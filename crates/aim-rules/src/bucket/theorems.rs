//! What the token bucket guarantees over whole histories of requests.

use vstd::arithmetic::div_mod::{
    lemma_div_is_ordered, lemma_fundamental_div_mod, lemma_fundamental_div_mod_converse,
};
use vstd::prelude::*;

use super::{Fill, Limit};

verus! {

pub proof fn lemma_quotient(x: nat, d: nat)
    requires
        d >= 1,
    ensures
        x / d <= x,
        x % d < d,
        x == d * (x / d) + x % d,
{
    lemma_fundamental_div_mod(x as int, d as int);
    assert(x / d <= x) by (nonlinear_arith)
        requires
            d >= 1,
            x == d * (x / d) + x % d,
            x % d >= 0,
            x / d >= 0,
    ;
}

/// Polling is free: reading the clock at `now` on the way to `later` changes
/// nothing, so no fraction of a token is ever lost or invented.
pub proof fn lemma_polling_is_free(bucket: Fill, now: nat, later: nat, limit: Limit)
    requires
        now <= later,
        limit.interval >= 1,
    ensures
        bucket.refilled(now, limit).refilled(later, limit) == bucket.refilled(later, limit),
{
    let d = limit.interval as int;
    let mid = bucket.refilled(now, limit);
    let last = if now > bucket.last { now } else { bucket.last };
    let end = if later > bucket.last { later } else { bucket.last };
    let carried = if bucket.per == limit.interval { bucket.rem } else { 0 };
    let first = (last - bucket.last) * 1000 + carried;
    let whole = (end - bucket.last) * 1000 + carried;
    let rest = (end - last) * 1000 + first % d;
    lemma_quotient(first as nat, limit.interval);
    lemma_quotient(rest as nat, limit.interval);
    assert(whole == (first / d + rest / d) * d + rest % d) by (nonlinear_arith)
        requires
            whole == (end - last) * 1000 + first,
            first == d * (first / d) + first % d,
            rest == (end - last) * 1000 + first % d,
            rest == d * (rest / d) + rest % d,
    ;
    lemma_fundamental_div_mod_converse(whole, d, first / d + rest / d, rest % d);
    if mid.milli >= limit.capacity() {
        assert(((end - last) * 1000) / d >= 0) by {
            lemma_quotient(((end - last) * 1000) as nat, limit.interval);
        }
    }
}

/// One request to a bucket.
pub ghost struct Call {
    pub now: nat,
    pub limit: Limit,
}

/// How many of these requests are granted.
pub open spec fn granted(bucket: Fill, calls: Seq<Call>) -> nat
    decreases calls.len(),
{
    if calls.len() == 0 {
        0
    } else {
        let (after, ok) = bucket.take(calls[0].now, calls[0].limit);
        granted(after, calls.skip(1)) + if ok { 1nat } else { 0 }
    }
}

/// `budget` pays for what the bucket holds: `milli + rem / per` thousandths at
/// `base` each.  Multiplied out to stay in the integers.
pub open spec fn covered(bucket: Fill, base: nat, budget: int) -> bool {
    &&& bucket.valid()
    &&& base * (bucket.milli * bucket.per + bucket.rem) <= bucket.per * budget
}

pub open spec fn later_of(a: nat, b: nat) -> nat {
    if a > b { a } else { b }
}

/// Time passing by `t` ms adds at most `1000 * t` to the budget.
proof fn lemma_refill_is_paid(bucket: Fill, now: nat, limit: Limit, base: nat, budget: int)
    requires
        covered(bucket, base, budget),
        1 <= base <= limit.interval,
    ensures
        covered(
            bucket.refilled(now, limit),
            base,
            budget + 1000 * (later_of(bucket.last, now) - bucket.last),
        ),
{
    let i = limit.interval;
    let t = later_of(bucket.last, now) - bucket.last;
    let carried = if bucket.per == i { bucket.rem } else { 0 };
    let gained = (t * 1000 + carried) as nat;
    let more = budget + 1000 * t;
    let filled = bucket.refilled(now, limit);
    // What was held is covered at the new interval too.
    if bucket.per != i {
        assert(base * bucket.milli <= budget) by (nonlinear_arith)
            requires
                base * (bucket.milli * bucket.per + bucket.rem) <= bucket.per * budget,
                bucket.per >= 1,
                bucket.rem >= 0,
                base >= 1,
        ;
        assert(base * (bucket.milli * i + carried) <= i * budget) by (nonlinear_arith)
            requires
                base * bucket.milli <= budget,
                carried == 0,
                i >= 1,
        ;
    }
    assert(base * (bucket.milli * i + gained) <= i * more) by (nonlinear_arith)
        requires
            base * (bucket.milli * i + carried) <= i * budget,
            gained == t * 1000 + carried,
            more == budget + 1000 * t,
            base <= i,
            t >= 0,
    ;
    lemma_quotient(gained, i);
    let milli = bucket.milli + gained / i;
    assert(milli * i + gained % i == bucket.milli * i + gained) by (nonlinear_arith)
        requires
            milli == bucket.milli + gained / i,
            gained == i * (gained / i) + gained % i,
    ;
    assert(filled.milli * i + filled.rem <= bucket.milli * i + gained) by (nonlinear_arith)
        requires
            milli * i + gained % i == bucket.milli * i + gained,
            filled.milli <= milli,
            filled.rem <= gained % i,
    ;
    assert(base * (filled.milli * i + filled.rem) <= i * more) by (nonlinear_arith)
        requires
            filled.milli * i + filled.rem <= bucket.milli * i + gained,
            base * (bucket.milli * i + gained) <= i * more,
            base >= 1,
    ;
}

/// A granted request costs `1000 * base` of the budget.
proof fn lemma_grant_is_paid(filled: Fill, base: nat, budget: int)
    requires
        covered(filled, base, budget),
        filled.milli >= 1000,
    ensures
        covered(
            Fill { milli: (filled.milli - 1000) as nat, ..filled },
            base,
            budget - 1000 * base,
        ),
{
    let left = (filled.milli - 1000) as nat;
    assert(base * (left * filled.per + filled.rem) <= filled.per * (budget - 1000 * base))
        by (nonlinear_arith)
        requires
            base * (filled.milli * filled.per + filled.rem) <= filled.per * budget,
            left == filled.milli - 1000,
    ;
}

/// The potential argument: every grant is paid for by the budget the bucket
/// started with or by time that has passed since.
proof fn lemma_grants_are_paid(bucket: Fill, calls: Seq<Call>, base: nat, budget: int, end: nat)
    requires
        covered(bucket, base, budget),
        base >= 1,
        forall|i: int|
            0 <= i < calls.len() ==> (#[trigger] calls[i]).now <= end && calls[i].limit.interval
                >= base,
    ensures
        granted(bucket, calls) * (1000 * base) <= budget + 1000 * (later_of(bucket.last, end)
            - bucket.last),
    decreases calls.len(),
{
    if calls.len() == 0 {
        assert(budget >= 0) by (nonlinear_arith)
            requires
                base * (bucket.milli * bucket.per + bucket.rem) <= bucket.per * budget,
                bucket.per >= 1,
                bucket.milli >= 0,
                bucket.rem >= 0,
                base >= 1,
        ;
    } else {
        let Call { now, limit } = calls[0];
        let filled = bucket.refilled(now, limit);
        let (after, ok) = bucket.take(now, limit);
        let paid = budget + 1000 * (later_of(bucket.last, now) - bucket.last);
        lemma_refill_is_paid(bucket, now, limit, base, budget);
        let left = if ok { paid - 1000 * base } else { paid };
        if ok {
            lemma_grant_is_paid(filled, base, paid);
        }
        let rest = calls.skip(1);
        assert forall|i: int| 0 <= i < rest.len() implies (#[trigger] rest[i]).now <= end
            && rest[i].limit.interval >= base by {
            assert(rest[i] == calls[i + 1]);
        }
        lemma_grants_are_paid(after, rest, base, left, end);
        let one = if ok { 1nat } else { 0 };
        assert((granted(after, rest) + one) * (1000 * base) == granted(after, rest) * (1000 * base)
            + one * (1000 * base)) by (nonlinear_arith);
    }
}

/// The rate-limit theorem.  Take any bucket, in any state, and any requests
/// between the first one and `end`, at any times in any order, each with its
/// own limit of at most `burst` and an interval of at least `interval`.  No more
/// than `burst + (end - first) / interval` of them are granted.
///
/// Limits may vary, so changing a warning level midway cannot win extra
/// messages.
pub proof fn theorem_rate_limit(
    bucket: Fill,
    calls: Seq<Call>,
    burst: nat,
    interval: nat,
    end: nat,
)
    requires
        calls.len() > 0,
        interval >= 1,
        forall|i: int|
            0 <= i < calls.len() ==> {
                &&& (#[trigger] calls[i]).now <= end
                &&& calls[i].limit.burst <= burst
                &&& calls[i].limit.interval >= interval
            },
    ensures
        granted(bucket, calls) <= burst + (end - calls[0].now) as nat / interval,
{
    let Call { now, limit } = calls[0];
    let filled = bucket.refilled(now, limit);
    // The first request may as well start from the refilled bucket, which
    // holds at most one burst.
    lemma_polling_is_free(bucket, now, now, limit);
    assert(granted(filled, calls) == granted(bucket, calls));
    let budget = (1000 * burst * interval) as int;
    let per = limit.interval;
    let last = later_of(bucket.last, now);
    let carried = if bucket.per == per { bucket.rem } else { 0 };
    lemma_quotient(((last - bucket.last) * 1000 + carried) as nat, per);
    assert(filled.milli * per + filled.rem <= 1000 * burst * per) by (nonlinear_arith)
        requires
            filled.milli == 1000 * limit.burst && filled.rem == 0 || filled.milli + 1 <= 1000
                * limit.burst && filled.rem < per,
            limit.burst <= burst,
            per >= 1,
    ;
    assert(interval * (filled.milli * per + filled.rem) <= per * budget) by (nonlinear_arith)
        requires
            filled.milli * per + filled.rem <= 1000 * burst * per,
            budget == 1000 * burst * interval,
            interval >= 1,
    ;
    lemma_grants_are_paid(filled, calls, interval, budget, end);
    let count = granted(bucket, calls);
    let elapsed = (end - now) as nat;
    if count > burst {
        let extra = (count - burst) as nat;
        assert(extra * interval <= elapsed) by (nonlinear_arith)
            requires
                count * (1000 * interval) <= 1000 * burst * interval + 1000 * elapsed,
                extra == count - burst,
        ;
        lemma_div_is_ordered((extra * interval) as int, elapsed as int, interval as int);
        lemma_fundamental_div_mod_converse(
            (extra * interval) as int,
            interval as int,
            extra as int,
            0,
        );
    }
}

/// A clock that stands still or goes backwards adds nothing.
pub proof fn lemma_no_time_no_tokens(bucket: Fill, now: nat, limit: Limit)
    requires
        bucket.valid(),
        now <= bucket.last,
        limit.interval >= 1,
    ensures
        bucket.refilled(now, limit).milli <= bucket.milli,
        bucket.refilled(now, limit).last == bucket.last,
{
    let carried = if bucket.per == limit.interval { bucket.rem } else { 0 };
    assert(carried as int / limit.interval as int == 0) by {
        lemma_fundamental_div_mod_converse(carried as int, limit.interval as int, 0, carried as int);
    }
}

} // verus!
