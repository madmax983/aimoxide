//! User-written text.  Lengths are counted in characters, and control
//! characters are refused, so that nothing downstream has to look again.

use std::fmt;
use std::sync::Arc;

use serde::{Serialize, Serializer};

use crate::error::Invalid;

/// Which text an [`Invalid`] error is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// An instant message.
    Message,
    /// An away message.
    AwayMessage,
    /// A profile.
    Profile,
    /// A buddy group's name.
    GroupName,
    /// A password.
    Password,
}

impl fmt::Display for Field {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Message => "message",
            Self::AwayMessage => "away message",
            Self::Profile => "profile",
            Self::GroupName => "group name",
            Self::Password => "password",
        })
    }
}

fn is_forbidden(c: char) -> bool {
    c.is_control() && c != '\n' && c != '\t'
}

fn check(field: Field, text: &str, max: usize) -> Result<(), Invalid> {
    // Characters are never longer than bytes, so most texts need no counting.
    if text.len() > max && text.chars().count() > max {
        return Err(Invalid::TooLong { field, max });
    }
    if text.chars().any(is_forbidden) {
        return Err(Invalid::Character(field));
    }
    Ok(())
}

fn check_not_blank(field: Field, text: &str, max: usize) -> Result<(), Invalid> {
    check(field, text, max)?;
    if text.trim().is_empty() {
        return Err(Invalid::Empty(field));
    }
    Ok(())
}

/// Checks the length and characters of a new password.
pub fn check_password(password: &str) -> Result<(), Invalid> {
    const MIN: usize = 8;
    let field = Field::Password;
    check(field, password, 128)?;
    if password.chars().count() < MIN {
        return Err(Invalid::TooShort { field, min: MIN });
    }
    Ok(())
}

macro_rules! text_type {
    ($type:ident) => {
        impl $type {
            /// The text.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl Serialize for $type {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(&self.0)
            }
        }
    };
}

/// The text of an instant message: 1 to 2000 characters, not blank.
///
/// Its `Debug` output leaves the text out, so that no log can contain it.
#[derive(Clone, PartialEq, Eq)]
pub struct ImText(Arc<str>);
text_type!(ImText);

impl ImText {
    /// The maximum length in characters.
    pub const MAX: usize = 2000;

    /// Checks the text of a message.
    pub fn parse(text: &str) -> Result<Self, Invalid> {
        check_not_blank(Field::Message, text, Self::MAX)?;
        Ok(Self(text.into()))
    }

    /// Makes a message of text from a script: forbidden characters are left
    /// out and the rest is cut to length.  `None` when nothing remains.
    pub fn clipped(text: &str) -> Option<Self> {
        let kept: String = text
            .chars()
            .filter(|c| !is_forbidden(*c))
            .take(Self::MAX)
            .collect();
        Self::parse(&kept).ok()
    }
}

impl fmt::Debug for ImText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ImText({} bytes)", self.0.len())
    }
}

/// An away message answers IMs, and is as valid as one.
impl From<&AwayText> for ImText {
    fn from(away: &AwayText) -> Self {
        Self(Arc::clone(&away.0))
    }
}

/// An away message: 1 to 1024 characters, not blank.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AwayText(Arc<str>);
text_type!(AwayText);

impl AwayText {
    /// Checks an away message.
    pub fn parse(text: &str) -> Result<Self, Invalid> {
        check_not_blank(Field::AwayMessage, text, 1024)?;
        Ok(Self(text.into()))
    }
}

/// A profile: up to 1024 characters, empty by default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile(Arc<str>);
text_type!(Profile);

impl Profile {
    /// Checks a profile.
    pub fn parse(text: &str) -> Result<Self, Invalid> {
        check(Field::Profile, text, 1024)?;
        Ok(Self(text.into()))
    }
}

/// The name of a buddy group: 1 to 32 characters on one line, not blank.
/// Names that differ in case are different groups.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupName(Arc<str>);
text_type!(GroupName);

impl GroupName {
    /// Checks a group name.
    pub fn parse(text: &str) -> Result<Self, Invalid> {
        check_not_blank(Field::GroupName, text, 32)?;
        if text.contains(['\n', '\t']) {
            return Err(Invalid::Character(Field::GroupName));
        }
        Ok(Self(text.into()))
    }
}

impl fmt::Display for GroupName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests;
