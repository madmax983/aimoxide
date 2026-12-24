// When to tell the other side that one is typing. No DOM; timers are passed in.

export const PAUSE_MS = 5000;

/**
 * Sends `typing` once when text appears or typing resumes, `paused` after
 * `PAUSE_MS` without a change, `stopped` when the text is emptied or sent.
 */
export class TypingNotifier {
  #state = 'stopped';
  #timer = null;
  #send;
  #timers;

  constructor(send, timers = globalThis) {
    this.#send = send;
    this.#timers = timers;
  }

  get state() {
    return this.#state;
  }

  /** The input changed to `text`. */
  input(text) {
    this.#cancel();
    if (text === '') {
      this.#enter('stopped');
      return;
    }
    this.#enter('typing');
    this.#timer = this.#timers.setTimeout(() => this.#enter('paused'), PAUSE_MS);
  }

  /** The message was sent, or the window closed. */
  stop() {
    this.#cancel();
    this.#enter('stopped');
  }

  #cancel() {
    if (this.#timer !== null) this.#timers.clearTimeout(this.#timer);
    this.#timer = null;
  }

  #enter(state) {
    if (state === this.#state) return;
    this.#state = state;
    this.#send(state);
  }
}
