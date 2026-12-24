//! Registering, signing on, passwords and deleting.

use serde_json::json;

use crate::client::{Browser, PASSWORD};
use crate::server::{Options, Server, ADDRESS_HEADER};

#[test]
fn names_are_given_out_once() {
    let srv = Server::start();
    let browser = srv.browser();
    let answer = browser.register("Sk8er Boi");
    assert_eq!(answer.ok(), json!({ "screenName": "Sk8er Boi" }));
    // Registering does not sign on.
    assert_eq!(answer.header("set-cookie"), None);
    srv.browser().register("sk8erboi").is(409, "name_taken");
    for name in ["Admin", "SmarterCrab", "smarter crab"] {
        browser.register(name).is(403, "forbidden");
    }
    for name in ["7of9", "ab", "", "a  b c", "<script>"] {
        browser.register(name).is(400, "bad_request");
    }
    browser
        .post(
            "register",
            &json!({ "screenName": "Shorty", "password": "1234567" }),
        )
        .is(400, "bad_request");
}

#[test]
fn cookies_are_as_strict_as_the_connection_allows() {
    let srv = Server::start();
    let browser = srv.browser();
    browser.register("Amy").ok();
    let answer = browser.sign_on("Amy");
    let cookie = answer.header("set-cookie").unwrap();
    let (token, attributes) = cookie.split_once(';').unwrap();
    assert_eq!(token.len(), "aimsid=".len() + 64);
    assert_eq!(attributes, " Path=/; HttpOnly; SameSite=Strict");
    assert_eq!(answer.header("strict-transport-security"), None);

    let srv = Server::with_module("ns_param securecookies true");
    let browser = srv.browser();
    browser.register("Amy").ok();
    let answer = browser.sign_on("Amy");
    let cookie = answer.header("set-cookie").unwrap();
    assert!(cookie.starts_with("__Host-aimsid="), "{cookie}");
    assert!(cookie.ends_with("; Path=/; HttpOnly; SameSite=Strict; Secure"));
    assert_eq!(
        answer.header("strict-transport-security"),
        Some("max-age=31536000")
    );
    assert_eq!(browser.get("/api/session").ok()["signedOn"], true);
    // The plain name can be set by a neighbouring host; it does not count.
    let plain = browser.cookie.borrow().clone().unwrap();
    *browser.cookie.borrow_mut() = Some(plain.replace("__Host-", ""));
    assert_eq!(browser.get("/api/session").ok()["signedOn"], false);
}

#[test]
fn a_wrong_password_and_an_unknown_name_look_the_same() {
    let srv = Server::start();
    let browser = srv.browser();
    browser.register("Amy").ok();
    let wrong = browser.sign_on_with("Amy", "not my password");
    wrong.is(401, "invalid_credentials");
    let unknown = browser.sign_on_with("Bob", "not my password");
    unknown.is(401, "invalid_credentials");
    assert_eq!(wrong.text, unknown.text);
    assert_eq!(wrong.header("set-cookie"), None);
}

#[test]
fn changing_the_password_keeps_the_session() {
    let srv = Server::start();
    let amy = srv.person("Amy");
    let mut stream = amy.stream();
    let change = |current: &str, new: &str| {
        let body = json!({ "current": current, "new": new });
        amy.browser.post("password", &body)
    };
    change("wrong", "battery staple").is(401, "invalid_credentials");
    change(PASSWORD, "short").is(400, "bad_request");
    assert_eq!(change(PASSWORD, "battery staple").ok(), json!({}));
    amy.post("im", &json!({ "to": "Amy", "text": "still on" }));
    assert_eq!(stream.expect("im")["text"], "still on");
    let other = srv.browser();
    other.sign_on("Amy").is(401, "invalid_credentials");
    other.sign_on_with("Amy", "battery staple").ok();
}

/// Each guess costs the server as much as a sign-on.
#[test]
fn passwords_are_not_checked_more_often_than_at_the_door() {
    let srv = Server::start();
    let amy = srv.person("Amy");
    let guess = json!({ "password": "a guess it is" });
    // The burst is ten, and signing on was the first.
    for _ in 0..9 {
        let answer = amy.browser.post("delete", &guess);
        answer.is(401, "invalid_credentials");
    }
    amy.browser.post("delete", &guess).is(429, "rate_limited");
    let change = json!({ "current": PASSWORD, "new": "battery staple" });
    let answer = amy.browser.post("password", &change);
    answer.is(429, "rate_limited");
    // Anything else goes on.
    amy.post("im", &json!({ "to": "Amy", "text": "hm" }));
}

