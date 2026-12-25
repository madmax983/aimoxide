//! What a stream carries, serialised exactly as `docs/design.md` says.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::account::Privacy;
use crate::name::ScreenName;
use crate::style::Style;
use crate::text::{AwayText, GroupName, ImText, Profile};

/// One event of a stream.  Its type and data are separate lines of the
/// stream: see [`kind`](Self::kind) and [`data`](Self::data).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Event {
    /// A snapshot that replaces what the client knew.
    Hello(Box<Hello>),
    /// The person's own state changed.
    Me(Me),
    /// The buddy or block list changed.
    Roster(Roster),
    /// The view of one buddy changed.
    Presence(Buddy),
    /// An instant message.
    Im(Im),
    /// Someone is typing, or no longer.
    Typing(Typing),
    /// Someone warned this person.
    Warned(Warned),
    /// An announcement to everyone.
    Notice {
        /// What the administrator has to say.
        text: ImText,
    },
    /// The last event of a stream.
    Bye(Bye),
}

impl Event {
    /// The event type.
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Hello(_) => "hello",
            Self::Me(_) => "self",
            Self::Roster(_) => "roster",
            Self::Presence(_) => "presence",
            Self::Im(_) => "im",
            Self::Typing(_) => "typing",
            Self::Warned(_) => "warned",
            Self::Notice { .. } => "notice",
            Self::Bye(_) => "bye",
        }
    }

    /// The event data: one line of JSON.
    pub fn data(&self) -> serde_json::Result<String> {
        serde_json::to_string(self)
    }
}

/// The first event of a fresh stream.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hello {
    /// The person themselves.
    pub me: Me,
    /// The buddy list.
    pub groups: Vec<GroupView>,
    /// The block list.
    pub blocked: Vec<ScreenName>,
    /// The server's clock.
    pub server_time: u64,
    /// The message of the day.
    pub motd: Option<Arc<str>>,
    /// Whether events were lost before this one.
    pub missed: bool,
}

/// A person's own state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Me {
    /// The registered spelling.
    pub screen_name: ScreenName,
    /// The warning level in percent.
    pub warning: u8,
    /// The away message while away.
    pub away_message: Option<AwayText>,
    /// Since when this person is idle.
    pub idle_since: Option<u64>,
    /// Who may see this person.
    pub privacy: Privacy,
    /// The profile.
    pub profile: Profile,
    /// When the session began.
    pub signed_on_at: u64,
}

/// The buddy and block lists after a change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Roster {
    /// The buddy list.
    pub groups: Vec<GroupView>,
    /// The block list.
    pub blocked: Vec<ScreenName>,
}

/// One group with the owner's view of each buddy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GroupView {
    /// The group's name.
    pub name: GroupName,
    /// Its buddies, in order.
    pub buddies: Vec<Buddy>,
}

/// Whether a buddy can be reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Signed on.
    Online,
    /// Signed on, with an away message.
    Away,
    /// Signed off, invisible or non-existent.
    Offline,
}

/// One person's view of another.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Buddy {
    /// The registered spelling while signed on, else the one on the list.
    /// The key is the same.
    pub screen_name: ScreenName,
    /// Whether they can be reached.
    pub status: Status,
    /// The away message while away.
    pub away_message: Option<AwayText>,
    /// Since when they are idle.
    pub idle_since: Option<u64>,
    /// The warning level in percent.
    pub warning: u8,
    /// When their session began.
    pub signed_on_at: Option<u64>,
}

impl Buddy {
    /// What offline, invisible and non-existent people all look like.
    pub(crate) const fn offline(screen_name: ScreenName) -> Self {
        Self {
            screen_name,
            status: Status::Offline,
            away_message: None,
            idle_since: None,
            warning: 0,
            signed_on_at: None,
        }
    }
}

/// An instant message as its recipient gets it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Im {
    /// A number no other message has.
    pub id: u64,
    /// The sender, in the registered spelling.
    pub from: ScreenName,
    /// The text.
    pub text: ImText,
    /// How to show it.
    pub style: Style,
    /// Whether this is an away message answering for its sender.
    pub auto: bool,
    /// When it was sent.
    pub at: u64,
    /// The sender's warning level.
    pub warning: u8,
}

/// What someone is doing with their keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TypingState {
    /// Typing right now.
    Typing,
    /// There is unsent text, but nothing is being typed.
    Paused,
    /// There is no unsent text any more.
    Stopped,
}

/// A typing notice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Typing {
    /// Who is typing.
    pub from: ScreenName,
    /// What they are doing.
    pub state: TypingState,
}

/// A warning received.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Warned {
    /// The new warning level.
    pub level: u8,
    /// Who did it, unless they stay anonymous.
    pub by: Option<ScreenName>,
}

/// Why a stream ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ByeReason {
    /// The same screen name signed on again.
    SignedOnElsewhere,
    /// A newer stream of the same session took over.
    Replaced,
    /// The person signed off.
    SignedOff,
    /// An administrator ended the session.
    Kicked,
    /// The server is stopping.
    ServerShutdown,
}

/// The last event of a stream; the client must not reconnect.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Bye {
    /// Why, for the client.
    pub reason: ByeReason,
    /// Why, for the person.
    pub message: String,
}

impl From<ByeReason> for Bye {
    fn from(reason: ByeReason) -> Self {
        let message = match reason {
            ByeReason::SignedOnElsewhere => {
                "You have been signed off because your screen name signed on somewhere else."
            }
            ByeReason::Replaced => "Your Buddy List was opened in another window.",
            ByeReason::SignedOff => "You have signed off.",
            ByeReason::Kicked => "You have been signed off by an administrator.",
            ByeReason::ServerShutdown => {
                "The service is restarting. Please sign on again in a moment."
            }
        };
        Self {
            reason,
            message: message.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests;
