//! Conversations between people.

use serde_json::{json, Value};

use crate::client::{Browser, PASSWORD};
use crate::server::Server;

#[test]
fn two_people_meet_talk_and_part() {
    let srv = Server::start();
    let browser = srv.browser();
    let session = browser.get("/api/session").ok();
    assert_eq!(
        session,
        json!({ "signedOn": false, "screenName": null, "registration": "open", "online": 0, "bot": "SmarterCrab" })
    );
    let amy = srv.person("Amy Lee");
    let session = amy.browser.get("/api/session").ok();
    assert_eq!(session["signedOn"], true);
    assert_eq!(session["screenName"], "Amy Lee");
    assert_eq!(session["online"], 1);

    let mut at_amy = amy.browser.stream(None);
    let hello = at_amy.expect("hello");
    assert_eq!(hello["me"]["screenName"], "Amy Lee");
    assert_eq!(hello["missed"], false);
    assert_eq!(hello["motd"], Value::Null);
    let names: Vec<_> = hello["groups"].as_array().unwrap().iter().collect();
    assert_eq!(names[0]["name"], "Buddies");
    assert_eq!(names[0]["buddies"][0]["screenName"], "SmarterCrab");
    assert_eq!(names[2]["name"], "Co-Workers");

    amy.add("sk8er boi");
    let roster = at_amy.expect("roster");
    let sk8er = &roster["groups"][0]["buddies"][1];
    assert_eq!(sk8er["screenName"], "sk8er boi");
    assert_eq!(sk8er["status"], "offline");

    let boi = srv.person("Sk8er Boi");
    let presence = at_amy.expect("presence");
    assert_eq!(presence["screenName"], "Sk8er Boi");
    assert_eq!(presence["status"], "online");
    let mut at_boi = boi.stream();

    boi.post("typing", &json!({ "to": "amylee", "state": "typing" }));
    assert_eq!(
        at_amy.expect("typing"),
        json!({ "from": "Sk8er Boi", "state": "typing" })
    );
    let style = json!({ "bold": true, "color": "#FF00ff", "font": "Comic Sans MS" });
    let text = "hey <b>you</b>\n\u{1f980} \"quoted\"";
    let sent = boi.post(
        "im",
        &json!({ "to": "amylee", "text": text, "style": style }),
    );
    assert_eq!(sent["to"], "Amy Lee");
    let im = at_amy.expect("im");
    assert_eq!(
        im,
        json!({
            "id": sent["id"], "at": sent["at"], "from": "Sk8er Boi", "text": text, "auto": false, "warning": 0,
            "style": { "bold": true, "italic": false, "underline": false, "color": "#ff00ff",
                       "background": null, "size": 3, "font": "Comic Sans MS" },
        })
    );

    boi.post("idle", &json!({ "idle": true, "seconds": 0 }));
    assert!(at_amy.expect("presence")["idleSince"].is_u64());
    assert!(at_boi.expect("self")["idleSince"].is_u64());
    boi.post("idle", &json!({ "idle": false }));
    assert_eq!(at_amy.expect("presence")["idleSince"], Value::Null);

    boi.post("profile", &json!({ "profile": "sk8 or die, %n" }));
    let info = amy.browser.get("/api/info?screenName=sk8er%20boi").ok();
    assert_eq!(info["profile"], "sk8 or die, %n");
    assert_eq!(info["screenName"], "Sk8er Boi");
    assert_eq!(info["status"], "online");
    assert!(info["memberSince"].is_u64());

    let answer = boi.browser.post("signoff", &json!({}));
    assert_eq!(answer.ok(), json!({}));
    let cookie = answer.header("set-cookie").unwrap();
    assert_eq!(
        cookie,
        "aimsid=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0"
    );
    at_boi.expect_bye("signed_off");
    // His typing notice was still open.
    assert_eq!(at_amy.expect("typing")["state"], "stopped");
    assert_eq!(at_amy.expect("presence")["status"], "offline");
    amy.browser
        .post("im", &json!({ "to": "Sk8er Boi", "text": "?" }))
        .is(404, "not_online");

    // The log knows who was here, and nothing of what was said.
    let log = srv.log();
    assert!(log.contains("nsaim: Sk8er Boi signed on from 10."), "{log}");
    let token = amy.browser.cookie.borrow().clone().unwrap();
    let token = token.strip_prefix("aimsid=").unwrap();
    assert_eq!(token.len(), 64);
    for secret in ["quoted", "or die", PASSWORD, token] {
        assert!(!log.contains(secret), "{secret}");
    }
}

