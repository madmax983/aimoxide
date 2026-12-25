# CLAUDE.md

aimoxide: a late-90s style instant messenger on aoloxide (AOLserver in Rust).
`docs/design.md` is the contract between the crates and the browser client:
change it first, then the code.  Decisions are in `docs/adr/`.

## Layout

| Path | What |
|---|---|
| `crates/aim-rules` | invariants as verified exec code (`verus!`), no I/O |
| `crates/aim-core` | `ScreenName`, events, `Hub` (all live state; synchronous, time is an argument) |
| `crates/nsaim` | aoloxide module: SQLite store, `/api/*`, SSE streams, `aim` Tcl command |
| `crates/aimoxide` | the server binary |
| `home/` | server home: ADP pages, JS, CSS, `modules/tcl/nsaim/bot.tcl` |
| `nsconfig.tcl` | config, driven by environment variables |
| `e2e/` | Playwright tests against the real server |

## Commands

```sh
sudo apt-get install tcl8.6-dev
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
node --test 'home/servers/aim/pages/js/test/*.test.js'
./run-dev.sh                       # http://localhost:8000
(cd e2e && npm ci && npx playwright install chromium && npx playwright test)  # while the server runs
verus --crate-type=lib crates/aim-rules/src/lib.rs
cargo llvm-cov --workspace --summary-only --fail-under-lines 85
git config core.hooksPath .githooks
```

## Rules

* An invariant that `aim-rules` proves is never reimplemented elsewhere.
* The Hub never reads a clock and never does I/O.  Never hold its lock across
  either, or across script evaluation.
* IM text never reaches the log or the disk.
* User content is text: no HTML in, none out; the client uses `textContent`,
  never `innerHTML`.  User text reaches Tcl only as a word (`eval_words`).
* An invisible, offline and unknown screen name must look the same to a client.
* No `unwrap()`/`expect()` in production code.
* Take the socket from a connection only after its headers are flushed; never
  hold `conn_mut()` across a call that may re-enter.
* All artwork, names and sounds are original.  Never add AOL's or anyone else's
  logos, mascots or recordings.
