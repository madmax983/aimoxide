//! What a screen name keeps when it signs off: its warning level, and how
//! many IMs it may send, so that signing on again resets neither.

use aim_rules::bucket::Bucket;
use aim_rules::warning::{may_send, Level};

use super::session::Queued;
use super::Hub;
use crate::error::Error;
use crate::limits::IM_RATE;
use crate::name::NameKey;

pub(super) struct Standing {
    level: Level,
    ims: Bucket,
}

impl Standing {
    fn new(now_ms: u64) -> Self {
        Self {
            level: Level::new(),
            ims: Bucket::new(now_ms, IM_RATE),
        }
    }

    /// Whether forgetting it makes no difference.
    fn is_clean(&self, now_ms: u64) -> bool {
        self.level.at(now_ms) == 0 && self.ims.is_full(now_ms, IM_RATE)
    }
}

impl Hub {
    /// Someone's warning level right now.
    pub(super) fn level(&self, key: &NameKey, now_ms: u64) -> u8 {
        self.standings
            .get(key)
            .map_or(0, |standing| standing.level.at(now_ms))
    }

    /// Counts one IM against its sender and returns their warning level.
    pub(super) fn charge_im(&mut self, from: &NameKey, now_ms: u64) -> Result<u8, Error> {
        let standing = self.standing(from, now_ms);
        let level = standing.level.at(now_ms);
        if !may_send(level) {
            return Err(Error::WarnedOut);
        }
        if !standing.ims.try_take(now_ms, IM_RATE.slowed(level)) {
            return Err(Error::TooManyIms);
        }
        Ok(level)
    }

    pub(super) fn raise_level(&mut self, key: &NameKey, anonymous: bool, now_ms: u64) -> u8 {
        self.standing(key, now_ms).level.raise(now_ms, anonymous)
    }

    fn standing(&mut self, key: &NameKey, now_ms: u64) -> &mut Standing {
        self.standings
            .entry(key.clone())
            .or_insert_with(|| Standing::new(now_ms))
    }

    /// Announces the levels that have fallen since they were last announced,
    /// and forgets the standings that are clean again.
    pub(super) fn settle_levels(&mut self, now_ms: u64) {
        let mut fallen: Vec<(u64, NameKey, u8)> = Vec::new();
        for (key, standing) in &self.standings {
            let level = standing.level.at(now_ms);
            if let Some(session) = self.person(key).filter(|session| session.level != level) {
                fallen.push((session.serial, key.clone(), level));
            }
        }
        for (serial, key, level) in fallen {
            self.show_level(serial, &key, level);
        }
        self.standings
            .retain(|_, standing| !standing.is_clean(now_ms));
    }

    /// Tells a person and everyone watching them their new level.
    pub(super) fn show_level(&mut self, serial: u64, key: &NameKey, level: u8) {
        if let Some(session) = self.sessions.get_mut(&serial) {
            session.level = level;
        }
        self.queue(serial, Queued::Me);
        self.announce(key);
    }
}
