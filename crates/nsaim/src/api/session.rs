//! Signing on and off.

use aim_core::{ScreenName, SessionToken};
use ns_core::log::Severity;
use serde::Deserialize;
use serde_json::json;

use super::error::ApiError;
use super::request::Request;
use super::Reply;
use crate::app::now_ms;
use crate::password::PasswordError;

/// `GET /api/session`
pub(super) fn show(request: &Request<'_>) -> Result<Reply, ApiError> {
    let app = request.app;
    let name = request.token().and_then(|token| app.live.whoami(&token));
    let (online, bot) = app
        .live
        .with(|hub, _| (hub.stats().online, hub.bot_name().cloned()));
    Reply::json(&json!({
        "signedOn": name.is_some(),
        "screenName": name,
        "registration": app.settings.registration.as_str(),
        "online": online,
        "bot": bot.as_ref().map_or("", ScreenName::as_str),
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SignOn {
    screen_name: String,
    password: String,
}

/// `POST /api/signon`
pub(super) fn sign_on(request: &Request<'_>) -> Result<Reply, ApiError> {
    let app = request.app;
    let SignOn {
        screen_name,
        password,
    } = request.json()?;
    let name = ScreenName::parse(&screen_name)?;
    let key = name.key();
    let address = request.address();
    app.limit(aim_core::AddressLimits::sign_on, address)?;

    let checked = app.store.lock().credentials(key)?.map(|found| found.hash);
    if !app.passwords.verify(&password, checked.as_deref())? {
        return Err(ApiError::Credentials);
    }

    let token = new_token()?;
    let accounts = app.store.lock();
    // Look again: the account may have been deleted, banned or given another
    // password while this one was being checked.
    let found = accounts
        .credentials(key)?
        .filter(|found| Some(&found.hash) == checked.as_ref())
        .ok_or(ApiError::Credentials)?;
    if found.banned {
        // Only now, so that a ban is nobody else's business.
        return Err(ApiError::Banned);
    }
    let account = accounts.load(key)?;
    let name = account.name().clone();
    app.live.sign_on(account, token, request.token())?;
    if let Err(e) = accounts.note_sign_on(key, now_ms()) {
        // A date for the administrator is no reason to turn anyone away.
        app.log(Severity::Warning, &format!("last sign-on of {name}: {e}"));
    }
    drop(accounts);

    app.log(
        Severity::Notice,
        &format!("{name} signed on from {address}"),
    );
    let cookie = request.cookie(Some(token));
    Ok(Reply::json(&json!({ "screenName": name }))?.with_cookie(cookie))
}

fn new_token() -> Result<SessionToken, PasswordError> {
    let mut random = [0; 32];
    getrandom::fill(&mut random)?;
    Ok(SessionToken::new(random))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

/// `POST /api/signoff`
pub(super) fn sign_off(request: &Request<'_>) -> Result<Reply, ApiError> {
    let token = request.session()?;
    let Nothing {} = request.json()?;
    let name = request
        .app
        .live
        .with(|hub, now| hub.sign_off(&token, now))?;
    request
        .app
        .log(Severity::Notice, &format!("{name} signed off"));
    Ok(Reply::done().with_cookie(request.cookie(None)))
}
