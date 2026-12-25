//! The aimoxide messenger as an aoloxide module.
//!
//! The world itself is [`aim_core::Hub`]; this crate gives it a network, a
//! disk and a clock:
//!
//! * `api`: the JSON requests of `docs/design.md`, run by connection threads;
//! * `stream`: the event streams, one tokio task each, on sockets taken over
//!   from connection threads;
//! * `store`: accounts in SQLite;
//! * `command`: the `aim` Tcl command; `bot`: asking `aimbot::reply`.
//!
//! There are two locks, taken in this order: the accounts (`Store::lock`),
//! then the Hub (`Live::with`).  The Hub's is held only for moments, never
//! across I/O, a password hash or a script.  The accounts' is held across a
//! change of the database *and* the matching change of the Hub, so that both
//! always tell the same story; see `store`.

mod api;
mod app;
mod bot;
mod command;
mod config;
mod live;
mod password;
mod store;
mod stream;

use std::sync::Arc;
use std::time::Duration;

use ns_core::UrlFlags;
use nsd::op::{register_filter, register_request, Filter, FilterWhen, RequestEntry};
use nsd::sched::{Repeat, SchedFlags};
use nsd::{ModuleContext, NsError, Status, When};

use crate::app::App;
use crate::config::Settings;

/// How long shutdown waits for the streams to say goodbye.
const FAREWELL: Duration = Duration::from_secs(2);

/// Module init: opens the database and registers everything with the server.
pub fn init(ctx: &ModuleContext<'_>) -> Result<(), NsError> {
    let Some(server) = ctx.server else {
        return Err(NsError::Config(format!(
            "{}: load this module in a server, not globally",
            ctx.name
        )));
    };
    let settings = Settings::read(
        &ctx.global.config,
        &ctx.config_path(),
        &ctx.global.info.home,
    )
    .map_err(|e| NsError::Config(format!("{}: {e}", ctx.name)))?;
    let secure = settings.secure_cookies;
    let app = App::new(settings, ctx.global)
        .map(Arc::new)
        .map_err(|e| NsError::Config(format!("{}: {e}", ctx.name)))?;

    register_filter(server, security_headers(secure));
    let a = Arc::clone(&app);
    register_filter(
        server,
        Filter {
            // A filter and not request procs, which exist per method: this one
            // also has to refuse the methods nobody thought of.
            method: "*".into(),
            url: "/api*".into(),
            when: FilterWhen::PostAuth.bit(),
            proc_: Arc::new(move |conn, _| api::serve(&a, conn)),
            desc: "nsaim:api".into(),
        },
    );
    for method in ["GET", "HEAD"] {
        let a = Arc::clone(&app);
        let entry = RequestEntry {
            proc_: Arc::new(move |conn| api::health(&a, conn)),
            desc: "nsaim:health".into(),
        };
        register_request(server, method, "/healthz", entry, UrlFlags::default());
    }
    server.add_command("aim", command::aim(Arc::clone(&app)));

    let a = Arc::clone(&app);
    ctx.global.sched.schedule(
        Arc::new(move |_| a.tick()),
        SchedFlags::default(),
        Repeat::Interval(Duration::from_secs(1)),
        "nsaim:tick",
    );
    let a = Arc::clone(&app);
    ctx.global
        .callbacks
        .register(When::Shutdown, Arc::new(move || a.live.shutdown(FAREWELL)));
    // Connection threads are gone by then, and nobody writes any more.
    ctx.global
        .callbacks
        .register(When::Exit, Arc::new(move || app.close()));
    Ok(())
}

/// Puts the security headers on every response, before anything else can
/// answer the request.
fn security_headers(secure: bool) -> Filter {
    const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; \
                       img-src 'self' data:; connect-src 'self'; font-src 'self'; \
                       media-src 'self'; form-action 'self'; base-uri 'none'; \
                       frame-ancestors 'none'";
    Filter {
        method: "*".into(),
        url: "*".into(),
        when: FilterWhen::PreQueue.bit(),
        proc_: Arc::new(move |conn, _| {
            conn.update_header("Content-Security-Policy", CSP);
            conn.update_header("X-Content-Type-Options", "nosniff");
            conn.update_header("Referrer-Policy", "no-referrer");
            // Browsers ask each time, so a deploy never leaves them with half
            // of the old scripts.  API responses replace this by `no-store`.
            conn.update_header("Cache-Control", "no-cache");
            if secure {
                conn.update_header("Strict-Transport-Security", "max-age=31536000");
            }
            Status::Ok
        }),
        desc: "nsaim:headers".into(),
    }
}
