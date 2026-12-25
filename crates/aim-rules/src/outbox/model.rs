//! The outbox as a sequence, and what holds after any history of pushes.

use vstd::prelude::*;

use super::Resume;

verus! {

pub open spec fn spec_resume(first: nat, next: nat, last_seen: nat) -> Resume {
    if last_seen < next && first <= last_seen + 1 {
        Resume::Replay { from: (last_seen + 1) as u64 }
    } else {
        Resume::Snapshot
    }
}

pub open spec fn retained(first: nat, next: nat, number: nat) -> bool {
    first <= number < next
}

pub open spec fn evicted(first: nat, number: nat) -> bool {
    1 <= number < first
}

/// A replay starts right after the last event seen, and all of it is retained:
/// no gap, nothing repeated.
pub proof fn lemma_replay_is_complete(first: nat, next: nat, last_seen: nat)
    requires
        next <= u64::MAX,
        spec_resume(first, next, last_seen) is Replay,
    ensures
        spec_resume(first, next, last_seen)->from == last_seen + 1,
        forall|n: nat| last_seen < n < next ==> #[trigger] retained(first, next, n),
        last_seen + 1 <= next,
{
}

/// A snapshot is asked for exactly when an issued event after `last_seen` was
/// evicted, or `last_seen` was never issued.
pub proof fn lemma_snapshot_only_when_needed(first: nat, next: nat, last_seen: nat)
    requires
        1 <= first <= next,
    ensures
        spec_resume(first, next, last_seen) is Snapshot <==> {
            ||| last_seen >= next
            ||| exists|n: nat| last_seen < n && #[trigger] evicted(first, n)
        },
{
    if first > last_seen + 1 {
        assert(evicted(first, last_seen + 1));
    }
}

/// An outbox as a mathematical object: `events[i]` has number `first() + i`.
pub ghost struct Queue<T> {
    pub events: Seq<T>,
    pub next: nat,
    pub cap: nat,
}

impl<T> Queue<T> {
    pub open spec fn empty(cap: nat) -> Self {
        Queue { events: Seq::empty(), next: 1, cap }
    }

    pub open spec fn valid(self) -> bool {
        &&& self.cap >= 1
        &&& self.events.len() <= self.cap
        &&& self.events.len() < self.next
    }

    pub open spec fn first(self) -> nat {
        (self.next - self.events.len()) as nat
    }

    /// The event with a number, if it is retained.
    pub open spec fn event(self, number: nat) -> Option<T> {
        if self.first() <= number < self.next {
            Some(self.events[number - self.first()])
        } else {
            None
        }
    }

    pub open spec fn push(self, event: T) -> Self {
        let kept = if self.events.len() >= self.cap {
            self.events.skip(1)
        } else {
            self.events
        };
        Queue { events: kept.push(event), next: self.next + 1, cap: self.cap }
    }

    pub open spec fn push_all(self, events: Seq<T>) -> Self
        decreases events.len(),
    {
        if events.len() == 0 {
            self
        } else {
            self.push_all(events.drop_last()).push(events.last())
        }
    }
}

/// One push keeps the bound, moves the numbers on, evicts at most the oldest
/// event, and renumbers nothing.
pub proof fn lemma_push<T>(queue: Queue<T>, event: T)
    requires
        queue.valid(),
    ensures
        queue.push(event).valid(),
        queue.push(event).next == queue.next + 1,
        queue.first() <= queue.push(event).first() <= queue.first() + 1,
        queue.push(event).first() > queue.first() ==> queue.events.len() == queue.cap,
        queue.push(event).event(queue.next) == Some(event),
        forall|n: nat|
            queue.push(event).first() <= n < queue.next ==> #[trigger] queue.push(event).event(n)
                == queue.event(n),
{
}

/// The numbering theorem: after any history of pushes, event `n` is the `n`th
/// one pushed, and the newest `cap` (or all of them) are there.
pub proof fn lemma_history<T>(cap: nat, history: Seq<T>)
    requires
        cap >= 1,
    ensures
        ({
            let queue = Queue::empty(cap).push_all(history);
            &&& queue.valid()
            &&& queue.cap == cap
            &&& queue.next == history.len() + 1
            &&& queue.events.len() == if history.len() < cap { history.len() } else { cap }
            &&& forall|n: nat|
                queue.first() <= n < queue.next ==> #[trigger] queue.event(n) == Some(
                    history[n - 1],
                )
        }),
    decreases history.len(),
{
    if history.len() > 0 {
        let before = Queue::empty(cap).push_all(history.drop_last());
        lemma_history(cap, history.drop_last());
        lemma_push(before, history.last());
        let queue = Queue::empty(cap).push_all(history);
        assert forall|n: nat| queue.first() <= n < queue.next implies #[trigger] queue.event(n)
            == Some(history[n - 1]) by {
            if n < before.next {
                assert(queue.event(n) == before.event(n));
            }
        }
    }
}

} // verus!
