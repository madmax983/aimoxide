//! What a request can be refused with.

use aim_core::{Error, Invalid};

use crate::live::SignOnError;
use crate::password::PasswordError;
use crate::store::StoreError;

/// Its `Display` is the `message` for the person.
#[derive(Debug, thiserror::Error)]
pub(super) enum ApiError {
    #[error(transparent)]
    Hub(#[from] Error),
    #[error("The request was not understood: {0}")]
    Json(serde_json::Error),
    #[error("{0}")]
    BadRequest(&'static str),
    #[error("This request did not come from the messenger.")]
    Origin,
    #[error("There is nothing here.")]
    NotFound,
    /// Holds the methods that are allowed.
    #[error("That is not possible here.")]
    MethodNotAllowed(&'static str),
    #[error("That is too long.")]
    TooLarge,
    #[error("The screen name or password is not right.")]
    Credentials,
    #[error("That is not your password.")]
    Password,
    #[error("This screen name has been suspended.")]
    Banned,
    #[error("New screen names are not being given out right now.")]
    RegistrationClosed,
    #[error("That invite code is not right.")]
    Invite,
    #[error("That screen name is taken. Please try another one.")]
    NameTaken,
    #[error("The service is busy right now. Please try again in a moment.")]
    Busy,
    #[error("The service is restarting. Please sign on again in a moment.")]
    Closing,
    #[error("Something went wrong on our side. Please try again.")]
    Store(#[from] StoreError),
    #[error("Something went wrong on our side. Please try again.")]
    Hash(PasswordError),
    #[error("Something went wrong on our side. Please try again.")]
    Encode(serde_json::Error),
}

impl From<Invalid> for ApiError {
    fn from(e: Invalid) -> Self {
        Self::Hub(e.into())
    }
}

impl From<SignOnError> for ApiError {
    fn from(e: SignOnError) -> Self {
        match e {
            SignOnError::Hub(e) => Self::Hub(e),
            SignOnError::Closing => Self::Closing,
        }
    }
}

impl From<PasswordError> for ApiError {
    fn from(e: PasswordError) -> Self {
        match e {
            PasswordError::Busy => Self::Busy,
            other => Self::Hash(other),
        }
    }
}

impl ApiError {
    /// The `error` code.
    pub(super) const fn code(&self) -> &'static str {
        match self {
            Self::Hub(e) => e.code(),
            Self::Json(_) | Self::BadRequest(_) => "bad_request",
            Self::Origin => "bad_request_origin",
            Self::NotFound => "not_found",
            Self::MethodNotAllowed(_) => "method_not_allowed",
            Self::TooLarge => "too_large",
            Self::Credentials | Self::Password => "invalid_credentials",
            Self::Banned => "banned",
            Self::RegistrationClosed => "registration_closed",
            Self::Invite => "invalid_invite",
            Self::NameTaken => "name_taken",
            Self::Busy | Self::Closing => "unavailable",
            Self::Store(_) | Self::Hash(_) | Self::Encode(_) => "server_error",
        }
    }

    /// The HTTP status, which follows from the code.
    pub(super) fn status(&self) -> u16 {
        match self.code() {
            "bad_request" => 400,
            "not_signed_on" | "invalid_credentials" => 401,
            "bad_request_origin"
            | "banned"
            | "registration_closed"
            | "invalid_invite"
            | "forbidden" => 403,
            "not_found" | "not_online" => 404,
            "method_not_allowed" => 405,
            "name_taken" | "conflict" | "limit_reached" => 409,
            "too_large" => 413,
            "rate_limited" => 429,
            "unavailable" => 503,
            _ => 500,
        }
    }

    /// For the log, when it is our fault.  Nothing here contains user text.
    pub(super) fn details(&self) -> Option<String> {
        match self {
            Self::Store(e) => Some(e.to_string()),
            Self::Hash(e) => Some(e.to_string()),
            Self::Encode(e) => Some(e.to_string()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
