use super::*;

/// Ann, watched by nobody, with a stream that has read its `hello`.
fn ann() -> World {
    let mut world = World::new();
    world.on("Ann", &[]);
    world
}

fn ids(events: &[Numbered]) -> Vec<u64> {
    events.iter().map(|event| event.id).collect()
}

fn lines(events: &[Numbered]) -> Vec<String> {
    events.iter().map(|event| line(&event.event)).collect()
}

fn notice(world: &mut World, message: &str) {
    assert_eq!(world.hub.broadcast(text(message)), world.hub.stats().online);
}

#[test]
fn hello_is_a_full_snapshot() {
    let motd = Some("Welcome!".into());
    let mut world = World::with(Config {
        motd,
        ..Config::default()
    });
    world.on("Bob", &[]);
    let mut account = account("Ann", &["bob", "Cat"]);
    account.apply(&block("Bad Guy")).unwrap();
    let token = world.sign_on(account).unwrap();
    let attached = world.hub.attach(&token, Resume::Fresh, NOON + 3).unwrap();
    assert_eq!(ids(&attached.events), [0]);
    let Event::Hello(hello) = &*attached.events[0].event else {
        panic!("{attached:?}")
    };
    assert_eq!(hello.me.screen_name, name("Ann"));
    assert_eq!(hello.me.signed_on_at, NOON);
    assert_eq!(hello.blocked, [name("Bad Guy")]);
    assert_eq!(hello.server_time, NOON + 3);
    assert_eq!(hello.motd.as_deref(), Some("Welcome!"));
    assert!(!hello.missed);
    let groups: Vec<_> = hello
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(groups, ["Buddies", "Family", "Co-Workers"]);
    assert_eq!(
        line(&attached.events[0].event),
        "hello [Bob Online, Cat Offline]"
    );
}

#[test]
fn events_are_numbered_from_one_and_wake_the_stream() {
    let mut world = ann();
    let client = &world.clients["Ann"];
    let (stream, written) = (client.stream, client.written);
    assert_eq!(world.hub.take_wakes(), []);
    notice(&mut world, "one");
    notice(&mut world, "two");
    assert_eq!(world.hub.take_wakes(), [stream]);
    assert_eq!(world.hub.take_wakes(), []);
    let batch = world.hub.poll(stream, written, NOON);
    assert!(batch.open);
    assert_eq!(ids(&batch.events), [1, 2]);
    // Until they are reported written they are not sent.
    assert_eq!(ids(&world.hub.poll(stream, 1, NOON).events), [2]);
    let batch = world.hub.poll(stream, 2, NOON);
    assert!(batch.open && batch.events.is_empty());
}

#[test]
fn a_reload_gets_a_hello_and_everything_not_yet_written() {
    let mut world = ann();
    let token = world.token("Ann");
    let stream = world.clients["Ann"].stream;
    for message in ["one", "two", "three"] {
        notice(&mut world, message);
    }
    assert_eq!(ids(&world.hub.poll(stream, 0, NOON).events), [1, 2, 3]);
    // The socket died after the first of them.
    world.hub.detach(stream, 1, NOON);
    notice(&mut world, "four");
    assert_eq!(world.hub.take_wakes(), [stream], "from before the detach");
    let attached = world.hub.attach(&token, Resume::Fresh, NOON).unwrap();
    assert_eq!(ids(&attached.events), [1, 2, 3, 4]);
    assert_eq!(
        lines(&attached.events),
        ["hello []", "notice two", "notice three", "notice four"]
    );
    // This one died before it wrote anything.
    world.hub.detach(attached.stream, 0, NOON);
    let again = world.hub.attach(&token, Resume::Fresh, NOON).unwrap();
    assert_eq!(again.events, attached.events);
    // This one wrote it all.
    world.hub.detach(again.stream, 4, NOON);
    let last = world.hub.attach(&token, Resume::Fresh, NOON).unwrap();
    assert_eq!(lines(&last.events), ["hello []"]);
    assert_eq!(ids(&last.events), [4]);
}

