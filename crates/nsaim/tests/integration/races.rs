//! Requests for the same account at the same time.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use serde_json::{json, Value};

use crate::client::PASSWORD;
use crate::server::Server;

#[test]
fn concurrent_edits_leave_one_truth() {
    let srv = Server::start();
    let amy = srv.person("Amy");
    let mut stream = amy.stream();
    thread::scope(|s| {
        for n in 0..4 {
            let window = amy.browser.clone_window();
            s.spawn(move || {
                let buddy = format!("Pal {n}");
                for round in 0..4 {
                    let group = ["Buddies", "Family"][round % 2];
                    let add = json!({ "action": "add", "screenName": buddy, "group": group });
                    window.post("buddies", &add).ok();
                    let block = json!({ "screenName": buddy, "blocked": round % 2 == 1 });
                    window.post("block", &block).ok();
                    if round < 3 {
                        let remove = json!({ "action": "remove", "screenName": buddy });
                        window.post("buddies", &remove).ok();
                    }
                }
            });
        }
    });
    amy.post("im", &json!({ "to": "Amy", "text": "done" }));
    let mut shown = Value::Null;
    loop {
        let event = stream.next().unwrap();
        match event.kind.as_str() {
            "roster" => shown = event.data,
            "im" => break,
            other => panic!("{other}"),
        }
    }
    // What is stored is what a new session starts with.
    amy.browser.sign_on("Amy").ok();
    let hello = amy.browser.stream(None).expect("hello");
    assert_eq!(hello["groups"], shown["groups"]);
    assert_eq!(hello["blocked"], shown["blocked"]);
    assert_eq!(hello["groups"][1]["buddies"].as_array().unwrap().len(), 4);
}

/// Has people sign on as Amy all the time while the administrator bans her.
#[test]
fn no_session_outlives_a_ban() {
    let srv = Server::start();
    srv.browser().register("Amy").ok();
    for _ in 0..3 {
        let over = AtomicBool::new(false);
        thread::scope(|s| {
            for _ in 0..3 {
                s.spawn(|| {
                    while !over.load(Ordering::Relaxed) {
                        let answer = srv.browser().sign_on("Amy");
                        assert!([200, 403].contains(&answer.status), "{}", answer.text);
                    }
                });
            }
            thread::sleep(Duration::from_millis(150));
            srv.tcl("aim ban Amy").unwrap();
            for _ in 0..10 {
                assert_eq!(srv.tcl("aim count").unwrap(), "0");
                thread::sleep(Duration::from_millis(20));
            }
            over.store(true, Ordering::Relaxed);
        });
        srv.tcl("aim unban Amy").unwrap();
    }
}

/// Lets a sign-on and the deletion of the account overlap in different ways.
#[test]
fn no_session_outlives_its_account() {
    let srv = Server::start();
    let mut deleted = 0;
    for round in 0..12 {
        srv.browser().register("Amy");
        let amy = srv.browser();
        amy.sign_on("Amy").ok();
        // Each gets a head start of up to 55 ms in turn.
        let pause = |whether: bool| {
            if whether {
                thread::sleep(Duration::from_millis(round * 5));
            }
        };
        let (delete, sign_on) = thread::scope(|s| {
            let sign_on = s.spawn(|| {
                pause(round % 2 == 1);
                srv.browser().sign_on("Amy").status
            });
            pause(round % 2 == 0);
            let delete = amy.post("delete", &json!({ "password": PASSWORD }));
            (delete.status, sign_on.join().unwrap())
        });
        if delete == 200 {
            // Whether the other one came too early or too late.
            assert_eq!(srv.tcl("aim count").unwrap(), "0");
            srv.browser().sign_on("Amy").is(401, "invalid_credentials");
            deleted += 1;
        } else {
            // The other one took over the session first, so nothing happened.
            assert_eq!((delete, sign_on), (401, 200));
            assert_eq!(srv.tcl("aim count").unwrap(), "1");
        }
    }
    assert!(deleted > 0);
}

#[test]
fn a_name_is_registered_once() {
    let srv = Server::start();
    let won: usize = thread::scope(|s| {
        let tries: Vec<_> = (0..6)
            .map(|_| s.spawn(|| srv.browser().register("Amy").status))
            .collect();
        tries
            .into_iter()
            .map(|t| match t.join().unwrap() {
                200 => 1,
                409 => 0,
                other => panic!("{other}"),
            })
            .sum()
    });
    assert_eq!(won, 1);
}
