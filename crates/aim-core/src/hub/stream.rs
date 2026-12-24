//! Streams: how events leave the Hub.
//!
//! A stream task attaches, writes the batch it gets, and then loops:
//!
//! 1. lock, `poll(stream, written)` with the number of the last event it has
//!    written completely, unlock;
//! 2. write the batch;
//! 3. if the batch was not `open`, close the socket: its last event was the
//!    `bye`;
//! 4. if the batch was empty, wait until [`Hub::take_wakes`] names the stream.
//!
//! Whenever it stops for a reason of its own it calls `detach`.  An event
//! counts as sent only once a later `poll` or `detach` reports it written, so
//! a batch that dies with its socket is delivered again to the next stream.

use std::sync::Arc;

use aim_rules::outbox::{Outbox, Resume as Replay};

use super::session::{Queued, Session};
use super::Hub;
use crate::error::Error;
use crate::event::{Bye, ByeReason, Event, Hello};
use crate::token::SessionToken;

/// One stream of one session.  Never used twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StreamId {
    pub(super) session: u64,
    pub(super) number: u64,
}

/// An event with its number, the `id:` of the stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Numbered {
    /// The number.  That of a `hello` is the last one before what follows it.
    pub id: u64,
    /// The event.
    pub event: Arc<Event>,
}

/// What a client that connects still knows.  The numbers count only if this
/// session gave them out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resume {
    /// Nothing.
    Fresh,
    /// Everything up to this event.
    After(u64),
    /// Not who is there, but that it saw everything up to this event: a page
    /// that was loaded again.  It gets a `hello` and all events since.
    Since(u64),
}

/// A newly attached stream.
#[derive(Clone, Debug)]
pub struct Attached {
    /// Its identity for [`Hub::poll`] and [`Hub::detach`].
    pub stream: StreamId,
    /// The first events to write: a `hello` with what was not delivered yet,
    /// or just the events after the client's resume point.
    pub events: Vec<Numbered>,
}

/// What a stream is to write next.
#[derive(Clone, Debug)]
pub struct Batch {
    /// The events, in order.
    pub events: Vec<Numbered>,
    /// Whether the stream goes on.  If not, write the events, close the
    /// socket and forget the stream.
    pub open: bool,
}

/// What a stream still has to be told after its session ended or a newer
/// stream took over.
pub(super) struct Farewell {
    /// The outbox of an ended session.  A replaced stream has none: its
    /// events belong to the new stream.
    outbox: Option<Outbox<Queued>>,
    bye: Arc<Event>,
    since_ms: u64,
}

impl Farewell {
    pub(super) fn new(outbox: Option<Outbox<Queued>>, bye: Bye, since_ms: u64) -> Self {
        Self {
            outbox,
            bye: Arc::new(Event::Bye(bye)),
            since_ms,
        }
    }

    /// Whether the stream had a grace period to say goodbye and did not.
    pub(super) const fn is_overdue(&self, now_ms: u64, grace_ms: u64) -> bool {
        now_ms.saturating_sub(self.since_ms) >= grace_ms
    }

    fn into_batch(self, written: u64) -> Batch {
        let (mut events, id) = match &self.outbox {
            Some(outbox) => {
                let from = outbox.first().max(written.saturating_add(1));
                // Its state is of no interest any more.
                let events = numbered(outbox, from, |_| None);
                (events, outbox.next())
            }
            None => (Vec::new(), written),
        };
        events.push(Numbered {
            id,
            event: self.bye,
        });
        Batch {
            events,
            open: false,
        }
    }
}

/// The events from a number on.  `look_up` says what a mark stands for, and
/// that it stands for nothing if a later one says it all.
fn numbered(
    outbox: &Outbox<Queued>,
    from: u64,
    look_up: impl Fn(u64) -> Option<Event>,
) -> Vec<Numbered> {
    (from..outbox.next())
        .filter_map(|id| {
            let event = match outbox.get(id)? {
                Queued::Event(event) => Arc::clone(event),
                Queued::Me | Queued::Roster => Arc::new(look_up(id)?),
            };
            Some(Numbered { id, event })
        })
        .collect()
}

impl Session {
    /// Notes that the attached stream has written everything up to `written`.
    fn wrote(&mut self, written: u64) {
        self.sent = self.sent.max(written.min(self.handed.unwrap_or(0)));
    }

