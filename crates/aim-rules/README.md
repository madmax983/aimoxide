# aim-rules

The rules of aimoxide that must not break, as ordinary Rust functions verified by
[Verus](https://github.com/verus-lang/verus) ([ADR 0005](../../docs/adr/0005-verified-rules-crate.md)).
No I/O, no clock: time is an argument, in milliseconds.  Nothing public has a
precondition, so code that Verus never sees cannot break a rule.

```sh
verus --crate-type=lib crates/aim-rules/src/lib.rs   # the proofs
cargo test -p aim-rules                              # the same properties, on the compiled code
```

| Theorem | About | What it protects |
|---|---|---|
| `theorem_rate_limit`: any requests in any order, with limits that may change midway, get at most `burst + elapsed / interval` grants | `Bucket::try_take` | nobody floods, and a changing warning level wins no extra messages |
| `lemma_polling_is_free`: reading the clock in between changes nothing | `Bucket::try_take` | an impatient client is not starved by rounding |
| `lemma_no_time_no_tokens` | `Bucket::try_take` | a clock set back hands out no tokens |
| `lemma_slowed`, `lemma_slowed_monotone`: every point slows, more points never speed up | `Rate::slowed` | warnings have an effect from the first one |
| `is_full`'s postcondition: a full bucket equals a new one | `Bucket::is_full` | idle addresses can be forgotten |
| `lemma_decay_antitone`, `lemma_decay_composes` | `decayed` | levels only fall with time, one point a minute |
| `lemma_observations_are_free`: settling a level any number of times does not change it later | `Level::at`, `Level::raise` | looking at a buddy does not change their level |
| `raise`'s postcondition: at most 100, never lower | `raise`, `Level::raise` | the level stays a percentage |
| `lemma_push`, `lemma_history`: event `n` is the `n`th pushed, the newest `cap` are kept | `Outbox::push`, `Outbox::get` | numbers are never reused, memory is bounded |
| `lemma_replay_is_complete`: a replay starts at `last_seen + 1` and all of it is kept | `resume`, `Outbox::resume` | a reconnect neither loses nor repeats an IM |
| `lemma_snapshot_only_when_needed`: a snapshot exactly when an event is lost or the number was never issued | `resume`, `Outbox::resume` | a reconnect does not reset the desktop needlessly |
| `lemma_symmetric`, `lemma_block_hides_both`, `lemma_buddies_only` | `permits`, `visible` | a block works both ways; "buddies only" means it |
| `lemma_gone_is_final`, `lemma_attached_never_expires`, `tick`'s postcondition | `Lifecycle` | a session ends once, and only after the whole grace period |
| `lemma_stale_stream_stays_stale`, `lemma_replaced_stream_is_stale` | `Lifecycle::detach` | the late death of an old stream does not sign off the new one |

Specifications and proofs are in each module's `model.rs` (and `bucket/theorems.rs`),
which a cargo build leaves out.  Trusted, not proved: `vstd`'s specification of
`VecDeque`, and that callers pass the time and the settings they mean.
