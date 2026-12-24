// Idle detection: ten minutes without a touch of the keyboard or mouse.

export const IDLE_MS = 10 * 60_000;

/** When to say again what the server has not taken note of. */
export const RETRY_MS = 5000;

/**
 * Calls `onChange(true, seconds)` once idle and `onChange(false, 0)` on the
 * next activity. One timer that re-arms itself, so that activity is cheap.
 */
export class IdleWatch {
  #onChange;
  #now;
  #timers;
  #timer = null;
  #last = 0;
  #idle = false;

  constructor(onChange, { now = Date.now, timers = globalThis } = {}) {
    this.#onChange = onChange;
    this.#now = now;
    this.#timers = timers;
  }

  get idle() {
    return this.#idle;
  }

  /** Seconds since the last activity. */
  get quiet() {
    return Math.floor((this.#now() - this.#last) / 1000);
  }

  start() {
    this.stop();
    this.#last = this.#now();
    this.#arm(IDLE_MS);
  }

  stop() {
    if (this.#timer !== null) this.#timers.clearTimeout(this.#timer);
    this.#timer = null;
    this.#idle = false;
  }

  activity() {
    this.#last = this.#now();
    if (!this.#idle) return;
    this.#idle = false;
    this.#arm(IDLE_MS);
    this.#onChange(false, 0);
  }

  #arm(ms) {
    this.#timer = this.#timers.setTimeout(() => this.#check(), ms);
  }

  #check() {
    const quiet = this.#now() - this.#last;
    if (quiet < IDLE_MS) {
      this.#arm(IDLE_MS - quiet);
      return;
    }
    this.#timer = null;
    this.#idle = true;
    this.#onChange(true, this.quiet);
  }
}

const ACTIVITY = ['pointerdown', 'pointermove', 'keydown', 'wheel', 'touchstart'];

/** Feed `watch` from the page. */
export function watchActivity(watch, target = document) {
  for (const type of ACTIVITY) {
    target.addEventListener(type, () => watch.activity(), { passive: true, capture: true });
  }
}

/**
 * Watch the page while someone is signed on here, and see to it that the
 * server agrees. It may not: a request can fail, and whoever was idle before
 * a reload is so no longer.
 */
export function reportIdle({ store, api }, { page = document, timers = globalThis, now = Date.now } = {}) {
  const watch = new IdleWatch(report, { now, timers });
  let running = false;
  let said = null;
  let timer = null;

  function report() {
    const { phase, connection, me } = store.state;
    if (phase !== 'on' || connection !== 'open' || (me.idleSince !== null) === watch.idle) return;
    if (timer !== null) {
      if (said === watch.idle) return;
      timers.clearTimeout(timer);
    }
    said = watch.idle;
    timer = timers.setTimeout(() => {
      timer = null;
      report();
    }, RETRY_MS);
    api.idle(said, said ? watch.quiet : 0).catch(() => {});
  }

  store.subscribe(({ phase, connection }) => {
    // Closed while signed on: another tab has taken over.
    const here = phase === 'on' && connection !== 'closed';
    if (here !== running) {
      running = here;
      if (here) watch.start();
      else watch.stop();
    }
    report();
  });
  watchActivity(watch, page);
}
