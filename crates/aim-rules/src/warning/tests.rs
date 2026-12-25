use super::*;

const MINUTE: u64 = POINT_MS;

#[test]
fn raising_adds_a_step_and_stops_at_the_maximum() {
    assert_eq!(raise(0, false), 20);
    assert_eq!(raise(0, true), 10);
    assert_eq!(raise(79, false), 99);
    assert_eq!(raise(80, false), 100);
    assert_eq!(raise(95, true), 100);
    assert_eq!(raise(255, true), 100);
}

#[test]
fn a_point_goes_after_a_whole_minute() {
    assert_eq!(decayed(20, MINUTE - 1), 20);
    assert_eq!(decayed(20, MINUTE), 19);
    assert_eq!(decayed(20, 20 * MINUTE), 0);
    assert_eq!(decayed(20, u64::MAX), 0);
}

#[test]
fn only_the_maximum_silences() {
    assert!(may_send(0));
    assert!(may_send(99));
    assert!(!may_send(100));
    assert!(!may_send(255));
}

#[test]
fn nobody_starts_out_warned() {
    assert_eq!(Level::new(), Level::default());
    assert_eq!(Level::new().at(0), 0);
    assert_eq!(Level::new().at(u64::MAX), 0);
}

#[test]
fn a_second_warning_keeps_the_minute_already_begun() {
    let mut level = Level::new();
    assert_eq!(level.raise(1_000, false), 20);
    // 90 s later one point is gone and the next is half-way.
    assert_eq!(level.raise(1_000 + MINUTE * 3 / 2, true), 29);
    assert_eq!(level.at(1_000 + 2 * MINUTE - 1), 29);
    assert_eq!(level.at(1_000 + 2 * MINUTE), 28);
}

#[test]
fn a_first_warning_starts_its_own_minute() {
    let mut level = Level::new();
    level.raise(1_234_567, true);
    assert_eq!(level.at(1_234_567 + MINUTE - 1), 10);
    assert_eq!(level.at(1_234_567 + MINUTE), 9);
}

#[test]
fn a_clock_that_goes_back_changes_nothing() {
    let mut level = Level::new();
    level.raise(10 * MINUTE, false);
    assert_eq!(level.at(0), 20);
    assert_eq!(level.raise(0, false), 40);
    assert_eq!(level.at(10 * MINUTE), 40);
}
