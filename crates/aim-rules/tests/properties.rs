//! The theorems of `aim-rules`, checked on the code cargo compiles, through
//! its public API.

use aim_rules::bucket::{Bucket, Rate};
use aim_rules::outbox::{resume, Outbox, Resume};
use aim_rules::session::{Lifecycle, Phase};
use aim_rules::visibility::{permits, visible, Privacy};
use aim_rules::warning::{decayed, raise, Level, MAX, POINT_MS};
use proptest::collection::vec;
use proptest::prelude::*;

fn privacy() -> impl Strategy<Value = Privacy> {
    prop_oneof![Just(Privacy::Everyone), Just(Privacy::Buddies)]
}

/// Small numbers for the interesting cases, any number for the rest.
fn time() -> impl Strategy<Value = u64> {
    prop_oneof![4 => 0..50_000u64, 1 => any::<u64>()]
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Attach,
    /// Detach the `n`th newest stream ever issued.
    Detach(usize),
    Wait(u64),
    End,
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        4 => Just(Op::Attach),
        4 => (0..3usize).prop_map(Op::Detach),
        4 => (0..30_000u64).prop_map(Op::Wait),
        1 => Just(Op::End),
    ]
}

proptest! {
    #[test]
    fn no_history_beats_the_rate_limit(
        burst in 0..20u32,
        interval in 1..5_000u64,
        born in time(),
        calls in vec((time(), 0..=100u8), 1..300),
    ) {
        let rate = Rate::new(burst, interval);
        let mut bucket = Bucket::new(born, rate);
        let granted = calls
            .iter()
            .filter(|(now, level)| bucket.try_take(*now, rate.slowed(*level)))
            .count() as u64;
        let end = calls.iter().map(|(now, _)| *now).max().unwrap();
        prop_assert!(granted <= u64::from(burst) + (end - calls[0].0) / interval);
    }

    #[test]
    fn a_greedy_caller_gets_exactly_the_rate(
        burst in 2..20u32,
        interval in 201..3_000u64,
        steps in vec(0..200u64, 1..200),
    ) {
        // Under one token is left after each poll and under one more arrives before
        // the next, so the bucket never fills and nothing may be lost.
        let rate = Rate::new(burst, interval);
        let mut bucket = Bucket::new(0, rate);
        let mut granted = 0;
        let mut now = 0;
        while bucket.try_take(now, rate) {
            granted += 1;
        }
        prop_assert_eq!(granted, u64::from(burst));
        for step in steps {
            now += step;
            while bucket.try_take(now, rate) {
                granted += 1;
            }
            prop_assert_eq!(granted, u64::from(burst) + now / interval);
        }
    }

    #[test]
    fn refused_requests_do_not_postpone_the_next_token(
        interval in 1..50_000u64,
        polls in vec(any::<prop::sample::Index>(), 0..200),
    ) {
        let rate = Rate::new(1, interval);
        let mut bucket = Bucket::new(0, rate);
        prop_assert!(bucket.try_take(0, rate));
        for poll in polls {
            let now = poll.index(usize::try_from(interval).unwrap()) as u64;
            prop_assert!(!bucket.try_take(now, rate));
        }
        prop_assert!(bucket.try_take(interval, rate));
    }

    #[test]
    fn a_full_bucket_is_as_good_as_new(
        interval in 1..100u64,
        spent in 0..10usize,
        now in 0..2_000u64,
    ) {
        let rate = Rate::new(10, interval);
        let mut bucket = Bucket::new(0, rate);
        for _ in 0..spent {
            bucket.try_take(0, rate);
        }
        if bucket.is_full(now, rate) {
            let mut fresh = Bucket::new(now, rate);
            bucket.try_take(now, rate);
            fresh.try_take(now, rate);
            prop_assert_eq!(bucket, fresh);
        }
    }

    #[test]
    fn every_point_slows(interval in 0..u64::MAX, lower in any::<u8>(), higher in any::<u8>()) {
        let rate = Rate::new(1, interval);
        let (lower, higher) = (lower.min(higher), lower.max(higher));
        prop_assert!(rate.slowed(lower).interval_ms() <= rate.slowed(higher).interval_ms());
        prop_assert_eq!(higher > 0, rate.slowed(higher).interval_ms() > rate.interval_ms());
    }

    #[test]
    fn a_warning_level_stays_in_range_and_never_drops_when_raised(
        level in 0..=MAX,
        anonymous in any::<bool>(),
        elapsed in any::<u64>(),
        more in any::<u64>(),
    ) {
        let raised = raise(level, anonymous);
        prop_assert!(raised <= MAX && raised >= level);
        prop_assert!(decayed(level, elapsed.saturating_add(more)) <= decayed(level, elapsed));
    }

    #[test]
    fn decaying_twice_is_decaying_once(
        level in 0..=MAX,
        first in 0..200 * POINT_MS,
        second in 0..200 * POINT_MS,
    ) {
        let twice = decayed(decayed(level, first), first % POINT_MS + second);
        prop_assert_eq!(twice, decayed(level, first + second));
    }

    #[test]
    fn a_level_is_the_sum_of_its_history(
        warnings in vec((0..10 * POINT_MS, any::<bool>()), 0..40),
        after in 0..150 * POINT_MS,
    ) {
        // The model counts minute by minute from the first warning after zero.
        let (mut now, mut level) = (0, Level::new());
        let (mut points, mut carried) = (0u8, 0);
        for (wait, anonymous) in warnings {
            now += wait;
            points = decayed(points, carried + wait);
            carried = if points == 0 { 0 } else { (carried + wait) % POINT_MS };
            points = raise(points, anonymous);
            prop_assert_eq!(level.raise(now, anonymous), points);
        }
        prop_assert_eq!(level.at(now + after), decayed(points, carried + after));
    }

    #[test]
    fn a_resume_never_skips_and_never_repeats(
        cap in 0..12usize,
        count in 0..40u64,
        last_seen in 0..45u64,
    ) {
        let mut outbox = Outbox::new(cap);
        for n in 1..=count {
            prop_assert_eq!(outbox.push(n), Some(n));
            prop_assert!(outbox.len() <= cap.max(1));
        }
        match outbox.resume(last_seen) {
            Resume::Replay { from } => {
                let got: Vec<u64> =
                    (from..outbox.next()).map(|n| *outbox.get(n).unwrap()).collect();
                let missed: Vec<u64> = (last_seen + 1..=count).collect();
                prop_assert_eq!(got, missed);
            }
            Resume::Snapshot => {
                prop_assert!(last_seen > count || outbox.get(last_seen + 1).is_none());
                prop_assert!(last_seen != count);
            }
        }
    }

    #[test]
    fn a_resume_is_total(first in any::<u64>(), next in any::<u64>(), last_seen in any::<u64>()) {
        if let Resume::Replay { from } = resume(first, next, last_seen) {
            prop_assert_eq!(from - 1, last_seen);
            prop_assert!(first <= from && from <= next);
        }
    }

    #[test]
    fn visibility_is_mutual(
        a in (privacy(), any::<bool>(), any::<bool>()),
        b in (privacy(), any::<bool>(), any::<bool>()),
    ) {
        let a_permits = permits(a.0, a.1, a.2);
        let b_permits = permits(b.0, b.1, b.2);
        let seen = visible(a_permits, b_permits);
        prop_assert_eq!(seen, visible(b_permits, a_permits));
        if a.2 || b.2 || (a.0 == Privacy::Buddies && !a.1) || (b.0 == Privacy::Buddies && !b.1) {
            prop_assert!(!seen);
        } else {
            prop_assert!(seen);
        }
    }

    #[test]
    fn a_session_lives_while_its_newest_stream_does(ops in vec(op(), 0..60)) {
        const GRACE: u64 = 20_000;
        let mut now = 0;
        let mut session = Lifecycle::new(now);
        let mut streams = Vec::new();
        for op in ops {
            let before = session.phase();
            match op {
                Op::Attach => {
                    let stream = session.attach();
                    prop_assert_eq!(stream.is_none(), before == Phase::Gone);
                    if let Some(stream) = stream {
                        prop_assert!(streams.iter().all(|older| *older < stream));
                        streams.push(stream);
                    }
                }
                Op::Detach(back) => {
                    let Some(stream) = streams.iter().rev().nth(back) else { continue };
                    let detached = session.detach(*stream, now);
                    prop_assert_eq!(detached, before == Phase::Attached { stream: *stream });
                    prop_assert!(!detached || back == 0);
                }
                Op::Wait(ms) => {
                    now += ms;
                    let due = matches!(before, Phase::Detached { since_ms } if now - since_ms >= GRACE);
                    prop_assert_eq!(session.tick(now, GRACE), due);
                }
                Op::End => session.end(),
            }
            if before == Phase::Gone {
                prop_assert_eq!(session.phase(), Phase::Gone);
            }
        }
    }
}
