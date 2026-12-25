use super::*;

const IM: Rate = Rate::new(10, 1_000);

fn drain(bucket: &mut Bucket, now_ms: u64, rate: Rate) -> usize {
    (0..100_000)
        .take_while(|_| bucket.try_take(now_ms, rate))
        .count()
}

#[test]
fn a_burst_and_then_one_per_interval() {
    let mut bucket = Bucket::new(0, IM);
    assert_eq!(drain(&mut bucket, 0, IM), 10);
    assert!(!bucket.try_take(999, IM));
    assert!(bucket.try_take(1_000, IM));
    assert!(!bucket.try_take(1_000, IM));
    assert_eq!(drain(&mut bucket, 1_000_000, IM), 10);
}

#[test]
fn polling_every_millisecond_loses_nothing() {
    // 7 does not divide 1000: every poll leaves a fraction behind.
    let rate = Rate::new(1, 7_000);
    let mut bucket = Bucket::new(0, rate);
    assert!(bucket.try_take(0, rate));
    for now in 1..7_000 {
        assert!(!bucket.try_take(now, rate), "at {now}");
    }
    assert!(bucket.try_take(7_000, rate));
}

#[test]
fn time_going_back_adds_nothing_even_when_it_returns() {
    let mut bucket = Bucket::new(10_000, IM);
    assert_eq!(drain(&mut bucket, 10_000, IM), 10);
    for _ in 0..10 {
        assert!(!bucket.try_take(0, IM));
        assert!(!bucket.try_take(10_000, IM));
    }
    assert!(bucket.try_take(11_000, IM));
}

#[test]
fn extremes_do_not_overflow() {
    let rate = Rate::new(u32::MAX, u64::MAX);
    let mut bucket = Bucket::new(0, rate);
    assert!(bucket.try_take(u64::MAX, rate));
    let fast = Rate::new(u32::MAX, 1);
    assert!(bucket.try_take(u64::MAX, fast));
    assert!(bucket.try_take(0, fast));
}

#[test]
fn a_rate_without_an_interval_or_burst_is_still_a_rate() {
    assert_eq!(Rate::new(3, 0).interval_ms(), 1);
    assert_eq!(Rate::new(3, 0).burst(), 3);
    let closed = Rate::new(0, 1);
    let mut bucket = Bucket::new(0, closed);
    assert!(!bucket.try_take(u64::MAX, closed));
}

#[test]
fn warnings_slow_the_rate() {
    assert_eq!(IM.slowed(0), IM);
    assert_eq!(IM.slowed(10).interval_ms(), 1_400);
    assert_eq!(IM.slowed(25).interval_ms(), 2_000);
    assert_eq!(IM.slowed(100).interval_ms(), 5_000);
    assert_eq!(IM.slowed(255), IM.slowed(100));
    assert_eq!(IM.slowed(40).burst(), 10);
    assert_eq!(Rate::new(1, 1).slowed(1).interval_ms(), 2);
    assert_eq!(Rate::new(1, u64::MAX).slowed(100).interval_ms(), u64::MAX);
}

#[test]
fn a_new_level_does_not_refill_the_bucket() {
    let mut bucket = Bucket::new(0, IM);
    assert_eq!(drain(&mut bucket, 0, IM), 10);
    assert!(!bucket.try_take(0, IM.slowed(100)));
    assert!(!bucket.try_take(4_999, IM.slowed(100)));
    assert!(bucket.try_take(5_000, IM.slowed(100)));
}

#[test]
fn a_smaller_burst_takes_the_excess_away() {
    let mut bucket = Bucket::new(0, IM);
    assert_eq!(drain(&mut bucket, 0, Rate::new(3, 1_000)), 3);
}

#[test]
fn a_bucket_is_full_again_once_everything_is_refilled() {
    let mut bucket = Bucket::new(0, IM);
    assert!(bucket.is_full(0, IM));
    bucket.try_take(0, IM);
    bucket.try_take(0, IM);
    assert!(!bucket.is_full(1_999, IM));
    assert!(bucket.is_full(2_000, IM));
}
