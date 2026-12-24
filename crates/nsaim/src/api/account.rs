//! Getting, securing and giving up a screen name.

use aim_core::{
    check_password, is_reserved, Account, AddressLimits, Error, ScreenName, SessionToken,
};
use ns_core::log::Severity;
use serde::Deserialize;
use serde_json::json;

use super::error::ApiError;
use super::request::Request;
use super::Reply;
use crate::app::now_ms;
use crate::config::Registration;
use crate::store::Accounts;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Register {
    screen_name: String,
    password: String,
    #[serde(default)]
    invite: Option<String>,
}

/// `POST /api/register`
pub(super) fn register(request: &Request<'_>) -> Result<Reply, ApiError> {
    let app = request.app;
    let address = request.address();
    let body: Register = request.json()?;
    if app.settings.registration == Registration::Closed {
        return Err(ApiError::RegistrationClosed);
    }
    let name = ScreenName::parse(&body.screen_name)?;
    check_password(&body.password)?;
    let bot = app.live.with(|hub, _| hub.bot_name().cloned());
    if is_reserved(name.key(), bot.as_ref()) {
        return Err(Error::Reserved.into());
    }
    if let Registration::Invite(code) = &app.settings.registration {
        if !same_secret(code, body.invite.as_deref().unwrap_or_default()) {
            app.limit(AddressLimits::register, address)?;
            return Err(ApiError::Invite);
        }
    }
    // Before looking the name up: whoever has no registrations left must not
    // learn from the answer who exists.
    app.limit(
        |limits, address, now| limits.may_register(address, now),
        address,
    )?;
    if app.store.lock().credentials(name.key())?.is_some() {
        // Trying names is what new people do, so it does not use up their few
        // registrations.  But it is not free.
        app.limit(AddressLimits::sign_on, address)
            .map_err(|_| Error::TooManyRegistrations)?;
        return Err(ApiError::NameTaken);
    }
    app.limit(AddressLimits::register, address)?;

    let hash = app.passwords.hash(&body.password)?;
    let account = Account::new(name, bot.as_ref(), now_ms());
    if !app.store.lock().register(&account, &hash)? {
        return Err(ApiError::NameTaken);
    }
    let name = account.name();
    app.log(
        Severity::Notice,
        &format!("{name} registered from {address}"),
    );
    Reply::json(&json!({ "screenName": name }))
}

/// Compares without telling by the time it takes how much was right.
fn same_secret(a: &str, b: &str) -> bool {
    let differences = a
        .bytes()
        .zip(b.bytes())
        .fold(0, |all, (a, b)| all | (a ^ b));
    a.len() == b.len() && std::hint::black_box(differences) == 0
}

/// Someone signed on who has just proved that they know their password.
struct Confirmed {
    token: SessionToken,
    name: ScreenName,
    /// The hash of the password they gave.
    hash: String,
}

impl Confirmed {
    fn check(request: &Request<'_>, token: SessionToken, password: &str) -> Result<Self, ApiError> {
        let app = request.app;
        let name = app.live.with(|hub, now| hub.charge(&token, now))?;
        // As costly as signing on, and as good a place to guess passwords.
        app.limit(AddressLimits::sign_on, request.address())
            .map_err(|_| Error::TooManyRequests)?;
        let found = app.store.lock().credentials(name.key())?;
        let hash = found.ok_or(Error::NotSignedOn)?.hash;
        if app.passwords.verify(password, Some(&hash))? {
            Ok(Self { token, name, hash })
        } else {
            Err(ApiError::Password)
        }
    }

    /// Checks under the lock that all of it is still true.
    fn still_holds(&self, request: &Request<'_>, accounts: &Accounts<'_>) -> Result<(), ApiError> {
        if request.app.live.whoami(&self.token).is_none() {
            return Err(Error::NotSignedOn.into());
        }
        match accounts.credentials(self.name.key())? {
            Some(found) if found.hash == self.hash => Ok(()),
            _ => Err(ApiError::Password),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangePassword {
    current: String,
    new: String,
}

/// `POST /api/password`.  The session goes on: a screen name has only one.
pub(super) fn password(request: &Request<'_>) -> Result<Reply, ApiError> {
    let token = request.session()?;
    let body: ChangePassword = request.json()?;
    check_password(&body.new)?;
    let confirmed = Confirmed::check(request, token, &body.current)?;
    let hash = request.app.passwords.hash(&body.new)?;
    let accounts = request.app.store.lock();
    confirmed.still_holds(request, &accounts)?;
    accounts.set_password(confirmed.name.key(), &hash)?;
    Ok(Reply::done())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Delete {
    password: String,
}

/// `POST /api/delete`
pub(super) fn delete(request: &Request<'_>) -> Result<Reply, ApiError> {
    let token = request.session()?;
    let body: Delete = request.json()?;
    let confirmed = Confirmed::check(request, token, &body.password)?;
    let accounts = request.app.store.lock();
    confirmed.still_holds(request, &accounts)?;
    accounts.delete(confirmed.name.key())?;
    // It can only have ended by itself since.
    let _ = request.app.live.with(|hub, now| hub.sign_off(&token, now));
    drop(accounts);
    request.app.log(
        Severity::Notice,
        &format!("{} deleted their account", confirmed.name),
    );
    Ok(Reply::done().with_cookie(request.cookie(None)))
}
