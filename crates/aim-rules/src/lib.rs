//! The invariants of aimoxide, as code verified by Verus (ADR 0005).
//!
//! Every function here is ordinary Rust that `cargo build` compiles as is; the
//! `requires`, `ensures` and `proof fn` parts of the `verus!` blocks are erased.
//! Nothing public has a precondition: a caller that Verus never sees cannot
//! break an invariant, because arguments are clamped and state is private.
//!
//! | Module | Rule |
//! |---|---|
//! | [`warning`] | the warning level: raised by steps, capped, decaying a point a minute |
//! | [`bucket`] | rate limits, and how a warning level slows them |
//! | [`outbox`] | the numbered event queue: resume without a gap, or ask for a snapshot |
//! | [`visibility`] | who can see whom |
//! | [`session`] | attached, detached, gone |

pub mod bucket;
pub mod outbox;
pub mod session;
pub mod visibility;
pub mod warning;
