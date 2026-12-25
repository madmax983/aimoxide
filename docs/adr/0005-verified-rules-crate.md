# ADR 0005: The critical rules are verified code, not verified models

* Status: accepted
* Date: 2026-12-24

## Context

aoloxide proves properties of standalone models in `verus/`, which can drift from the code they describe.

## Decision

`aim-rules` holds the few invariants worth proving as executable functions inside `verus! { }`.  `cargo build` compiles
that source as ordinary Rust (the macro erases specs), and CI runs Verus on the same files.  The crate has no I/O and no dependency but `vstd`, and
`aim-core` may not reimplement what it provides.

## Consequences

* What is proved is what runs; the glue around it is covered by tests and property tests.
* Verus and `vstd` release together and break often: `vstd` is pinned for `cargo build`, while CI verifies with the newest Verus and the `vstd` it bundles.
