//! The bot.

use std::time::{Duration, Instant};

use serde_json::json;

use crate::client::{Person, Stream};
use crate::server::{Options, Server};

fn ask(person: &Person, text: &str) {
    let sent = person.post("im", &json!({ "to": "smarter crab", "text": text }));
    assert_eq!(sent["to"], "SmarterCrab");
}

/// The bot's next answer, after its typing notice.
#[track_caller]
fn answer(stream: &mut Stream) -> String {
    let typing = |state| json!({ "from": "SmarterCrab", "state": state });
    assert_eq!(stream.expect("typing"), typing("typing"));
    assert_eq!(stream.expect("typing"), typing("stopped"));
    let im = stream.expect("im");
    assert_eq!(
        (&im["from"], &im["auto"]),
        (&json!("SmarterCrab"), &json!(false))
    );
    im["text"].as_str().unwrap().to_owned()
}

#[test]
fn the_bot_answers_like_a_person() {
    let srv = Server::start();
    let amy = srv.person("Amy");
    let mut stream = amy.stream();
    let asked = Instant::now();
    ask(&amy, "hi");
    assert_eq!(answer(&mut stream), "Amy said: hi");
    assert!(asked.elapsed() >= Duration::from_secs(1));

    // Scripts are text to it, and what it says is cut to length.
    let script = "[ns_shutdown] $x {\\";
    ask(&amy, script);
    ask(&amy, "empty");
    ask(&amy, "long");
    ask(&amy, "people");
    assert_eq!(answer(&mut stream), format!("Amy said: {script}"));
    assert_eq!(answer(&mut stream), "x".repeat(2_000));
    assert_eq!(answer(&mut stream), "1 with Amy");

    let info = amy.browser.get("/api/info?screenName=SmarterCrab").ok();
    assert_eq!(info["status"], "online");
    amy.browser
        .post(
            "warn",
            &json!({ "screenName": "SmarterCrab", "anonymous": false }),
        )
        .is(403, "forbidden");
}

/// One crab in a message to it used to end the server.
#[test]
fn an_emoji_is_no_match_for_the_bot() {
    let srv = Server::start();
    let amy = srv.person("Amy");
    let mut stream = amy.stream();
    ask(&amy, "loud \u{1f980}\u{fe0f} hi");
    assert_eq!(answer(&mut stream), "LOUD \u{1f980}\u{fe0f} HI");
}

#[test]
fn a_broken_bot_apologises_and_the_log_stays_discreet() {
    let srv = Server::start();
    let amy = srv.person("Amy");
    let mut stream = amy.stream();
    ask(&amy, "broken");
    assert!(answer(&mut stream).starts_with("Sorry"));
    let log = srv.log();
    assert!(
        log.contains("nsaim: aimbot::reply: script error, aimbot::reply line 6"),
        "{log}"
    );
    assert!(!log.contains("cannot answer"), "{log}");

    let srv = Server::with(&Options {
        bot: "",
        ..Options::default()
    });
    let amy = srv.person("Amy");
    let mut stream = amy.stream();
    ask(&amy, "anyone?");
    assert!(answer(&mut stream).starts_with("Sorry"));
    assert!(srv.log().contains("aimbot::reply: no such procedure"));
}

#[test]
fn the_bot_does_not_talk_to_people_who_block_it() {
    let srv = Server::start();
    let amy = srv.person("Amy");
    let mut stream = amy.stream();
    let block = |blocked: bool| {
        let body = json!({ "screenName": "SmarterCrab", "blocked": blocked });
        amy.post("block", &body);
    };
    ask(&amy, "hi");
    block(true);
    amy.browser
        .post("im", &json!({ "to": "SmarterCrab", "text": "hi" }))
        .is(404, "not_online");
    std::thread::sleep(Duration::from_millis(1_500));
    block(false);
    stream.expect("roster");
    stream.expect("roster");
    ask(&amy, "again");
    assert_eq!(answer(&mut stream), "Amy said: again");
}
