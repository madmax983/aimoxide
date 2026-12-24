use super::*;
use crate::style::FontSize;

/// Whoever sends two IMs must not learn how many others were sent between.
#[test]
fn ids_do_not_count_messages() {
    let gap = |others: usize| {
        let mut world = World::new();
        world.on("Ann", &[]);
        world.on("Bob", &[]);
        world.on("Cat", &[]);
        let first = world.im("Ann", "bob", "1").unwrap().id;
        for _ in 0..others {
            world.im("Cat", "bob", "x").unwrap();
        }
        world.now += 1_000;
        world.im("Ann", "bob", "2").unwrap().id - first
    };
    assert_eq!(gap(0), gap(5));
}

#[test]
fn an_im_arrives_as_it_was_sent() {
    let mut world = World::new();
    world.on("Ann", &[]);
    world.on("Sk8er Boi", &[]);
    let style = Style {
        bold: true,
        size: FontSize::new(5).unwrap(),
        ..Style::default()
    };
    let token = world.token("Ann");
    let sent = world
        .hub
        .im(
            &token,
            &name("sk8erboi"),
            text("hi\nthere"),
            style,
            NOON + 1,
        )
        .unwrap();
    assert_eq!((sent.from.as_str(), sent.to.as_str()), ("Ann", "Sk8er Boi"));
    assert_eq!((sent.at, sent.for_bot), (NOON + 1, false));
    let client = &world.clients["Sk8er Boi"];
    let batch = world.hub.poll(client.stream, client.written, NOON);
    let Event::Im(im) = &*batch.events[0].event else {
        panic!("{batch:?}")
    };
    assert_eq!((im.id, im.at, im.warning), (sent.id, NOON + 1, 0));
    assert_eq!(
        (im.text.as_str(), im.style, im.auto),
        ("hi\nthere", style, false)
    );
    assert_eq!(world.hub.stats().ims, 1);
}

#[test]
fn message_numbers_stay_unique_over_a_restart() {
    let mut last = 0;
    for start in [NOON, NOON + 1_000] {
        let mut hub = Hub::new(Config::default(), start);
        hub.sign_on(account("Ann", &[]), token(1), start).unwrap();
        for _ in 0..10 {
            let to = name("ann");
            let sent = hub
                .im(&token(1), &to, text("note"), Style::default(), start)
                .unwrap();
            assert!(sent.id > last);
            last = sent.id;
        }
    }
}

#[test]
fn ims_come_ten_at_once_and_then_one_a_second() {
    let mut world = World::new();
    world.on("Ann", &[]);
    world.on("Bob", &[]);
    for _ in 0..10 {
        world.im("Ann", "Bob", "spam").unwrap();
    }
    assert_eq!(world.im("Ann", "Bob", "spam"), Err(Error::TooManyIms));
    // Signing on again does not help.
    world.on("Ann", &[]);
    assert_eq!(world.im("Ann", "Bob", "spam"), Err(Error::TooManyIms));
    world.now += 1_000;
    world.im("Ann", "Bob", "spam").unwrap();
    assert_eq!(world.im("Ann", "Bob", "spam"), Err(Error::TooManyIms));
}

#[test]
fn an_away_message_answers_each_sender_once() {
    let mut world = World::new();
    world.on("Ann", &[]);
    world.on("Bob", &[]);
    world.on("Cat", &[]);
    world.away("Bob", Some("lunch"));
    world.away("Ann", Some("also away"));
    world.quiet();
    world.im("Ann", "Bob", "hi").unwrap();
    world.im("Ann", "Bob", "hello?").unwrap();
    world.im("Cat", "Bob", "hi").unwrap();
    // The answer to Ann does not make Ann's client answer in turn.
    assert_eq!(
        world.read("Bob"),
        ["im Ann: hi", "im Ann: hello?", "im Cat: hi"]
    );
    assert_eq!(world.read("Ann"), ["auto im Bob: lunch"]);
    assert_eq!(world.read("Cat"), ["auto im Bob: lunch"]);
    // A new message is a new away period; the same one is not.
    world.away("Bob", Some("lunch"));
    world.im("Ann", "Bob", "hi").unwrap();
    assert_eq!(world.read("Ann"), [""; 0]);
    world.away("Bob", Some("dinner"));
    world.im("Ann", "Bob", "hi").unwrap();
    assert_eq!(world.read("Ann"), ["auto im Bob: dinner"]);
    world.away("Bob", None);
    world.im("Ann", "Bob", "hi").unwrap();
    assert_eq!(world.read("Ann"), [""; 0]);
    assert_eq!(world.hub.stats().ims, 6, "answers do not count");
}

#[test]
fn a_note_to_oneself_gets_no_answer() {
    let mut world = World::new();
    world.on("Ann", &[]);
    world.away("Ann", Some("out"));
    world.quiet();
    world.im("Ann", "Ann", "buy milk").unwrap();
    world.typing("Ann", "Ann", TypingState::Typing);
    assert_eq!(world.read("Ann"), ["im Ann: buy milk"]);
}

#[test]
fn the_bot_answers_through_the_caller() {
    let mut world = World::with_bot();
    world.on("Ann", &[]);
    assert_eq!(world.hub.bot_name().unwrap().as_str(), "SmarterCrab");
    let sent = world.im("Ann", "smartercrab", "hi").unwrap();
    assert!(sent.for_bot);
    assert_eq!(
        (sent.from.as_str(), sent.to.as_str()),
        ("Ann", "SmarterCrab")
    );
    world.typing("Ann", "SmarterCrab", TypingState::Typing);
    assert_eq!(world.read("Ann"), [""; 0]);
    let ann = key("Ann");
    assert!(world.hub.bot_typing(&ann, TypingState::Typing));
    assert!(world
        .hub
        .bot_reply(&ann, text("*click*"), Style::default(), NOON));
    assert_eq!(
        world.read("Ann"),
        ["SmarterCrab Typing", "im SmarterCrab: *click*"]
    );
}

#[test]
fn the_bot_is_silent_for_those_who_cannot_see_it() {
    let mut world = World::with_bot();
    world.on("Ann", &[]);
    let ann = key("Ann");
    assert!(world.hub.bot_typing(&ann, TypingState::Typing));
    world.edit("Ann", &block("SmarterCrab"));
    assert!(!world.hub.bot_typing(&ann, TypingState::Typing));
    assert!(!world
        .hub
        .bot_reply(&ann, text("hi"), Style::default(), NOON));
    assert_eq!(
        world.read("Ann"),
        [
            "SmarterCrab Typing",
            "SmarterCrab Stopped",
            r#"roster [] blocked ["SmarterCrab"]"#
        ]
    );
    world.sign_off("Ann");
    assert!(!world
        .hub
        .bot_reply(&ann, text("hi"), Style::default(), NOON));
    let mut world = World::new();
    world.on("Ann", &[]);
    assert!(!world
        .hub
        .bot_reply(&ann, text("hi"), Style::default(), NOON));
}

#[test]
fn a_broadcast_reaches_everyone() {
    let mut world = World::new();
    world.on("Ann", &[]);
    world.on("Bob", &[]);
    world.edit("Ann", &block("Bob"));
    world.quiet();
    assert_eq!(world.hub.broadcast(text("Upgrade at noon")), 2);
    assert_eq!(world.hub.take_wakes().len(), 2);
    assert_eq!(world.read("Ann"), ["notice Upgrade at noon"]);
    assert_eq!(world.read("Bob"), ["notice Upgrade at noon"]);
}
