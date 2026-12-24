use super::*;
use crate::error::Invalid;

#[test]
fn signing_on_and_off_is_counted_and_seen() {
    let mut world = World::new();
    world.on("Ann", &["bob"]);
    world.on("Bob", &[]);
    assert_eq!(world.read("Ann"), ["presence Bob Online"]);
    assert_eq!(
        world.hub.whoami(&world.token("Bob")).unwrap().as_str(),
        "Bob"
    );
    assert_eq!(world.hub.online(), [name("Ann"), name("Bob")]);
    world.sign_off("Bob");
    assert_eq!(world.read("Ann"), ["presence bob Offline"]);
    assert_eq!(world.read("Bob"), ["bye SignedOff"]);
    let stats = Stats {
        online: 1,
        peak: 2,
        ims: 0,
        sign_ons: 2,
    };
    assert_eq!(world.hub.stats(), stats);
}

#[test]
fn a_second_sign_on_ends_the_first_session_everywhere() {
    let mut world = World::new();
    world.on("Ann", &["Sk8er Boi"]);
    world.on("Sk8er Boi", &[]);
    world.quiet();
    let old = world.token("Sk8er Boi");
    world.away("Sk8er Boi", Some("brb"));
    world.quiet();
    world.now += 1;
    let new = world.sign_on(account("sk8erboi", &[])).unwrap();

    // One change of view for the watcher, no flicker through "offline".
    assert_eq!(world.read("Ann"), ["presence sk8erboi Online"]);
    assert_eq!(world.read("Sk8er Boi"), ["bye SignedOnElsewhere"]);
    assert_eq!(world.hub.stats().online, 2);
    assert!(world.hub.whoami(&new).is_some());

    let hub = &mut world.hub;
    let now = world.now;
    let gone = Err(Error::NotSignedOn);
    let ann = name("Ann");
    assert_eq!(hub.whoami(&old), None);
    assert!(hub.account(&old).is_none());
    assert_eq!(hub.charge(&old, now).map(drop), gone);
    assert_eq!(hub.sign_off(&old, now).map(drop), gone);
    assert_eq!(hub.attach(&old, Resume::Fresh, now).map(drop), gone);
    assert_eq!(
        hub.im(&old, &ann, text("hi"), Style::default(), now)
            .map(drop),
        gone
    );
    assert_eq!(hub.typing(&old, &ann, TypingState::Typing, now), gone);
    assert_eq!(hub.away(&old, None, now), gone);
    assert_eq!(hub.idle(&old, None, now), gone);
    assert_eq!(hub.warn(&old, &ann, false, now).map(drop), gone);
    assert_eq!(hub.prepare(&old, &block("Ann"), now).map(drop), gone);
    assert_eq!(hub.apply(&old, &block("Ann")), gone);
    assert_eq!(hub.info(&old, &ann, now).map(drop), gone);
}

#[test]
fn a_token_never_names_two_sessions() {
    let mut world = World::new();
    world.on("Ann", &[]);
    let token = world.token("Ann");
    world.hub.sign_on(account("Bob", &[]), token, NOON).unwrap();
    assert_eq!(world.read("Ann"), ["bye SignedOff"]);
    assert_eq!(world.hub.online(), [name("Bob")]);
    // The same person with the same token is an ordinary second sign-on.
    world.hub.sign_on(account("Bob", &[]), token, NOON).unwrap();
    assert_eq!(world.hub.whoami(&token), Some(&name("Bob")));
}

#[test]
fn the_service_can_be_full_but_not_for_those_inside() {
    let mut world = World::with(Config {
        max_sessions: 2,
        ..Config::default()
    });
    world.on("Ann", &[]);
    world.on("Bob", &[]);
    assert_eq!(
        world.sign_on(account("Cat", &[])).map(drop),
        Err(Error::Full)
    );
    world.sign_on(account("Bob", &[])).unwrap();
    world.sign_off("Ann");
    world.sign_on(account("Cat", &[])).unwrap();
}

#[test]
fn nobody_signs_on_as_the_bot() {
    let mut world = World::with_bot();
    let error = world.sign_on(account("smarter crab", &[])).map(drop);
    assert_eq!(error, Err(Error::Reserved));
}

