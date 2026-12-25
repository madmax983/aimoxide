//! Event streams: resuming, replacing, and many of them.

use std::time::{Duration, Instant};

use serde_json::json;

use crate::server::{Options, Server};

#[test]
fn the_head_is_that_of_an_event_stream() {
    let srv = Server::start();
    let amy = srv.person("Amy");
    let mut stream = amy.browser.stream(None);
    let head = stream.head.to_ascii_lowercase();
    assert!(head.starts_with("http/1.1 200 ok\r\n"), "{head}");
    for line in [
        "content-type: text/event-stream\r\n",
        "cache-control: no-store\r\n",
        "x-accel-buffering: no\r\n",
        "connection: close\r\n",
        "x-content-type-options: nosniff\r\n",
    ] {
        assert!(head.contains(line), "{head}");
    }
    assert!(!head.contains("content-length") && !head.contains("transfer-encoding"));
    assert_eq!(stream.line().unwrap(), "retry: 2000");
    stream.expect("hello");

    // HEAD shows the head and leaves the stream alone.
    let answer = amy.browser.request("HEAD", "/api/stream", "", "");
    assert_eq!((answer.status, answer.text.as_str()), (200, ""));
    assert_eq!(answer.header("content-type"), Some("text/event-stream"));
    let nobody = srv.browser().request("HEAD", "/api/stream", "", "");
    assert_eq!((nobody.status, nobody.text.as_str()), (401, ""));
    amy.post("im", &json!({ "to": "Amy", "text": "note" }));
    assert_eq!(stream.expect("im")["text"], "note");

    // HTTP/1.0 is fine, as the end of the stream is the end of the connection.
    let cookie = amy.browser.cookie.borrow().clone().unwrap();
    let request = format!("GET /api/stream HTTP/1.0\r\nCookie: {cookie}\r\n\r\n");
    let mut old = std::io::BufReader::new(amy.browser.connect(&request));
    let mut line = String::new();
    std::io::BufRead::read_line(&mut old, &mut line).unwrap();
    assert_eq!(line, "HTTP/1.0 200 OK\r\n");
    stream.expect_bye("replaced");
    // HTTP/0.9 has no headers, so nobody is signed on there.
    let older = amy.browser.raw("GET /api/stream\r\n\r\n");
    assert!(older.text.is_empty(), "{}", older.text);
}

#[test]
fn a_reload_loses_nothing() {
    let srv = Server::start();
    let (amy, bob) = (srv.person("Amy"), srv.person("Bob"));
    let mut stream = amy.stream();
    bob.im(&amy, "one");
    assert_eq!(stream.expect("im")["text"], "one");
    let last = stream.last;
    let id = stream.id();
    drop(stream);
    bob.im(&amy, "two");
    bob.im(&amy, "three");

    // The connection broke: everything after the last event seen.
    let mut stream = amy.browser.stream(Some(&id));
    assert_eq!(stream.expect("im")["text"], "two");
    assert_eq!(stream.expect("im")["text"], "three");
    assert_eq!(stream.last, last + 2);
    drop(stream);
    std::thread::sleep(Duration::from_millis(100));
    bob.im(&amy, "four");

    // The page was loaded again: a snapshot, and what it had not seen.
    let mut stream = amy.browser.stream(None);
    assert_eq!(stream.expect("hello")["missed"], false);
    assert_eq!(stream.expect("im")["text"], "four");
    bob.im(&amy, "five");
    assert_eq!(stream.expect("im")["text"], "five");

    // Resuming with nothing missed is silent until something happens.
    let mut again = amy.browser.stream(Some(&stream.id()));
    stream.expect_bye("replaced");
    bob.im(&amy, "six");
    assert_eq!(again.expect("im")["text"], "six");
    // Resume points from nowhere get a snapshot.
    let mark = again.id().split('-').next().unwrap().to_owned();
    for nowhere in [format!("{mark}-9999"), "1-1".into(), "1".into(), "x".into()] {
        amy.browser.stream(Some(&nowhere)).expect("hello");
    }
}

#[test]
fn a_resume_point_belongs_to_its_session() {
    let srv = Server::start();
    let (amy, bob) = (srv.person("Amy"), srv.person("Bob"));
    let mut stream = amy.stream();
    bob.im(&amy, "old");
    stream.expect("im");
    let old = stream.id();

    // The same numbers exist in the next session, but mean something else.
    amy.browser.sign_on("Amy");
    let mut stream = amy.stream();
    bob.im(&amy, "new one");
    bob.im(&amy, "new two");
    stream.expect("im");
    stream.expect("im");
    drop(stream);
    amy.browser.stream(Some(&old)).expect("hello");
}

