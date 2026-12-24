# ADR 0001: aimoxide is an aoloxide module plus pages

* Status: accepted
* Date: 2026-12-24

## Context

aimoxide exists to put a real application on aoloxide.  AOLserver applications were C modules
for the hot paths and Tcl/ADP for everything people wanted to change on a running site.

## Decision

* The messenger is a module, `nsaim`, linked into our own binary with a custom
  `ModuleRegistry` (aoloxide ADR 0004).  It uses only aoloxide's public API, pinned by revision.
* Protocol, state and storage are Rust.  Pages are ADP.  The bot's personality is Tcl, and the
  `aim` command gives Tcl (including the `nscp` control port) the administrative operations.
* The live world is `aim-core::Hub`, a synchronous state machine without I/O or a clock, so its behaviour is
  tested without a server.

## Consequences

* Changing the bot or a page needs no Rust build.
* An aoloxide change reaches us only when the pinned revision moves.
