use super::*;
use crate::account::ListError;

#[test]
fn a_list_change_sends_the_new_roster() {
    let mut world = World::new();
    world.on("Bob", &[]);
    world.on("Ann", &[]);
    world.edit("Ann", &add("bob"));
    assert_eq!(world.read("Ann"), ["roster [Bob Online] blocked []"]);
    world.away("Bob", Some("lunch"));
    assert_eq!(world.read("Ann"), ["presence Bob Away 'lunch'"]);
    let group = GroupName::parse("Band").unwrap();
    world.edit(
        "Ann",
        &Edit::AddGroup {
            group: group.clone(),
        },
    );
    world.edit(
        "Ann",
        &Edit::MoveBuddy {
            name: name("bob"),
            group,
        },
    );
    assert_eq!(world.read("Ann"), ["roster [Bob Away 'lunch'] blocked []"]);
    world.edit("Ann", &Edit::RemoveBuddy { name: name("bob") });
    assert_eq!(world.read("Ann"), ["roster [] blocked []"]);
    // Off the list, no longer watched.
    world.away("Bob", None);
    assert_eq!(world.read("Ann"), [""; 0]);
    assert!(world.hub.watchers.is_empty());
}

/// Queued as they are, the lists of fifty people took half a gigabyte.
#[test]
fn only_the_last_of_many_changes_is_sent() {
    let mut world = World::new();
    world.on("Bob", &[]);
    world.on("Ann", &[]);
    world.edit("Ann", &add("Cat"));
    world.away("Ann", Some("brb"));
    world.im("Bob", "Ann", "hi").unwrap();
    world.edit("Ann", &add("Bob"));
    world.away("Bob", Some("lunch"));
    world.away("Ann", None);
    assert_eq!(
        world.read("Ann"),
        [
            "im Bob: hi",
            // As it is now, not as it was then.
            "roster [Cat Offline, Bob Away 'lunch'] blocked []",
            "presence Bob Away 'lunch'",
            "self 0% [] None",
        ]
    );

    // A client that lost them gets them again, and the current ones.
    let (token, stream, written) = {
        let ann = &world.clients["Ann"];
        (ann.token, ann.stream, ann.written)
    };
    world.away("Bob", None);
    world.hub.detach(stream, written, world.now);
    world.edit("Ann", &Edit::RemoveBuddy { name: name("Cat") });
    world.attach("Ann", token, Resume::After(written - 3));
    assert_eq!(
        world.read("Ann"),
        [
            "presence Bob Away 'lunch'",
            "self 0% [] None",
            "presence Bob Online",
            "roster [Bob Online] blocked []",
        ]
    );

    // Nobody looks at the lists of a session that is over.
    world.edit("Ann", &add("Dan"));
    world.im("Bob", "Ann", "bye").unwrap();
    world.edit("Ann", &add("Eve"));
    world.sign_off("Ann");
    assert_eq!(world.read("Ann"), ["im Bob: bye", "bye SignedOff"]);
}

#[test]
fn an_edit_without_effect_says_nothing() {
    let mut world = World::new();
    world.on("Ann", &[]);
    world.edit("Ann", &block("Bob"));
    world.quiet();
    world.edit("Ann", &block("bob"));
    world.edit("Ann", &unblock("Cat"));
    world.edit("Ann", &Edit::SetPrivacy(Privacy::Everyone));
    world.edit("Ann", &Edit::SetProfile(Profile::default()));
    assert_eq!(world.read("Ann"), [""; 0]);
}

#[test]
fn preparing_changes_nothing_and_returns_what_to_store() {
    let mut world = World::new();
    world.on("Ann", &[]);
    let ann = world.token("Ann");
    let account = world.hub.prepare(&ann, &add("Bob"), NOON).unwrap();
    assert!(account.lists(&key("Bob")));
    assert!(!world.hub.account(&ann).unwrap().lists(&key("Bob")));
    world.hub.apply(&ann, &add("Bob")).unwrap();
    assert_eq!(*world.hub.account(&ann).unwrap(), account);
    let error = Error::List(ListError::AlreadyListed(name("bob")));
    assert_eq!(
        world.hub.prepare(&ann, &add("bob"), NOON),
        Err(error.clone())
    );
    assert_eq!(world.hub.apply(&ann, &add("bob")), Err(error));
}

