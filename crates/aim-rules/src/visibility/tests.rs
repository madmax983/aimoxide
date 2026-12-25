use super::*;

#[test]
fn everyone_means_everyone_who_is_not_blocked() {
    assert!(permits(Privacy::Everyone, false, false));
    assert!(permits(Privacy::Everyone, true, false));
    assert!(!permits(Privacy::Everyone, true, true));
}

#[test]
fn buddies_means_buddies_who_are_not_blocked() {
    assert!(permits(Privacy::Buddies, true, false));
    assert!(!permits(Privacy::Buddies, false, false));
    assert!(!permits(Privacy::Buddies, true, true));
}

#[test]
fn visibility_takes_both() {
    assert!(visible(true, true));
    assert!(!visible(true, false));
    assert!(!visible(false, true));
    assert!(!visible(false, false));
}

#[test]
fn a_new_account_shows_to_everyone() {
    assert_eq!(Privacy::default(), Privacy::Everyone);
}
