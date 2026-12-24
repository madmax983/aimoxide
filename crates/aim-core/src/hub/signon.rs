//! The beginning and end of sessions.

use super::session::Session;
use super::stream::Farewell;
use super::Hub;
use crate::account::Account;
use crate::error::Error;
use crate::event::{Bye, ByeReason};
use crate::name::{NameKey, ScreenName};
use crate::token::SessionToken;

impl Hub {
    /// Signs someone on, whose password the caller has checked, and signs off
    /// their older session.  The session ends unless a stream is attached
    /// within the grace period.
    pub fn sign_on(
        &mut self,
        account: Account,
        token: SessionToken,
        now_ms: u64,
    ) -> Result<(), Error> {
        let name = account.name().clone();
        let key = name.key();
        if self.bot_name().is_some_and(|bot| bot.key() == key) {
            return Err(Error::Reserved);
        }
        let older = self.people.get(key).copied();
        if older.is_none() && self.sessions.len() >= self.config.max_sessions {
            return Err(Error::Full);
        }
        // A token names one session.  Random ones never meet, but a caller's
        // mistake must not leave a session behind that nobody can end.
        if let Some(&holder) = self
            .tokens
            .get(&token)
            .filter(|serial| older != Some(**serial))
        {
            self.finish(holder, ByeReason::SignedOff.into(), now_ms);
        }
        if let Some(older) = older {
            self.end(older, ByeReason::SignedOnElsewhere.into(), now_ms);
        }

        self.last_serial += 1;
        let serial = self.last_serial;
        let level = self.level(key, now_ms);
        let buddies: Vec<NameKey> = account.buddies().map(|buddy| buddy.key().clone()).collect();
        let session = Session::new(serial, token, account, level, self.config.outbox, now_ms);
        self.sessions.insert(serial, session);
        self.tokens.insert(token, serial);
        self.people.insert(key.clone(), serial);
        self.rebuild_views(serial);
        for buddy in &buddies {
            self.watch(serial, buddy);
        }
        self.announce(key);
        self.stats.sign_ons += 1;
        self.stats.peak = self.stats.peak.max(self.sessions.len());
        Ok(())
    }

    /// Signs someone off at their own request.
    pub fn sign_off(&mut self, token: &SessionToken, now_ms: u64) -> Result<ScreenName, Error> {
        let serial = self.serial(token)?;
        self.finish(serial, ByeReason::SignedOff.into(), now_ms)
            .ok_or(Error::NotSignedOn)
    }

    /// Signs someone off for an administrator, who may give a reason to show.
    /// Returns whether they were signed on.
    pub fn kick(&mut self, who: &NameKey, reason: Option<&str>, now_ms: u64) -> bool {
        let mut bye = Bye::from(ByeReason::Kicked);
        if let Some(reason) = reason.map(str::trim).filter(|reason| !reason.is_empty()) {
            bye.message = format!("You have been signed off by an administrator: {reason}");
        }
        let serial = self.people.get(who).copied();
        serial
            .and_then(|serial| self.finish(serial, bye, now_ms))
            .is_some()
    }

    /// Signs everyone off because the server is stopping.
    pub fn end_all(&mut self, now_ms: u64) {
        let serials: Vec<u64> = self.sessions.keys().copied().collect();
        for serial in serials {
            // Nobody will be left to see the others go.
            self.end(serial, ByeReason::ServerShutdown.into(), now_ms);
        }
    }

    /// Lets time pass; call it about once a second.  Signs off the sessions
    /// whose grace period is over, and returns their names; announces warning
    /// levels that have fallen; forgets what is no longer needed.
    pub fn tick(&mut self, now_ms: u64) -> Vec<ScreenName> {
        let grace = self.config.grace_ms;
        let mut expired: Vec<u64> = self
            .sessions
            .values_mut()
            .filter_map(|session| session.life.tick(now_ms, grace).then_some(session.serial))
            .collect();
        expired.sort_unstable();
        let ended = expired
            .into_iter()
            .filter_map(|serial| self.finish(serial, ByeReason::SignedOff.into(), now_ms))
            .collect();
        self.settle_levels(now_ms);
        self.closing
            .retain(|_, farewell| !farewell.is_overdue(now_ms, grace));
        ended
    }

    /// Ends a session and tells those who were watching.
    fn finish(&mut self, serial: u64, bye: Bye, now_ms: u64) -> Option<ScreenName> {
        let name = self.end(serial, bye, now_ms)?;
        self.announce(name.key());
        Some(name)
    }

    /// Ends a session without updating anyone's view of it.
    fn end(&mut self, serial: u64, bye: Bye, now_ms: u64) -> Option<ScreenName> {
        self.close_typing(serial, true);
        let session = self.sessions.remove(&serial)?;
        let name = session.account.name().clone();
        self.tokens.remove(&session.token);
        self.people.remove(name.key());
        for buddy in session.account.buddies() {
            self.unwatch(serial, buddy.key());
        }
        if let Some(stream) = session.stream() {
            self.closing
                .insert(stream, Farewell::new(Some(session.outbox), bye, now_ms));
            self.wakes.insert(stream);
        }
        Some(name)
    }
}
