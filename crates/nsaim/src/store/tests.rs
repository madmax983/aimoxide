use aim_core::GroupName;

use super::*;

fn name(text: &str) -> ScreenName {
    ScreenName::parse(text).unwrap()
}

fn group(text: &str) -> GroupName {
    GroupName::parse(text).unwrap()
}

struct Fixture {
    store: Store,
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("data/aim.db")).unwrap();
        Self { store, dir }
    }

    /// Another connection, for doing what this program never does.
    fn sql(&self, sql: &str) {
        self.raw().execute_batch(sql).unwrap();
    }

    fn raw(&self) -> Connection {
        Connection::open(self.dir.path().join("data/aim.db")).unwrap()
    }

    fn register(&self, who: &str) -> Account {
        let account = Account::new(name(who), Some(&name("Crabby")), 1_000);
        assert!(self.store.lock().register(&account, "hash").unwrap());
        account
    }
}

#[test]
fn an_account_comes_back_as_it_was_stored() {
    let f = Fixture::new();
    let mut account = f.register("Sk8er Boi");
    let key = account.name().key().clone();
    assert_eq!(f.store.lock().load(&key).unwrap(), account);

    let edits = [
        Edit::AddBuddy {
            name: name("Zed Zed"),
            group: group("Buddies"),
        },
        Edit::AddBuddy {
            name: name("Amy"),
            group: group("Buddies"),
        },
        Edit::AddBuddy {
            name: name("Mum"),
            group: group("Ze Family'; --"),
        },
        Edit::MoveBuddy {
            name: name("amy"),
            group: group("Family"),
        },
        Edit::RemoveBuddy {
            name: name("crabby"),
        },
        Edit::AddGroup { group: group("A") },
        Edit::RemoveGroup {
            group: group("Co-Workers"),
        },
        Edit::RenameGroup {
            group: group("Buddies"),
            to: group("Pals"),
        },
        Edit::Block { name: name("Moe") },
        Edit::Block { name: name("Joe") },
        Edit::Unblock { name: name("moe") },
        Edit::SetPrivacy(Privacy::Buddies),
        Edit::SetProfile(Profile::parse("hi\n%n").unwrap()),
    ];
    for edit in edits {
        account.apply(&edit).unwrap();
        f.store.lock().save(&account, &edit).unwrap();
        assert_eq!(f.store.lock().load(&key).unwrap(), account, "{edit:?}");
    }
}

#[test]
fn names_with_the_same_key_are_taken() {
    let f = Fixture::new();
    f.register("Sk8er Boi");
    let twin = Account::new(name("SK8ERBOI"), None, 5);
    assert!(!f.store.lock().register(&twin, "other").unwrap());
    let found = f.store.lock().credentials(twin.name().key()).unwrap();
    assert_eq!(found.unwrap().hash, "hash");
    assert_eq!(f.store.lock().count().unwrap(), 1);
}

#[test]
fn standing_and_record() {
    let f = Fixture::new();
    let account = f.register("Sk8er Boi");
    let (key, nobody) = (account.name().key(), name("Nobody Here"));
    let db = f.store.lock();
    assert!(!db.credentials(key).unwrap().unwrap().banned);
    assert!(db.set_banned(key, true).unwrap());
    assert!(db.set_password(key, "new").unwrap());
    assert!(db.note_sign_on(key, 77).unwrap());
    let c = db.credentials(key).unwrap().unwrap();
    assert_eq!((c.hash.as_str(), c.banned), ("new", true));
    let r = db.record(key).unwrap().unwrap();
    assert_eq!((r.name.as_str(), r.banned), ("Sk8er Boi", true));
    assert_eq!((r.created_at, r.last_sign_on), (1_000, Some(77)));

    assert_eq!(db.credentials(nobody.key()).unwrap(), None);
    assert_eq!(db.record(nobody.key()).unwrap(), None);
    assert!(!db.set_banned(nobody.key(), true).unwrap());
    assert!(!db.set_password(nobody.key(), "x").unwrap());
    assert!(!db.delete(nobody.key()).unwrap());
    assert!(matches!(db.load(nobody.key()), Err(StoreError::Missing)));
}

#[test]
fn deleting_takes_the_lists_along() {
    let f = Fixture::new();
    let mut account = f.register("Sk8er Boi");
    let edit = Edit::Block { name: name("Moe") };
    account.apply(&edit).unwrap();
    f.store.lock().save(&account, &edit).unwrap();
    assert!(f.store.lock().delete(account.name().key()).unwrap());
    for table in ["accounts", "\"groups\"", "buddies", "blocks"] {
        let sql = format!("SELECT count(*) FROM {table}");
        let left: u64 = f.raw().query_row(&sql, [], |r| r.get(0)).unwrap();
        assert_eq!(left, 0, "{table}");
    }
    assert!(matches!(
        f.store.lock().save(&account, &edit),
        Err(StoreError::Missing)
    ));
}

#[test]
fn a_failed_write_changes_nothing() {
    let f = Fixture::new();
    let mut account = f.register("Sk8er Boi");
    let before = account.clone();
    f.sql("CREATE TRIGGER full BEFORE INSERT ON buddies BEGIN SELECT RAISE(ABORT, 'full'); END");
    let edit = Edit::AddBuddy {
        name: name("Amy"),
        group: group("Buddies"),
    };
    account.apply(&edit).unwrap();
    let mut db = f.store.lock();
    assert!(db.save(&account, &edit).is_err());
    assert_eq!(db.load(before.name().key()).unwrap(), before);
}

#[test]
fn rows_nobody_wrote_are_errors() {
    for (sql, what) in [
        ("UPDATE accounts SET name = '7'", "screen name"),
        ("UPDATE accounts SET privacy = 'none'", "privacy"),
        ("UPDATE accounts SET profile = char(1)", "profile"),
        ("UPDATE buddies SET name = '<b>'", "name on a list"),
        (
            "INSERT INTO \"groups\" VALUES ((SELECT id FROM accounts), '', 9)",
            "group name",
        ),
    ] {
        let f = Fixture::new();
        let account = f.register("Sk8er Boi");
        f.sql(sql);
        let loaded = f.store.lock().load(account.name().key());
        match loaded {
            Err(StoreError::Invalid(found)) => assert_eq!(found, what),
            other => panic!("{sql}: {other:?}"),
        }
    }
}

#[test]
fn a_database_is_kept_private_checked_and_reopened() {
    let f = Fixture::new();
    let account = f.register("Sk8er Boi");
    let path = f.dir.path().join("data/aim.db");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let mode: String = f
        .raw()
        .pragma_query_value(None, "journal_mode", |r| r.get(0))
        .unwrap();
    assert_eq!(mode, "wal");

    f.store.lock().check().unwrap();
    f.store.lock().checkpoint().unwrap();
    let copy = f.dir.path().join("copy.db");
    std::fs::copy(&path, &copy).unwrap();
    let copy = Store::open(&copy).unwrap();
    assert_eq!(copy.lock().load(account.name().key()).unwrap(), account);

    f.sql("DROP TABLE accounts");
    assert!(f.store.lock().check().is_err());
}

#[test]
fn a_newer_database_is_left_alone() {
    let f = Fixture::new();
    f.sql("PRAGMA user_version = 99");
    let again = Store::open(&f.dir.path().join("data/aim.db"));
    assert!(matches!(again, Err(StoreError::Newer(99))));
}
