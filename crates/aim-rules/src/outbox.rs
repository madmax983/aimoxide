//! The bounded, numbered queue of events behind each session's stream.
//!
//! Events are numbered 1, 2, 3... and the newest `cap` of them are kept.  A
//! stream that reconnects says the last number it saw and either gets
//! everything after it, or learns that it needs a snapshot.

use std::collections::VecDeque;

use vstd::prelude::*;

verus! {

/// How a reconnecting stream continues.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resume {
    /// Send every event from this number on.  When it is the number of the
    /// next event, the stream has already seen everything.
    Replay {
        /// The number after the last one seen.
        from: u64,
    },
    /// Something after the last event seen is lost, or that number was never
    /// issued: start again from a snapshot.
    Snapshot,
}

/// Decides how to continue after `last_seen` (0: nothing seen yet) when the
/// events `first..next` are retained.
pub fn resume(first: u64, next: u64, last_seen: u64) -> (how: Resume)
    ensures
        how == spec_resume(first as nat, next as nat, last_seen as nat),
{
    if last_seen < next && first <= last_seen + 1 {
        Resume::Replay { from: last_seen + 1 }
    } else {
        Resume::Snapshot
    }
}

/// A bounded queue of numbered events.
#[derive(Debug)]
pub struct Outbox<T> {
    events: VecDeque<T>,
    next: u64,
    cap: usize,
}

impl<T> Outbox<T> {
    #[verifier::type_invariant]
    spec fn bounded(self) -> bool {
        self@.valid()
    }

    pub closed spec fn view(&self) -> Queue<T> {
        Queue { events: self.events@, next: self.next as nat, cap: self.cap as nat }
    }

    /// An empty outbox that keeps the newest `cap` events (at least one).
    pub fn new(cap: usize) -> (outbox: Self)
        ensures
            outbox@ == Queue::<T>::empty(if cap == 0 { 1 } else { cap as nat }),
    {
        Self { events: VecDeque::new(), next: 1, cap: if cap == 0 { 1 } else { cap } }
    }

    /// The number of the oldest event kept, or of the next event when none is.
    pub fn first(&self) -> (first: u64)
        ensures
            first == self@.first(),
            1 <= first <= self@.next,
    {
        proof {
            use_type_invariant(self);
        }
        self.next - self.events.len() as u64
    }

    /// The number the next event will get.
    pub fn next(&self) -> (next: u64)
        ensures
            next == self@.next,
            next >= 1,
    {
        proof {
            use_type_invariant(self);
        }
        self.next
    }

    /// How many events are kept.
    pub fn len(&self) -> (len: usize)
        ensures
            len == self@.events.len(),
            len <= self@.cap,
    {
        proof {
            use_type_invariant(self);
        }
        self.events.len()
    }

    /// Whether no event is kept.
    pub fn is_empty(&self) -> (empty: bool)
        ensures
            empty == (self@.events.len() == 0),
    {
        self.events.len() == 0
    }

    /// Appends an event, evicting the oldest one when full, and returns its
    /// number.  `None`, with nothing changed, only once 2^64 - 2 events have
    /// been numbered.
    pub fn push(&mut self, event: T) -> (number: Option<u64>)
        ensures
            number is None <==> old(self)@.next == u64::MAX,
            number is None ==> final(self)@ == old(self)@,
            number matches Some(n) ==> {
                &&& n == old(self)@.next
                &&& final(self)@ == old(self)@.push(event)
                &&& final(self)@.event(n as nat) == Some(event)
            },
    {
        proof {
            use_type_invariant(&*self);
        }
        if self.next == u64::MAX {
            return None;
        }
        // Take the outbox apart, leaving a valid empty one behind, so that it
        // is valid at every moment, even if growing the queue panics.
        let (next, cap) = (self.next, self.cap);
        let mut whole = Self { events: VecDeque::new(), next, cap };
        core::mem::swap(self, &mut whole);
        let mut events = whole.events;
        if events.len() >= cap {
            let _ = events.pop_front();
        }
        events.push_back(event);
        *self = Self { events, next: next + 1, cap };
        Some(next)
    }

    /// The event with this number, if it is still kept.
    pub fn get(&self, number: u64) -> (event: Option<&T>)
        ensures
            event is Some <==> self@.first() <= number < self@.next,
            event matches Some(e) ==> self@.event(number as nat) == Some(*e),
    {
        proof {
            use_type_invariant(self);
        }
        let first = self.first();
        if number < first || number >= self.next {
            None
        } else {
            #[allow(clippy::cast_possible_truncation, reason = "below `len()`; proved exact")]
            let index = (number - first) as usize;
            Some(&self.events[index])
        }
    }

    /// Decides how a stream that last saw `last_seen` continues.  After
    /// `Replay { from }`, [`get`](Self::get) has every number in `from..next()`.
    pub fn resume(&self, last_seen: u64) -> (how: Resume)
        ensures
            how == spec_resume(self@.first(), self@.next, last_seen as nat),
            how matches Resume::Replay { from } ==> {
                &&& from == last_seen + 1
                &&& forall|n: nat| from <= n < self@.next ==> #[trigger] self@.event(n) is Some
            },
            how is Snapshot <==> {
                ||| last_seen >= self@.next
                ||| exists|n: nat| last_seen < n && #[trigger] evicted(self@.first(), n)
            },
    {
        proof {
            use_type_invariant(self);
            lemma_snapshot_only_when_needed(self@.first(), self@.next, last_seen as nat);
        }
        resume(self.first(), self.next, last_seen)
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
