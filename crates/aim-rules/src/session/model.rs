//! The session lifecycle as a state machine, and what holds over whole lives.

use vstd::prelude::*;

use super::Phase;

verus! {

/// One thing that happens to a session.
pub ghost enum Op {
    Attach,
    Detach { stream: u64, now: u64 },
    Tick { now: u64, grace: u64 },
    End,
}

/// A session's phase and the last stream number issued.
pub ghost struct State {
    pub phase: Phase,
    pub issued: u64,
}

pub open spec fn expired(since: u64, now: u64, grace: u64) -> bool {
    now >= since && now - since >= grace
}

impl State {
    /// Only the newest stream can be the attached one.
    pub open spec fn valid(self) -> bool {
        self.phase matches Phase::Attached { stream } ==> stream == self.issued && stream > 0
    }

    pub open spec fn step(self, op: Op) -> State {
        match (op, self.phase) {
            (_, Phase::Gone) => self,
            (Op::Attach, _) => if self.issued == u64::MAX {
                self
            } else {
                let stream = (self.issued + 1) as u64;
                State { phase: Phase::Attached { stream }, issued: stream }
            },
            (Op::Detach { stream, now }, Phase::Attached { stream: current }) => if stream
                == current {
                State { phase: Phase::Detached { since_ms: now }, ..self }
            } else {
                self
            },
            (Op::Tick { now, grace }, Phase::Detached { since_ms }) => if expired(
                since_ms,
                now,
                grace,
            ) {
                State { phase: Phase::Gone, ..self }
            } else {
                self
            },
            (Op::End, _) => State { phase: Phase::Gone, ..self },
            _ => self,
        }
    }

    pub open spec fn run(self, ops: Seq<Op>) -> State
        decreases ops.len(),
    {
        if ops.len() == 0 {
            self
        } else {
            self.step(ops[0]).run(ops.skip(1))
        }
    }
}

/// Gone is final, whatever happens afterwards.
pub proof fn lemma_gone_is_final(state: State, ops: Seq<Op>)
    requires
        state.phase is Gone,
    ensures
        state.run(ops) == state,
    decreases ops.len(),
{
    if ops.len() > 0 {
        lemma_gone_is_final(state.step(ops[0]), ops.skip(1));
    }
}

/// Time alone never ends an attached session.
pub proof fn lemma_attached_never_expires(state: State, ops: Seq<Op>)
    requires
        state.phase is Attached,
        forall|i: int| 0 <= i < ops.len() ==> ops[i] is Tick,
    ensures
        state.run(ops) == state,
    decreases ops.len(),
{
    if ops.len() > 0 {
        assert(ops[0] is Tick);
        lemma_attached_never_expires(state.step(ops[0]), ops.skip(1));
    }
}

/// Once a stream number is no longer attached it never is again, so its
/// owner's reports are ignored forever.
pub proof fn lemma_stale_stream_stays_stale(state: State, ops: Seq<Op>, stale: u64, now: u64)
    requires
        state.valid(),
        stale <= state.issued,
        state.phase != (Phase::Attached { stream: stale }),
    ensures
        state.run(ops).phase != (Phase::Attached { stream: stale }),
        state.run(ops).step(Op::Detach { stream: stale, now }) == state.run(ops),
    decreases ops.len(),
{
    if ops.len() > 0 {
        lemma_stale_stream_stays_stale(state.step(ops[0]), ops.skip(1), stale, now);
    }
}

/// A replaced stream is stale from the moment of its replacement.
pub proof fn lemma_replaced_stream_is_stale(state: State, old_stream: u64, ops: Seq<Op>, now: u64)
    requires
        state.valid(),
        state.phase == (Phase::Attached { stream: old_stream }),
        state.issued < u64::MAX,
    ensures
        ({
            let later = state.step(Op::Attach).run(ops);
            later.step(Op::Detach { stream: old_stream, now }) == later
        }),
{
    lemma_stale_stream_stays_stale(state.step(Op::Attach), ops, old_stream, now);
}

} // verus!
