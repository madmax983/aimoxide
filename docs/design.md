# aimoxide design

An instant messenger in the style of the late 1990s, served by
[aoloxide](https://github.com/madmax983/aoloxide) (AOLserver 4.5 in Rust).
This document is the contract between the crates and the browser client.
Decisions and their reasons are in [adr/](adr).

## Shape

```mermaid
flowchart LR
    B[browser desktop] -->|"POST /api/* (JSON)"| P[conn thread pool]
    B -->|"GET /api/stream (SSE)"| P
    P -->|"hands the socket over"| T["tokio stream task<br/>(one per session)"]
    P --> H["Hub (aim-core)<br/>presence, IMs, warnings"]
    H -->|"outbox + wakeup"| T
    T -->|events| B
    P --> S[("SQLite<br/>accounts, buddy lists")]
    H --> R["aim-rules<br/>(verified by Verus)"]
    P -->|"IM to the bot"| K["bot.tcl"]
```

| Crate | Role | I/O? |
|---|---|---|
| `aim-rules` | the invariants: warning level, rate limiting, outbox resume, visibility. Exec code verified by Verus | none |
| `aim-core` | `ScreenName`, `Style`, events, and `Hub`: the whole live world as a synchronous state machine; time is an argument | none |
| `nsaim` | the aoloxide module: SQLite store, HTTP API, SSE streams, `aim` Tcl command, bot plumbing | yes |
| `aimoxide` | the server binary: aoloxide's modules + `nsaim` | yes |
| `home/` | `nsconfig.tcl`'s server home: ADP pages, JS, CSS, `bot.tcl` | |

Dependencies point down the table's first three rows only:
`aimoxide → nsaim → aim-core → aim-rules`.

## Vocabulary and rules

**Screen name.** 3–16 characters: ASCII letters, digits and single interior
spaces, starting with a letter.  Its *key* is the name lowercased with spaces
removed (at least 3 characters); names with the same key are the same person
(`Sk8er Boi` = `sk8erboi`).  Display form is what was registered.  Reserved
keys (the bot, `admin`, `system`, `aimoxide`, ...) cannot be registered.

**Session.** Signing on creates the one session of a screen name; signing on
again elsewhere ends the older one (`bye: signed_on_elsewhere`).  A session has
at most one *stream*; a newer stream replaces the older (`bye: replaced`).  A
session with no stream for 20 s (`grace`) signs off.  Sessions live in memory
only.

**Outbox.** Each session has a bounded queue (256) of events numbered 1, 2, 3...
A stream that reconnects with `Last-Event-ID` for `n` gets everything after `n`
with no gap, or, when that is no longer in the queue or belongs to an earlier session, a fresh `hello` snapshot.
Browsers send that header only when they reconnect by themselves.  A page that opens a new stream (loaded
again, or giving up on a dead one) asks for `/api/stream?after=n` instead and gets a `hello` *and* everything
after `n`, because what the server wrote may have died on the way.

**Visibility.** A *permits* B unless A blocks B, or A's privacy is `buddies` and
B is not on A's buddy list.  A and B are *visible* to each other only when each
permits the other.  Everything between two people (presence, IM, typing, info,
warnings) requires visibility; an invisible, offline or non-existent screen
name are indistinguishable (`not_online`).

**Warning level.** 0–100 %.  A warning adds 20, an anonymous one 10.  You may
warn someone only if they have sent you an (non-automatic) IM since you last
warned them.  Levels decay 1 point a minute, and survive signing off (kept by
key, in memory).  A higher level slows the IM rate limit; at 100 % you cannot
send IMs.

**Rate limits.** Token buckets, integer arithmetic in milli-tokens.
IMs: burst 10, one per second at level 0, interval × (1 + level/25).
Other session POSTs: burst 60, 5/s.  Typing notices over the limit are dropped
silently.  Per client address (IPv6 by /64): sign-on burst 10 then 1/6 s,
registration burst 5 then 1/600 s; a password check of someone signed on
(`/api/password`, `/api/delete`) counts as a sign-on.  At most two passwords are
hashed at a time and four requests wait for it; the next gets 503.

**Away.** An away person can still receive IMs.  The first IM from each sender in an
away period is answered automatically with the away message (`auto: true`).
Automatic messages never trigger automatic messages.  `%n` (reader's screen
name), `%d` (date) and `%t` (time) are expanded by the *reader's client*, for
away messages and profiles.

**Privacy of messages.** IM text is relayed, never written to disk or to the log.
There are no offline messages: the recipient must be signed on.

**Text is text.** The server never accepts or produces HTML in user content.
Formatting is a separate, validated `style` object for the whole message.  The client
renders with `textContent`.

Limits: IM 1–2000 characters, away message 1–1024, profile 0–1024, buddies 500, groups
50, blocks 500, group name 1–32, password 8–128 characters.  Control characters
other than `\n` and `\t` are rejected in all of them.

## HTTP API

All paths under `/api/`.  Bodies are JSON, at most 64 KiB, `Content-Type:
application/json`, and every POST must carry `X-Aimoxide: 1` (a header a
cross-site form cannot set), else 403 `bad_request_origin`.  Responses are JSON with
`Cache-Control: no-store`.  Success is 200.  Errors are

```json
{"error": "not_online", "message": "Sk8er Boi is not currently signed on."}
```

`message` is ready to show.  Codes: `bad_request` 400, `not_signed_on` 401,
`invalid_credentials` 401, `bad_request_origin` 403, `banned` 403, `registration_closed` 403,
`invalid_invite` 403, `forbidden` 403, `not_found` 404, `not_online` 404, `method_not_allowed`
405, `name_taken` 409, `conflict` 409, `limit_reached` 409, `too_large` 413, `rate_limited` 429,
`server_error` 500, `unavailable` 503.

The session cookie is `aimsid` (`__Host-aimsid` when secure cookies are on):
256 random bits, `HttpOnly; SameSite=Strict; Path=/`.

| Request | Body | Response |
|---|---|---|
| `GET /api/session` | | `{signedOn, screenName\|null, registration: "open"\|"invite"\|"closed", online: <count>, bot: "<name>"}` (never 401) |
| `POST /api/register` | `{screenName, password, invite?}` | `{screenName}`; does not sign on |
| `POST /api/signon` | `{screenName, password}` | `{screenName}` + cookie |
| `POST /api/signoff` | `{}` | `{}` + cookie cleared |
| `GET /api/stream` | `?after=ID`, optional | SSE, below; 401 if not signed on |
| `POST /api/im` | `{to, text, style?}` | `{id, at, to}` (`to` in display form); the sender renders its own copy |
| `POST /api/typing` | `{to, state: "typing"\|"paused"\|"stopped"}` | `{}` (also when dropped or not visible) |
| `POST /api/away` | `{message: string\|null}` | `{}` |
| `POST /api/idle` | `{idle: bool, seconds?}` | `{}`; `seconds` already idle |
| `POST /api/warn` | `{screenName, anonymous: bool}` | `{screenName, level}`; 403 `forbidden` when not entitled |
| `POST /api/block` | `{screenName, blocked: bool}` | `{}` |
| `POST /api/privacy` | `{mode: "everyone"\|"buddies"}` | `{}` |
| `POST /api/buddies` | `{action, ...}` below | `{}` |
| `GET /api/info?screenName=` | | `{screenName, profile, status, awayMessage, idleSince, warning, signedOnAt, memberSince}` |
| `POST /api/profile` | `{profile}` | `{}` |
| `POST /api/password` | `{current, new}` | `{}` |
| `POST /api/delete` | `{password}` | `{}` + cookie cleared; the account and its lists are gone |
| `GET /healthz` | | `ok` (text), 503 when the database is unusable |

`/api/buddies` actions: `add {screenName, group}` (creates the group),
`remove {screenName}`, `move {screenName, group}`, `addGroup {group}`,
`removeGroup {group}` (must be empty, else 409 `conflict`),
`renameGroup {group, to}`.  A buddy is in exactly one group.  Any well-formed screen name can
be added; a name that does not exist is just never online.
New accounts start with groups `Buddies`, `Family`, `Co-Workers` and the bot in `Buddies`.

Times are integer milliseconds since the epoch.

`style`: `{bold, italic, underline: bool, color: "#rrggbb"|null, background: "#rrggbb"|null, size: 1..7, font: one of
"Arial","Times New Roman","Courier New","Comic Sans MS","Verdana","Georgia"|null}`; all
optional on input, always complete on output (defaults `false`, `null`, `3`).
Unknown fields and values are 400.

## Event stream

`text/event-stream`; each event is `id: <session>-<n>` (opaque to
the client), `event: <type>`, `data: <one
line of JSON>`.  A comment line every 15 s keeps proxies from idling the connection.

| Event | Data |
|---|---|
| `hello` | `{me, groups, blocked: [name], serverTime, motd, missed: bool}`: full snapshot, replaces all client state except open conversations; first event of a fresh stream. `missed` = events were lost before it |
| `self` | `me`: `{screenName, warning, awayMessage\|null, idleSince\|null, privacy, profile, signedOnAt}` |
| `roster` | `{groups, blocked}` after a list change, once for changes in quick succession: `groups: [{name, buddies: [<buddy>]}]` |
| `presence` | `<buddy>`: `{screenName, status: "online"\|"away"\|"offline", awayMessage\|null, idleSince\|null, warning, signedOnAt\|null}` |
| `im` | `{id, from, text, style, auto: bool, at, warning}` (`warning`: sender's level) |
| `typing` | `{from, state}` |
| `warned` | `{level, by: name\|null}` (`null` = anonymous); a `self` event follows |
| `notice` | `{text}`: administrator broadcast |
| `bye` | `{reason, message}`; the stream then closes and the client must not reconnect. Reasons: `signed_on_elsewhere`, `replaced`, `signed_off`, `kicked`, `server_shutdown` |

`me` with privacy: `"everyone"|"buddies"`.  A buddy that is offline or not visible has `status:
"offline"`, nulls and `warning: 0`.  Presence is sent only when the view of that buddy changed.

`hello` carries the id of the last event the session has already been sent, and undelivered
events follow it, so a page reload never loses an IM.  When a resume point is still queued there
is no `hello`: missed events simply follow.

The state in `self` and `roster` is that of the moment they are sent, and of several that wait
only the last is sent; so numbers can be left out.  While nobody is connected typing notices are
not kept, except the `stopped` that closes an open one.

The client uses `EventSource`.  On a fatal error it asks `GET /api/session`: signed on
means reconnect, otherwise show Sign On.

## The bot

`SmarterCrab` (configurable) is always online and cannot be warned; it can be blocked like
anyone, and it never initiates.  An IM to it calls the Tcl proc
`aimbot::reply <from> <text>` (in `modules/tcl/nsaim/bot.tcl`) and its result
is sent back as an IM after a short typing notice.  User text is only ever passed as a *word*
(`eval_words`), never evaluated.

## `aim` Tcl command

For ADP pages, `bot.tcl` and the control port (`nscp`):
`aim count`, `aim online` (list), `aim stats` (key/value list: `online`, `peak`, `accounts`, `ims`,
`signons`, `uptime`), `aim whois name` (key/value list), `aim kick name ?reason?`,
`aim ban name`, `aim unban name`, `aim resetpassword name` (gives them a random one and returns it),
`aim broadcast text`.  Bot: `aim botname`.

## Module configuration

Section `ns/server/S/module/nsaim`:

| Parameter | Default | |
|---|---|---|
| `database` | `<home>/aim.db` | SQLite file |
| `securecookies` | `false` | `Secure` + `__Host-` prefix, and HSTS |
| `clientipheader` | (none) | header holding the client address; set only behind a proxy that overwrites it |
| `registration` | `open` | `open`, `invite`, `closed` |
| `invitecode` | (none) | required by `invite`; an `invite` server without a code refuses to start |
| `maxsessions` | `2000` | sign-ons over this get 503 |
| `botname` | `SmarterCrab` | empty disables the bot |
| `motd` | (none) | shown at sign-on |
| `grace` | `20` | seconds a session lives without a stream; lowered by tests |

The module also adds security headers to every response (CSP allowing only same-origin
script, style, connections; `img-src 'self' data:`; no framing; `nosniff`; `no-referrer`).

## Database

SQLite through `rusqlite` (the version `nsdb` links), WAL, `foreign_keys=ON`, migrations by
`user_version`: `accounts(id, key unique, name, pwhash, profile, privacy, banned, created_at,
last_signon)`, `groups(account, name, pos)`, `buddies(account, key, name, grp, pos)`,
`blocks(account, key, name)`.  Passwords are Argon2id (19 MiB, t=2, p=1), at
most 2 hashes at a time; a sign-on for an unknown name costs the same as a wrong password.
