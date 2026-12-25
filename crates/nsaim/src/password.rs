//! Password hashing: Argon2id, a few at a time.

use std::ops::{Deref, DerefMut};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use argon2::password_hash::{self, Output, PasswordHash, Salt, SaltString};
use argon2::{Algorithm, Argon2, Block, Params, Version};

/// Each hash takes 19 MiB and a processor.  Without a limit, a crowd at the
/// door would take the whole machine.
const AT_ONCE: usize = 2;
/// How long a request waits for its turn.  It occupies a connection thread
/// meanwhile, so not long.
const PATIENCE: Duration = Duration::from_secs(3);
/// How many may wait.  With those being served they must be fewer than the
/// connection threads (`maxthreads`), which have IMs to pass on as well.
const QUEUE: usize = 4;

/// Why a password could not be hashed or checked.
#[derive(Debug, thiserror::Error)]
pub(crate) enum PasswordError {
    /// Too many others are ahead.
    #[error("too many passwords to check")]
    Busy,
    /// The parameters or a stored hash are broken.
    #[error("password hash: {0}")]
    Hash(#[from] password_hash::Error),
    /// The system has no random numbers.
    #[error("random numbers: {0}")]
    Random(#[from] getrandom::Error),
}

/// A password for someone who forgot theirs: 80 random bits, without letters and
/// digits that look alike.
pub(crate) fn random() -> Result<String, PasswordError> {
    const LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
    let mut random = [0_u8; 16];
    getrandom::fill(&mut random)?;
    Ok(random
        .iter()
        .map(|byte| char::from(LETTERS[usize::from(byte % 32)]))
        .collect())
}

/// The password hasher.
pub(crate) struct Passwords {
    argon: Argon2<'static>,
    /// The hash of nothing in particular, checked for names that do not
    /// exist, so that they take as long as a wrong password.
    dummy: String,
    desks: Desks,
}

impl Passwords {
    pub(crate) fn new() -> Result<Self, PasswordError> {
        Self::with(AT_ONCE, QUEUE, PATIENCE)
    }

    fn with(at_once: usize, queue: usize, patience: Duration) -> Result<Self, PasswordError> {
        let params = Params::new(19 * 1024, 2, 1, None).map_err(password_hash::Error::from)?;
        let desks = Desks::new(at_once, params.block_count(), queue, patience);
        let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut hasher = Self {
            argon,
            dummy: String::new(),
            desks,
        };
        hasher.dummy = hasher.hash("")?;
        Ok(hasher)
    }

    /// Hashes a new password, as a PHC string.
    pub(crate) fn hash(&self, password: &str) -> Result<String, PasswordError> {
        let mut raw_salt = [0; 16];
        getrandom::fill(&mut raw_salt)?;
        let salt = SaltString::encode_b64(&raw_salt)?;
        let mut desk = self.desks.sit().ok_or(PasswordError::Busy)?;
        let output = compute(
            &self.argon,
            password,
            &raw_salt,
            Params::DEFAULT_OUTPUT_LEN,
            &mut desk,
        )?;
        Ok(PasswordHash {
            algorithm: Algorithm::Argon2id.ident(),
            version: Some(Version::V0x13.into()),
            params: self.argon.params().try_into()?,
            salt: Some(salt.as_salt()),
            hash: Some(output),
        }
        .to_string())
    }

    /// Whether a password matches a stored hash.  Without a hash the answer
    /// is no, and takes as long.
    pub(crate) fn verify(&self, password: &str, hash: Option<&str>) -> Result<bool, PasswordError> {
        let stored = PasswordHash::new(hash.unwrap_or(&self.dummy))?;
        let (Some(salt), Some(expected)) = (stored.salt, stored.hash) else {
            return Err(password_hash::Error::PhcStringField.into());
        };
        let mut raw_salt = [0; Salt::MAX_LENGTH];
        let raw_salt = salt.decode_b64(&mut raw_salt)?;
        // With the parameters it was made with, which may not be today's.
        let argon = Argon2::new(
            stored.algorithm.try_into()?,
            stored
                .version
                .map_or(Ok(Version::V0x13), Version::try_from)
                .map_err(password_hash::Error::from)?,
            Params::try_from(&stored)?,
        );
        let mut desk = self.desks.sit().ok_or(PasswordError::Busy)?;
        let output = compute(&argon, password, raw_salt, expected.len(), &mut desk)?;
        // `Output` compares in constant time.
        Ok(output == expected && hash.is_some())
    }
}

fn compute(
    argon: &Argon2<'_>,
    password: &str,
    salt: &[u8],
    len: usize,
    desk: &mut Vec<Block>,
) -> Result<Output, password_hash::Error> {
    let blocks = argon.params().block_count();
    if desk.len() < blocks {
        desk.resize(blocks, Block::default());
    }
    Output::init_with(len, |out| {
        Ok(argon.hash_password_into_with_memory(password.as_bytes(), salt, out, desk)?)
    })
}

/// The places to work at, each with the memory that one hash needs.  They are
/// kept because giving 19 MiB back and asking again, from many threads, leaves
/// holes that the allocator cannot fill: every thread ended up holding 60 MiB.
struct Desks {
    room: Mutex<Room>,
    freed: Condvar,
    queue: usize,
    patience: Duration,
}

struct Room {
    free: Vec<Vec<Block>>,
    waiting: usize,
}

/// A place taken, until it is dropped.
struct Desk<'a> {
    desks: &'a Desks,
    memory: Vec<Block>,
}

impl Desks {
    fn new(places: usize, blocks: usize, queue: usize, patience: Duration) -> Self {
        Self {
            room: Mutex::new(Room {
                free: vec![vec![Block::default(); blocks]; places],
                waiting: 0,
            }),
            freed: Condvar::new(),
            queue,
            patience,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Room> {
        self.room.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for a place, but not for ever, and not behind too many others.
    fn sit(&self) -> Option<Desk<'_>> {
        let mut room = self.lock();
        if room.free.is_empty() && room.waiting >= self.queue {
            return None;
        }
        room.waiting += 1;
        let (mut room, _) = self
            .freed
            .wait_timeout_while(room, self.patience, |room| room.free.is_empty())
            .unwrap_or_else(PoisonError::into_inner);
        room.waiting -= 1;
        let memory = room.free.pop()?;
        drop(room);
        Some(Desk {
            desks: self,
            memory,
        })
    }
}

impl Deref for Desk<'_> {
    type Target = Vec<Block>;

    fn deref(&self) -> &Vec<Block> {
        &self.memory
    }
}

impl DerefMut for Desk<'_> {
    fn deref_mut(&mut self) -> &mut Vec<Block> {
        &mut self.memory
    }
}

impl Drop for Desk<'_> {
    fn drop(&mut self) {
        self.desks
            .lock()
            .free
            .push(std::mem::take(&mut self.memory));
        self.desks.freed.notify_one();
    }
}

#[cfg(test)]
mod tests;
