use super::*;
use crate::event::Status;

#[test]
fn watchers_see_every_change_once() {
    let mut world = World::new();
    world.on("Ann", &["Bob"]);
    world.on("Cat", &[]);
    world.on("Bob", &[]);
    world.quiet();
    world.away("Bob", Some("lunch"));
    world.away("Bob", Some("lunch"));
    assert_eq!(world.read("Ann"), ["presence Bob Away 'lunch'"]);
    assert_eq!(world.read("Bob"), ["self 0% [lunch] None"]);
    let bob = world.token("Bob");
    world.now += 60_000;
    world.hub.idle(&bob, Some(10), world.now).unwrap();
    world.hub.idle(&bob, Some(3), world.now).unwrap();
    assert_eq!(world.read("Ann"), ["presence Bob Away 'lunch' idle 50000"]);
    assert_eq!(world.read("Bob"), ["self 0% [lunch] Some(50000)"]);
    world.away("Bob", None);
    world.hub.idle(&bob, None, world.now).unwrap();
    world.hub.idle(&bob, None, world.now).unwrap();
    assert_eq!(
        world.read("Ann"),
        ["presence Bob Online idle 50000", "presence Bob Online"]
    );
    // Bob is not on Cat's list.
    assert_eq!(world.read("Cat"), [""; 0]);
}

#[test]
fn nobody_is_idle_for_longer_than_signed_on() {
    let mut world = World::new();
    world.on("Bob", &[]);
    let bob = world.token("Bob");
    world.hub.idle(&bob, Some(u64::MAX), NOON + 5).unwrap();
    assert_eq!(world.read("Bob"), ["self 0% [] Some(0)"]);
}

#[test]
fn a_buddy_has_the_typed_name_until_they_are_seen() {
    let mut world = World::new();
    world.on("Ann", &["sk8erboi"]);
    world.on("Sk8er Boi", &[]);
    assert_eq!(world.read("Ann"), ["presence Sk8er Boi Online"]);
    // Invisible looks like offline, down to the spelling.
    world.edit("Sk8er Boi", &block("ANN"));
    assert_eq!(world.read("Ann"), ["presence sk8erboi Offline"]);
    world.edit("Sk8er Boi", &unblock("ann"));
    assert_eq!(world.read("Ann"), ["presence Sk8er Boi Online"]);
    world.sign_off("Sk8er Boi");
    assert_eq!(world.read("Ann"), ["presence sk8erboi Offline"]);
}

#[test]
fn someone_can_be_their_own_buddy() {
    let mut world = World::new();
    let mut account = account("Ann", &["ann"]);
    account.apply(&Edit::SetPrivacy(Privacy::Buddies)).unwrap();
    let token = world.sign_on(account).unwrap();
    world.attach("Ann", token, Resume::Fresh);
    assert_eq!(world.read("Ann"), ["hello [Ann Online]"]);
    world.away("Ann", Some("zzz"));
    assert_eq!(
        world.read("Ann"),
        ["self 0% [zzz] None", "presence Ann Away 'zzz'"]
    );
    let remove = Edit::RemoveBuddy { name: name("ann") };
    world.edit("Ann", &remove);
    assert_eq!(world.read("Ann"), ["roster [] blocked []"]);
    // Privacy is about others.
    assert_eq!(
        world.hub.info(&token, &name("ann"), NOON).unwrap().status,
        Status::Away
    );
}

#[test]
fn info_shows_a_visible_person() {
    let mut world = World::with_bot();
    world.on("Ann", &[]);
    world.on("Bob", &[]);
    world.edit("Bob", &Edit::SetProfile(Profile::parse("a/s/l?").unwrap()));
    world.away("Bob", Some("lunch"));
    let ann = world.token("Ann");
    let info = world.hub.info(&ann, &name("bob"), NOON).unwrap();
    assert_eq!(
        serde_json::to_value(&info).unwrap(),
        serde_json::json!({
            "screenName": "Bob", "profile": "a/s/l?", "status": "away", "awayMessage": "lunch",
            "idleSince": null, "warning": 0, "signedOnAt": NOON, "memberSince": 5,
        })
    );
    assert_eq!(world.hub.whois(&key("bob"), NOON), Some(info));
    assert_eq!(world.hub.whois(&key("Nobody Here"), NOON), None);
    let bot = world.hub.info(&ann, &name("smartercrab"), NOON).unwrap();
    assert_eq!(bot.profile.as_str(), "*click*");
    assert_eq!(
        (bot.status, bot.warning, bot.signed_on_at),
        (Status::Online, 0, NOON)
    );
    assert_eq!(world.hub.whois(&key("SmarterCrab"), NOON), Some(bot));
}

/// Every way to ask about someone who cannot be seen has the same answer.
#[test]
fn invisible_offline_and_unknown_look_the_same() {
    let mut world = World::with_bot();
    world.on("Ann", &[]);
    world.on("Blocker", &[]);
    world.on("Blocked", &[]);
    world.on("Private", &[]);
    world.on("Offline", &[]);
    for who in ["Blocker", "Blocked", "Private", "Offline"] {
        world.im(who, "Ann", "remember me").unwrap();
    }
    world.edit("Blocker", &block("Ann"));
    world.edit("Ann", &block("Blocked"));
    world.edit("Ann", &block("SmarterCrab"));
    world.edit("Private", &Edit::SetPrivacy(Privacy::Buddies));
    world.sign_off("Offline");
    world.quiet();
    let ann = world.token("Ann");
    for (n, who) in [
        "blocker",
        "BLOCKED",
        "Pri Vate",
        "offline",
        "smarterCRAB",
        "Unknown",
    ]
    .iter()
    .enumerate()
    {
        let who = name(who);
        let expected = Error::NotOnline(who.clone());
        assert_eq!(
            expected.to_string(),
            format!("{who} is not currently signed on.")
        );
        let hub = &mut world.hub;
        let im = hub.im(&ann, &who, text("hi"), Style::default(), NOON);
        // Failed messages count like any other: ten, whoever they were for.
        assert_eq!(im.unwrap_err(), expected);
        assert_eq!(hub.info(&ann, &who, NOON).unwrap_err(), expected);
        assert_eq!(hub.warn(&ann, &who, true, NOON).unwrap_err(), expected);
        assert_eq!(hub.typing(&ann, &who, TypingState::Typing, NOON), Ok(()));
        assert!(n < 10);
    }
    assert_eq!(world.hub.take_wakes(), []);
    for who in ["Blocker", "Blocked", "Private", "Ann"] {
        assert_eq!(world.read(who), [""; 0], "{who}");
    }
}

#[test]
fn failed_messages_use_up_the_limit_like_delivered_ones() {
    let mut world = World::new();
    world.on("Ann", &[]);
    world.on("Bob", &[]);
    let ann = world.token("Ann");
    let mut attempts = |to: &str| {
        let send = |_: &u32| {
            let hub = &mut world.hub;
            let sent = hub.im(&ann, &name(to), text("hi"), Style::default(), world.now);
            sent.err() != Some(Error::TooManyIms)
        };
        let count = (0..20).filter(send).count();
        world.now += 10_000;
        count
    };
    assert_eq!(
        (attempts("Bob"), attempts("Unknown"), attempts("Bob")),
        (10, 10, 10)
    );
}
