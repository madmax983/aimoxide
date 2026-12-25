//! Changes of what is stored: lists, privacy and profile.

use aim_core::{Edit, Error, GroupName, Privacy, Profile, ScreenName};
use serde::Deserialize;

use super::error::ApiError;
use super::request::Request;
use super::Reply;

/// Makes one change.  `read` parses it from the body, after the cheap check
/// that there is a session cookie at all.
fn change<T, F>(request: &Request<'_>, read: F) -> Result<Reply, ApiError>
where
    T: serde::de::DeserializeOwned,
    F: FnOnce(T) -> Result<Edit, ApiError>,
{
    let token = request.session()?;
    let edit = read(request.json()?)?;
    let live = &request.app.live;
    let mut accounts = request.app.store.lock();
    let account = live.with(|hub, now| hub.prepare(&token, &edit, now))?;
    accounts.save(&account, &edit)?;
    match live.with(|hub, _| hub.apply(&token, &edit)) {
        // Signed off in this very moment; the change is stored all the same.
        Ok(()) | Err(Error::NotSignedOn) => Ok(Reply::done()),
        Err(e) => Err(e.into()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Block {
    screen_name: String,
    blocked: bool,
}

/// `POST /api/block`
pub(super) fn block(request: &Request<'_>) -> Result<Reply, ApiError> {
    change(request, |body: Block| {
        let name = ScreenName::parse(&body.screen_name)?;
        Ok(if body.blocked {
            Edit::Block { name }
        } else {
            Edit::Unblock { name }
        })
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetPrivacy {
    mode: Privacy,
}

/// `POST /api/privacy`
pub(super) fn privacy(request: &Request<'_>) -> Result<Reply, ApiError> {
    change(request, |body: SetPrivacy| Ok(Edit::SetPrivacy(body.mode)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetProfile {
    profile: String,
}

/// `POST /api/profile`
pub(super) fn profile(request: &Request<'_>) -> Result<Reply, ApiError> {
    change(request, |body: SetProfile| {
        Ok(Edit::SetProfile(Profile::parse(&body.profile)?))
    })
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Buddies {
    Add { screen_name: String, group: String },
    Remove { screen_name: String },
    Move { screen_name: String, group: String },
    AddGroup { group: String },
    RemoveGroup { group: String },
    RenameGroup { group: String, to: String },
}

/// `POST /api/buddies`
pub(super) fn buddies(request: &Request<'_>) -> Result<Reply, ApiError> {
    let name = |text: String| ScreenName::parse(&text);
    let group = |text: String| GroupName::parse(&text);
    change(request, |body: Buddies| {
        Ok(match body {
            Buddies::Add {
                screen_name,
                group: to,
            } => Edit::AddBuddy {
                name: name(screen_name)?,
                group: group(to)?,
            },
            Buddies::Remove { screen_name } => Edit::RemoveBuddy {
                name: name(screen_name)?,
            },
            Buddies::Move {
                screen_name,
                group: to,
            } => Edit::MoveBuddy {
                name: name(screen_name)?,
                group: group(to)?,
            },
            Buddies::AddGroup { group: new } => Edit::AddGroup { group: group(new)? },
            Buddies::RemoveGroup { group: old } => Edit::RemoveGroup { group: group(old)? },
            Buddies::RenameGroup { group: old, to } => Edit::RenameGroup {
                group: group(old)?,
                to: group(to)?,
            },
        })
    })
}
