//! Accounts on disk.
//!
//! What the Hub knows about an account is a copy, and requests for the same
//! account race.  One rule keeps the two in step: whoever changes a stored
//! account holds [`Accounts`] from before they look until the Hub knows too.
//! In particular
//!
//! * an edit is prepared by the Hub, stored, and then applied by the Hub, so
//!   a failed write changes neither;
//! * a sign-on reads the account and starts the session under the lock, and
//!   whoever deletes or bans an account ends its session under the lock, so no
//!   session outlives its account.
//!
//! Password hashes are computed outside it: they take long, and nothing is
//! decided until the lock is held and the stored hash is still the same.
//! There is one lock for everyone, because SQLite has one writer anyway.

mod lists;

use std::fs::OpenOptions;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use aim_core::{Account, Edit, NameKey, Privacy, Profile, ScreenName};
use rusqlite::{params, Connection, ErrorCode, OptionalExtension, TransactionBehavior};

/// `user_version` counts how many of these a database has had.
const MIGRATIONS: [&str; 1] = [include_str!("store/schema.sql")];

/// What can go wrong with the database.
#[derive(Debug, thiserror::Error)]
pub(crate) enum StoreError {
    #[error("database: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("database file: {0}")]
    File(#[from] std::io::Error),
    /// Going back to an older release is not supported.
    #[error("the database is from a newer release (schema {0})")]
    Newer(usize),
    /// A row that this program would not have written.
    #[error("the database has an invalid {0}")]
    Invalid(&'static str),
    /// An account that must exist does not.
    #[error("the account is not in the database")]
    Missing,
}

type Result<T> = std::result::Result<T, StoreError>;

/// The database.
pub(crate) struct Store {
    db: Mutex<Connection>,
}

/// Exclusive access to the accounts.
pub(crate) struct Accounts<'a> {
    db: MutexGuard<'a, Connection>,
}

/// What a sign-on is checked against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Credentials {
    /// Salted, so it is unique to one password of one account: if it is still
    /// the same later, so are they.
    pub(crate) hash: String,
    pub(crate) banned: bool,
}

/// What the administrator can see of an account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Record {
    pub(crate) name: String,
    pub(crate) banned: bool,
    pub(crate) created_at: u64,
    pub(crate) last_sign_on: Option<u64>,
}

impl Store {
    /// Opens the database, creating or upgrading it as needed.
    pub(crate) fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        create_private(path)?;
        let mut db = Connection::open(path)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
        // In WAL mode a crash can then lose the last changes, not the file.
        db.pragma_update(None, "synchronous", "NORMAL")?;
        db.pragma_update(None, "foreign_keys", true)?;
        migrate(&mut db)?;
        Ok(Self { db: Mutex::new(db) })
    }

    /// Takes the lock described at the top of this module.  Never call it
    /// while holding the Hub's.
    pub(crate) fn lock(&self) -> Accounts<'_> {
        Accounts {
            db: self.db.lock().unwrap_or_else(PoisonError::into_inner),
        }
    }
}

/// Password hashes are nobody else's business.  SQLite gives its other files
/// the same permissions.
fn create_private(path: &Path) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path).map(drop)
}

fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let done: usize = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if done > MIGRATIONS.len() {
        return Err(StoreError::Newer(done));
    }
    for migration in &MIGRATIONS[done..] {
        tx.execute_batch(migration)?;
    }
    tx.pragma_update(None, "user_version", MIGRATIONS.len())?;
    Ok(tx.commit()?)
}

