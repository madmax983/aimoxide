# ADR 0004: One machine

* Status: accepted
* Date: 2026-12-24

## Context

Presence and sessions live in memory, and accounts in SQLite on a Fly volume, which attaches to one machine.

## Decision

Run exactly one machine, always on (`auto_stop_machines = "off"`).  A deploy signs everyone off with a `bye`; browsers
return to the Sign On window.

## Consequences

* A second machine would split the world in two.  Scaling out means moving the Hub behind a shared bus first; scaling up is a bigger machine.
* A few seconds of downtime per deploy.
