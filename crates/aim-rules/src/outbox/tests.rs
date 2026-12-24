use super::*;

fn filled(cap: usize, count: u64) -> Outbox<u64> {
    let mut outbox = Outbox::new(cap);
    for n in 1..=count {
        assert_eq!(outbox.push(n), Some(n));
    }
    outbox
}

#[test]
fn numbers_start_at_one() {
    let outbox = Outbox::<()>::new(4);
    assert_eq!((outbox.first(), outbox.next()), (1, 1));
    assert!(outbox.is_empty());
    assert_eq!(outbox.get(0), None);
    assert_eq!(outbox.get(1), None);
}

#[test]
fn the_oldest_events_make_room() {
    let outbox = filled(3, 5);
    assert_eq!((outbox.first(), outbox.next(), outbox.len()), (3, 6, 3));
    assert!(!outbox.is_empty());
    assert_eq!(outbox.get(2), None);
    assert_eq!(outbox.get(3), Some(&3));
    assert_eq!(outbox.get(5), Some(&5));
    assert_eq!(outbox.get(6), None);
}

#[test]
fn an_outbox_holds_at_least_one_event() {
    assert_eq!(filled(0, 2).get(2), Some(&2));
}

#[test]
fn resuming_replays_what_was_missed() {
    let outbox = filled(3, 5);
    assert_eq!(outbox.resume(2), Resume::Replay { from: 3 });
    assert_eq!(outbox.resume(4), Resume::Replay { from: 5 });
    assert_eq!(outbox.resume(5), Resume::Replay { from: 6 });
}

#[test]
fn resuming_across_a_gap_needs_a_snapshot() {
    let outbox = filled(3, 5);
    assert_eq!(outbox.resume(0), Resume::Snapshot);
    assert_eq!(outbox.resume(1), Resume::Snapshot);
}

#[test]
fn resuming_from_a_number_never_issued_needs_a_snapshot() {
    let outbox = filled(3, 5);
    assert_eq!(outbox.resume(6), Resume::Snapshot);
    assert_eq!(outbox.resume(u64::MAX), Resume::Snapshot);
}

#[test]
fn having_seen_nothing_replays_from_the_start() {
    assert_eq!(filled(3, 0).resume(0), Resume::Replay { from: 1 });
    assert_eq!(filled(3, 3).resume(0), Resume::Replay { from: 1 });
}

#[test]
fn senseless_bounds_never_replay() {
    assert_eq!(resume(9, 3, 2), Resume::Snapshot);
    assert_eq!(resume(0, 0, 0), Resume::Snapshot);
}

#[test]
fn numbers_run_out_rather_than_repeat() {
    let mut outbox = Outbox {
        events: VecDeque::new(),
        next: u64::MAX - 1,
        cap: 2,
    };
    assert_eq!(outbox.push('a'), Some(u64::MAX - 1));
    assert_eq!(outbox.push('b'), None);
    assert_eq!(outbox.get(u64::MAX - 1), Some(&'a'));
    assert_eq!(outbox.len(), 1);
}
