// The event stream: EventSource plus the recovery it does not do itself.

const EVENTS = ['hello', 'self', 'roster', 'presence', 'im', 'typing', 'warned', 'notice', 'bye'];
const CLOSED = 2;
const MAX_DELAY_MS = 30_000;

/** Exponential backoff with jitter, so that a restart is not met by everyone at once. */
export function backoff(attempt, random = Math.random) {
  const ceiling = Math.min(MAX_DELAY_MS, 1000 * 2 ** attempt);
  return Math.round(ceiling / 2 + (ceiling / 2) * random());
}

/**
 * Status goes `connecting` -> `open` <-> `reconnecting`, and `closed` after
 * `stop()`, a `bye`, or when the session turns out to be gone.
 *
 * EventSource reconnects by itself (with Last-Event-ID) after a dropped
 * connection, but gives up on an HTTP error. Then the session is checked:
 * signed on means try again, otherwise `onSignedOut`.
 *
 * `onEvent(type, data, id)` gets every event, and `resumeFrom()` returns the
 * id of the last one that this page still knows, or null. The server may have
 * written more than arrived; without the id those events would be lost.
 */
export function createStream({
  EventSource = globalThis.EventSource,
  checkSession,
  resumeFrom,
  onEvent,
  onStatus,
  onSignedOut,
  timers = globalThis,
  random = Math.random,
}) {
  let source = null;
  let timer = null;
  let attempt = 0;
  let status = 'closed';
  // Changes whenever the stream is started or stopped, to drop late answers.
  let generation = 0;

  function setStatus(value) {
    if (value === status) return;
    status = value;
    onStatus(value);
  }

  function drop() {
    generation += 1;
    source?.close();
    source = null;
    if (timer !== null) timers.clearTimeout(timer);
    timer = null;
  }

  function stop() {
    drop();
    setStatus('closed');
  }

  function receive(type, message) {
    let data;
    try {
      data = JSON.parse(message.data);
    } catch {
      return;
    }
    // The server closes after `bye`; EventSource would reconnect.
    if (type === 'bye') stop();
    onEvent(type, data, message.lastEventId);
  }

  async function recover() {
    drop();
    const mine = generation;
    setStatus('reconnecting');
    let session = null;
    try {
      session = await checkSession();
    } catch {
      // Unreachable: as good a reason to wait as any.
    }
    if (mine !== generation) return;
    if (session && !session.signedOn) {
      stop();
      onSignedOut();
      return;
    }
    timer = timers.setTimeout(open, backoff(attempt, random));
    attempt += 1;
  }

  function open() {
    drop();
    const seen = resumeFrom();
    const current = new EventSource(seen ? `/api/stream?after=${encodeURIComponent(seen)}` : '/api/stream');
    source = current;
    current.addEventListener('open', () => {
      if (source !== current) return;
      attempt = 0;
      setStatus('open');
    });
    current.addEventListener('error', () => {
      if (source !== current) return;
      if (current.readyState === CLOSED) recover();
      else setStatus('reconnecting');
    });
    for (const type of EVENTS) {
      current.addEventListener(type, (message) => {
        if (source === current) receive(type, message);
      });
    }
  }

  return {
    get status() {
      return status;
    },
    start() {
      attempt = 0;
      setStatus('connecting');
      open();
    },
    stop,
    /** The network came back: do not sit out the backoff. */
    retryNow() {
      if (status === 'reconnecting') open();
    },
  };
}
