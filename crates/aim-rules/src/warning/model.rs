//! The decay of a warning level, and why reading it is free.

use vstd::prelude::*;

verus! {

pub open spec fn spec_raise(level: nat, anonymous: bool) -> nat {
    let raised = level + if anonymous { 10nat } else { 20nat };
    if raised > 100 { 100 } else { raised }
}

pub open spec fn spec_decayed(level: nat, elapsed: nat) -> nat {
    let lost = elapsed / 60_000;
    if lost >= level { 0 } else { (level - lost) as nat }
}

/// The time from `since` to `now`; none when the clock went backwards.
pub open spec fn span(since: nat, now: nat) -> nat {
    if now > since { (now - since) as nat } else { 0 }
}

/// A warning level as an observer sees it.
pub ghost struct Points {
    pub points: nat,
    pub since: nat,
}

impl Points {
    pub open spec fn at(self, now: nat) -> nat {
        spec_decayed(self.points, span(self.since, now))
    }

    /// The same level measured from later: whole minutes become lost points, and
    /// the started minute stays on the clock.
    pub open spec fn settled(self, now: nat) -> Points {
        Points {
            points: self.at(now),
            since: self.since + span(self.since, now) / 60_000 * 60_000,
        }
    }

    pub open spec fn raised(self, now: nat, anonymous: bool) -> Points {
        let settled = self.settled(now);
        Points {
            points: spec_raise(settled.points, anonymous),
            since: if settled.points == 0 { now } else { settled.since },
        }
    }
}

/// Waiting longer never leaves a higher level.
pub proof fn lemma_decay_antitone(level: nat, sooner: nat, later: nat)
    requires
        sooner <= later,
    ensures
        spec_decayed(level, later) <= spec_decayed(level, sooner),
{
}

/// Two decays in a row, the second carrying what the first left of its last
/// minute, are one decay.
pub proof fn lemma_decay_composes(level: nat, first: nat, second: nat)
    ensures
        spec_decayed(spec_decayed(level, first), first % 60_000 + second) == spec_decayed(
            level,
            first + second,
        ),
{
}

/// Settling a level at any moment does not change what is seen later.
pub proof fn lemma_settling_is_invisible(level: Points, now: nat, later: nat)
    requires
        now <= later,
    ensures
        level.settled(now).at(later) == level.at(later),
{
    lemma_decay_composes(level.points, span(level.since, now), (later - now) as nat);
}

pub open spec fn settle_all(level: Points, times: Seq<nat>) -> Points
    decreases times.len(),
{
    if times.len() == 0 {
        level
    } else {
        settle_all(level.settled(times[0]), times.skip(1))
    }
}

/// However often, and at whatever moments up to `end`, a level is settled, it
/// reads the same at `end`.
pub proof fn lemma_observations_are_free(level: Points, times: Seq<nat>, end: nat)
    requires
        forall|i: int| 0 <= i < times.len() ==> times[i] <= end,
    ensures
        settle_all(level, times).at(end) == level.at(end),
    decreases times.len(),
{
    if times.len() > 0 {
        assert(times[0] <= end);
        lemma_settling_is_invisible(level, times[0], end);
        lemma_observations_are_free(level.settled(times[0]), times.skip(1), end);
    }
}

} // verus!