#[test]
fn a_deleted_account_is_gone() {
    let srv = Server::start();
    let (amy, bob) = (srv.person("Amy"), srv.person("Bob"));
    let (mut at_amy, mut at_bob) = (amy.stream(), bob.stream());
    bob.add("Amy");
    at_bob.expect("roster");
    amy.browser
        .post("delete", &json!({ "password": "wrong password" }))
        .is(401, "invalid_credentials");
    let answer = amy.browser.post("delete", &json!({ "password": PASSWORD }));
    assert_eq!(answer.ok(), json!({}));
    assert!(answer.header("set-cookie").unwrap().contains("Max-Age=0"));
    at_amy.expect_bye("signed_off");
    assert_eq!(at_bob.expect("presence")["status"], "offline");
    amy.browser.sign_on("Amy").is(401, "invalid_credentials");
    // The name is free again, without the old lists.
    amy.browser.register("AMY").ok();
}

#[test]
fn registration_can_be_closed_or_by_invite() {
    let srv = Server::with_module("ns_param registration closed");
    srv.browser().register("Amy").is(403, "registration_closed");
    assert_eq!(
        srv.browser().get("/api/session").ok()["registration"],
        "closed"
    );

    let srv = Server::with_module("ns_param registration invite\nns_param invitecode {let me in}");
    let register = |browser: &Browser, name: &str, invite: &str| {
        let body = json!({ "screenName": name, "password": PASSWORD, "invite": invite });
        browser.post("register", &body)
    };
    let browser = srv.browser();
    browser.register("Amy").is(403, "invalid_invite");
    register(&browser, "Amy", "let me").is(403, "invalid_invite");
    register(&browser, "Amy", "let me in").ok();
    assert_eq!(browser.get("/api/session").ok()["registration"], "invite");
    // Guessing uses up the address's registrations.
    let guesser = srv.browser();
    for _ in 0..5 {
        register(&guesser, "Bob", "guess").is(403, "invalid_invite");
    }
    register(&guesser, "Bob", "let me in").is(429, "rate_limited");
}

#[test]
fn an_address_can_only_try_so_often() {
    let srv = Server::start();
    let browser = srv.browser();
    browser.register("Amy").ok();
    // Finding out that names are taken does not cost registrations...
    for _ in 0..7 {
        browser.register("Amy").is(409, "name_taken");
    }
    for name in ["Bob", "Cat", "Dan", "Eve"] {
        browser.register(name).ok();
    }
    browser.register("Fay").is(429, "rate_limited");
    // Nor can they be found out for free once those are used up.
    let (taken, free) = (browser.register("Amy"), browser.register("Fay"));
    taken.is(429, "rate_limited");
    assert_eq!(taken.text, free.text);
    // ... but attempts to sign on.  Seven of ten are gone, and one comes back
    // every six seconds.
    let count = (0..20)
        .take_while(|_| browser.sign_on("Amy").status == 200)
        .count();
    assert!((3..10).contains(&count), "{count}");
    // Others are not affected.
    srv.browser().sign_on("Amy").ok();
}

#[test]
fn the_address_is_what_the_proxy_said_last() {
    let srv = Server::start();
    // The client's own header, which the proxy left in place, comes first.
    let browser = Browser::new(
        srv.port,
        format!("192.0.2.66\r\n{ADDRESS_HEADER}: 192.0.2.7"),
    );
    browser.register("Amy").ok();
    let log = srv.log();
    assert!(log.contains("Amy registered from 192.0.2.7"), "{log}");
}

#[test]
fn an_unreadable_address_header_counts_as_the_proxy() {
    let srv = Server::start();
    let browser = Browser::new(srv.port, "unknown".to_owned());
    browser.register("Amy").ok();
    browser.sign_on("Amy").ok();
    let log = srv.log();
    assert!(log.contains("Amy signed on from 127.0.0.1"), "{log}");
}

#[test]
fn signing_on_works_when_its_time_cannot_be_noted() {
    let srv = Server::start();
    let browser = srv.browser();
    browser.register("Amy").ok();
    srv.sql("CREATE TRIGGER t BEFORE UPDATE ON accounts BEGIN SELECT RAISE(ABORT, 'full'); END");
    browser.sign_on("Amy").ok();
    assert!(srv.log().contains("last sign-on of Amy: database: full"));
}

#[test]
fn a_full_server_says_so() {
    let srv = Server::with_module("ns_param maxsessions 1");
    let amy = srv.person("Amy");
    let browser = srv.browser();
    browser.register("Bob").ok();
    browser.sign_on("Bob").is(503, "unavailable");
    amy.browser.sign_on("Amy").ok();
}

#[test]
fn nonsense_in_the_configuration_stops_the_server() {
    let home = std::sync::Arc::new(tempfile::tempdir().unwrap());
    for (module, want) in [
        ("ns_param registration invite", "invitecode"),
        ("ns_param database /dev/null/x.db", "database file"),
        (
            "ns_section ns/modules\nns_param nsaim nsaim.so",
            "not globally",
        ),
    ] {
        let options = Options {
            module,
            ..Options::default()
        };
        let Err(e) = Server::start_in(std::sync::Arc::clone(&home), &options) else {
            panic!("started with {module}");
        };
        assert!(e.to_string().contains(want), "{e}");
    }
}