#[test]
fn a_block_hides_both_at_once() {
    let mut world = World::new();
    world.on("Ann", &["Bob"]);
    world.on("Bob", &["Ann"]);
    world.quiet();
    world.edit("Ann", &block("bob"));
    assert_eq!(
        world.read("Ann"),
        [r#"roster [Bob Offline] blocked ["bob"]"#]
    );
    assert_eq!(world.read("Bob"), ["presence Ann Offline"]);
    // Neither hears of the other any more.
    world.away("Ann", Some("a"));
    world.away("Bob", Some("b"));
    assert_eq!(world.read("Ann"), ["self 0% [a] None"]);
    assert_eq!(world.read("Bob"), ["self 0% [b] None"]);
    world.edit("Ann", &unblock("bob"));
    assert_eq!(world.read("Ann"), ["roster [Bob Away 'b'] blocked []"]);
    assert_eq!(world.read("Bob"), ["presence Ann Away 'a'"]);
}

#[test]
fn privacy_hides_both_ways_and_follows_the_buddy_list() {
    let mut world = World::new();
    world.on("Ann", &["Bob"]);
    world.on("Bob", &["Ann"]);
    world.on("Cat", &["Ann"]);
    world.quiet();
    world.edit("Ann", &Edit::SetPrivacy(Privacy::Buddies));
    assert_eq!(world.read("Ann"), ["self 0% [] None"]);
    assert_eq!(world.read("Bob"), [""; 0]);
    assert_eq!(world.read("Cat"), ["presence Ann Offline"]);
    assert!(world.im("Cat", "Ann", "hi").is_err());
    // Adding someone permits them, removing them takes it back.
    world.edit("Ann", &add("Cat"));
    assert_eq!(
        world.read("Ann"),
        ["roster [Bob Online, Cat Online] blocked []"]
    );
    assert_eq!(world.read("Cat"), ["presence Ann Online"]);
    world.edit("Ann", &Edit::RemoveBuddy { name: name("Bob") });
    assert_eq!(world.read("Bob"), ["presence Ann Offline"]);
    world.edit("Ann", &Edit::SetPrivacy(Privacy::Everyone));
    assert_eq!(world.read("Bob"), ["presence Ann Online"]);
}

#[test]
fn ones_own_privacy_changes_the_view_of_the_bot() {
    let mut world = World::with_bot();
    let mut account = Account::new(name("Ann"), Some(&name("smartercrab")), 0);
    let token = world.sign_on(account.clone()).unwrap();
    world.attach("Ann", token, Resume::Fresh);
    assert_eq!(world.read("Ann"), ["hello [SmarterCrab Online]"]);
    world.edit("Ann", &block("SmarterCrab"));
    let blocked = r#"roster [smartercrab Offline] blocked ["SmarterCrab"]"#;
    assert_eq!(world.read("Ann"), [blocked]);
    // "Buddies only" is about the bot, too.
    let remove = Edit::RemoveBuddy {
        name: name("SmarterCrab"),
    };
    account.apply(&remove).unwrap();
    account.apply(&Edit::SetPrivacy(Privacy::Buddies)).unwrap();
    let token = world.sign_on(account).unwrap();
    world.attach("Ann", token, Resume::Fresh);
    assert!(world.im("Ann", "SmarterCrab", "hi").is_err());
}

#[test]
fn a_profile_change_is_ones_own_business() {
    let mut world = World::new();
    world.on("Ann", &["Bob"]);
    world.on("Bob", &[]);
    world.quiet();
    world.edit("Bob", &Edit::SetProfile(Profile::parse("new").unwrap()));
    assert_eq!(world.read("Bob"), ["self 0% [] None"]);
    assert_eq!(world.read("Ann"), [""; 0]);
}
