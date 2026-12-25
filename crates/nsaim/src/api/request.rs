//! Reading requests, strictly.

use std::net::IpAddr;

use aim_core::{Error, SessionToken};
use nsd::ConnRef;
use serde::de::DeserializeOwned;

use super::error::ApiError;
use super::{find_header, last_header};
use crate::app::App;

const MAX_BODY: usize = 64 * 1024;

pub(super) struct Request<'a> {
    pub(super) app: &'a std::sync::Arc<App>,
    pub(super) conn: &'a ConnRef,
}

impl Request<'_> {
    /// A form on another site can post here, with the cookie of an older
    /// browser even; but it cannot add a header.
    pub(super) fn check_origin(&self) -> Result<(), ApiError> {
        match self.conn.header("x-aimoxide") {
            Some(value) if value.trim() == "1" => Ok(()),
            _ => Err(ApiError::Origin),
        }
    }

    /// The JSON body.
    pub(super) fn json<T: DeserializeOwned>(&self) -> Result<T, ApiError> {
        let content_type = self.conn.header("content-type").unwrap_or_default();
        let essence = content_type.split(';').next().unwrap_or_default().trim();
        if !essence.eq_ignore_ascii_case("application/json") {
            return Err(ApiError::BadRequest(
                "The request body must be application/json.",
            ));
        }
        let conn = self.conn.conn();
        if conn.content.len() > MAX_BODY {
            return Err(ApiError::TooLarge);
        }
        let body = conn
            .content
            .bytes()
            .map_err(|_| ApiError::BadRequest("The request body could not be read."))?;
        // Serde would also take an array of the fields' values.
        if body.trim_ascii_start().first() != Some(&b'{') {
            return Err(ApiError::BadRequest(
                "The request body must be a JSON object.",
            ));
        }
        serde_json::from_slice(body).map_err(ApiError::Json)
    }

    /// The one parameter of the query string.
    pub(super) fn query(&self, name: &'static str) -> Result<String, ApiError> {
        let query = self.conn.conn().request.query.clone().unwrap_or_default();
        let mut found = ns_core::urlencode::parse_query(&query, None).into_iter();
        match (found.next(), found.next()) {
            (Some((key, value)), None) if key == name => Ok(value),
            _ => Err(ApiError::BadRequest("The question is not complete.")),
        }
    }

    /// The session cookie's name.  The prefix makes browsers insist that this
    /// host set it, over HTTPS.
    fn cookie_name(&self) -> &'static str {
        if self.app.settings.secure_cookies {
            "__Host-aimsid"
        } else {
            "aimsid"
        }
    }

    /// The token in the session cookie, valid or not.
    pub(super) fn token(&self) -> Option<SessionToken> {
        find_header(self.conn, "cookie", |value| {
            find_cookie(value, self.cookie_name()).and_then(SessionToken::from_hex)
        })
    }

    /// The same where there has to be one.
    pub(super) fn session(&self) -> Result<SessionToken, ApiError> {
        self.token().ok_or_else(|| Error::NotSignedOn.into())
    }

    /// The `Set-Cookie` that begins a session, or ends it with `None`.
    pub(super) fn cookie(&self, token: Option<SessionToken>) -> String {
        let name = self.cookie_name();
        let (value, age) = token.map_or_else(
            || (String::new(), "; Max-Age=0"),
            |token| (token.to_hex(), ""),
        );
        let secure = if self.app.settings.secure_cookies {
            "; Secure"
        } else {
            ""
        };
        format!("{name}={value}; Path=/; HttpOnly; SameSite=Strict{secure}{age}")
    }

    /// The client's address: what the proxy says, if there is one to trust,
    /// else the other end of the connection.
    pub(super) fn address(&self) -> IpAddr {
        self.app
            .settings
            .client_ip_header
            .as_ref()
            .and_then(|name| last_header(self.conn, name))
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or_else(|| self.conn.conn().peer.ip())
            .to_canonical()
    }
}

fn find_cookie<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    header
        .split(';')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| key.trim() == name)
        .map(|(_, value)| value.trim())
}

#[cfg(test)]
mod tests;
