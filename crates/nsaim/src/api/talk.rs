//! What signed-on people do to each other, all of it live.

use aim_core::{AwayText, ImText, ScreenName, Style, TypingState};
use serde::{Deserialize, Deserializer};
use serde_json::json;

use super::error::ApiError;
use super::request::Request;
use super::Reply;
use crate::bot::Question;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Im {
    to: String,
    text: String,
    #[serde(default)]
    style: Style,
}

/// `POST /api/im`
pub(super) fn im(request: &Request<'_>) -> Result<Reply, ApiError> {
    let token = request.session()?;
    let body: Im = request.json()?;
    let to = ScreenName::parse(&body.to)?;
    let text = ImText::parse(&body.text)?;
    let sent = request
        .app
        .live
        .with(|hub, now| hub.im(&token, &to, text.clone(), body.style, now))?;
    let mut reply = Reply::json(&json!({ "id": sent.id, "at": sent.at, "to": sent.to }))?;
    reply.question = sent.for_bot.then(|| Question {
        turn: request.app.bot.turn(sent.from.key()),
        from: sent.from,
        text,
    });
    Ok(reply)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Typing {
    to: String,
    state: TypingState,
}

/// `POST /api/typing`
pub(super) fn typing(request: &Request<'_>) -> Result<Reply, ApiError> {
    let token = request.session()?;
    let body: Typing = request.json()?;
    let to = ScreenName::parse(&body.to)?;
    request
        .app
        .live
        .with(|hub, now| hub.typing(&token, &to, body.state, now))?;
    Ok(Reply::done())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Away {
    // Leaving the message out is a mistake, not a way to come back.
    #[serde(deserialize_with = "nullable")]
    message: Option<String>,
}

/// An `Option` that must be there, if only as `null`.
fn nullable<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Option::deserialize(deserializer)
}

/// `POST /api/away`
pub(super) fn away(request: &Request<'_>) -> Result<Reply, ApiError> {
    let token = request.session()?;
    let body: Away = request.json()?;
    let message = body.message.as_deref().map(AwayText::parse).transpose()?;
    request
        .app
        .live
        .with(|hub, now| hub.away(&token, message, now))?;
    Ok(Reply::done())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Idle {
    idle: bool,
    #[serde(default)]
    seconds: u64,
}

/// `POST /api/idle`
pub(super) fn idle(request: &Request<'_>) -> Result<Reply, ApiError> {
    let token = request.session()?;
    let body: Idle = request.json()?;
    let since = body.idle.then_some(body.seconds);
    request
        .app
        .live
        .with(|hub, now| hub.idle(&token, since, now))?;
    Ok(Reply::done())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Warn {
    screen_name: String,
    anonymous: bool,
}

/// `POST /api/warn`
pub(super) fn warn(request: &Request<'_>) -> Result<Reply, ApiError> {
    let token = request.session()?;
    let body: Warn = request.json()?;
    let who = ScreenName::parse(&body.screen_name)?;
    let warning = request
        .app
        .live
        .with(|hub, now| hub.warn(&token, &who, body.anonymous, now))?;
    Reply::json(&json!({ "screenName": warning.screen_name, "level": warning.level }))
}

/// `GET /api/info?screenName=`
pub(super) fn info(request: &Request<'_>) -> Result<Reply, ApiError> {
    let token = request.session()?;
    let who = ScreenName::parse(&request.query("screenName")?)?;
    let info = request
        .app
        .live
        .with(|hub, now| hub.info(&token, &who, now))?;
    Reply::json(&info)
}
