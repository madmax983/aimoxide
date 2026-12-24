//! Token-bucket rate limits in integer arithmetic.
//!
//! Tokens are counted in thousandths, and what a refill leaves of the next
//! thousandth is carried exactly, so a bucket that is polled every millisecond
//! fills as fast as one that is left alone.

use vstd::prelude::*;

use crate::warning::MAX as MAX_LEVEL;

verus! {

/// One token, in the unit a [`Bucket`] counts.
const TOKEN: u64 = 1000;

/// A rate limit: up to `burst` at once, then one every `interval_ms`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate {
    burst: u32,
    interval_ms: u64,
}

impl Rate {
    #[verifier::type_invariant]
    spec fn takes_time(self) -> bool {
        self.interval_ms >= 1
    }

    pub closed spec fn view(&self) -> Limit {
        Limit { burst: self.burst as nat, interval: self.interval_ms as nat }
    }

    /// A limit of `burst` at once, then one every `interval_ms` (at least 1).
    pub const fn new(burst: u32, interval_ms: u64) -> (rate: Self)
        ensures
            rate@ == (Limit {
                burst: burst as nat,
                interval: if interval_ms == 0 { 1 } else { interval_ms as nat },
            }),
    {
        Self { burst, interval_ms: if interval_ms == 0 { 1 } else { interval_ms } }
    }

    /// The most that is granted at once.
    pub const fn burst(&self) -> (burst: u32)
        ensures
            burst == self@.burst,
    {
        self.burst
    }

    /// The time between grants once the burst is used up.
    pub const fn interval_ms(&self) -> (interval_ms: u64)
        ensures
            interval_ms == self@.interval,
            interval_ms >= 1,
    {
        proof {
            use_type_invariant(self);
        }
        self.interval_ms
    }

    /// This limit for someone with a warning level: the interval grows by 1/25
    /// per point, rounded up so that every point counts.  Levels over the
    /// maximum count as the maximum, intervals stop at `u64::MAX`.
    #[must_use]
    pub fn slowed(self, level: u8) -> (rate: Self)
        ensures
            rate@.burst == self@.burst,
            ({
                let points = if level > MAX_LEVEL { MAX_LEVEL as nat } else { level as nat };
                let interval = spec_slowed(self@.interval, points);
                rate@.interval == if interval > u64::MAX { u64::MAX as nat } else { interval }
            }),
            rate@.interval >= self@.interval,
            level > 0 && self@.interval < u64::MAX ==> rate@.interval > self@.interval,
    {
        let points = if level > MAX_LEVEL { MAX_LEVEL } else { level };
        proof {
            use_type_invariant(&self);
            lemma_slowed(self@.interval, points as nat);
            assert(self.interval_ms * (25 + points) <= u64::MAX * 125) by (nonlinear_arith)
                requires
                    self.interval_ms <= u64::MAX,
                    points <= 100,
            ;
        }
        #[allow(clippy::manual_div_ceil, reason = "vstd has no specification of div_ceil")]
        let exact = (u128::from(self.interval_ms) * (25 + u128::from(points)) + 24) / 25;
        #[allow(clippy::cast_possible_truncation, reason = "compared first; proved exact")]
        let interval_ms = if exact > u128::from(u64::MAX) { u64::MAX } else { exact as u64 };
        Self { burst: self.burst, interval_ms }
    }
}

/// A token bucket.  It does not hold its [`Rate`], which may change from call
/// to call as a warning level does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bucket {
    /// Thousandths of a token.
    milli: u64,
    /// What is left of the next thousandth, in units of `1 / per`.
    rem: u64,
    /// The interval `rem` was measured with.
    per: u64,
    last_ms: u64,
}

impl Bucket {
    #[verifier::type_invariant]
    spec fn fraction_is_proper(self) -> bool {
        self@.valid()
    }

    pub closed spec fn view(&self) -> Fill {
        Fill {
            milli: self.milli as nat,
            rem: self.rem as nat,
            per: self.per as nat,
            last: self.last_ms as nat,
        }
    }

    /// A full bucket.
    pub fn new(now_ms: u64, rate: Rate) -> (bucket: Self)
        ensures
            bucket@ == Fill::full(rate@, now_ms as nat),
    {
        proof {
            use_type_invariant(&rate);
        }
        Self {
            milli: u64::from(rate.burst) * TOKEN,
            rem: 0,
            per: rate.interval_ms,
            last_ms: now_ms,
        }
    }

    /// Takes one token if there is one.  A clock that went backwards adds
    /// nothing, now or when it catches up.
    pub fn try_take(&mut self, now_ms: u64, rate: Rate) -> (granted: bool)
        ensures
            (final(self)@, granted) == old(self)@.take(now_ms as nat, rate@),
            final(self)@.milli <= rate@.capacity(),
            granted ==> final(self)@.milli + 1000 <= rate@.capacity(),
    {
        let filled = self.refilled(now_ms, rate);
        proof {
            use_type_invariant(&filled);
        }
        if filled.milli >= TOKEN {
            *self = Self {
                milli: filled.milli - TOKEN,
                rem: filled.rem,
                per: filled.per,
                last_ms: filled.last_ms,
            };
            true
        } else {
            *self = filled;
            false
        }
    }

    /// Whether the bucket has refilled completely, so that forgetting it and
    /// starting a new one later makes no difference.
    pub fn is_full(&self, now_ms: u64, rate: Rate) -> (full: bool)
        ensures
            full == (self@.refilled(now_ms as nat, rate@).milli >= rate@.capacity()),
            full && self@.last <= now_ms ==> self@.refilled(now_ms as nat, rate@) == Fill::full(
                rate@,
                now_ms as nat,
            ),
    {
        proof {
            use_type_invariant(&rate);
            let last = if now_ms > self@.last { now_ms as nat } else { self@.last };
            let carried = if self@.per == rate@.interval { self@.rem } else { 0 };
            lemma_quotient(((last - self@.last) * 1000 + carried) as nat, rate@.interval);
        }
        self.refilled(now_ms, rate).milli >= u64::from(rate.burst) * TOKEN
    }

    fn refilled(&self, now_ms: u64, rate: Rate) -> (filled: Self)
        ensures
            filled@ == self@.refilled(now_ms as nat, rate@),
            filled@.milli <= rate@.capacity(),
    {
        proof {
            use_type_invariant(self);
            use_type_invariant(&rate);
        }
        let interval = u128::from(rate.interval_ms);
        let capacity = u64::from(rate.burst) * TOKEN;
        let last_ms = if now_ms > self.last_ms { now_ms } else { self.last_ms };
        let carried = if self.per == rate.interval_ms { self.rem } else { 0 };
        let gained = u128::from(last_ms - self.last_ms) * u128::from(TOKEN) + u128::from(carried);
        proof {
            lemma_quotient(gained as nat, interval as nat);
        }
        let milli = u128::from(self.milli) + gained / interval;
        if milli >= u128::from(capacity) {
            Self { milli: capacity, rem: 0, per: rate.interval_ms, last_ms }
        } else {
            #[allow(clippy::cast_possible_truncation, reason = "below a u64; proved exact")]
            let (milli, rem) = (milli as u64, (gained % interval) as u64);
            Self { milli, rem, per: rate.interval_ms, last_ms }
        }
    }
}

} // verus!

// The specifications and theorems; a cargo build has none of this.
#[cfg(verus_keep_ghost)]
mod model;
#[cfg(verus_keep_ghost)]
pub use model::*;
#[cfg(verus_keep_ghost)]
mod theorems;
#[cfg(verus_keep_ghost)]
pub use theorems::*;

#[cfg(test)]
mod tests;