#[test]
fn a_reconnect_continues_without_a_hello() {
    let mut world = ann();
    let token = world.token("Ann");
    let stream = world.clients["Ann"].stream;
    for message in ["one", "two", "three"] {
        notice(&mut world, message);
    }
    assert_eq!(world.hub.poll(stream, 0, NOON).events.len(), 3);
    world.hub.detach(stream, 3, NOON);
    // Written is not received: the client's word counts.
    let attached = world.hub.attach(&token, Resume::After(1), NOON).unwrap();
    assert_eq!(lines(&attached.events), ["notice two", "notice three"]);
    world.hub.detach(attached.stream, 0, NOON);
    let fresh = world.hub.attach(&token, Resume::Fresh, NOON).unwrap();
    assert_eq!(
        lines(&fresh.events),
        ["hello []", "notice two", "notice three"]
    );
    // Everything received, reported by the client before by the stream.
    let attached = world.hub.attach(&token, Resume::After(3), NOON).unwrap();
    assert_eq!(attached.events, []);
}

#[test]
fn a_page_loaded_again_gets_a_hello_and_what_it_missed() {
    let mut world = ann();
    let token = world.token("Ann");
    let stream = world.clients["Ann"].stream;
    for message in ["one", "two", "three"] {
        notice(&mut world, message);
    }
    assert_eq!(world.hub.poll(stream, 0, NOON).events.len(), 3);
    // All of it was written, but the network swallowed the last two.
    world.hub.detach(stream, 3, NOON);
    let attached = world.hub.attach(&token, Resume::Since(1), NOON).unwrap();
    assert_eq!(
        lines(&attached.events),
        ["hello []", "notice two", "notice three"]
    );
    assert_eq!(ids(&attached.events), [1, 2, 3]);
    // A number that was never given out means nothing.
    let attached = world.hub.attach(&token, Resume::Since(9), NOON).unwrap();
    assert_eq!(ids(&attached.events), [1, 2, 3]);
}

#[test]
fn a_resume_point_from_another_session_gets_a_hello() {
    let mut world = ann();
    let token = world.sign_on(account("Ann", &[])).unwrap();
    // Nothing was ever given to this session's client, not even a hello.
    let attached = world.hub.attach(&token, Resume::After(0), NOON).unwrap();
    assert_eq!(lines(&attached.events), ["hello []"]);
    notice(&mut world, "one");
    let attached = world.hub.attach(&token, Resume::After(7), NOON).unwrap();
    assert_eq!(lines(&attached.events), ["hello []", "notice one"]);
    assert_eq!(ids(&attached.events), [0, 1]);
    let attached = world
        .hub
        .attach(&token, Resume::After(u64::MAX), NOON)
        .unwrap();
    assert_eq!(attached.events.len(), 2);
}

#[test]
fn a_hello_says_when_events_were_lost() {
    let mut world = World::with(Config {
        outbox: 3,
        ..Config::default()
    });
    world.on("Ann", &[]);
    let token = world.token("Ann");
    let stream = world.clients["Ann"].stream;
    world.hub.detach(stream, 0, NOON);
    for message in ["one", "two", "three", "four", "five"] {
        notice(&mut world, message);
    }
    let expected = [
        "hello missed []",
        "notice three",
        "notice four",
        "notice five",
    ];
    // It keeps saying so until a hello has arrived.
    for resume in [Resume::Fresh, Resume::After(0), Resume::Since(0)] {
        let attached = world.hub.attach(&token, resume, NOON).unwrap();
        assert_eq!(lines(&attached.events), expected);
        assert_eq!(ids(&attached.events), [2, 3, 4, 5]);
        world.hub.detach(attached.stream, 0, NOON);
    }
    let attached = world.hub.attach(&token, Resume::Fresh, NOON).unwrap();
    world.hub.detach(attached.stream, 2, NOON);
    let attached = world.hub.attach(&token, Resume::Fresh, NOON).unwrap();
    assert_eq!(lines(&attached.events)[0], "hello []");
}

