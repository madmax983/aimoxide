// Idle detection: ten minutes without a touch of the keyboard or mouse.

export const IDLE_MS = 10 * 60_000;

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
    this.#onChange(true, Math.floor(quiet / 1000));
  }
}

const ACTIVITY = ['pointerdown', 'pointermove', 'keydown', 'wheel', 'touchstart'];

/** Feed `watch` from the page. */
export function watchActivity(watch, target = document) {
  for (const type of ACTIVITY) {
    target.addEventListener(type, () => watch.activity(), { passive: true, capture: true });
  }
}