#[test]
fn a_session_without_a_stream_ends_after_the_grace_period() {
    let mut world = World::new();
    world.on("Ann", &["bob", "cat"]);
    world.on("Bob", &[]);
    world.sign_on(account("Cat", &[])).unwrap();
    world.quiet();
    assert_eq!(world.wait(19_999), []);
    // Cat never had a stream, Bob loses his.
    let bob = &world.clients["Bob"];
    world.hub.detach(bob.stream, bob.written, world.now);
    assert_eq!(world.wait(1), [name("Cat")]);
    assert_eq!(world.read("Ann"), ["presence cat Offline"]);
    assert_eq!(world.wait(19_998), []);
    assert_eq!(world.wait(1), [name("Bob")]);
    assert_eq!(world.read("Ann"), ["presence bob Offline"]);
    assert_eq!(world.wait(1_000_000), []);
}

#[test]
fn a_kick_shows_its_reason() {
    let mut world = World::new();
    for (who, reason, message) in [
        ("Ann", None, "You have been signed off by an administrator."),
        (
            "Bob",
            Some(" "),
            "You have been signed off by an administrator.",
        ),
        (
            "Cat",
            Some("no spam"),
            "You have been signed off by an administrator: no spam",
        ),
    ] {
        world.on(who, &[]);
        assert!(world.hub.kick(&key(who), reason, NOON));
        let client = &world.clients[who];
        let batch = world.hub.poll(client.stream, client.written, NOON);
        let Event::Bye(bye) = &*batch.events[0].event else {
            panic!("{batch:?}")
        };
        assert_eq!(bye.message, message);
    }
    assert!(!world.hub.kick(&key("Ann"), None, NOON));
}

#[test]
fn a_shutdown_says_goodbye_to_everyone() {
    let mut world = World::new();
    world.on("Ann", &["Bob"]);
    world.on("Bob", &["Ann"]);
    world.quiet();
    world.hub.end_all(NOON);
    assert_eq!(world.hub.take_wakes().len(), 2);
    assert_eq!(world.read("Ann"), ["bye ServerShutdown"]);
    assert_eq!(world.read("Bob"), ["bye ServerShutdown"]);
    assert_eq!(world.hub.stats().online, 0);
    assert!(world.hub.watchers.is_empty());
}

#[test]
fn requests_are_limited_to_five_a_second() {
    let mut world = World::new();
    world.on("Ann", &[]);
    let ann = world.token("Ann");
    for _ in 0..60 {
        assert_eq!(world.hub.charge(&ann, NOON).unwrap().as_str(), "Ann");
    }
    let full = Err(Error::TooManyRequests);
    assert_eq!(world.hub.charge(&ann, NOON + 199).map(drop), full);
    assert_eq!(world.hub.away(&ann, None, NOON), full);
    assert_eq!(world.hub.idle(&ann, None, NOON), full);
    assert_eq!(
        world.hub.warn(&ann, &name("Bob"), false, NOON).map(drop),
        full
    );
    assert_eq!(world.hub.prepare(&ann, &block("Bob"), NOON).map(drop), full);
    world.hub.charge(&ann, NOON + 200).unwrap();
    // What was prepared can always be applied, and signing off always works.
    world.hub.apply(&ann, &block("Bob")).unwrap();
    world.hub.sign_off(&ann, NOON + 200).unwrap();
}

#[test]
fn errors_have_the_codes_of_the_api() {
    let ann = name("Ann");
    for (error, code) in [
        (Error::from(Invalid::NameStart), "bad_request"),
        (crate::ListError::NotListed(ann.clone()).into(), "not_found"),
        (Error::NotSignedOn, "not_signed_on"),
        (Error::NotOnline(ann.clone()), "not_online"),
        (Error::NothingToWarnAbout(ann.clone()), "forbidden"),
        (Error::NotWarnable(ann), "forbidden"),
        (Error::WarnSelf, "forbidden"),
        (Error::Reserved, "forbidden"),
        (Error::TooManyIms, "rate_limited"),
        (Error::WarnedOut, "rate_limited"),
        (Error::TooManyRequests, "rate_limited"),
        (Error::TooManySignOns, "rate_limited"),
        (Error::TooManyRegistrations, "rate_limited"),
        (Error::Full, "unavailable"),
    ] {
        assert_eq!(error.code(), code);
        assert!(error.to_string().ends_with('.'));
    }
}
