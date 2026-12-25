//! Screen names.

use std::fmt;
use std::sync::Arc;

use serde::{Serialize, Serializer};

use crate::error::Invalid;

const MIN_CHARS: usize = 3;
const MAX_CHARS: usize = 16;

/// Keys nobody can register, besides the bot's: names that sound like staff
/// or like the service itself.
const RESERVED: [&str; 14] = [
    "admin",
    "administrator",
    "aimoxide",
    "aoloxide",
    "helpdesk",
    "moderator",
    "nobody",
    "operator",
    "root",
    "smartercrab",
    "staff",
    "support",
    "sysop",
    "system",
];

/// The identity behind a screen name: lowercase, without spaces.  Two names
/// with the same key are the same person.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NameKey(Arc<str>);

impl NameKey {
    /// The key as text, for storage.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for NameKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A well-formed screen name, as someone wrote it.
///
/// Equality compares the spelling too; use [`key`](Self::key) to ask whether
/// two names are the same person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenName {
    display: Arc<str>,
    key: NameKey,
}

impl ScreenName {
    /// Checks a screen name.  Nothing is trimmed or corrected.
    pub fn parse(name: &str) -> Result<Self, Invalid> {
        if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ') {
            return Err(Invalid::NameCharacter);
        }
        if !(MIN_CHARS..=MAX_CHARS).contains(&name.len()) {
            return Err(Invalid::NameLength);
        }
        if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return Err(Invalid::NameStart);
        }
        if name.ends_with(' ') || name.contains("  ") {
            return Err(Invalid::NameSpaces);
        }
        let key: String = name
            .chars()
            .filter(|c| *c != ' ')
            .map(|c| c.to_ascii_lowercase())
            .collect();
        if key.len() < MIN_CHARS {
            return Err(Invalid::NameKeyLength);
        }
        Ok(Self {
            display: name.into(),
            key: NameKey(key.into()),
        })
    }

    /// The name as it was written.
    pub fn as_str(&self) -> &str {
        &self.display
    }

    /// Who this is.
    pub const fn key(&self) -> &NameKey {
        &self.key
    }
}

impl fmt::Display for ScreenName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display)
    }
}

impl Serialize for ScreenName {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.display)
    }
}

/// Whether this name cannot be registered, given the bot's name if there is a bot.
pub fn is_reserved(key: &NameKey, bot: Option<&ScreenName>) -> bool {
    RESERVED.contains(&key.as_str()) || bot.is_some_and(|bot| bot.key() == key)
}

#[cfg(test)]
mod tests;