impl Accounts<'_> {
    /// The password hash and standing of an account.
    pub(crate) fn credentials(&self, key: &NameKey) -> Result<Option<Credentials>> {
        let mut query = self
            .db
            .prepare_cached("SELECT pwhash, banned FROM accounts WHERE key = ?1")?;
        let found = query.query_row([key.as_str()], |row| {
            Ok(Credentials {
                hash: row.get(0)?,
                banned: row.get(1)?,
            })
        });
        Ok(found.optional()?)
    }

    /// Stores a new account.  Returns false when the name is taken.
    pub(crate) fn register(&mut self, account: &Account, hash: &str) -> Result<bool> {
        let tx = self.db.transaction()?;
        let name = account.name();
        let inserted = tx.execute(
            "INSERT INTO accounts (key, name, pwhash, profile, privacy, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                name.key().as_str(),
                name.as_str(),
                hash,
                account.profile().as_str(),
                account.privacy().as_str(),
                account.member_since(),
            ],
        );
        match inserted {
            Err(e) if e.sqlite_error_code() == Some(ErrorCode::ConstraintViolation) => {
                return Ok(false)
            }
            other => other?,
        };
        let id = tx.last_insert_rowid();
        lists::write_groups(&tx, id, account)?;
        lists::write_blocks(&tx, id, account)?;
        tx.commit()?;
        Ok(true)
    }

    /// Everything the Hub needs of an account.
    pub(crate) fn load(&self, key: &NameKey) -> Result<Account> {
        let (id, name, profile, privacy, created_at) = self
            .db
            .prepare_cached(
                "SELECT id, name, profile, privacy, created_at FROM accounts WHERE key = ?1",
            )?
            .query_row([key.as_str()], |row| {
                let texts: (String, String, String) = (row.get(1)?, row.get(2)?, row.get(3)?);
                Ok((
                    row.get::<_, i64>(0)?,
                    texts.0,
                    texts.1,
                    texts.2,
                    row.get(4)?,
                ))
            })
            .optional()?
            .ok_or(StoreError::Missing)?;
        Ok(Account::restore(
            ScreenName::parse(&name).map_err(|_| StoreError::Invalid("screen name"))?,
            lists::read_groups(&self.db, id)?,
            lists::read_blocks(&self.db, id)?,
            Privacy::parse(&privacy).ok_or(StoreError::Invalid("privacy"))?,
            Profile::parse(&profile).map_err(|_| StoreError::Invalid("profile"))?,
            created_at,
        ))
    }

    /// Stores an account after `edit`, writing the part that it changed.
    pub(crate) fn save(&mut self, account: &Account, edit: &Edit) -> Result<()> {
        let tx = self.db.transaction()?;
        let id: i64 = tx
            .prepare_cached("SELECT id FROM accounts WHERE key = ?1")?
            .query_row([account.name().key().as_str()], |row| row.get(0))
            .optional()?
            .ok_or(StoreError::Missing)?;
        match edit {
            Edit::AddBuddy { .. }
            | Edit::RemoveBuddy { .. }
            | Edit::MoveBuddy { .. }
            | Edit::AddGroup { .. }
            | Edit::RemoveGroup { .. }
            | Edit::RenameGroup { .. } => lists::write_groups(&tx, id, account)?,
            Edit::Block { .. } | Edit::Unblock { .. } => lists::write_blocks(&tx, id, account)?,
            Edit::SetPrivacy(_) | Edit::SetProfile(_) => {
                tx.execute(
                    "UPDATE accounts SET privacy = ?2, profile = ?3 WHERE id = ?1",
                    params![id, account.privacy().as_str(), account.profile().as_str()],
                )?;
            }
        }
        Ok(tx.commit()?)
    }

    /// Notes when someone signed on.
    pub(crate) fn note_sign_on(&self, key: &NameKey, now_ms: u64) -> Result<bool> {
        self.update(
            "UPDATE accounts SET last_signon = ?2 WHERE key = ?1",
            params![key.as_str(), now_ms],
        )
    }

    /// Replaces a password.  Returns whether there is such an account.
    pub(crate) fn set_password(&self, key: &NameKey, hash: &str) -> Result<bool> {
        self.update(
            "UPDATE accounts SET pwhash = ?2 WHERE key = ?1",
            params![key.as_str(), hash],
        )
    }

    /// Bans or unbans.  Returns whether there is such an account.
    pub(crate) fn set_banned(&self, key: &NameKey, banned: bool) -> Result<bool> {
        self.update(
            "UPDATE accounts SET banned = ?2 WHERE key = ?1",
            params![key.as_str(), banned],
        )
    }

    /// Deletes an account and its lists.  Returns whether there was one.
    pub(crate) fn delete(&self, key: &NameKey) -> Result<bool> {
        self.update("DELETE FROM accounts WHERE key = ?1", params![key.as_str()])
    }

    fn update(&self, sql: &str, params: &[&dyn rusqlite::ToSql]) -> Result<bool> {
        Ok(self.db.prepare_cached(sql)?.execute(params)? > 0)
    }

    /// The administrator's view of an account.
    pub(crate) fn record(&self, key: &NameKey) -> Result<Option<Record>> {
        let sql = "SELECT name, banned, created_at, last_signon FROM accounts WHERE key = ?1";
        let found = self.db.query_row(sql, [key.as_str()], |row| {
            Ok(Record {
                name: row.get(0)?,
                banned: row.get(1)?,
                created_at: row.get(2)?,
                last_sign_on: row.get(3)?,
            })
        });
        Ok(found.optional()?)
    }

    /// How many accounts there are.
    pub(crate) fn count(&self) -> Result<u64> {
        let sql = "SELECT count(*) FROM accounts";
        Ok(self.db.query_row(sql, [], |row| row.get(0))?)
    }

    /// Fails when the database is unusable.
    pub(crate) fn check(&self) -> Result<()> {
        let mut query = self.db.prepare_cached("SELECT 1 FROM accounts LIMIT 1")?;
        query.exists([])?;
        Ok(())
    }

    /// Moves everything into the main file, so that a copy of that file alone
    /// is a complete backup.
    pub(crate) fn checkpoint(&self) -> Result<()> {
        Ok(self
            .db
            .pragma_update_and_check(None, "wal_checkpoint", "TRUNCATE", |_| Ok(()))?)
    }
}

#[cfg(test)]
mod tests;
