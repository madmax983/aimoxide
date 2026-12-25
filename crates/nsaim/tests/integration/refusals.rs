//! What the API refuses, and how.

use serde_json::{json, Value};

use crate::server::Server;

/// Every POST with a valid body, and whether it needs a session.
fn posts() -> Vec<(&'static str, Value, bool)> {
    let password = "correct horse";
    vec![
        (
            "register",
            json!({ "screenName": "Zoe", "password": password }),
            false,
        ),
        (
            "signon",
            json!({ "screenName": "Amy", "password": password }),
            false,
        ),
        ("signoff", json!({}), true),
        ("im", json!({ "to": "Bob", "text": "x" }), true),
        ("typing", json!({ "to": "Bob", "state": "paused" }), true),
        ("away", json!({ "message": "x" }), true),
        ("idle", json!({ "idle": true }), true),
        (
            "warn",
            json!({ "screenName": "Bob", "anonymous": true }),
            true,
        ),
        (
            "block",
            json!({ "screenName": "Bob", "blocked": true }),
            true,
        ),
        ("privacy", json!({ "mode": "everyone" }), true),
        (
            "buddies",
            json!({ "action": "addGroup", "group": "x" }),
            true,
        ),
        ("profile", json!({ "profile": "x" }), true),
        (
            "password",
            json!({ "current": password, "new": password }),
            true,
        ),
        ("delete", json!({ "password": password }), true),
    ]
}

const JSON: &str = "Content-Type: application/json\r\n";

#[test]
fn every_post_checks_its_envelope() {
    let srv = Server::start();
    let amy = srv.person("Amy");
    let stranger = srv.browser();
    *stranger.cookie.borrow_mut() = Some(format!("aimsid={}", "0".repeat(64)));
    for (what, body, needs_session) in posts() {
        let (path, text) = (format!("/api/{what}"), body.to_string());
        let ask = |method: &str, headers: &str, body: &str| {
            amy.browser.request(method, &path, headers, body)
        };
        ask("POST", JSON, &text).is(403, "bad_request_origin");
        ask("POST", &format!("X-Aimoxide: 2\r\n{JSON}"), &text).is(403, "bad_request_origin");
        ask(
            "POST",
            "X-Aimoxide: 1\r\nContent-Type: text/plain\r\n",
            &text,
        )
        .is(400, "bad_request");
        ask("POST", "X-Aimoxide: 1\r\n", &text).is(400, "bad_request");
        for method in ["GET", "HEAD", "PUT", "DELETE", "OPTIONS", "BREW"] {
            let answer = ask(method, "", "");
            assert_eq!(answer.status, 405, "{method} {path}");
            assert_eq!(answer.header("allow"), Some("POST"));
        }
        let mut extra = body.clone();
        extra["extra"] = json!(1);
        for bad in ["", "[]", "{", &format!("{text}x"), &extra.to_string()] {
            amy.browser.post_text(what, bad).is(400, "bad_request");
        }
        let huge = format!("{text}{}", " ".repeat(64 * 1024));
        amy.browser.post_text(what, &huge).is(413, "too_large");
        if needs_session {
            stranger.post(what, &body).is(401, "not_signed_on");
            srv.browser().post(what, &body).is(401, "not_signed_on");
        }
    }
    // After all this Amy is still signed on, and nothing has happened.
    let session = amy.browser.get("/api/session").ok();
    assert_eq!(session["signedOn"], true);
}

#[test]
fn values_are_checked() {
    let srv = Server::start();
    let amy = srv.person("Amy");
    for (what, body) in [
        ("im", json!({ "to": "Amy", "text": "" })),
        ("im", json!({ "to": "Amy", "text": "x".repeat(2_001) })),
        ("im", json!({ "to": "Amy", "text": "bell\u{7}" })),
        ("im", json!({ "to": "<Amy>", "text": "x" })),
        (
            "im",
            json!({ "to": "Amy", "text": "x", "style": { "size": 8 } }),
        ),
        (
            "im",
            json!({ "to": "Amy", "text": "x", "style": { "html": true } }),
        ),
        ("typing", json!({ "to": "Amy", "state": "thinking" })),
        ("typing", json!({ "to": "?", "state": "typing" })),
        ("away", json!({})),
        ("away", json!({ "message": "x".repeat(1_025) })),
        ("idle", json!({ "idle": true, "seconds": -1 })),
        ("warn", json!({ "screenName": "Amy" })),
        ("block", json!({ "screenName": "Amy", "blocked": true })),
        ("privacy", json!({ "mode": "friends" })),
        ("profile", json!({ "profile": "x".repeat(1_025) })),
        ("buddies", json!({ "action": "add", "screenName": "Bob" })),
        ("buddies", json!({ "action": "addGroup", "group": " " })),
        ("buddies", json!({ "action": "explode", "group": "x" })),
        (
            "buddies",
            json!({ "action": "remove", "screenName": "Bob", "group": "x" }),
        ),
        ("signon", json!({ "screenName": "<Amy>", "password": "x" })),
    ] {
        let answer = amy.browser.post(what, &body);
        assert_eq!(answer.status, 400, "{what} {body}: {}", answer.text);
        answer.is(400, "bad_request");
    }
    amy.post(
        "im",
        &json!({ "to": "Amy", "text": "\u{1f980}".repeat(2_000) }),
    );
    // Two of a kind could be read differently by whoever looks in between.
    let twice = r#"{"to":"Amy","to":"Bob","text":"x"}"#;
    amy.browser.post_text("im", twice).is(400, "bad_request");
}

#[test]
fn reads_check_too() {
    let srv = Server::start();
    let amy = srv.person("Amy");
    for path in ["/api", "/api/", "/api/nothing", "/api/im/", "/api/im/x"] {
        amy.browser.get(path).is(404, "not_found");
        amy.browser
            .request("POST", path, "", "")
            .is(404, "not_found");
    }
    // Not ours at all.
    let other = amy.browser.get("/apiary");
    assert_eq!(other.status, 404);
    assert!(other.header("content-type").unwrap().contains("html"));

    for path in ["/api/session", "/api/info?screenName=Amy", "/api/stream"] {
        let answer = amy.browser.post_text(&path["/api/".len()..], "{}");
        answer.is(405, "method_not_allowed");
        assert_eq!(answer.header("allow"), Some("GET, HEAD"));
    }
    for query in [
        "",
        "?",
        "?name=Amy",
        "?screenName=Amy&x=1",
        "?screenName=%00",
    ] {
        let path = format!("/api/info{query}");
        amy.browser.get(&path).is(400, "bad_request");
    }
    let stranger = srv.browser();
    stranger
        .get("/api/info?screenName=Amy")
        .is(401, "not_signed_on");
    stranger.get("/api/stream").is(401, "not_signed_on");
    for cookie in ["aimsid=", "aimsid=xyz", "aimsid"] {
        *stranger.cookie.borrow_mut() = Some(cookie.to_owned());
        stranger.get("/api/stream").is(401, "not_signed_on");
        assert_eq!(stranger.get("/api/session").ok()["signedOn"], false);
    }
    let head = amy.browser.request("HEAD", "/api/session", "", "");
    assert_eq!((head.status, head.text.as_str()), (200, ""));
}