#[test]
fn a_stream_that_falls_behind_gets_a_new_hello() {
    let mut world = World::with(Config {
        outbox: 2,
        ..Config::default()
    });
    world.on("Ann", &[]);
    for message in ["one", "two", "three"] {
        notice(&mut world, message);
    }
    assert_eq!(
        world.read("Ann"),
        ["hello missed []", "notice two", "notice three"]
    );
    notice(&mut world, "four");
    assert_eq!(world.read("Ann"), ["notice four"]);
}

#[test]
fn a_newer_stream_replaces_the_older() {
    let mut world = ann();
    let token = world.token("Ann");
    let older = world.clients["Ann"].stream;
    notice(&mut world, "one");
    let _ = world.hub.take_wakes();
    let newer = world.hub.attach(&token, Resume::Fresh, NOON).unwrap();
    assert_eq!(world.hub.take_wakes(), [older]);
    assert_eq!(lines(&newer.events), ["hello []", "notice one"]);
    // The older one is told, and leaves the event to the newer.
    let batch = world.hub.poll(older, 0, NOON);
    assert!(!batch.open);
    assert_eq!(lines(&batch.events), ["bye Replaced"]);
    assert_eq!(ids(&batch.events), [0]);
    // Its late death does not detach the newer one.
    world.hub.detach(older, 0, NOON);
    assert_eq!(world.wait(60_000), []);
    notice(&mut world, "two");
    assert_eq!(world.hub.take_wakes(), [newer.stream]);
    let batch = world.hub.poll(older, 0, NOON);
    assert!(!batch.open && batch.events.is_empty());
}

#[test]
fn an_ended_session_delivers_what_was_left_and_then_the_bye() {
    let mut world = ann();
    let Client { stream, token, .. } = world.clients["Ann"];
    for message in ["one", "two"] {
        notice(&mut world, message);
    }
    assert_eq!(world.hub.poll(stream, 0, NOON).events.len(), 2);
    notice(&mut world, "three");
    let _ = world.hub.take_wakes();
    world.sign_off("Ann");
    assert_eq!(world.hub.take_wakes(), [stream]);
    assert_eq!(
        world.hub.attach(&token, Resume::Fresh, NOON).map(drop),
        Err(Error::NotSignedOn)
    );
    let batch = world.hub.poll(stream, 2, NOON);
    assert!(!batch.open);
    assert_eq!(lines(&batch.events), ["notice three", "bye SignedOff"]);
    assert_eq!(ids(&batch.events), [3, 4]);
    let batch = world.hub.poll(stream, 4, NOON);
    assert!(!batch.open && batch.events.is_empty());
}

#[test]
fn a_goodbye_nobody_fetches_is_forgotten() {
    let mut world = ann();
    world.on("Bob", &[]);
    world.sign_off("Ann");
    world.sign_off("Bob");
    assert_eq!(world.hub.closing.len(), 2);
    let ann = &world.clients["Ann"];
    world.hub.detach(ann.stream, ann.written, NOON);
    assert_eq!(world.hub.closing.len(), 1);
    world.wait(19_999);
    assert_eq!(world.hub.closing.len(), 1);
    world.wait(1);
    assert!(world.hub.closing.is_empty());
    assert_eq!(world.read("Bob"), [""; 0]);
}

#[test]
fn a_detached_session_has_no_stream_to_wake() {
    let mut world = ann();
    world.hub.detach(world.clients["Ann"].stream, 0, NOON);
    notice(&mut world, "one");
    assert_eq!(world.hub.take_wakes(), []);
}

#[test]
fn a_stream_cannot_claim_events_it_was_not_given() {
    let mut world = ann();
    let Client { stream, token, .. } = world.clients["Ann"];
    notice(&mut world, "one");
    world.hub.detach(stream, 99, NOON);
    let attached = world.hub.attach(&token, Resume::Fresh, NOON).unwrap();
    assert_eq!(lines(&attached.events), ["hello []", "notice one"]);
}