#[test]
fn away_messages_answer_once() {
    let srv = Server::start();
    let (amy, bob) = (srv.person("Amy"), srv.person("Bob"));
    let (mut at_amy, mut at_bob) = (amy.stream(), bob.stream());
    bob.post("away", &json!({ "message": "brb, %n" }));
    assert_eq!(at_bob.expect("self")["awayMessage"], "brb, %n");
    amy.im(&bob, "there?");
    let answer = at_amy.expect("im");
    assert_eq!(
        (&answer["text"], &answer["auto"], &answer["from"]),
        (&json!("brb, %n"), &json!(true), &json!("Bob"))
    );
    amy.im(&bob, "guess not");
    assert_eq!(at_bob.expect("im")["text"], "there?");
    assert_eq!(at_bob.expect("im")["text"], "guess not");
    bob.post("away", &json!({ "message": null }));
    bob.im(&amy, "back");
    // Not another automatic answer.
    assert_eq!(at_amy.expect("im")["text"], "back");
}

#[test]
fn warnings_need_a_reason_and_have_consequences() {
    let srv = Server::start();
    let (amy, bob) = (srv.person("Amy"), srv.person("Bob"));
    let mut at_bob = bob.stream();
    let warn = |anonymous: bool| {
        let body = json!({ "screenName": "bob", "anonymous": anonymous });
        amy.browser.post("warn", &body)
    };
    warn(false).is(403, "forbidden");
    bob.im(&amy, "yo");
    assert_eq!(
        warn(false).ok(),
        json!({ "screenName": "Bob", "level": 20 })
    );
    assert_eq!(at_bob.expect("warned"), json!({ "level": 20, "by": "Amy" }));
    assert_eq!(at_bob.expect("self")["warning"], 20);
    warn(true).is(403, "forbidden");
    bob.im(&amy, "hey!");
    assert_eq!(warn(true).ok()["level"], 30);
    assert_eq!(at_bob.expect("warned"), json!({ "level": 30, "by": null }));
    // The level belongs to the name, not to the session.
    bob.browser.sign_on("bob").ok();
    let hello = bob.browser.stream(None).expect("hello");
    assert_eq!(hello["me"]["warning"], 30);
}

#[test]
fn a_blocked_person_sees_someone_who_is_offline() {
    let srv = Server::start();
    let (amy, bob) = (srv.person("Amy"), srv.person("Bob"));
    let mut at_bob = bob.stream();
    for name in ["Amy", "Nobody Here"] {
        bob.add(name);
        at_bob.expect("roster");
    }
    bob.im(&amy, "hi");
    amy.post("block", &json!({ "screenName": "Bob", "blocked": true }));
    let presence = at_bob.expect("presence");
    let gone = json!({
        "screenName": "Amy", "status": "offline", "awayMessage": null, "idleSince": null,
        "warning": 0, "signedOnAt": null,
    });
    assert_eq!(presence, gone);

    // Word for word what a name that does not exist gets.
    let same = |ask: &dyn Fn(&str) -> (u16, String)| {
        let (status, blocked) = ask("Amy");
        assert_eq!(status, 404, "{blocked}");
        assert_eq!(blocked, ask("Nobody Here").1.replace("Nobody Here", "Amy"));
    };
    let post = |what: &'static str, body: fn(&str) -> Value, browser: &Browser, who: &str| {
        let answer = browser.post(what, &body(who));
        (answer.status, answer.text)
    };
    same(&|who| {
        post(
            "im",
            |who| json!({ "to": who, "text": "?" }),
            &bob.browser,
            who,
        )
    });
    same(&|who| {
        let body = |who: &str| json!({ "screenName": who, "anonymous": false });
        post("warn", body, &bob.browser, who)
    });
    same(&|who| {
        let path = format!("/api/info?screenName={}", who.replace(' ', "+"));
        let answer = bob.browser.get(&path);
        (answer.status, answer.text)
    });
    bob.post("typing", &json!({ "to": "Amy", "state": "typing" }));

    amy.post("block", &json!({ "screenName": "Bob", "blocked": false }));
    assert_eq!(at_bob.expect("presence")["status"], "online");
    amy.post("privacy", &json!({ "mode": "buddies" }));
    assert_eq!(at_bob.expect("presence")["status"], "offline");
    let mut at_amy = amy.browser.stream(None);
    let hello = at_amy.expect("hello");
    assert_eq!(hello["me"]["privacy"], "buddies");
    assert_eq!(at_amy.expect("im")["text"], "hi");
}

#[test]
fn eleven_messages_at_once_are_too_many() {
    let srv = Server::start();
    let (amy, bob) = (srv.person("Amy"), srv.person("Bob"));
    let send = || {
        amy.browser
            .post("im", &json!({ "to": "Bob", "text": "spam" }))
    };
    let refused = (0..100).map(|_| send()).find(|answer| answer.status != 200);
    refused.unwrap().is(429, "rate_limited");
    // Typing notices over their limit vanish without an error.
    let refused = (0..50).find_map(|_| {
        for _ in 0..70 {
            bob.post("typing", &json!({ "to": "Amy", "state": "typing" }));
        }
        let answer = bob.browser.post("away", &json!({ "message": null }));
        (answer.status != 200).then_some(answer)
    });
    refused.unwrap().is(429, "rate_limited");
}