    /// The events from a number on, with the state as it is now.  That may be
    /// newer than its place among them, but what follows it leads there.
    fn queued(&self, from: u64) -> Vec<Numbered> {
        let last = |mark: fn(&Queued) -> bool| {
            (from..self.outbox.next())
                .rev()
                .find(|&id| self.outbox.get(id).is_some_and(mark))
        };
        let me = last(|queued| matches!(queued, Queued::Me));
        let roster = last(|queued| matches!(queued, Queued::Roster));
        numbered(&self.outbox, from, |id| {
            if me == Some(id) {
                Some(Event::Me(self.me()))
            } else if roster == Some(id) {
                Some(Event::Roster(self.roster()))
            } else {
                None
            }
        })
    }
}

impl Hub {
    /// Connects a stream, replacing the session's older one.
    pub fn attach(
        &mut self,
        token: &SessionToken,
        resume: Resume,
        now_ms: u64,
    ) -> Result<Attached, Error> {
        let serial = self.serial(token)?;
        let session = self.sessions.get_mut(&serial).ok_or(Error::NotSignedOn)?;
        let older = session.stream();
        let number = session.life.attach().ok_or(Error::NotSignedOn)?;
        let mut fresh = true;
        if let Resume::After(seen) | Resume::Since(seen) = resume {
            if session.handed.is_some_and(|last| seen <= last) {
                // The client knows better than we do what reached it.
                session.sent = seen;
                fresh = !matches!(resume, Resume::After(_));
            }
        }
        if let Some(older) = older {
            let farewell = Farewell::new(None, ByeReason::Replaced.into(), now_ms);
            self.closing.insert(older, farewell);
            self.wakes.insert(older);
        }
        let events = self.pending(serial, fresh, now_ms);
        Ok(Attached {
            stream: StreamId {
                session: serial,
                number,
            },
            events,
        })
    }

    /// The events after `written`, the number of the last event this stream
    /// has written (that of the `hello` if nothing else).
    ///
    /// A stream that has fallen so far behind that events are lost gets a new
    /// `hello`.  A stream that is over gets what was left for it, ending with
    /// a `bye`; asking again, or for a stream that never was, gets a closed
    /// batch without events.  An ended session has no `hello` to offer: should it
    /// have lost events, only the numbers show it.
    pub fn poll(&mut self, stream: StreamId, written: u64, now_ms: u64) -> Batch {
        if let Some(farewell) = self.closing.remove(&stream) {
            return farewell.into_batch(written);
        }
        match self.sessions.get_mut(&stream.session) {
            Some(session) if session.stream() == Some(stream) => {
                session.wrote(written);
                let events = self.pending(stream.session, false, now_ms);
                Batch { events, open: true }
            }
            _ => Batch {
                events: Vec::new(),
                open: false,
            },
        }
    }

    /// Reports that a stream is gone, having written everything up to
    /// `written`.  Starts the grace period, unless a newer stream took over or
    /// the session is over; then nothing happens.
    pub fn detach(&mut self, stream: StreamId, written: u64, now_ms: u64) {
        self.closing.remove(&stream);
        if let Some(session) = self.sessions.get_mut(&stream.session) {
            if session.life.detach(stream.number, now_ms) {
                session.wrote(written);
            }
        }
    }

    /// Everything not sent yet, after a `hello` if the stream is fresh or
    /// events were lost.
    fn pending(&mut self, serial: u64, fresh: bool, now_ms: u64) -> Vec<Numbered> {
        let Some(session) = self.sessions.get_mut(&serial) else {
            return Vec::new();
        };
        let (from, missed) = match session.outbox.resume(session.sent) {
            Replay::Replay { from } => (from, false),
            Replay::Snapshot => (session.outbox.first(), true),
        };
        let mut events = Vec::new();
        if fresh || missed {
            let hello = Hello {
                me: session.me(),
                groups: session.groups(),
                blocked: session.blocked(),
                server_time: now_ms,
                motd: self.config.motd.clone(),
                missed,
            };
            let event = Arc::new(Event::Hello(Box::new(hello)));
            events.push(Numbered {
                id: from - 1,
                event,
            });
        }
        events.extend(session.queued(from));
        if let Some(last) = events.last() {
            session.handed = session.handed.max(Some(last.id));
        }
        events
    }
}
