//! What people change about themselves.

use std::collections::BTreeSet;

use super::Hub;
use crate::account::{Account, Edit};
use crate::error::Error;
use crate::event::{Event, Roster};
use crate::name::NameKey;
use crate::text::AwayText;
use crate::token::SessionToken;

impl Hub {
    /// Goes away with a message, or comes back with `None`.  A new message
    /// begins a new away period.
    pub fn away(
        &mut self,
        token: &SessionToken,
        message: Option<AwayText>,
        now_ms: u64,
    ) -> Result<(), Error> {
        let serial = self.charged(token, now_ms)?;
        let session = self.sessions.get_mut(&serial).ok_or(Error::NotSignedOn)?;
        if session.away != message {
            session.away = message;
            session.answered.clear();
            self.show_change(serial);
        }
        Ok(())
    }

    /// Becomes idle, having been so for some seconds already, or active with
    /// `None`.  Someone who is idle stays so since the same moment.
    pub fn idle(
        &mut self,
        token: &SessionToken,
        seconds: Option<u64>,
        now_ms: u64,
    ) -> Result<(), Error> {
        let serial = self.charged(token, now_ms)?;
        let session = self.sessions.get_mut(&serial).ok_or(Error::NotSignedOn)?;
        if session.idle_since.is_some() != seconds.is_some() {
            session.idle_since = seconds.map(|seconds| {
                // Nobody has been idle for longer than they are signed on.
                now_ms
                    .saturating_sub(seconds.saturating_mul(1_000))
                    .max(session.signed_on_at)
            });
            self.show_change(serial);
        }
        Ok(())
    }

    /// Counts and checks a change of the stored settings without making it,
    /// and returns the account as it will be.
    ///
    /// Storing takes time the Hub's lock must not be held for.  So: under a
    /// lock of the store's own, `prepare`, store, [`apply`](Self::apply).
    pub fn prepare(
        &mut self,
        token: &SessionToken,
        edit: &Edit,
        now_ms: u64,
    ) -> Result<Account, Error> {
        let serial = self.charged(token, now_ms)?;
        let mut account = self
            .session(serial)
            .ok_or(Error::NotSignedOn)?
            .account
            .clone();
        account.apply(edit)?;
        Ok(account)
    }

    /// Makes a change of the stored settings, and updates the views of
    /// everyone it makes visible or invisible.  Does not count against the
    /// rate limit; [`prepare`](Self::prepare) did.
    pub fn apply(&mut self, token: &SessionToken, edit: &Edit) -> Result<(), Error> {
        let serial = self.serial(token)?;
        let session = self.sessions.get_mut(&serial).ok_or(Error::NotSignedOn)?;
        let before = session.account.clone();
        session.account.apply(edit)?;
        let after = &session.account;
        let lists_changed =
            before.groups() != after.groups() || !before.blocks().eq(after.blocks());
        let me_changed = before.privacy() != after.privacy() || before.profile() != after.profile();
        let (old, new) = (keys(&before), keys(after));
        for key in old.difference(&new) {
            self.unwatch(serial, key);
        }
        for key in new.difference(&old) {
            self.watch(serial, key);
        }

        self.close_typing(serial, false);
        if me_changed {
            self.push_me(serial);
        }
        if lists_changed {
            self.rebuild_views(serial);
            if let Some(session) = self.session(serial) {
                let roster = Roster {
                    groups: session.groups(),
                    blocked: session.blocked(),
                };
                self.push(serial, Event::Roster(roster));
            }
        }
        // Without a list change one's own views stay: privacy never hides
        // the people on one's own list.
        self.announce(before.name().key());
        Ok(())
    }

    /// Tells a person and everyone watching them that their state changed.
    fn show_change(&mut self, serial: u64) {
        self.push_me(serial);
        if let Some(key) = self.session(serial).map(|session| session.key().clone()) {
            self.announce(&key);
        }
    }
}

fn keys(account: &Account) -> BTreeSet<NameKey> {
    account.buddies().map(|buddy| buddy.key().clone()).collect()
}
