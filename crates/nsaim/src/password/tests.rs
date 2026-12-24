use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

#[test]
fn hashes_are_argon2id_with_the_design_parameters() {
    let p = Passwords::new().unwrap();
    let hash = p.hash("open sesame").unwrap();
    assert!(
        hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
        "{hash}"
    );
    assert_ne!(hash, p.hash("open sesame").unwrap(), "the salt is random");
    assert!(p.verify("open sesame", Some(&hash)).unwrap());
    assert!(!p.verify("open sesamf", Some(&hash)).unwrap());
}

#[test]
fn a_name_without_a_hash_matches_nothing() {
    let p = Passwords::new().unwrap();
    // The empty string is what the dummy is made of.
    assert!(!p.verify("", None).unwrap());
    assert!(!p.verify("x", None).unwrap());
}

#[test]
fn a_broken_hash_is_an_error() {
    let p = Passwords::new().unwrap();
    assert!(matches!(
        p.verify("x", Some("plain text")),
        Err(PasswordError::Hash(_))
    ));
}

#[test]
fn a_full_house_is_busy_after_a_while() {
    let p = Passwords::with_gate(Gate::new(1, Duration::from_millis(20))).unwrap();
    let turn = p.gate.enter().unwrap();
    assert!(matches!(p.hash("x"), Err(PasswordError::Busy)));
    assert!(matches!(p.verify("x", None), Err(PasswordError::Busy)));
    drop(turn);
    p.hash("x").unwrap();
}

#[test]
fn no_more_than_the_limit_at_once() {
    let gate = Gate::new(2, Duration::from_secs(10));
    let (inside, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                let _turn = gate.enter().unwrap();
                most.fetch_max(inside.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(5));
                inside.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    assert_eq!(most.into_inner(), 2);
    assert_eq!(*gate.lock(), 2);
}
