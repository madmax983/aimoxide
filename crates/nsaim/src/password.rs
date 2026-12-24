//! Password hashing: Argon2id, a few at a time.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use argon2::password_hash::{self, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};

/// Each hash takes 19 MiB and a processor.  Without a limit, a crowd at the
/// door would take the whole machine.
const AT_ONCE: usize = 2;
/// How long a request waits for its turn.  It occupies a connection thread
/// meanwhile, so not long.
const PATIENCE: Duration = Duration::from_secs(3);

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

/// The password hasher.
pub(crate) struct Passwords {
    argon: Argon2<'static>,
    /// The hash of nothing in particular, checked for names that do not
    /// exist, so that they take as long as a wrong password.
    dummy: String,
    gate: Gate,
}

impl Passwords {
    pub(crate) fn new() -> Result<Self, PasswordError> {
        Self::with_gate(Gate::new(AT_ONCE, PATIENCE))
    }

    fn with_gate(gate: Gate) -> Result<Self, PasswordError> {
        let params = Params::new(19 * 1024, 2, 1, None).map_err(password_hash::Error::from)?;
        let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let dummy = hash(&argon, "")?;
        Ok(Self { argon, dummy, gate })
    }

    /// Hashes a new password, as a PHC string.
    pub(crate) fn hash(&self, password: &str) -> Result<String, PasswordError> {
        let _turn = self.gate.enter().ok_or(PasswordError::Busy)?;
        hash(&self.argon, password)
    }

    /// Whether a password matches a stored hash.  Without a hash the answer
    /// is no, and takes as long.
    pub(crate) fn verify(&self, password: &str, hash: Option<&str>) -> Result<bool, PasswordError> {
        let stored = PasswordHash::new(hash.unwrap_or(&self.dummy))?;
        let _turn = self.gate.enter().ok_or(PasswordError::Busy)?;
        match self.argon.verify_password(password.as_bytes(), &stored) {
            Ok(()) => Ok(hash.is_some()),
            Err(password_hash::Error::Password) => Ok(false),
            Err(e) => Err(e.into()),
        }
    }
}

fn hash(argon: &Argon2<'_>, password: &str) -> Result<String, PasswordError> {
    let mut salt = [0; 16];
    getrandom::fill(&mut salt)?;
    let salt = SaltString::encode_b64(&salt)?;
    Ok(argon.hash_password(password.as_bytes(), &salt)?.to_string())
}

/// A counting semaphore for threads.
struct Gate {
    free: Mutex<usize>,
    freed: Condvar,
    patience: Duration,
}

struct Turn<'a>(&'a Gate);

impl Gate {
    const fn new(places: usize, patience: Duration) -> Self {
        Self {
            free: Mutex::new(places),
            freed: Condvar::new(),
            patience,
        }
    }

    fn lock(&self) -> MutexGuard<'_, usize> {
        self.free.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for a place, but not for ever.
    fn enter(&self) -> Option<Turn<'_>> {
        let (mut free, _) = self
            .freed
            .wait_timeout_while(self.lock(), self.patience, |free| *free == 0)
            .unwrap_or_else(PoisonError::into_inner);
        *free = free.checked_sub(1)?;
        Some(Turn(self))
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *self.0.lock() += 1;
        self.0.freed.notify_one();
    }
}

#[cfg(test)]
mod tests;
