// Fakes shared by the tests.

/** Timers that run when told to. */
export class FakeTimers {
  now = 0;
  #next = 1;
  #timers = new Map();

  setTimeout = (fn, ms) => {
    const id = this.#next++;
    this.#timers.set(id, { at: this.now + ms, fn });
    return id;
  };

  clearTimeout = (id) => this.#timers.delete(id);

  get pending() {
    return this.#timers.size;
  }

  advance(ms) {
    const end = this.now + ms;
    for (;;) {
      const [due] = [...this.#timers].filter(([, t]) => t.at <= end).sort((a, b) => a[1].at - b[1].at);
      if (!due) break;
      this.#timers.delete(due[0]);
      this.now = due[1].at;
      due[1].fn();
    }
    this.now = end;
  }
}

export class FakeStorage {
  constructor(entries = {}) {
    this.map = new Map(Object.entries(entries));
  }

  getItem = (key) => this.map.get(key) ?? null;
  setItem = (key, value) => void this.map.set(key, String(value));
  removeItem = (key) => void this.map.delete(key);
}

export const STYLE = { bold: false, italic: false, underline: false, color: null, background: null, size: 3, font: null };

export const buddy = (screenName, more = {}) => ({
  screenName, status: 'online', awayMessage: null, idleSince: null, warning: 0, signedOnAt: 1000, ...more,
});

export const offline = (screenName) => buddy(screenName, { status: 'offline', signedOnAt: null });

export const me = (screenName = 'Sk8er Boi', more = {}) => ({
  screenName, warning: 0, awayMessage: null, idleSince: null, privacy: 'everyone', profile: '', signedOnAt: 1000, ...more,
});

export const helloData = (more = {}) => ({
  me: me(),
  groups: [{ name: 'Buddies', buddies: [buddy('CrabbyPatti'), offline('MoonPie Jr')] }, { name: 'Family', buddies: [] }],
  blocked: [],
  serverTime: 5000,
  motd: '',
  missed: false,
  ...more,
});

export const imData = (more = {}) => ({ id: 1, from: 'CrabbyPatti', text: 'hey', style: STYLE, auto: false, at: 6000, warning: 0, ...more });
