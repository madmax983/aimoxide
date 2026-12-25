use super::*;

const MINUTE: u64 = 60_000;

/// Ann, and Bob who has sent her a message.
fn provoked() -> World {
    let mut world = World::new();
    world.on("Ann", &["Bob"]);
    world.on("Bob", &[]);
    world.im("Bob", "Ann", "ur dumb").unwrap();
    world.quiet();
    world
}

#[test]
fn a_warning_raises_the_level_for_all_to_see() {
    let mut world = provoked();
    assert_eq!(world.warn("Ann", "bob", false), Ok(20));
    assert_eq!(
        world.read("Bob"),
        [r#"warned 20% by Some("Ann")"#, "self 20% [] None"]
    );
    assert_eq!(world.read("Ann"), ["presence Bob Online 20%"]);
    world.im("Bob", "Ann", "hey").unwrap();
    assert_eq!(world.warn("Ann", "bob", true), Ok(30));
    assert_eq!(
        world.read("Bob"),
        ["warned 30% by None", "self 30% [] None"]
    );
    assert_eq!(world.hub.whois(&key("Bob"), NOON).unwrap().warning, 30);
}

#[test]
fn every_warning_needs_a_new_message() {
    let mut world = provoked();
    world.im("Bob", "Ann", "really").unwrap();
    world.warn("Ann", "Bob", true).unwrap();
    let nothing = Err(Error::NothingToWarnAbout(name("Bob")));
    assert_eq!(world.warn("Ann", "bob", true), nothing);
    world.im("Bob", "Ann", "again").unwrap();
    world.warn("Ann", "bob", true).unwrap();
    // Bob has no message from Ann.
    assert_eq!(
        world.warn("Bob", "Ann", true),
        Err(Error::NothingToWarnAbout(name("Ann")))
    );
}

#[test]
fn an_automatic_answer_is_no_reason_for_a_warning() {
    let mut world = World::new();
    world.on("Ann", &[]);
    world.on("Bob", &[]);
    world.away("Bob", Some("lunch"));
    world.im("Ann", "Bob", "hi").unwrap();
    assert_eq!(world.read("Ann"), ["auto im Bob: lunch"]);
    assert_eq!(
        world.warn("Ann", "Bob", false),
        Err(Error::NothingToWarnAbout(name("Bob")))
    );
}

#[test]
fn neither_the_bot_nor_oneself_can_be_warned() {
    let mut world = World::with_bot();
    world.on("Ann", &[]);
    world.im("Ann", "Ann", "note").unwrap();
    assert_eq!(world.warn("Ann", "ann", false), Err(Error::WarnSelf));
    let error = Error::NotWarnable(name("SmarterCrab"));
    assert_eq!(world.warn("Ann", "smartercrab", false), Err(error));
}

#[test]
fn the_level_falls_by_the_minute_and_is_announced() {
    let mut world = provoked();
    world.warn("Ann", "Bob", true).unwrap();
    world.quiet();
    world.wait(MINUTE - 1);
    assert_eq!(world.read("Ann"), [""; 0]);
    world.wait(1);
    assert_eq!(world.read("Ann"), ["presence Bob Online 9%"]);
    assert_eq!(world.read("Bob"), ["self 9% [] None"]);
    world.wait(8 * MINUTE);
    assert_eq!(world.read("Ann"), ["presence Bob Online 1%"]);
    assert_eq!(world.hub.standings.len(), 1);
    world.wait(MINUTE);
    assert_eq!(world.read("Ann"), ["presence Bob Online"]);
    assert!(world.hub.standings.is_empty(), "nothing left to remember");
}

#[test]
fn the_level_survives_signing_off() {
    let mut world = provoked();
    world.warn("Ann", "Bob", false).unwrap();
    world.sign_off("Bob");
    world.quiet();
    world.wait(5 * MINUTE);
    world.on("Bob", &[]);
    assert_eq!(world.read("Ann"), ["presence Bob Online 15%"]);
    // The message he was warned for is used up, too.
    assert_eq!(
        world.warn("Ann", "Bob", false),
        Err(Error::NothingToWarnAbout(name("Bob")))
    );
}

#[test]
fn a_message_can_be_warned_for_after_its_sender_came_back() {
    let mut world = provoked();
    world.sign_off("Bob");
    assert_eq!(
        world.warn("Ann", "Bob", false),
        Err(Error::NotOnline(name("Bob")))
    );
    world.on("Bob", &[]);
    assert_eq!(world.warn("Ann", "Bob", false), Ok(20));
}

#[test]
fn a_level_slows_messages_and_stops_them_at_the_top() {
    let mut world = provoked();
    world.warn("Ann", "Bob", false).unwrap();
    for _ in 1..10 {
        world.im("Bob", "Ann", "spam").unwrap();
    }
    // At 20% a message takes 1.8 seconds.
    world.now += 1_799;
    assert_eq!(world.im("Bob", "Ann", "spam"), Err(Error::TooManyIms));
    world.now += 1;
    world.im("Bob", "Ann", "spam").unwrap();
    for expected in [40, 60, 80, 100] {
        assert_eq!(world.warn("Ann", "Bob", false), Ok(expected));
        world.now += 5_000;
        if expected < 100 {
            world.im("Bob", "Ann", "spam").unwrap();
        }
    }
    let error = world.im("Bob", "Ann", "spam").unwrap_err();
    assert_eq!(error, Error::WarnedOut);
    assert_eq!(error.code(), "rate_limited");
    assert!(error.to_string().contains("100%"));
    // Others can still write to him.
    world.im("Ann", "Bob", "there").unwrap();
    world.now += MINUTE;
    world.im("Bob", "Ann", "sorry").unwrap();
}
