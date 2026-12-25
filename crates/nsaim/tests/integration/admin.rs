//! The `aim` Tcl command.

use serde_json::json;

use crate::client::PASSWORD;
use crate::server::Server;

#[test]
fn reports() {
    let srv = Server::start();
    assert_eq!(srv.tcl("aim botname").unwrap(), "SmarterCrab");
    let (amy, bob) = (srv.person("Amy Lee"), srv.person("Bob"));
    amy.im(&bob, "hi");
    amy.post("away", &json!({ "message": "out {to} lunch" }));
    assert_eq!(srv.tcl("aim count").unwrap(), "2");
    assert_eq!(srv.tcl("aim online").unwrap(), "{Amy Lee} Bob");
    assert_eq!(srv.browser().get("/count.adp").text.trim(), "2 online");
    let get = |script: &str, key: &str| srv.tcl(&format!("dict get [{script}] {key}")).unwrap();
    for (key, want) in [
        ("online", "2"),
        ("peak", "2"),
        ("accounts", "2"),
        ("ims", "1"),
        ("signons", "2"),
    ] {
        assert_eq!(get("aim stats", key), want, "{key}");
    }
    assert!(get("aim stats", "uptime").parse::<u64>().unwrap() < 60);

    bob.post("idle", &json!({ "idle": true }));
    for (name, key, want) in [
        ("amylee", "screenName", "Amy Lee"),
        ("amylee", "awayMessage", "out {to} lunch"),
        ("amylee", "online", "1"),
        ("amylee", "banned", "0"),
        ("amylee", "warning", "0"),
        ("amylee", "idleSince", ""),
        ("SmarterCrab", "online", "1"),
    ] {
        assert_eq!(get(&format!("aim whois {name}"), key), want, "{name} {key}");
    }
    assert!(get("aim whois bob", "idleSince").parse::<u64>().is_ok());
    bob.post("signoff", &json!({}));
    assert_eq!(get("aim whois bob", "online"), "0");
    assert!(get("aim whois bob", "lastSignOn").parse::<u64>().is_ok());
}

#[test]
fn actions() {
    let srv = Server::start();
    let (amy, bob) = (srv.person("Amy"), srv.person("Bob"));
    let (mut at_amy, mut at_bob) = (amy.stream(), bob.stream());
    assert_eq!(srv.tcl("aim broadcast {dinner's ready}").unwrap(), "2");
    assert_eq!(at_amy.expect("notice"), json!({ "text": "dinner's ready" }));

    assert_eq!(srv.tcl("aim kick bob {go to bed}").unwrap(), "1");
    let bye = at_bob.expect_bye("kicked");
    assert!(bye["message"].as_str().unwrap().contains("go to bed"));
    assert_eq!(srv.tcl("aim kick bob").unwrap(), "0");
    bob.browser.sign_on("Bob").ok();
    let mut at_bob = bob.stream();

    assert_eq!(srv.tcl("aim ban bob").unwrap(), "");
    at_bob.expect_bye("kicked");
    bob.browser.sign_on("Bob").is(403, "banned");
    // Whoever does not know the password does not learn of the ban.
    bob.browser
        .sign_on_with("Bob", "wrong password")
        .is(401, "invalid_credentials");
    assert_eq!(srv.tcl("dict get [aim whois bob] banned").unwrap(), "1");
    assert_eq!(srv.tcl("aim unban bob").unwrap(), "");
    bob.browser.sign_on("Bob").ok();

    let new = srv.tcl("aim resetpassword amy").unwrap();
    assert!(new.len() == 16 && new.bytes().all(|b| b.is_ascii_alphanumeric()));
    assert_ne!(srv.tcl("aim resetpassword Bob").unwrap(), new);
    at_amy.expect_bye("kicked");
    let browser = srv.browser();
    browser
        .sign_on_with("Amy", PASSWORD)
        .is(401, "invalid_credentials");
    browser.sign_on_with("Amy", &new).ok();
}

#[test]
fn mistakes_are_tcl_errors() {
    let srv = Server::start();
    srv.browser().register("Amy").ok();
    for (script, want) in [
        ("aim", "wrong # args: should be \"aim option ?arg ...?\""),
        ("aim explode", "bad option \"explode\": must be ban, "),
        (
            "aim kick",
            "wrong # args: should be \"aim kick name ?reason?\"",
        ),
        ("aim count x", "wrong # args: should be \"aim count\""),
        ("aim kick 7", "Screen names"),
        ("aim ban Nobody", "there is no account \"Nobody\""),
        ("aim unban Nobody", "there is no account"),
        ("aim whois Nobody", "there is no account"),
        ("aim resetpassword Nobody", "there is no account"),
        // A password in the command would end up in the log with a mistake.
        ("aim resetpassword Amy password123", "wrong # args"),
        ("aim broadcast { }", "empty"),
    ] {
        let e = srv.tcl(script).unwrap_err();
        assert!(e.contains(want), "{script}: {e}");
    }
    srv.sql("ALTER TABLE accounts RENAME TO elsewhere");
    assert!(srv.tcl("aim stats").unwrap_err().contains("database"));
}
