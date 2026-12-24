# aimoxide

A late-90s style instant messenger that runs on
[aoloxide](https://github.com/madmax983/aoloxide), the Rust port of AOLserver.  Buddy list,
away messages, warning levels, door sounds, and a crab that tells knock-knock jokes.

![The desktop: a buddy list, a chat with a friend, and a chat with SmarterCrab](docs/img/desktop.png)

- **Buddy list** with groups, presence, idle time and away messages that answer for you.
- **IMs** with fonts, colours, smileys and "is typing".  They are
  [never stored](docs/adr/0003-messages-are-not-stored.md), on disk or in the log.
- **Warn** people who deserve it, block the ones who really do, or appear only to your buddies.
- **SmarterCrab**, a bot written in [200 lines of Tcl](home/modules/tcl/nsaim/bot.tcl).
- A draggable desktop in the browser, [one window at a time on a phone](docs/img/phone.png).  No framework, no build step.

## Quick start

```sh
sudo apt-get install tcl8.6-dev
./run-dev.sh
```

Open <http://localhost:8000> in two browser profiles, register two screen names, and say hi.

## How it works

```mermaid
flowchart LR
    B[browser desktop] -->|"POST /api/* (JSON)"| P[connection threads]
    B -->|"GET /api/stream (SSE)"| P
    P -->|hands the socket over| T[one tokio task per session]
    P --> H["Hub (aim-core)"]
    H -->|events| T -->|events| B
    H --> R["aim-rules, verified by Verus"]
    P --> S[(SQLite: accounts, lists)]
    P -->|IM to the bot| K[bot.tcl]
```

AOLserver gives every connection a thread.  A messenger needs a connection per person that stays open
all evening, so a stream's socket is
[taken from its thread](docs/adr/0002-sse-over-released-sockets.md) once the headers are out.  A thousand
people signed on take about 70 MB, on one processor and ten threads.

| Path | What |
|---|---|
| `crates/aim-rules` | warning levels, rate limits, resuming a stream, who sees whom, sessions: proved with [Verus](https://github.com/verus-lang/verus) |
| `crates/aim-core` | everything that is live, as one state machine without I/O or a clock |
| `crates/nsaim` | the aoloxide module: SQLite, HTTP API, streams, `aim` Tcl command |
| `crates/aimoxide` | the server binary |
| `home/` | pages, JavaScript, artwork, the bot |
| `e2e/` | browser tests |

[docs/design.md](docs/design.md) is the full contract, [docs/adr/](docs/adr) has the reasons, and
[CLAUDE.md](CLAUDE.md) the commands for tests, proofs and coverage.

## Deploy

It runs on one small Fly.io machine: [docs/operations.md](docs/operations.md) has the first deploy, deploys from
GitHub, backups, and the control port.

## Not AOL

An affectionate tribute.  aimoxide is not affiliated with AOL, Yahoo or anyone else, does not speak to
their services, and uses none of their code, names, artwork or sounds.

Licensed like aoloxide, MPL-1.1 or GPL-2.0-or-later: see [LICENSE](LICENSE).
