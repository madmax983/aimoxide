//! What every part of the module shares.

use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{SystemTime, UNIX_EPOCH};

use aim_core::{AddressLimits, Error};
use ns_core::log::Severity;
use nsd::Global;

use crate::bot::Queue;
use crate::config::Settings;
use crate::live::Live;
use crate::password::{PasswordError, Passwords};
use crate::store::{Store, StoreError};

/// The messenger of one server.
pub(crate) struct App {
    pub(crate) settings: Settings,
    pub(crate) started_ms: u64,
    pub(crate) live: Arc<Live>,
    pub(crate) store: Store,
    pub(crate) passwords: Passwords,
    pub(crate) bot: Queue,
    limits: Mutex<AddressLimits>,
    pub(crate) runtime: tokio::runtime::Handle,
    /// Weak, because the server's callbacks hold the `App`.
    global: Weak<Global>,
}

/// Why the module cannot start.
#[derive(Debug, thiserror::Error)]
pub(crate) enum StartError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Password(#[from] PasswordError),
}

/// Milliseconds since the epoch, the Hub's only idea of time.
pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

impl App {
    pub(crate) fn new(settings: Settings, global: &Arc<Global>) -> Result<Self, StartError> {
        let started_ms = now_ms();
        Ok(Self {
            started_ms,
            live: Arc::new(Live::new(settings.hub.clone(), started_ms)),
            store: Store::open(&settings.database)?,
            passwords: Passwords::new()?,
            bot: Queue::default(),
            limits: Mutex::new(AddressLimits::new()),
            runtime: global.runtime.clone(),
            global: Arc::downgrade(global),
            settings,
        })
    }

    /// Writes to the server log.  Never pass it the text of a message, a
    /// password or a token.
    pub(crate) fn log(&self, severity: Severity, message: &str) {
        if let Some(global) = self.global.upgrade() {
            global.log(severity, &format!("nsaim: {message}"));
        }
    }

    /// Counts a request against the limits of a client address.
    pub(crate) fn limit(
        &self,
        count: fn(&mut AddressLimits, IpAddr, u64) -> Result<(), Error>,
        address: IpAddr,
    ) -> Result<(), Error> {
        let mut limits = self.limits.lock().unwrap_or_else(PoisonError::into_inner);
        count(&mut limits, address, now_ms())
    }

    /// Lets a second pass.
    pub(crate) fn tick(&self) {
        for name in self.live.with(aim_core::Hub::tick) {
            self.log(Severity::Notice, &format!("{name} is gone"));
        }
        let now = now_ms();
        self.limits
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .prune(now);
        self.bot.prune();
    }

    /// The last thing to happen.
    pub(crate) fn close(&self) {
        let done = self.store.lock().checkpoint();
        if let Err(e) = done {
            self.log(Severity::Warning, &format!("checkpoint: {e}"));
        }
    }
}
