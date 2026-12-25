use super::*;

const GRACE: u64 = 20_000;

#[test]
fn a_new_session_waits_for_its_first_stream() {
    let mut session = Lifecycle::new(5);
    assert_eq!(session.phase(), Phase::Detached { since_ms: 5 });
    assert!(!session.tick(GRACE + 4, GRACE));
    assert!(session.tick(GRACE + 5, GRACE));
    assert!(session.is_gone());
}

#[test]
fn an_attached_session_never_expires() {
    let mut session = Lifecycle::new(0);
    let stream = session.attach().unwrap();
    assert!(!session.tick(u64::MAX, 0));
    assert_eq!(session.phase(), Phase::Attached { stream });
}

#[test]
fn a_replaced_stream_cannot_detach_its_successor() {
    let mut session = Lifecycle::new(0);
    let older = session.attach().unwrap();
    let newer = session.attach().unwrap();
    assert!(newer > older);
    assert!(!session.detach(older, 1));
    assert_eq!(session.phase(), Phase::Attached { stream: newer });
    assert!(session.detach(newer, 2));
    assert!(!session.detach(newer, 3), "a second report changes nothing");
    assert_eq!(session.phase(), Phase::Detached { since_ms: 2 });
}

#[test]
fn coming_back_in_time_keeps_the_session() {
    let mut session = Lifecycle::new(0);
    let stream = session.attach().unwrap();
    session.detach(stream, 100);
    assert!(!session.tick(100 + GRACE - 1, GRACE));
    assert!(session.attach().is_some());
    assert!(!session.tick(100 + GRACE, GRACE));
}

#[test]
fn a_clock_that_goes_back_does_not_expire_a_session() {
    let mut session = Lifecycle::new(1_000);
    assert!(!session.tick(999, 0));
    assert!(session.tick(1_000, 0));
}

#[test]
fn gone_is_final_and_announced_once() {
    let mut session = Lifecycle::new(0);
    let stream = session.attach().unwrap();
    session.end();
    assert!(session.is_gone());
    assert_eq!(session.attach(), None);
    assert!(!session.detach(stream, 1));
    assert!(!session.tick(u64::MAX, 0));
    assert_eq!(session.phase(), Phase::Gone);
}

#[test]
fn stream_numbers_run_out_rather_than_repeat() {
    let mut session = Lifecycle {
        phase: Phase::Detached { since_ms: 0 },
        issued: u64::MAX - 1,
    };
    assert_eq!(session.attach(), Some(u64::MAX));
    assert_eq!(session.attach(), None);
    assert_eq!(session.phase(), Phase::Attached { stream: u64::MAX });
}