/// What the server wrote may never have arrived, and a page that was loaded
/// again, or that opens a new `EventSource`, has no `Last-Event-ID` to say so.
#[test]
fn a_page_that_says_where_it_was_misses_nothing() {
    let srv = Server::start();
    let (amy, bob) = (srv.person("Amy"), srv.person("Bob"));
    let mut stream = amy.stream();
    bob.im(&amy, "one");
    stream.expect("im");
    let seen = stream.id();
    bob.im(&amy, "two");
    // Written, but suppose that the network swallowed it.
    stream.expect("im");
    drop(stream);

    let mut stream = amy.browser.stream_since(&seen);
    stream.expect("hello");
    assert_eq!(stream.expect("im")["text"], "two");
    let last = stream.id();
    drop(stream);

    // The browser reconnects to the same address by itself: what it says then
    // is newer.
    let path = format!("/api/stream?after={seen}");
    let mut stream = amy.browser.stream_at(&path, Some(&last));
    bob.im(&amy, "three");
    assert_eq!(stream.next().unwrap().data["text"], "three");

    // Nonsense is no resume point.
    for after in ["", "1", "x-y", "1-1"] {
        amy.browser.stream_since(after).expect("hello");
    }
}

#[test]
fn files_are_revalidated_after_a_deploy() {
    let srv = Server::start();
    let bob = srv.browser();
    for path in ["/", "/nowhere.js"] {
        let answer = bob.get(path);
        assert_eq!(answer.header("cache-control"), Some("no-cache"), "{path}");
    }
}

#[test]
fn signing_on_again_ends_the_older_session() {
    let srv = Server::start();
    let amy = srv.person("Amy");
    let mut home = amy.stream();
    let work = srv.browser();
    work.sign_on("AMY").ok();
    home.expect_bye("signed_on_elsewhere");
    amy.browser.get("/api/stream").is(401, "not_signed_on");
    assert_eq!(work.stream(None).expect("hello")["me"]["screenName"], "Amy");

    // Someone else at the same browser.
    let mut at_work = work.stream(None);
    let window = work.clone_window();
    work.register("Bob").ok();
    work.sign_on("Bob").ok();
    at_work.expect_bye("signed_off");
    window.get("/api/stream").is(401, "not_signed_on");
    assert_eq!(srv.tcl("aim online").unwrap(), "Bob");
}

#[test]
fn many_streams_need_few_threads_and_no_socket_slots() {
    let srv = Server::with(&Options {
        driver: "ns_param maxsock 10",
        ..Options::default()
    });
    // Connected at once: a slow machine may need longer for all of them than
    // someone without a stream may take.
    let (people, mut streams): (Vec<_>, Vec<_>) = (0..30)
        .map(|n| {
            let person = srv.person(&format!("Fan {n}"));
            let stream = person.stream();
            (person, stream)
        })
        .unzip();
    // All of them work, and so does everything else.
    for (n, person) in people.iter().enumerate() {
        person.im(&people[(n + 1) % people.len()], &format!("from {n}"));
    }
    for (n, stream) in streams.iter_mut().enumerate() {
        let from = (n + people.len() - 1) % people.len();
        assert_eq!(stream.expect("im")["text"], format!("from {from}"));
    }
    assert_eq!(srv.browser().get("/api/session").ok()["online"], 30);
}

#[test]
fn whoever_loses_the_connection_goes_offline_after_the_grace_period() {
    let srv = Server::with_module("ns_param grace 2");
    let (amy, bob) = (srv.person("Amy"), srv.person("Bob"));
    let mut at_amy = amy.stream();
    amy.add("Bob");
    at_amy.expect("roster");
    let at_bob = bob.stream();
    // A quick reload is not a departure.
    drop(at_bob);
    std::thread::sleep(Duration::from_millis(300));
    let at_bob = bob.stream();
    std::thread::sleep(Duration::from_millis(2_500));
    bob.im(&amy, "still here");
    assert_eq!(at_amy.expect("im")["text"], "still here");

    let left = Instant::now();
    drop(at_bob);
    assert_eq!(at_amy.expect("presence")["status"], "offline");
    let took = left.elapsed();
    assert!(took >= Duration::from_millis(1_900), "{took:?}");
    assert!(took < Duration::from_secs(8), "{took:?}");
    assert_eq!(bob.browser.get("/api/session").ok()["signedOn"], false);
    assert!(srv.log().contains("nsaim: Bob is gone"));
}

#[test]
fn a_restart_says_goodbye_and_keeps_the_accounts() {
    let mut srv = Server::start();
    let amy = srv.person("Amy");
    amy.add("Bob");
    amy.post("block", &json!({ "screenName": "Moe", "blocked": true }));
    amy.post("profile", &json!({ "profile": "me" }));
    let mut streams = [amy.stream(), srv.person("Bob").stream()];
    let began = Instant::now();
    srv.stop();
    assert!(began.elapsed() < Duration::from_secs(5));
    for stream in &mut streams {
        stream.expect_bye("server_shutdown");
    }

    let srv = Server::start_in(srv.home(), &Options::default()).unwrap();
    let browser = srv.browser();
    browser.sign_on("amy").ok();
    let hello = browser.stream(None).expect("hello");
    assert_eq!(hello["me"]["profile"], "me");
    assert_eq!(hello["blocked"], json!(["Moe"]));
    assert_eq!(hello["groups"][0]["buddies"][1]["screenName"], "Bob");
}
