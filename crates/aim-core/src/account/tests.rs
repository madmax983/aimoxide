use super::*;

fn name(text: &str) -> ScreenName {
    ScreenName::parse(text).unwrap()
}

fn group(text: &str) -> GroupName {
    GroupName::parse(text).unwrap()
}

fn account() -> Account {
    Account::new(name("Sk8er Boi"), Some(&name("SmarterCrab")), 7)
}

/// The list as `group: buddy buddy`.
fn list(account: &Account) -> Vec<String> {
    let line = |g: &Group| {
        let buddies: Vec<_> = g.buddies.iter().map(ScreenName::as_str).collect();
        format!("{}: {}", g.name, buddies.join(", "))
    };
    account.groups().iter().map(line).collect()
}

fn add(buddy: &str, to: &str) -> Edit {
    Edit::AddBuddy {
        name: name(buddy),
        group: group(to),
    }
}

/// Expects an error with this code, this message and no change.
#[track_caller]
fn refused(account: &mut Account, edit: &Edit, code: &str, message: &str) {
    let before = account.clone();
    let error = account.apply(edit).unwrap_err();
    assert_eq!((error.code(), error.to_string().as_str()), (code, message));
    assert_eq!(*account, before);
}

#[test]
fn a_new_account_has_three_groups_and_the_bot() {
    let account = account();
    assert_eq!(
        list(&account),
        ["Buddies: SmarterCrab", "Family: ", "Co-Workers: "]
    );
    assert_eq!(account.name().as_str(), "Sk8er Boi");
    assert_eq!(account.privacy(), Privacy::Everyone);
    assert_eq!(account.profile().as_str(), "");
    assert_eq!(account.member_since(), 7);
    assert_eq!(account.blocks().count(), 0);
    assert_eq!(Account::new(name("abc"), None, 0).buddies().count(), 0);
}

#[test]
fn adding_keeps_the_spelling_and_creates_the_group() {
    let mut account = account();
    account.apply(&add("Mom 1950", "Family")).unwrap();
    account.apply(&add("xXDaveXx", "Band")).unwrap();
    assert_eq!(
        list(&account),
        [
            "Buddies: SmarterCrab",
            "Family: Mom 1950",
            "Co-Workers: ",
            "Band: xXDaveXx"
        ]
    );
    assert!(account.lists(name("mom1950").key()));
    refused(
        &mut account,
        &add("mom1950", "Elsewhere"),
        "conflict",
        "mom1950 is already on your Buddy List.",
    );
}

#[test]
fn removing_and_moving_go_by_key() {
    let mut account = account();
    account.apply(&add("Mom 1950", "Family")).unwrap();
    let to = |g| Edit::MoveBuddy {
        name: name("MOM1950"),
        group: group(g),
    };
    account.apply(&to("Buddies")).unwrap();
    assert_eq!(
        list(&account),
        ["Buddies: SmarterCrab, Mom 1950", "Family: ", "Co-Workers: "]
    );
    assert!(account.lists(name("mom1950").key()));
    let before = account.clone();
    account.apply(&to("Buddies")).unwrap();
    assert_eq!(account, before);
    refused(
        &mut account,
        &to("Attic"),
        "not_found",
        "You have no group named Attic.",
    );
    let remove = Edit::RemoveBuddy {
        name: name("mom1950"),
    };
    account.apply(&remove).unwrap();
    assert!(!account.lists(name("mom1950").key()));
    assert_eq!(
        list(&account),
        ["Buddies: SmarterCrab", "Family: ", "Co-Workers: "]
    );
    let message = "mom1950 is not on your Buddy List.";
    refused(&mut account, &remove, "not_found", message);
    let message = "MOM1950 is not on your Buddy List.";
    refused(&mut account, &to("Family"), "not_found", message);
}

#[test]
fn groups_can_be_added_renamed_and_removed_when_empty() {
    let mut account = account();
    let rename = |from, to| Edit::RenameGroup {
        group: group(from),
        to: group(to),
    };
    account
        .apply(&Edit::AddGroup {
            group: group("Band"),
        })
        .unwrap();
    account.apply(&rename("Family", "Folks")).unwrap();
    account.apply(&rename("Folks", "Folks")).unwrap();
    account
        .apply(&Edit::RemoveGroup {
            group: group("Co-Workers"),
        })
        .unwrap();
    assert_eq!(
        list(&account),
        ["Buddies: SmarterCrab", "Folks: ", "Band: "]
    );
    refused(
        &mut account,
        &Edit::AddGroup {
            group: group("Band"),
        },
        "conflict",
        "You already have a group named Band.",
    );
    let message = "You already have a group named Folks.";
    refused(&mut account, &rename("Band", "Folks"), "conflict", message);
    let message = "You have no group named Attic.";
    refused(
        &mut account,
        &rename("Attic", "Cellar"),
        "not_found",
        message,
    );
    refused(
        &mut account,
        &Edit::RemoveGroup {
            group: group("Attic"),
        },
        "not_found",
        message,
    );
    refused(
        &mut account,
        &Edit::RemoveGroup {
            group: group("Buddies"),
        },
        "conflict",
        "The group Buddies is not empty. Move or remove its buddies first.",
    );
}

