//! The live world of aimoxide: screen names, buddy lists, presence and instant
//! messages, without I/O.
//!
//! [`Hub`] holds everything about the people who are signed on.  It is
//! synchronous, reads no clock and draws no random numbers: times
//! (milliseconds since the epoch) and session tokens are arguments.  The rules
//! that must not break come from `aim-rules`, where they are proved.
//!
//! The types here are valid by construction: a [`ScreenName`], [`ImText`] or
//! [`Style`] that exists has passed the limits of `docs/design.md`.  Every
//! error's `Display` is ready to show to a person.

mod account;
mod address;
mod error;
mod event;
mod hub;
mod limits;
mod name;
mod style;
mod text;
mod token;

pub use account::{Account, Edit, Group, ListError, Privacy};
pub use address::AddressLimits;
pub use error::{Error, Invalid};
pub use event::{
    Buddy, Bye, ByeReason, Event, GroupView, Hello, Im, Me, Roster, Status, Typing, TypingState,
    Warned,
};
pub use hub::{
    Attached, Batch, Bot, Config, Hub, Info, Numbered, Resume, Sent, Stats, StreamId, Warning,
};
pub use limits::{MAX_BLOCKS, MAX_BUDDIES, MAX_GROUPS};
pub use name::{is_reserved, NameKey, ScreenName};
pub use style::{Color, Font, FontSize, Style};
pub use text::{check_password, AwayText, Field, GroupName, ImText, Profile};
pub use token::SessionToken;
