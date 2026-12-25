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
    let p = Passwords::with(1, 1, Duration::from_millis(20)).unwrap();
    let turn = p.desks.sit().unwrap();
    assert!(matches!(p.hash("x"), Err(PasswordError::Busy)));
    assert!(matches!(p.verify("x", None), Err(PasswordError::Busy)));
    drop(turn);
    p.hash("x").unwrap();
}

#[test]
fn no_more_than_the_limit_at_once() {
    let desks = Desks::new(2, 1, 6, Duration::from_secs(10));
    let (inside, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                let _turn = desks.sit().unwrap();
                most.fetch_max(inside.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(5));
                inside.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    assert_eq!(most.into_inner(), 2);
    assert_eq!(desks.lock().free.len(), 2);
}

#[test]
fn a_long_queue_turns_the_next_one_away_at_once() {
    let desks = Desks::new(1, 1, 2, Duration::from_secs(60));
    let turn = desks.sit().unwrap();
    std::thread::scope(|s| {
        let waiting: Vec<_> = (0..2).map(|_| s.spawn(|| desks.sit().is_some())).collect();
        while desks.lock().waiting < 2 {
            std::thread::yield_now();
        }
        assert!(desks.sit().is_none());
        drop(turn);
        assert!(waiting.into_iter().all(|one| one.join().unwrap()));
    });
    assert!(desks.sit().is_some());
}

#[test]
fn the_memory_is_reused() {
    let p = Passwords::new().unwrap();
    let places = || {
        let mut at: Vec<_> = p.desks.lock().free.iter().map(Vec::as_ptr).collect();
        at.sort_unstable();
        at
    };
    let before = places();
    assert_eq!(before.len(), AT_ONCE);
    let hash = p.hash("x").unwrap();
    assert!(p.verify("x", Some(&hash)).unwrap());
    assert!(!p.verify("x", None).unwrap());
    assert_eq!(places(), before);
}

/// Accounts made by earlier versions, and by later ones, keep working.
#[test]
fn hashes_of_the_library_itself_match() {
    use argon2::password_hash::{PasswordHasher, PasswordVerifier};

    let p = Passwords::new().unwrap();
    let salt = SaltString::encode_b64(b"sixteen bytes ok").unwrap();
    for (algorithm, version, m, t, len) in [
        (Algorithm::Argon2id, Version::V0x13, 19 * 1024, 2, None),
        (Algorithm::Argon2id, Version::V0x13, 20 * 1024, 1, Some(24)),
        (Algorithm::Argon2i, Version::V0x10, 64, 3, None),
    ] {
        let params = Params::new(m, t, 1, len).unwrap();
        let theirs = Argon2::new(algorithm, version, params);
        let hash = theirs.hash_password(b"pass", &salt).unwrap().to_string();
        assert!(p.verify("pass", Some(&hash)).unwrap(), "{hash}");
        assert!(!p.verify("Pass", Some(&hash)).unwrap(), "{hash}");
    }
    let ours = p.hash("pass").unwrap();
    Argon2::default()
        .verify_password(b"pass", &PasswordHash::new(&ours).unwrap())
        .unwrap();
}

#[test]
fn a_hash_without_its_salt_is_an_error() {
    let p = Passwords::new().unwrap();
    for hash in [
        "$argon2id$v=19$m=19456,t=2,p=1",
        "$scrypt$ln=1$c2FsdHNhbHQ$aGFzaGhhc2hoYXNo",
    ] {
        assert!(matches!(
            p.verify("x", Some(hash)),
            Err(PasswordError::Hash(_))
        ));
    }
}