#[test]
fn lists_have_limits() {
    let mut account = Account::new(name("abc"), None, 0);
    for n in 0..MAX_BUDDIES {
        account.apply(&add(&format!("bud{n}"), "Buddies")).unwrap();
        account
            .apply(&Edit::Block {
                name: name(&format!("foe{n}")),
            })
            .unwrap();
    }
    for n in account.groups().len()..MAX_GROUPS {
        account
            .apply(&Edit::AddGroup {
                group: group(&format!("g{n}")),
            })
            .unwrap();
    }
    let message = "Your Buddy List is full. The limit is 500 buddies.";
    refused(
        &mut account,
        &add("one more", "Buddies"),
        "limit_reached",
        message,
    );
    let message = "You cannot have more than 50 groups.";
    let more = Edit::AddGroup {
        group: group("more"),
    };
    refused(&mut account, &more, "limit_reached", message);
    let message = "You cannot block more than 500 people.";
    let block = Edit::Block {
        name: name("one more"),
    };
    refused(&mut account, &block, "limit_reached", message);
    // At the limit, what exists can still be changed.
    account.apply(&Edit::Block { name: name("foe1") }).unwrap();
    account
        .apply(&Edit::RemoveBuddy { name: name("bud1") })
        .unwrap();
    let message = "You cannot have more than 50 groups.";
    refused(
        &mut account,
        &add("one more", "a new group"),
        "limit_reached",
        message,
    );
    account.apply(&add("one more", "Buddies")).unwrap();
}

#[test]
fn blocking_and_unblocking_are_idempotent() {
    let mut account = account();
    let block = |n| Edit::Block { name: name(n) };
    account.apply(&block("Zed")).unwrap();
    account.apply(&block("Bad Guy")).unwrap();
    account.apply(&block("badguy")).unwrap();
    let blocked: Vec<_> = account.blocks().map(ScreenName::as_str).collect();
    assert_eq!(blocked, ["Bad Guy", "Zed"]);
    assert!(!account.permits(name("BADGUY").key()));
    let unblock = Edit::Unblock {
        name: name("BadGuy"),
    };
    account.apply(&unblock).unwrap();
    account.apply(&unblock).unwrap();
    assert!(account.permits(name("BADGUY").key()));
    refused(
        &mut account,
        &block("sk8erboi"),
        "bad_request",
        "You cannot block yourself.",
    );
}

#[test]
fn privacy_decides_who_is_permitted() {
    let mut account = account();
    account.apply(&add("Friend", "Buddies")).unwrap();
    account.apply(&Edit::SetPrivacy(Privacy::Buddies)).unwrap();
    assert!(account.permits(name("friend").key()));
    assert!(!account.permits(name("stranger").key()));
    account
        .apply(&Edit::Block {
            name: name("friend"),
        })
        .unwrap();
    assert!(!account.permits(name("friend").key()));
}

#[test]
fn the_profile_is_replaced() {
    let mut account = account();
    let profile = Profile::parse("a/s/l?").unwrap();
    account.apply(&Edit::SetProfile(profile.clone())).unwrap();
    assert_eq!(*account.profile(), profile);
}

#[test]
fn duplicates_in_storage_are_dropped() {
    let twice = |g, buddies: &[&str]| Group {
        name: group(g),
        buddies: buddies.iter().map(|b| name(b)).collect(),
    };
    let account = Account::restore(
        name("abc"),
        vec![
            twice("A", &["one", "O n e", "two"]),
            twice("B", &["two", "three"]),
            twice("A", &[]),
        ],
        [name("Foe One"), name("foeone")],
        Privacy::Buddies,
        Profile::default(),
        1,
    );
    assert_eq!(list(&account), ["A: one, two", "B: three"]);
    assert_eq!(account.blocks().count(), 1);
}

#[test]
fn privacy_has_one_spelling() {
    for (privacy, text) in [
        (Privacy::Everyone, "everyone"),
        (Privacy::Buddies, "buddies"),
    ] {
        assert_eq!(privacy.as_str(), text);
        assert_eq!(Privacy::parse(text), Some(privacy));
        assert_eq!(serde_json::to_value(privacy).unwrap(), text);
        assert_eq!(
            serde_json::from_value::<Privacy>(text.into()).unwrap(),
            privacy
        );
    }
    assert_eq!(Privacy::parse("nobody"), None);
}
