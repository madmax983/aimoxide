//! Who can reach whom, and keeping everyone's view of their buddies current.

use std::collections::HashMap;

use aim_rules::visibility::visible;
use serde::Serialize;

use super::session::Session;
use super::{Bot, Hub};
use crate::error::Error;
use crate::event::{Buddy, Event, Status, Typing, TypingState};
use crate::name::{NameKey, ScreenName};
use crate::text::{AwayText, Profile};
use crate::token::SessionToken;

/// Someone who is signed on and can be reached.
pub(super) enum Reached<'a> {
    Bot(&'a Bot),
    Person(&'a Session),
}

/// What one person can look up about another.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    /// The registered spelling.
    pub screen_name: ScreenName,
    /// The profile.
    pub profile: Profile,
    /// Online or away.
    pub status: Status,
    /// The away message while away.
    pub away_message: Option<AwayText>,
    /// Since when they are idle.
    pub idle_since: Option<u64>,
    /// The warning level in percent.
    pub warning: u8,
    /// When their session began.
    pub signed_on_at: u64,
    /// When the account was registered.
    pub member_since: u64,
}

impl Hub {
    /// Looks someone up for `from`.  This is the only way from one person to
    /// another, and does not say why there is nobody.
    pub(super) fn reach(&self, from: &Session, to: &NameKey) -> Option<Reached<'_>> {
        if let Some(bot) = self.config.bot.as_ref().filter(|bot| bot.name.key() == to) {
            return visible(from.account.permits(to), true).then_some(Reached::Bot(bot));
        }
        let person = self.person(to)?;
        // Privacy is about others: nobody is invisible to themselves.
        let seen = person.serial == from.serial
            || visible(from.account.permits(to), person.account.permits(from.key()));
        seen.then_some(Reached::Person(person))
    }

    /// The profile and state of someone visible.
    pub fn info(&self, token: &SessionToken, who: &ScreenName, now_ms: u64) -> Result<Info, Error> {
        let session = self
            .session(self.serial(token)?)
            .ok_or(Error::NotSignedOn)?;
        match self.reach(session, who.key()) {
            Some(Reached::Bot(bot)) => Ok(self.bot_info(bot)),
            Some(Reached::Person(person)) => Ok(self.person_info(person, now_ms)),
            None => Err(Error::NotOnline(who.clone())),
        }
    }

    /// The same for an administrator, who sees everyone signed on.
    pub fn whois(&self, who: &NameKey, now_ms: u64) -> Option<Info> {
        match self.config.bot.as_ref().filter(|bot| bot.name.key() == who) {
            Some(bot) => Some(self.bot_info(bot)),
            None => self
                .person(who)
                .map(|person| self.person_info(person, now_ms)),
        }
    }

    fn person_info(&self, person: &Session, now_ms: u64) -> Info {
        let buddy = person.buddy();
        Info {
            screen_name: buddy.screen_name,
            profile: person.account.profile().clone(),
            status: buddy.status,
            away_message: buddy.away_message,
            idle_since: buddy.idle_since,
            warning: self.level(person.key(), now_ms),
            signed_on_at: person.signed_on_at,
            member_since: person.account.member_since(),
        }
    }

    fn bot_info(&self, bot: &Bot) -> Info {
        Info {
            screen_name: bot.name.clone(),
            profile: bot.profile.clone(),
            status: Status::Online,
            away_message: None,
            idle_since: None,
            warning: 0,
            signed_on_at: self.started_at,
            member_since: self.started_at,
        }
    }

    fn view(&self, viewer: &Session, listed: &ScreenName) -> Buddy {
        match self.reach(viewer, listed.key()) {
            Some(Reached::Person(person)) => person.buddy(),
            Some(Reached::Bot(bot)) => Buddy {
                screen_name: bot.name.clone(),
                status: Status::Online,
                signed_on_at: Some(self.started_at),
                ..Buddy::offline(listed.clone())
            },
            None => Buddy::offline(listed.clone()),
        }
    }

    /// Computes all of a session's views again, telling nobody.
    pub(super) fn rebuild_views(&mut self, serial: u64) {
        let Some(session) = self.session(serial) else {
            return;
        };
        let views: HashMap<_, _> = session
            .account
            .buddies()
            .map(|buddy| (buddy.key().clone(), self.view(session, buddy)))
            .collect();
        if let Some(session) = self.sessions.get_mut(&serial) {
            session.views = views;
        }
    }

    /// Computes one view again, and tells the viewer if it changed.
    fn refresh(&mut self, viewer: u64, key: &NameKey) {
        let Some(session) = self.session(viewer) else {
            return;
        };
        let Some(listed) = session.account.listed_as(key) else {
            return;
        };
        let view = self.view(session, listed);
        if session.views.get(key) == Some(&view) {
            return;
        }
        if let Some(session) = self.sessions.get_mut(&viewer) {
            session.views.insert(key.clone(), view.clone());
        }
        self.push(viewer, Event::Presence(view));
    }

    /// Brings everyone's view of this person up to date.
    pub(super) fn announce(&mut self, key: &NameKey) {
        let watchers: Vec<u64> = self
            .watchers
            .get(key)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        for watcher in watchers {
            self.refresh(watcher, key);
        }
    }

    pub(super) fn watch(&mut self, serial: u64, key: &NameKey) {
        self.watchers.entry(key.clone()).or_default().insert(serial);
    }

    pub(super) fn unwatch(&mut self, serial: u64, key: &NameKey) {
        if let Some(watchers) = self.watchers.get_mut(key) {
            watchers.remove(&serial);
            if watchers.is_empty() {
                self.watchers.remove(key);
            }
        }
    }

    /// Notes and delivers a typing notice between two people who can reach
    /// each other.  `from` may be the bot.
    ///
    /// While the recipient's client is away only what closes an open notice
    /// is kept for it: notices must not push IMs out of its outbox.
    pub(super) fn show_typing(&mut self, from: &ScreenName, to: &NameKey, state: TypingState) {
        let Some(&recipient) = self.people.get(to) else {
            return;
        };
        let news = self.session(recipient).is_some_and(|session| match state {
            TypingState::Stopped => session.typing_from.contains_key(from.key()),
            TypingState::Typing | TypingState::Paused => session.stream().is_some(),
        });
        if !news {
            return;
        }
        let sender = self.people.get(from.key()).copied();
        if let Some(session) = sender.and_then(|serial| self.sessions.get_mut(&serial)) {
            if state == TypingState::Stopped {
                session.typing_to.remove(to);
            } else {
                session.typing_to.insert(to.clone());
            }
        }
        if let Some(session) = self.sessions.get_mut(&recipient) {
            if state == TypingState::Stopped {
                session.typing_from.remove(from.key());
            } else {
                session.typing_from.insert(from.key().clone(), from.clone());
            }
        }
        self.push(
            recipient,
            Event::Typing(Typing {
                from: from.clone(),
                state,
            }),
        );
    }

    /// Closes the open typing notices, in both directions, between a person
    /// and everyone they cannot reach, or simply everyone when `leaving`.
    /// Otherwise a notice would stay on screen for good; and because a
    /// sign-off and a block both do it, it does not tell them apart.
    pub(super) fn close_typing(&mut self, serial: u64, leaving: bool) {
        let Some(session) = self.session(serial) else {
            return;
        };
        let name = session.account.name().clone();
        let lost = |key: &&NameKey| leaving || self.reach(session, key).is_none();
        let to: Vec<NameKey> = session.typing_to.iter().filter(lost).cloned().collect();
        let from: Vec<ScreenName> = session
            .typing_from
            .iter()
            .filter(|(key, _)| lost(key))
            .map(|(_, name)| name.clone())
            .collect();
        for peer in to {
            self.show_typing(&name, &peer, TypingState::Stopped);
        }
        for peer in from {
            self.show_typing(&peer, name.key(), TypingState::Stopped);
        }
    }
}
