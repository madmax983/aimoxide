//! The life of a session: attached to a stream, detached for up to the grace
//! period, gone.
//!
//! Each attach issues a new stream number.  A stream that dies reports its own
//! number, so the late report of a replaced stream cannot detach its successor.

use vstd::prelude::*;

verus! {

/// Where a session is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// A stream is connected.
    Attached {
        /// The number of that stream.
        stream: u64,
    },
    /// No stream; the session ends if none comes in time.
    Detached {
        /// When the last stream went away, or the sign-on if there was none.
        since_ms: u64,
    },
    /// Over.  Nothing brings it back.
    Gone,
}

/// The lifecycle of one session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lifecycle {
    phase: Phase,
    issued: u64,
}

impl Lifecycle {
    #[verifier::type_invariant]
    spec fn newest_stream_is_attached(self) -> bool {
        self@.valid()
    }

    pub closed spec fn view(&self) -> State {
        State { phase: self.phase, issued: self.issued }
    }

    /// Signed on at `now_ms`, waiting for the first stream.
    pub fn new(now_ms: u64) -> (session: Self)
        ensures
            session@ == (State { phase: Phase::Detached { since_ms: now_ms }, issued: 0 }),
    {
        Self { phase: Phase::Detached { since_ms: now_ms }, issued: 0 }
    }

    /// The current phase.
    pub fn phase(&self) -> (phase: Phase)
        ensures
            phase == self@.phase,
    {
        self.phase
    }

    /// Whether the session is over.
    pub fn is_gone(&self) -> (gone: bool)
        ensures
            gone == (self@.phase is Gone),
    {
        matches!(self.phase, Phase::Gone)
    }

    /// Connects a new stream, replacing any older one, and returns its number.
    /// `None` when the session is gone (or has had 2^64 streams).
    pub fn attach(&mut self) -> (stream: Option<u64>)
        ensures
            final(self)@ == old(self)@.step(Op::Attach),
            stream is None <==> old(self)@.phase is Gone || old(self)@.issued == u64::MAX,
            stream matches Some(new) ==> {
                &&& new > old(self)@.issued
                &&& final(self)@.phase == Phase::Attached { stream: new }
            },
    {
        if self.is_gone() || self.issued == u64::MAX {
            return None;
        }
        let stream = self.issued + 1;
        *self = Self { phase: Phase::Attached { stream }, issued: stream };
        Some(stream)
    }

    /// Reports that `stream` went away.  Returns whether it was the attached one;
    /// otherwise nothing changes.
    pub fn detach(&mut self, stream: u64, now_ms: u64) -> (detached: bool)
        ensures
            final(self)@ == old(self)@.step(Op::Detach { stream, now: now_ms }),
            detached == (old(self)@.phase == Phase::Attached { stream }),
            !detached ==> final(self)@ == old(self)@,
    {
        match self.phase {
            Phase::Attached { stream: current } if current == stream => {
                *self = Self {
                    phase: Phase::Detached { since_ms: now_ms },
                    issued: self.issued,
                };
                true
            },
            _ => false,
        }
    }

    /// Ends the session if it has been detached for `grace_ms`.  Returns
    /// whether this call ended it, so that it is announced once.
    pub fn tick(&mut self, now_ms: u64, grace_ms: u64) -> (ended: bool)
        ensures
            final(self)@ == old(self)@.step(Op::Tick { now: now_ms, grace: grace_ms }),
            ended == (old(self)@.phase matches Phase::Detached { since_ms } && expired(
                since_ms,
                now_ms,
                grace_ms,
            )),
            ended ==> final(self)@.phase is Gone,
            !ended ==> final(self)@ == old(self)@,
    {
        match self.phase {
            Phase::Detached { since_ms } if now_ms >= since_ms && now_ms - since_ms >= grace_ms => {
                self.end();
                true
            },
            _ => false,
        }
    }

    /// Ends the session: a sign-off, a kick, a sign-on elsewhere.
    pub fn end(&mut self)
        ensures
            final(self)@ == old(self)@.step(Op::End),
            final(self)@.phase is Gone,
    {
        *self = Self { phase: Phase::Gone, issued: self.issued };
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
