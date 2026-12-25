//! The module's configuration section.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use aim_core::{Bot, Invalid, Profile, ScreenName};
use ns_core::Config;

const BOT_NAME: &str = "SmarterCrab";
const BOT_PROFILE: &str = "I am a crab. I live in the server.\n\n\
                           Say \"help\" and I will tell you what I know, %n.";

/// Who can register a screen name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Registration {
    Open,
    /// People with this code.
    Invite(String),
    Closed,
}

impl Registration {
    /// The name used in the configuration and in JSON.
    pub(crate) const fn as_str(&self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Invite(_) => "invite",
            Self::Closed => "closed",
        }
    }
}

/// Everything configurable.
#[derive(Clone, Debug)]
pub(crate) struct Settings {
    pub(crate) database: PathBuf,
    pub(crate) secure_cookies: bool,
    pub(crate) client_ip_header: Option<String>,
    pub(crate) registration: Registration,
    pub(crate) hub: aim_core::Config,
}

/// A parameter that makes no sense.  The server does not start with one:
/// a typo must not quietly open what was meant to be closed.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ConfigError {
    #[error("{0} must be true or false")]
    Boolean(&'static str),
    #[error("{0} must be a whole number, at least 1")]
    Number(&'static str),
    #[error("registration must be open, invite or closed")]
    Registration,
    #[error("registration is by invite, but there is no invitecode")]
    NoInviteCode,
    #[error("botname: {0}")]
    BotName(Invalid),
}

impl Settings {
    /// Reads the section `path`.  A relative `database` is relative to `home`.
    pub(crate) fn read(config: &Config, path: &str, home: &Path) -> Result<Self, ConfigError> {
        let get = |key| config.get(path, key).map(str::trim);
        let filled = |key| get(key).filter(|value| !value.is_empty());
        let number = |key, default| match get(key) {
            None => Ok(default),
            Some(text) => text
                .parse::<u32>()
                .ok()
                .filter(|n| *n >= 1)
                .ok_or(ConfigError::Number(key)),
        };
        let registration = match get("registration").unwrap_or("open") {
            "open" => Registration::Open,
            "closed" => Registration::Closed,
            "invite" => filled("invitecode")
                .map(|code| Registration::Invite(code.to_owned()))
                .ok_or(ConfigError::NoInviteCode)?,
            _ => return Err(ConfigError::Registration),
        };
        let bot = match get("botname").unwrap_or(BOT_NAME) {
            "" => None,
            name => Some(Bot {
                name: ScreenName::parse(name).map_err(ConfigError::BotName)?,
                profile: Profile::parse(BOT_PROFILE).unwrap_or_default(),
            }),
        };
        let secure_cookies = match get("securecookies") {
            None => false,
            Some(text) => {
                ns_script::parse_bool(text).map_err(|_| ConfigError::Boolean("securecookies"))?
            }
        };
        let defaults = aim_core::Config::default();
        Ok(Self {
            database: home.join(filled("database").unwrap_or("aim.db")),
            secure_cookies,
            client_ip_header: filled("clientipheader").map(str::to_owned),
            registration,
            hub: aim_core::Config {
                bot,
                motd: filled("motd").map(Arc::from),
                max_sessions: usize::try_from(number("maxsessions", 2_000)?).unwrap_or(usize::MAX),
                grace_ms: u64::from(number("grace", 20)?) * 1_000,
                ..defaults
            },
        })
    }
}

#[cfg(test)]
mod tests;
