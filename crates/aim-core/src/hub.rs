//! The live world: who is signed on, what they see, and what is on its way
//! to them.
//!
//! The Hub is one synchronous state machine meant to sit behind a mutex.
//! Every method that changes something may leave streams with new events:
//! before unlocking, collect them with [`Hub::take_wakes`], and wake their
//! tasks after unlocking.
//!
//! Three things hold between any two calls:
//!
//! * a screen name has at most one session;
//! * `Session::views` is what the session's client shows once it has drained
//!   its events, and equals what the Hub would compute now;
//! * everything between two people went through [`Hub::reach`], so it needed
//!   both to be visible to each other.

mod edit;
mod presence;
mod session;
mod signon;
mod standing;
mod stream;
mod talk;

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use crate::account::Account;
use crate::error::Error;
use crate::event::Event;
use crate::name::{NameKey, ScreenName};
use crate::text::Profile;
use crate::token::SessionToken;
use session::Session;
use standing::Standing;
use stream::Farewell;

pub use presence::Info;
pub use stream::{Attached, Batch, Numbered, StreamId};
pub use talk::{Sent, Warning};

/// The resident bot: always online, never warned, never the one to start.
#[derive(Clone, Debug)]
pub struct Bot {
    /// Its screen name.
    pub name: ScreenName,
    /// Its profile.
    pub profile: Profile,
}

/// The settings of a [`Hub`].
#[derive(Clone, Debug)]
pub struct Config {
    /// The bot, if there is one.
    pub bot: Option<Bot>,
    /// The message of the day.
    pub motd: Option<Arc<str>>,
    /// The most people signed on at once.
    pub max_sessions: usize,
    /// How long a session lives without a stream, in milliseconds.
    pub grace_ms: u64,
    /// How many events wait for a stream before the oldest are lost.
    pub outbox: usize,
}

impl Default for Config {
    /// The design's defaults, without a bot.
    fn default() -> Self {
        Self {
            bot: None,
            motd: None,
            max_sessions: 2_000,
            grace_ms: 20_000,
            outbox: 256,
        }
    }
}

/// Counters for the administrator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// People signed on now, without the bot.
    pub online: usize,
    /// The most people signed on at once.
    pub peak: usize,
    /// Instant messages people have sent; automatic answers and the bot's do
    /// not count.
    pub ims: u64,
    /// Successful sign-ons.
    pub sign_ons: u64,
}

/// Everyone who is signed on.
pub struct Hub {
    config: Config,
    started_at: u64,
    /// By serial number.
    sessions: HashMap<u64, Session>,
    /// Serial numbers.  An ended session is in neither index.
    tokens: HashMap<SessionToken, u64>,
    people: HashMap<NameKey, u64>,
    /// The sessions that have someone on their buddy list, so that a change
    /// reaches those who watch without asking everyone.
    watchers: HashMap<NameKey, BTreeSet<u64>>,
    standings: HashMap<NameKey, Standing>,
    /// Streams that still have to say goodbye.
    closing: HashMap<StreamId, Farewell>,
    wakes: BTreeSet<StreamId>,
    last_serial: u64,
    last_im: u64,
    stats: Stats,
}

impl Hub {
    /// An empty world.
    pub fn new(config: Config, now_ms: u64) -> Self {
        Self {
            config,
            started_at: now_ms,
            sessions: HashMap::new(),
            tokens: HashMap::new(),
            people: HashMap::new(),
            watchers: HashMap::new(),
            standings: HashMap::new(),
            closing: HashMap::new(),
            wakes: BTreeSet::new(),
            last_serial: 0,
            // Clients outlive the server: a message after a restart must not
            // get the number of one before it.
            last_im: now_ms.saturating_mul(1_000),
            stats: Stats::default(),
        }
    }

    /// The streams with something new to [`poll`](Self::poll) since the last
    /// call.  Take them before unlocking the Hub, wake them after.
    #[must_use = "a stream that is not woken sleeps on its events"]
    pub fn take_wakes(&mut self) -> Vec<StreamId> {
        std::mem::take(&mut self.wakes).into_iter().collect()
    }

    /// Whose session this is.  `None` when it has ended.
    pub fn whoami(&self, token: &SessionToken) -> Option<&ScreenName> {
        self.account(token).map(Account::name)
    }

    /// When a session began.  `None` when it has ended.
    pub fn signed_on_at(&self, token: &SessionToken) -> Option<u64> {
        self.session(*self.tokens.get(token)?)
            .map(|session| session.signed_on_at)
    }

    /// The account behind a session.  `None` when it has ended.
    pub fn account(&self, token: &SessionToken) -> Option<&Account> {
        self.session(*self.tokens.get(token)?)
            .map(|session| &session.account)
    }

    /// The bot's name, if there is a bot.
    pub fn bot_name(&self) -> Option<&ScreenName> {
        self.config.bot.as_ref().map(|bot| &bot.name)
    }

    /// The counters.
    pub fn stats(&self) -> Stats {
        Stats {
            online: self.sessions.len(),
            ..self.stats
        }
    }

    /// Everyone signed on, without the bot, ordered by key.  For administrators:
    /// it ignores visibility.
    pub fn online(&self) -> Vec<ScreenName> {
        let mut names: Vec<_> = self
            .sessions
            .values()
            .map(|session| session.account.name().clone())
            .collect();
        names.sort_by(|a, b| a.key().cmp(b.key()));
        names
    }

    /// Checks a session and counts one request against its rate limit, for
    /// requests the Hub has no method for.
    pub fn charge(&mut self, token: &SessionToken, now_ms: u64) -> Result<ScreenName, Error> {
        let serial = self.charged(token, now_ms)?;
        self.session(serial)
            .map(|s| s.account.name().clone())
            .ok_or(Error::NotSignedOn)
    }

    fn charged(&mut self, token: &SessionToken, now_ms: u64) -> Result<u64, Error> {
        let serial = self.serial(token)?;
        let session = self.sessions.get_mut(&serial).ok_or(Error::NotSignedOn)?;
        if session.may_request(now_ms) {
            Ok(serial)
        } else {
            Err(Error::TooManyRequests)
        }
    }

    fn serial(&self, token: &SessionToken) -> Result<u64, Error> {
        self.tokens.get(token).copied().ok_or(Error::NotSignedOn)
    }

    fn session(&self, serial: u64) -> Option<&Session> {
        self.sessions.get(&serial)
    }

    fn person(&self, key: &NameKey) -> Option<&Session> {
        self.session(*self.people.get(key)?)
    }

    /// Queues an event for a session and notes that its stream has work.
    fn push(&mut self, serial: u64, event: impl Into<Arc<Event>>) {
        if let Some(session) = self.sessions.get_mut(&serial) {
            self.wakes.extend(session.push(event.into()));
        }
    }

    fn push_me(&mut self, serial: u64) {
        if let Some(me) = self.session(serial).map(Session::me) {
            self.push(serial, Event::Me(me));
        }
    }
}

#[cfg(test)]
mod tests;
