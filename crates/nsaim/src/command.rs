//! The `aim` Tcl command: administration, and a little for pages and the bot.

use std::sync::Arc;

use aim_core::{ImText, ScreenName};
use ns_script::{command, get_index, wrong_args, Command, Exception, Interp, ScriptResult};

use crate::app::{now_ms, App};
use crate::password::{self, PasswordError};
use crate::store::StoreError;

/// Name, usage, and the least and the most arguments.
const SUBCOMMANDS: [(&str, &str, usize, usize); 10] = [
    ("ban", "name", 1, 1),
    ("botname", "", 0, 0),
    ("broadcast", "text", 1, 1),
    ("count", "", 0, 0),
    ("kick", "name ?reason?", 1, 2),
    ("online", "", 0, 0),
    ("resetpassword", "name", 1, 1),
    ("stats", "", 0, 0),
    ("unban", "name", 1, 1),
    ("whois", "name", 1, 1),
];

#[derive(Debug, thiserror::Error)]
enum CommandError {
    #[error(transparent)]
    Invalid(#[from] aim_core::Invalid),
    #[error("there is no account \"{0}\"")]
    NoAccount(ScreenName),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Password(#[from] PasswordError),
}

/// Builds the command.
pub(crate) fn aim(app: Arc<App>) -> Command {
    command(move |interp, argv| run(&app, interp, argv))
}

fn run(app: &App, interp: &dyn Interp, argv: &[String]) -> ScriptResult {
    let Some(name) = argv.get(1) else {
        return Err(wrong_args(argv, 1, "option ?arg ...?"));
    };
    let names = SUBCOMMANDS.map(|(name, ..)| name);
    let (name, usage, least, most) = SUBCOMMANDS[get_index(name, &names, "option")?];
    let rest = &argv[2..];
    if !(least..=most).contains(&rest.len()) {
        return Err(wrong_args(argv, 2, usage));
    }
    let result = match name {
        "ban" => ban(app, rest),
        "botname" => Ok(bot_name(app)),
        "broadcast" => broadcast(app, rest),
        "count" => Ok(app.live.with(|hub, _| hub.stats().online).to_string()),
        "kick" => kick(app, rest),
        "online" => Ok(online(app, interp)),
        "resetpassword" => reset_password(app, rest),
        "stats" => stats(app, interp),
        "unban" => unban(app, rest),
        _ => whois(app, interp, rest),
    };
    result.map_err(|e| Exception::error(e.to_string()))
}

fn list(interp: &dyn Interp, items: &[(&str, String)]) -> String {
    let words: Vec<&str> = items
        .iter()
        .flat_map(|(key, value)| [*key, value.as_str()])
        .collect();
    interp.list_join(&words)
}

fn yes(whether: bool) -> String {
    u8::from(whether).to_string()
}

fn online(app: &App, interp: &dyn Interp) -> String {
    let names = app.live.with(|hub, _| hub.online());
    let names: Vec<&str> = names.iter().map(ScreenName::as_str).collect();
    interp.list_join(&names)
}

fn bot_name(app: &App) -> String {
    let name = app.live.with(|hub, _| hub.bot_name().cloned());
    name.map_or_else(String::new, |name| name.to_string())
}

fn stats(app: &App, interp: &dyn Interp) -> Result<String, CommandError> {
    let accounts = app.store.lock().count()?;
    let stats = app.live.with(|hub, _| hub.stats());
    let uptime = now_ms().saturating_sub(app.started_ms) / 1_000;
    Ok(list(
        interp,
        &[
            ("online", stats.online.to_string()),
            ("peak", stats.peak.to_string()),
            ("accounts", accounts.to_string()),
            ("ims", stats.ims.to_string()),
            ("signons", stats.sign_ons.to_string()),
            ("uptime", uptime.to_string()),
        ],
    ))
}

/// The account, and the session if there is one.
fn whois(app: &App, interp: &dyn Interp, args: &[String]) -> Result<String, CommandError> {
    let name = ScreenName::parse(&args[0])?;
    let accounts = app.store.lock();
    let record = accounts.record(name.key())?;
    let info = app.live.with(|hub, now| hub.whois(name.key(), now));
    drop(accounts);

    let mut items = Vec::new();
    match (&record, &info) {
        (Some(record), _) => {
            items.push(("screenName", record.name.clone()));
            items.push(("memberSince", record.created_at.to_string()));
            let last = record.last_sign_on.map(|at| at.to_string());
            items.push(("lastSignOn", last.unwrap_or_default()));
            items.push(("banned", yes(record.banned)));
        }
        // The bot has no account.
        (None, Some(info)) => items.push(("screenName", info.screen_name.to_string())),
        (None, None) => return Err(CommandError::NoAccount(name)),
    }
    items.push(("online", yes(info.is_some())));
    if let Some(info) = info {
        let away = info.away_message.map(|away| away.as_str().to_owned());
        let idle = info.idle_since.map(|at| at.to_string());
        items.push(("signedOnAt", info.signed_on_at.to_string()));
        items.push(("warning", info.warning.to_string()));
        items.push(("awayMessage", away.unwrap_or_default()));
        items.push(("idleSince", idle.unwrap_or_default()));
    }
    Ok(list(interp, &items))
}

/// Returns whether they were signed on.
fn kick(app: &App, args: &[String]) -> Result<String, CommandError> {
    let name = ScreenName::parse(&args[0])?;
    let reason = args.get(1).map(String::as_str);
    let kicked = app.live.with(|hub, now| hub.kick(name.key(), reason, now));
    Ok(yes(kicked))
}

/// Changes an account and ends its session, as one step for everyone else
/// who holds the accounts.
fn change_and_kick(
    app: &App,
    name: ScreenName,
    reason: &str,
    change: impl FnOnce(&crate::store::Accounts<'_>, &ScreenName) -> Result<bool, StoreError>,
) -> Result<String, CommandError> {
    let accounts = app.store.lock();
    if !change(&accounts, &name)? {
        return Err(CommandError::NoAccount(name));
    }
    app.live
        .with(|hub, now| hub.kick(name.key(), Some(reason), now));
    Ok(String::new())
}

fn ban(app: &App, args: &[String]) -> Result<String, CommandError> {
    let name = ScreenName::parse(&args[0])?;
    let reason = "this screen name has been suspended.";
    change_and_kick(app, name, reason, |db, name| {
        db.set_banned(name.key(), true)
    })
}

fn unban(app: &App, args: &[String]) -> Result<String, CommandError> {
    let name = ScreenName::parse(&args[0])?;
    if app.store.lock().set_banned(name.key(), false)? {
        Ok(String::new())
    } else {
        Err(CommandError::NoAccount(name))
    }
}

/// Gives an account a new password and returns it.  It is not an argument
/// because the control port logs a mistaken command as it was typed.
fn reset_password(app: &App, args: &[String]) -> Result<String, CommandError> {
    let name = ScreenName::parse(&args[0])?;
    let password = password::random()?;
    let hash = app.passwords.hash(&password)?;
    let reason = "your password has been changed.";
    change_and_kick(app, name, reason, |db, name| {
        db.set_password(name.key(), &hash)
    })?;
    Ok(password)
}

/// Returns how many people it reached.
fn broadcast(app: &App, args: &[String]) -> Result<String, CommandError> {
    let text = ImText::parse(&args[0])?;
    Ok(app.live.with(|hub, _| hub.broadcast(text)).to_string())
}
