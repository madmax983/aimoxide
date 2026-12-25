//! Buddy lists and other settings, live and on disk.

use serde_json::{json, Value};

use crate::server::Server;

/// `Group: names; Group: names`
fn outline(groups: &Value) -> String {
    let groups = groups.as_array().unwrap().iter().map(|group| {
        let buddies = group["buddies"].as_array().unwrap().iter();
        let names: Vec<_> = buddies.map(|b| b["screenName"].as_str().unwrap()).collect();
        format!("{}: {}", group["name"].as_str().unwrap(), names.join(", "))
    });
    groups.collect::<Vec<_>>().join("; ")
}

#[test]
fn every_change_is_shown_and_stored() {
    let srv = Server::with_module("ns_param botname {}");
    let amy = srv.person("Amy");
    let mut stream = amy.stream();
    for (change, want) in [
        (
            json!({ "action": "add", "screenName": "Bob", "group": "Pals" }),
            "Buddies: ; Family: ; Co-Workers: ; Pals: Bob",
        ),
        (
            json!({ "action": "move", "screenName": "bob", "group": "Family" }),
            "Buddies: ; Family: Bob; Co-Workers: ; Pals: ",
        ),
        (
            json!({ "action": "removeGroup", "group": "Pals" }),
            "Buddies: ; Family: Bob; Co-Workers: ",
        ),
        (
            json!({ "action": "addGroup", "group": "Foes" }),
            "Buddies: ; Family: Bob; Co-Workers: ; Foes: ",
        ),
        (
            json!({ "action": "renameGroup", "group": "Family", "to": "Clan" }),
            "Buddies: ; Clan: Bob; Co-Workers: ; Foes: ",
        ),
        (
            json!({ "action": "remove", "screenName": "BOB" }),
            "Buddies: ; Clan: ; Co-Workers: ; Foes: ",
        ),
    ] {
        amy.post("buddies", &change);
        assert_eq!(outline(&stream.expect("roster")["groups"]), want);
    }
    amy.browser.sign_on("Amy").ok();
    let hello = amy.browser.stream(None).expect("hello");
    assert_eq!(
        outline(&hello["groups"]),
        "Buddies: ; Clan: ; Co-Workers: ; Foes: "
    );
    // Without a bot there is no bot.
    assert_eq!(amy.browser.get("/api/session").ok()["bot"], "");
}

#[test]
fn impossible_changes_are_explained() {
    let srv = Server::start();
    let amy = srv.person("Amy");
    amy.add("Bob");
    let buddies = |body: Value| amy.browser.post("buddies", &body);
    buddies(json!({ "action": "add", "screenName": "BOB", "group": "Family" })).is(409, "conflict");
    buddies(json!({ "action": "removeGroup", "group": "Buddies" })).is(409, "conflict");
    buddies(json!({ "action": "addGroup", "group": "Buddies" })).is(409, "conflict");
    buddies(json!({ "action": "remove", "screenName": "Moe" })).is(404, "not_found");
    buddies(json!({ "action": "move", "screenName": "Bob", "group": "?" })).is(404, "not_found");
    for n in 3..50 {
        let group = format!("Group {n}");
        buddies(json!({ "action": "addGroup", "group": group })).ok();
    }
    buddies(json!({ "action": "addGroup", "group": "Last" })).is(409, "limit_reached");
}

#[test]
fn a_failed_write_changes_nothing_anywhere() {
    let srv = Server::start();
    let amy = srv.person("Amy");
    let mut stream = amy.stream();
    srv.sql("CREATE TRIGGER t BEFORE INSERT ON blocks BEGIN SELECT RAISE(ABORT, 'disk full'); END");
    let block = json!({ "screenName": "Bob", "blocked": true });
    let answer = amy.browser.post("block", &block);
    answer.is(500, "server_error");
    assert!(!answer.text.contains("disk full"));
    assert!(srv.log().contains("POST /api/block: database: disk full"));
    srv.sql("DROP TRIGGER t");
    amy.post("profile", &json!({ "profile": "next" }));
    // The failed change was not shown either.
    assert_eq!(stream.expect("self")["profile"], "next");
    let hello = amy.browser.stream(None).expect("hello");
    assert_eq!(hello["blocked"], json!([]));
}
