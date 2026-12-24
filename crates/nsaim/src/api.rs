//! The HTTP API of `docs/design.md`.

mod account;
mod error;
mod lists;
mod request;
mod session;
mod talk;

use std::io;
use std::sync::Arc;

use ns_core::log::Severity;
use nsd::conn::lock_set;
use nsd::{ConnRef, Status};
use serde::Serialize;

use crate::app::App;
use crate::bot::{self, Question};
use crate::live::Stream;
use crate::stream;
use error::ApiError;
use request::Request;

/// A successful answer.
struct Reply {
    body: String,
    /// A `Set-Cookie` header.
    cookie: Option<String>,
    /// Something for the bot to answer once the sender has theirs.
    question: Option<Question>,
}

impl Reply {
    fn json(body: &impl Serialize) -> Result<Self, ApiError> {
        Ok(Self {
            body: serde_json::to_string(body).map_err(ApiError::Encode)?,
            cookie: None,
            question: None,
        })
    }

    /// `{}`
    fn done() -> Self {
        Self {
            body: "{}".to_owned(),
            cookie: None,
            question: None,
        }
    }

    fn with_cookie(mut self, cookie: String) -> Self {
        self.cookie = Some(cookie);
        self
    }
}

type Handler = fn(&Request<'_>) -> Result<Reply, ApiError>;

enum Route {
    Get(Handler),
    Post(Handler),
    Stream,
}

fn route(path: &str) -> Option<Route> {
    Some(match path {
        "session" => Route::Get(session::show),
        "register" => Route::Post(account::register),
        "signon" => Route::Post(session::sign_on),
        "signoff" => Route::Post(session::sign_off),
        "stream" => Route::Stream,
        "im" => Route::Post(talk::im),
        "typing" => Route::Post(talk::typing),
        "away" => Route::Post(talk::away),
        "idle" => Route::Post(talk::idle),
        "warn" => Route::Post(talk::warn),
        "info" => Route::Get(talk::info),
        "block" => Route::Post(lists::block),
        "privacy" => Route::Post(lists::privacy),
        "buddies" => Route::Post(lists::buddies),
        "profile" => Route::Post(lists::profile),
        "password" => Route::Post(account::password),
        "delete" => Route::Post(account::delete),
        _ => return None,
    })
}

/// The filter that answers everything under `/api`.
pub(crate) fn serve(app: &Arc<App>, conn: &ConnRef) -> Status {
    let url = conn.url();
    let path = match url.strip_prefix("/api") {
        Some("") => "",
        Some(rest) if rest.starts_with('/') => &rest[1..],
        // Something else that begins with these letters.
        _ => return Status::Ok,
    };
    let request = Request { app, conn };
    let written = match answer(&request, path) {
        Ok(Some(reply)) => {
            if let Some(cookie) = &reply.cookie {
                conn.set_header("Set-Cookie", cookie);
            }
            let written = respond(conn, 200, &reply.body);
            if let Some(question) = reply.question {
                bot::ask(app, conn, question);
            }
            written
        }
        // The stream has taken over the connection.
        Ok(None) => Ok(()),
        Err(error) => refuse(&request, &error),
    };
    // Whoever left without waiting for the answer is no concern of ours.
    drop(written);
    Status::FilterReturn
}

fn answer(request: &Request<'_>, path: &str) -> Result<Option<Reply>, ApiError> {
    let method = request.conn.method();
    let reads = matches!(method.as_str(), "GET" | "HEAD");
    match route(path).ok_or(ApiError::NotFound)? {
        Route::Get(run) if reads => run(request).map(Some),
        Route::Post(run) if method == "POST" => {
            request.check_origin()?;
            run(request).map(Some)
        }
        Route::Stream if reads => open_stream(request, method == "HEAD").map(|()| None),
        Route::Get(_) | Route::Stream => Err(ApiError::MethodNotAllowed("GET, HEAD")),
        Route::Post(_) => Err(ApiError::MethodNotAllowed("POST")),
    }
}

fn respond(conn: &ConnRef, status: u16, body: &str) -> io::Result<()> {
    conn.update_header("Cache-Control", "no-store");
    conn.return_data(status, body.as_bytes(), Some("application/json"))
}

fn refuse(request: &Request<'_>, error: &ApiError) -> io::Result<()> {
    let Request { app, conn } = request;
    if let ApiError::MethodNotAllowed(allowed) = error {
        conn.update_header("Allow", allowed);
    }
    if let Some(details) = error.details() {
        let line = format!("{} {}: {details}", conn.method(), conn.url());
        app.log(Severity::Error, &line);
    }
    let body = serde_json::json!({ "error": error.code(), "message": error.to_string() });
    respond(conn, error.status(), &body.to_string())
}

/// Answers `GET /api/stream` by moving the socket to a task of its own.
fn open_stream(request: &Request<'_>, only_head: bool) -> Result<(), ApiError> {
    let Request { app, conn } = request;
    if conn.conn().flags.skip_hdrs {
        return Err(ApiError::BadRequest(
            "Event streams need HTTP/1.0 or later.",
        ));
    }
    let token = request.session()?;
    let last_event_id = conn.header("last-event-id");
    // For a page that has to start over, since only the browser itself can send
    // the header.  Not being asked for, it is nothing to complain about.
    let after = request.query("after").ok();
    // Attached first, because an unknown session is still an ordinary error.
    // From here on `stream` detaches itself wherever things go wrong.
    let attached = if only_head {
        app.live
            .whoami(&token)
            .ok_or(aim_core::Error::NotSignedOn)?;
        None
    } else {
        Some(
            app.live
                .attach(&token, last_event_id.as_deref(), after.as_deref())?,
        )
    };

    conn.set_required_headers(None, None);
    conn.update_header("Content-Type", "text/event-stream");
    conn.update_header("Cache-Control", "no-store");
    // Asks proxies not to collect the events.
    conn.update_header("X-Accel-Buffering", "no");
    // Without a length the end of the connection is the end of the body.
    conn.update_header("Connection", "close");
    conn.conn_mut().flags.keepalive = false;
    conn.queue_headers(200);
    if conn.send(&[]).is_ok() {
        if let Some((stream, first)) = attached {
            hand_over(app, conn, stream, first);
        }
    }
    Ok(())
}

/// Takes the socket from the connection.  What stays behind counts as closed,
/// so the connection thread neither answers nor waits; and the driver, whose
/// end of the `Sock` is dropped, stops counting it against `maxsock`.
fn hand_over(app: &App, conn: &ConnRef, stream: Stream, first: Vec<aim_core::Numbered>) {
    let sock = {
        let mut conn = conn.conn_mut();
        conn.flags.closed = true;
        conn.sock.take()
    };
    if let Some(sock) = sock {
        app.runtime.spawn(stream::run(stream, sock.stream, first));
    }
}

/// `GET /healthz`.
pub(crate) fn health(app: &App, conn: &ConnRef) -> Status {
    conn.update_header("Cache-Control", "no-store");
    let checked = app.store.lock().check();
    let (status, text) = match checked {
        Ok(()) => (200, "ok"),
        Err(e) => {
            app.log(Severity::Error, &format!("health check: {e}"));
            (503, "the database is unusable")
        }
    };
    let _ = conn.return_data(status, text.as_bytes(), Some("text/plain"));
    Status::Ok
}

/// The last value of a request header.  A proxy that adds its own to what the
/// client sent adds it at the end.
fn last_header(conn: &ConnRef, name: &str) -> Option<String> {
    let headers = conn.headers();
    let headers = lock_set(&headers);
    let last = headers
        .iter()
        .filter(|(key, _)| key.eq_ignore_ascii_case(name))
        .last();
    last.and_then(|(_, value)| value).map(str::to_owned)
}

/// The first value of a request header that satisfies `f`.
fn find_header<T>(conn: &ConnRef, name: &str, f: impl Fn(&str) -> Option<T>) -> Option<T> {
    let headers = conn.headers();
    let headers = lock_set(&headers);
    let found = headers
        .iter()
        .filter(|(key, _)| key.eq_ignore_ascii_case(name))
        .find_map(|(_, value)| f(value?));
    found
}
