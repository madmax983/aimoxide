//! Rates and buckets as numbers.

use vstd::prelude::*;

verus! {

/// A [`Rate`] as numbers.
pub ghost struct Limit {
    pub burst: nat,
    pub interval: nat,
}

impl Limit {
    pub open spec fn capacity(self) -> nat {
        self.burst * 1000
    }
}

/// `interval * (1 + level / 25)`, rounded up.
pub open spec fn spec_slowed(interval: nat, level: nat) -> nat {
    (interval * (25 + level) + 24) as nat / 25
}

/// No points, no slowdown; any point slows.
pub proof fn lemma_slowed(interval: nat, level: nat)
    ensures
        spec_slowed(interval, 0) == interval,
        spec_slowed(interval, level) >= interval,
        interval >= 1 && level >= 1 ==> spec_slowed(interval, level) > interval,
{
    assert(interval * (25 + level) == interval * 25 + interval * level) by (nonlinear_arith);
    if interval >= 1 && level >= 1 {
        assert(interval * level >= 1) by (nonlinear_arith)
            requires
                interval >= 1,
                level >= 1,
        ;
    }
}

/// A higher warning level never means a shorter interval.
pub proof fn lemma_slowed_monotone(interval: nat, lower: nat, higher: nat)
    requires
        lower <= higher,
    ensures
        spec_slowed(interval, lower) <= spec_slowed(interval, higher),
{
    assert(interval * (25 + lower) <= interval * (25 + higher)) by (nonlinear_arith)
        requires
            lower <= higher,
    ;
}

/// A [`Bucket`] as numbers.
pub ghost struct Fill {
    pub milli: nat,
    pub rem: nat,
    pub per: nat,
    pub last: nat,
}

impl Fill {
    pub open spec fn valid(self) -> bool {
        self.rem < self.per
    }

    pub open spec fn full(limit: Limit, now: nat) -> Fill {
        Fill { milli: limit.capacity(), rem: 0, per: limit.interval, last: now }
    }

    /// The bucket after the clock is read, before anything is taken.
    pub open spec fn refilled(self, now: nat, limit: Limit) -> Fill {
        let last = if now > self.last { now } else { self.last };
        let carried = if self.per == limit.interval { self.rem } else { 0 };
        let gained = (last - self.last) * 1000 + carried;
        let milli = self.milli + gained / limit.interval as int;
        if milli >= limit.capacity() {
            Fill::full(limit, last)
        } else {
            Fill {
                milli: milli as nat,
                rem: (gained % limit.interval as int) as nat,
                per: limit.interval,
                last,
            }
        }
    }

    /// The bucket after a request, and whether it was granted.
    pub open spec fn take(self, now: nat, limit: Limit) -> (Fill, bool) {
        let filled = self.refilled(now, limit);
        if filled.milli >= 1000 {
            (Fill { milli: (filled.milli - 1000) as nat, ..filled }, true)
        } else {
            (filled, false)
        }
    }
}

} // verus!
