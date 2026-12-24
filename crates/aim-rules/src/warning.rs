//! The warning level: 0 to 100 %, raised when someone is warned and decaying
//! one point a minute.

use vstd::prelude::*;

verus! {

/// The highest warning level, at which a person cannot send IMs.
pub const MAX: u8 = 100;

/// How much a signed warning adds.
pub const STEP: u8 = 20;

/// How much an anonymous warning adds.
pub const ANONYMOUS_STEP: u8 = 10;

/// How long one point takes to decay.
pub const POINT_MS: u64 = 60_000;

/// The level after one more warning, never above [`MAX`].
pub fn raise(level: u8, anonymous: bool) -> (raised: u8)
    ensures
        raised == spec_raise(level as nat, anonymous),
        raised <= MAX,
        level <= MAX ==> raised >= level,
        level < MAX ==> raised > level,
{
    let step = if anonymous { ANONYMOUS_STEP } else { STEP };
    if level >= MAX - step { MAX } else { level + step }
}

/// The level after `elapsed_ms` without another warning.
pub fn decayed(level: u8, elapsed_ms: u64) -> (left: u8)
    ensures
        left == spec_decayed(level as nat, elapsed_ms as nat),
        left <= level,
{
    let lost = elapsed_ms / POINT_MS;
    if lost >= u64::from(level) {
        0
    } else {
        #[allow(clippy::cast_possible_truncation, reason = "less than `level`; proved exact")]
        let lost = lost as u8;
        level - lost
    }
}

/// Whether a person at this level may send IMs.
pub fn may_send(level: u8) -> (allowed: bool)
    ensures
        allowed == (level < MAX),
{
    level < MAX
}

/// A person's warning level and the time from which it decays.
///
/// Reading it never changes it, so how often it is read cannot matter; raising
/// it keeps the minute already begun.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Level {
    points: u8,
    since_ms: u64,
}

impl Level {
    #[verifier::type_invariant]
    spec fn capped(self) -> bool {
        self.points <= MAX
    }

    pub closed spec fn view(&self) -> Points {
        Points { points: self.points as nat, since: self.since_ms as nat }
    }

    /// Never warned.
    pub fn new() -> (level: Self)
        ensures
            level@ == (Points { points: 0, since: 0 }),
            forall|now: nat| #[trigger] level@.at(now) == 0,
    {
        Self { points: 0, since_ms: 0 }
    }

    /// The level at `now_ms`, 0 to [`MAX`].
    pub fn at(&self, now_ms: u64) -> (level: u8)
        ensures
            level == self@.at(now_ms as nat),
            level <= MAX,
    {
        proof {
            use_type_invariant(self);
        }
        decayed(self.points, now_ms.saturating_sub(self.since_ms))
    }

    /// Adds one warning at `now_ms` and returns the new level.
    pub fn raise(&mut self, now_ms: u64, anonymous: bool) -> (level: u8)
        ensures
            final(self)@ == old(self)@.raised(now_ms as nat, anonymous),
            level == final(self)@.at(now_ms as nat),
            level == spec_raise(old(self)@.at(now_ms as nat), anonymous),
            level <= MAX,
    {
        let before = self.at(now_ms);
        let minutes = now_ms.saturating_sub(self.since_ms) / POINT_MS;
        let since_ms = if before == 0 { now_ms } else { self.since_ms + minutes * POINT_MS };
        let points = raise(before, anonymous);
        *self = Self { points, since_ms };
        points
    }
}

} // verus!

// The specifications and theorems; a cargo build has none of this.
#[cfg(verus_keep_ghost)]
mod model;
#[cfg(verus_keep_ghost)]
pub use model::*;

#[cfg(test)]
mod tests;
