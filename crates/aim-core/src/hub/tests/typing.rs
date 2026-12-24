use super::*;
use TypingState::{Paused, Stopped, Typing};

fn pair() -> World {
    let mut world = World::new();
    world.on("Ann", &["Bob"]);
    world.on("Bob", &["Ann"]);
    world.quiet();
    world
}

#[test]
fn notices_are_passed_on() {
    let mut world = pair();
    for state in [Stopped, Typing, Paused, Stopped, Stopped] {
        world.typing("Ann", "bob", state);
    }
    assert_eq!(
        world.read("Bob"),
        ["Ann Typing", "Ann Paused", "Ann Stopped"]
    );
}

#[test]
fn notices_do_not_push_out_what_waits_for_a_client_that_is_away() {
    let mut world = World::with(Config {
        outbox: 4,
        ..Config::default()
    });
    world.on("Ann", &[]);
    world.on("Bob", &[]);
    world.typing("Ann", "Bob", Typing);
    assert_eq!(world.read("Bob"), ["Ann Typing"]);
    let (token, stream, written) = {
        let bob = &world.clients["Bob"];
        (bob.token, bob.stream, bob.written)
    };
    world.hub.detach(stream, written, world.now);

    world.im("Ann", "Bob", "still there?").unwrap();
    for _ in 0..10 {
        world.typing("Ann", "Bob", Stopped);
        world.typing("Ann", "Bob", Typing);
        world.typing("Ann", "Bob", Paused);
    }
    world.attach("Bob", token, Resume::After(written));
    // The open one is closed, for there is no `hello` that would.
    assert_eq!(world.read("Bob"), ["im Ann: still there?", "Ann Stopped"]);
    world.typing("Ann", "Bob", Typing);
    assert_eq!(world.read("Bob"), ["Ann Typing"]);
}

#[test]
fn notices_over_the_limit_are_dropped_silently() {
    let mut world = pair();
    for _ in 0..100 {
        world.typing("Ann", "Bob", Typing);
    }
    assert_eq!(world.read("Bob").len(), 60);
}

/// Bob sees the same, whether Ann signs off or blocks him.
#[test]
fn an_open_notice_is_closed_when_its_sender_disappears() {
    let expected = ["Ann Typing", "Ann Stopped", "presence Ann Offline"];
    let mut world = pair();
    world.typing("Ann", "Bob", Typing);
    world.sign_off("Ann");
    assert_eq!(world.read("Bob"), expected);

    let mut world = pair();
    world.typing("Ann", "Bob", Typing);
    world.edit("Ann", &block("Bob"));
    assert_eq!(world.read("Bob"), expected);

    let mut world = pair();
    world.typing("Ann", "Bob", Typing);
    world.edit("Ann", &Edit::RemoveBuddy { name: name("Bob") });
    assert_eq!(world.read("Bob"), ["Ann Typing"], "still visible");
    world.edit("Ann", &Edit::SetPrivacy(Privacy::Buddies));
    assert_eq!(world.read("Bob"), expected[1..]);
}

#[test]
fn the_notice_of_someone_blocked_is_closed_too() {
    let mut world = pair();
    world.typing("Bob", "Ann", Typing);
    world.edit("Ann", &block("Bob"));
    let roster = r#"roster [Bob Offline] blocked ["Bob"]"#;
    assert_eq!(world.read("Ann"), ["Bob Typing", "Bob Stopped", roster]);
    assert_eq!(world.read("Bob"), ["presence Ann Offline"]);
    world.typing("Bob", "Ann", Typing);
    assert_eq!(world.read("Ann"), [""; 0]);
}

#[test]
fn closed_notices_are_not_closed_again() {
    let mut world = pair();
    world.typing("Ann", "Bob", Typing);
    world.typing("Ann", "Bob", Stopped);
    world.sign_off("Ann");
    assert_eq!(
        world.read("Bob"),
        ["Ann Typing", "Ann Stopped", "presence Ann Offline"]
    );
}

#[test]
fn a_notice_does_not_outlive_the_recipients_session() {
    let mut world = pair();
    world.typing("Ann", "Bob", Typing);
    world.sign_off("Bob");
    world.on("Bob", &[]);
    world.sign_off("Ann");
    assert_eq!(world.read("Bob"), [""; 0]);
}
