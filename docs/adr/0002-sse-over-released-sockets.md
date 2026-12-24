# ADR 0002: Real time over server-sent events on released sockets

* Status: accepted
* Date: 2026-12-24

## Context

Every signed-on browser needs a connection the server can push to.  aoloxide runs requests on a small
pool of threads, and holding one per buddy list would stop the server at `maxthreads` people.

## Decision

* Server to client is SSE (`EventSource`); client to server is ordinary POSTs.  SSE gives
  reconnection and a resume point (`Last-Event-ID`) for free and passes through Fly's proxy as plain HTTP.
* The stream handler writes the response head, takes the socket from the connection and moves it to a tokio task,
  the way `ns_conn channel` moves one to Tcl.  The connection thread returns to its pool and the
  driver forgets the socket (it no longer counts against `maxsock`).
* Each session keeps a bounded, numbered outbox.  Resumption is by sequence number; `aim-rules` proves
  that a resume either replays without a gap or asks for a snapshot.

## Consequences

* A slow or dead client costs one task and at most 256 queued events; writes have a timeout.
  A buddy list can take 50 kB, so an outbox holds only a mark that it changed, and the list is
  looked up when the mark is sent.  Everything else is at most a few kB.
* WebSockets would save a request per IM.  Not worth a protocol implementation at this scale.
