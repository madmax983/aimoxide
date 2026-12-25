# ADR 0003: Messages are relayed, never stored

* Status: accepted
* Date: 2026-12-24

## Decision

IM text exists only in the recipient's in-memory outbox and is never logged or written to disk.  The recipient must be signed on, as in the
original.  Accounts, buddy lists, block lists and profiles are stored.

## Consequences

* Nothing to leak, subpoena or migrate; no history across devices.  The browser keeps open conversations for the life of the tab.
* A server restart loses undelivered messages, at most seconds' worth.
* Moderation relies on warnings, blocks and bans, not on message content.
