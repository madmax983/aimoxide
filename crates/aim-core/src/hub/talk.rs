//! What people do to each other: IMs, typing notices and warnings; and what
//! the bot and the administrator say.

use std::sync::Arc;

use super::presence::Reached;
use super::Hub;
use crate::error::Error;
use crate::event::{Event, Im, TypingState, Warned};
use crate::name::{NameKey, ScreenName};
use crate::style::Style;
use crate::text::ImText;
use crate::token::SessionToken;

/// An IM on its way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    /// The number of the message.
    pub id: u64,
    /// When it was sent.
    pub at: u64,
    /// The sender, in the registered spelling.
    pub from: ScreenName,
    /// The recipient, in the registered spelling.
    pub to: ScreenName,
    /// Whether it went to the bot, so that the caller has to make it answer
    /// with [`Hub::bot_typing`] and [`Hub::bot_reply`].
    pub for_bot: bool,
}

/// A warning given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    /// Who was warned, in the registered spelling.
    pub screen_name: ScreenName,
    /// Their new level.
    pub level: u8,
}

impl Hub {
    /// Sends an instant message.
    pub fn im(
        &mut self,
        token: &SessionToken,
        to: &ScreenName,
        text: ImText,
        style: Style,
        now_ms: u64,
    ) -> Result<Sent, Error> {
        let serial = self.serial(token)?;
        let from = self.whoami(token).cloned().ok_or(Error::NotSignedOn)?;
        // Charged before anything depends on the recipient: how many attempts
        // fail for speed must not tell an invisible person from an offline one.
        let warning = self.charge_im(from.key(), now_ms)?;
        let sender = self.session(serial).ok_or(Error::NotSignedOn)?;
        let (recipient, to, away) = match self.reach(sender, to.key()) {
            None => return Err(Error::NotOnline(to.clone())),
            Some(Reached::Bot(bot)) => (None, bot.name.clone(), None),
            Some(Reached::Person(person)) => (
                Some(person.serial),
                person.account.name().clone(),
                person.away.clone(),
            ),
        };
        let id = self.next_im(now_ms);
        self.stats.ims += 1;
        if let Some(recipient) = recipient {
            let im = Im {
                id,
                from: from.clone(),
                text,
                style,
                auto: false,
                at: now_ms,
                warning,
            };
            self.push(recipient, Event::Im(im));
            let first = self.sessions.get_mut(&recipient).is_some_and(|session| {
                session.evidence.insert(from.key().clone());
                away.is_some() && session.answered.insert(from.key().clone())
            });
            if let Some(away) = away.filter(|_| first && recipient != serial) {
                self.answer(serial, &to, ImText::from(&away), now_ms);
            }
        }
        Ok(Sent {
            id,
            at: now_ms,
            from,
            to,
            for_bot: recipient.is_none(),
        })
    }

    /// Delivers an away message as the automatic answer to an IM.
    fn answer(&mut self, to: u64, from: &ScreenName, text: ImText, now_ms: u64) {
        let im = Im {
            id: self.next_im(now_ms),
            from: from.clone(),
            text,
            style: Style::default(),
            auto: true,
            at: now_ms,
            warning: self.level(from.key(), now_ms),
        };
        self.push(to, Event::Im(im));
    }

    /// Passes on that someone is typing.  Says nothing about a recipient who
    /// is not there or a notice too many: both are dropped silently.
    pub fn typing(
        &mut self,
        token: &SessionToken,
        to: &ScreenName,
        state: TypingState,
        now_ms: u64,
    ) -> Result<(), Error> {
        let serial = match self.charged(token, now_ms) {
            Err(Error::TooManyRequests) => return Ok(()),
            charged => charged?,
        };
        let sender = self.session(serial).ok_or(Error::NotSignedOn)?;
        if let Some(Reached::Person(person)) = self.reach(sender, to.key()) {
            if person.serial != serial {
                let (from, to) = (sender.account.name().clone(), person.key().clone());
                self.show_typing(&from, &to, state);
            }
        }
        Ok(())
    }

    /// Warns someone for an IM they sent.  Each warning needs a new IM.
    pub fn warn(
        &mut self,
        token: &SessionToken,
        who: &ScreenName,
        anonymous: bool,
        now_ms: u64,
    ) -> Result<Warning, Error> {
        let serial = self.charged(token, now_ms)?;
        let warner = self.session(serial).ok_or(Error::NotSignedOn)?;
        let (target, name) = match self.reach(warner, who.key()) {
            None => return Err(Error::NotOnline(who.clone())),
            Some(Reached::Bot(bot)) => return Err(Error::NotWarnable(bot.name.clone())),
            Some(Reached::Person(person)) => (person.serial, person.account.name().clone()),
        };
        if target == serial {
            return Err(Error::WarnSelf);
        }
        let by = (!anonymous).then(|| warner.account.name().clone());
        let entitled = self
            .sessions
            .get_mut(&serial)
            .is_some_and(|session| session.evidence.remove(name.key()));
        if !entitled {
            return Err(Error::NothingToWarnAbout(name));
        }
        let level = self.raise_level(name.key(), anonymous, now_ms);
        self.push(target, Event::Warned(Warned { level, by }));
        self.show_level(target, name.key(), level);
        Ok(Warning {
            screen_name: name,
            level,
        })
    }

    /// Shows someone that the bot is typing, if they can still see it.
    /// Returns whether they can.
    pub fn bot_typing(&mut self, to: &NameKey, state: TypingState) -> bool {
        let Some((_, bot)) = self.bot_reaches(to) else {
            return false;
        };
        self.show_typing(&bot, to, state);
        true
    }

    /// Delivers the bot's answer to someone, if they can still see it.
    /// Returns whether they can.
    pub fn bot_reply(&mut self, to: &NameKey, text: ImText, style: Style, now_ms: u64) -> bool {
        let Some((serial, from)) = self.bot_reaches(to) else {
            return false;
        };
        let id = self.next_im(now_ms);
        let im = Im {
            id,
            from,
            text,
            style,
            auto: false,
            at: now_ms,
            warning: 0,
        };
        self.push(serial, Event::Im(im));
        true
    }

    /// The session of someone who can see the bot, and the bot's name.
    fn bot_reaches(&self, to: &NameKey) -> Option<(u64, ScreenName)> {
        let bot = self.bot_name()?;
        let session = self.person(to)?;
        self.reach(session, bot.key())?;
        Some((session.serial, bot.clone()))
    }

    /// Tells everyone something, and returns how many people that is.
    pub fn broadcast(&mut self, text: ImText) -> usize {
        let notice = Arc::new(Event::Notice { text });
        let serials: Vec<u64> = self.sessions.keys().copied().collect();
        for &serial in &serials {
            self.push(serial, Arc::clone(&notice));
        }
        serials.len()
    }

    /// The number of a new IM.  It grows with the time and not with the
    /// messages, whose number is nobody's business, and so also differs from
    /// all that clients remember from before a restart.
    fn next_im(&mut self, now_ms: u64) -> u64 {
        self.last_im = (self.last_im + 1).max(now_ms.saturating_mul(1_000));
        self.last_im
    }
}
