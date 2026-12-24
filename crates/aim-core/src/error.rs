//! What can go wrong, in words for the person it happens to.

use crate::account::ListError;
use crate::name::ScreenName;
use crate::text::Field;

/// Input that breaks a rule about its form.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Invalid {
    /// A screen name of the wrong length.
    #[error("Screen names are 3 to 16 characters long.")]
    NameLength,
    /// A screen name with something other than letters, digits and spaces.
    #[error("Screen names can contain only the letters A to Z, digits and spaces.")]
    NameCharacter,
    /// A screen name that starts with something other than a letter.
    #[error("Screen names start with a letter.")]
    NameStart,
    /// A screen name with a space at the end or two in a row.
    #[error("Screen names can have only single spaces between other characters.")]
    NameSpaces,
    /// A screen name that is too short once its spaces are ignored.
    #[error("Screen names need at least 3 letters or digits.")]
    NameKeyLength,
    /// A required text that is missing or blank.
    #[error("Your {0} is empty.")]
    Empty(Field),
    /// A text below its minimum length.
    #[error("Your {field} is too short. It needs at least {min} characters.")]
    TooShort {
        /// Which text.
        field: Field,
        /// Its minimum length in characters.
        min: usize,
    },
    /// A text over its maximum length.
    #[error("Your {field} is too long. The limit is {max} characters.")]
    TooLong {
        /// Which text.
        field: Field,
        /// Its maximum length in characters.
        max: usize,
    },
    /// A text with control characters.
    #[error("Your {0} contains a character that is not allowed.")]
    Character(Field),
}

/// Why the [`Hub`](crate::Hub) or an [`Account`](crate::Account) refused.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// Malformed input.
    #[error(transparent)]
    Invalid(#[from] Invalid),
    /// A buddy list, block or privacy change that is not possible.
    #[error(transparent)]
    List(#[from] ListError),
    /// The session token is unknown, or its session has ended.
    #[error("You are not signed on.")]
    NotSignedOn,
    /// Offline, invisible or non-existent, deliberately without saying which.
    /// Holds the name as the caller typed it.
    #[error("{0} is not currently signed on.")]
    NotOnline(ScreenName),
    /// A warning without a message to base it on.
    #[error("You can warn {0} only after receiving a message from them.")]
    NothingToWarnAbout(ScreenName),
    /// The bot cannot be warned.
    #[error("{0} cannot be warned.")]
    NotWarnable(ScreenName),
    /// Someone tried to warn themselves.
    #[error("You cannot warn yourself.")]
    WarnSelf,
    /// The screen name belongs to the bot.
    #[error("That screen name is reserved.")]
    Reserved,
    /// Over the IM rate limit.
    #[error("You are sending messages too quickly. Please wait a moment.")]
    TooManyIms,
    /// The sender's warning level is at its maximum.
    #[error("Your warning level is 100%. You cannot send messages until it goes down.")]
    WarnedOut,
    /// Over the limit on other requests.
    #[error("You are doing that too quickly. Please wait a moment.")]
    TooManyRequests,
    /// Too many sign-ons from one address.
    #[error("Too many sign-on attempts. Please wait a minute and try again.")]
    TooManySignOns,
    /// Too many registrations from one address.
    #[error("Too many new screen names from your address. Please try again later.")]
    TooManyRegistrations,
    /// The configured number of sessions is reached.
    #[error("The service is full right now. Please try again in a few minutes.")]
    Full,
}

impl Error {
    /// The error code of the HTTP API.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "bad_request",
            Self::List(error) => error.code(),
            Self::NotSignedOn => "not_signed_on",
            Self::NotOnline(_) => "not_online",
            Self::NothingToWarnAbout(_)
            | Self::NotWarnable(_)
            | Self::WarnSelf
            | Self::Reserved => "forbidden",
            Self::TooManyIms
            | Self::WarnedOut
            | Self::TooManyRequests
            | Self::TooManySignOns
            | Self::TooManyRegistrations => "rate_limited",
            Self::Full => "unavailable",
        }
    }
}
