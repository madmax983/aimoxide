//! The Hub behind its lock, and the wakeups of the stream tasks.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use aim_core::{
    Account, Batch, Config, Error, Hub, Numbered, Resume, ScreenName, SessionToken, StreamId,
};
use tokio::sync::Notify;

use crate::app::now_ms;

/// The live world.
pub(crate) struct Live {
    inner: Mutex<Inner>,
    /// A stream ended.
    ended: Condvar,
}

struct Inner {
    hub: Hub,
    /// One for each [`Stream`].
    streams: HashMap<StreamId, Arc<Notify>>,
    /// The server is stopping; nobody signs on any more.
    closing: bool,
}

/// Why someone could not sign on.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum SignOnError {
    #[error(transparent)]
    Hub(#[from] Error),
    #[error("The service is restarting. Please sign on again in a moment.")]
    Closing,
}

impl Live {
    pub(crate) fn new(config: Config, now_ms: u64) -> Self {
        Self {
            inner: Mutex::new(Inner {
                hub: Hub::new(config, now_ms),
                streams: HashMap::new(),
                closing: false,
            }),
            ended: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Does something with the Hub at the present time, and wakes the streams
    /// that have something to say as a result.  `f` must not block.
    pub(crate) fn with<R>(&self, f: impl FnOnce(&mut Hub, u64) -> R) -> R {
        self.with_inner(|inner, now| f(&mut inner.hub, now))
    }

    fn with_inner<R>(&self, f: impl FnOnce(&mut Inner, u64) -> R) -> R {
        let mut inner = self.lock();
        let result = f(&mut inner, now_ms());
        let wakes: Vec<Arc<Notify>> = inner
            .hub
            .take_wakes()
            .iter()
            .filter_map(|stream| inner.streams.get(stream).cloned())
            .collect();
        drop(inner);
        for stream in wakes {
            stream.notify_one();
        }
        result
    }

    /// Whose session this is.
    pub(crate) fn whoami(&self, token: &SessionToken) -> Option<ScreenName> {
        self.with(|hub, _| hub.whoami(token).cloned())
    }

    /// Signs someone on and ends the session `older` that their browser had.
    pub(crate) fn sign_on(
        &self,
        account: Account,
        token: SessionToken,
        older: Option<SessionToken>,
    ) -> Result<(), SignOnError> {
        self.with_inner(|inner, now| {
            if inner.closing {
                return Err(SignOnError::Closing);
            }
            inner.hub.sign_on(account, token, now)?;
            if let Some(older) = older {
                // An error means it is over already, as it is when the same
                // person signed on again.
                let _ = inner.hub.sign_off(&older, now);
            }
            Ok(())
        })
    }

    /// Connects a stream.  `last_event_id` and `after` are ids as
    /// [`Stream::event_id`] made them: the last event the client has seen, and
    /// the same from a client that needs a `hello` nevertheless.  One from another
    /// session, whose numbers mean something else, or from nowhere is ignored.
    /// Also returns the first events to write.
    pub(crate) fn attach(
        self: &Arc<Self>,
        token: &SessionToken,
        last_event_id: Option<&str>,
        after: Option<&str>,
    ) -> Result<(Stream, Vec<Numbered>), Error> {
        self.with_inner(|inner, now| {
            let mark = inner.hub.signed_on_at(token).ok_or(Error::NotSignedOn)?;
            let number = |id: &str| {
                let (session, event) = id.trim().split_once('-')?;
                (session == mark.to_string()).then(|| event.parse().ok())?
            };
            let resume = match (last_event_id.and_then(number), after.and_then(number)) {
                (Some(seen), _) => Resume::After(seen),
                (None, Some(seen)) => Resume::Since(seen),
                (None, None) => Resume::Fresh,
            };
            let attached = inner.hub.attach(token, resume, now)?;
            let notify = Arc::new(Notify::new());
            // Under the same lock, so no wakeup can miss it.
            inner.streams.insert(attached.stream, Arc::clone(&notify));
            // Nothing to write means that the client's resume point was
            // accepted, so it is the last event written.  Otherwise nothing
            // has been written yet.
            let written = match resume {
                Resume::After(seen) if attached.events.is_empty() => seen,
                _ => 0,
            };
            let stream = Stream {
                live: Arc::clone(self),
                id: attached.stream,
                mark,
                written,
                notify,
            };
            Ok((stream, attached.events))
        })
    }

    /// Signs everyone off because the server stops, and waits up to `patience`
    /// for the streams to pass it on.  Call it from a thread that is not the
    /// runtime's, which has to write meanwhile.
    pub(crate) fn shutdown(&self, patience: Duration) {
        self.with_inner(|inner, now| {
            inner.closing = true;
            inner.hub.end_all(now);
        });
        // A stream that does not make it is cut off with the runtime.
        drop(
            self.ended
                .wait_timeout_while(self.lock(), patience, |inner| !inner.streams.is_empty())
                .unwrap_or_else(PoisonError::into_inner),
        );
    }
}

/// A connected stream.  Dropping it, for whatever reason, tells the Hub that
/// the connection is gone.
pub(crate) struct Stream {
    live: Arc<Live>,
    id: StreamId,
    /// When the session began, which tells its event ids from those of others.
    mark: u64,
    /// The last event that was written completely.
    written: u64,
    notify: Arc<Notify>,
}

impl Stream {
    /// The `id:` of an event.
    pub(crate) fn event_id(&self, number: u64) -> String {
        format!("{}-{number}", self.mark)
    }

    /// Notes that everything up to an event has been written.
    pub(crate) const fn wrote(&mut self, id: u64) {
        self.written = id;
    }

    /// What to write next.
    pub(crate) fn poll(&self) -> Batch {
        self.live
            .with(|hub, now| hub.poll(self.id, self.written, now))
    }

    /// Waits until there may be something to [`poll`](Self::poll).
    ///
    /// No wakeup is lost between a `poll` that found nothing and this: an event
    /// that comes after the `poll` calls `notify_one`, which leaves a permit
    /// when nobody is waiting, and the next `notified` takes it at once.
    /// Dropping the future half-way is fine too, since a permit it had been
    /// given goes back, and the caller polls again anyway.  A permit left over
    /// from events that a `poll` has already returned costs one idle round.
    pub(crate) async fn woken(&self) {
        self.notify.notified().await;
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.live.with_inner(|inner, now| {
            inner.streams.remove(&self.id);
            inner.hub.detach(self.id, self.written, now);
        });
        self.live.ended.notify_all();
    }
}

#[cfg(test)]
pub(crate) mod tests;
