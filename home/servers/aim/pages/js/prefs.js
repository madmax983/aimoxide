// Preferences of this browser, in localStorage.

export const DEFAULT_STYLE = Object.freeze({
  bold: false,
  italic: false,
  underline: false,
  color: null,
  background: null,
  size: 3,
  font: null,
});

export const FONTS = ['Arial', 'Times New Roman', 'Courier New', 'Comic Sans MS', 'Verdana', 'Georgia'];

const DEFAULTS = Object.freeze({
  sounds: true,
  timestamps: false,
  rememberName: true,
  lastName: '',
  style: DEFAULT_STYLE,
  collapsed: [],
  awayMessages: [],
  awayChoice: '',
});

const HEX = /^#[0-9a-f]{6}$/i;
const text = (value) => typeof value === 'string';

/** A complete style with only values the server accepts. */
export function normalizeStyle(style) {
  const s = style ?? {};
  return {
    bold: s.bold === true,
    italic: s.italic === true,
    underline: s.underline === true,
    color: HEX.test(s.color ?? '') ? s.color.toLowerCase() : null,
    background: HEX.test(s.background ?? '') ? s.background.toLowerCase() : null,
    size: Number.isInteger(s.size) && s.size >= 1 && s.size <= 7 ? s.size : 3,
    font: FONTS.includes(s.font) ? s.font : null,
  };
}

/** Stored preferences may be old, hand-edited or garbage. */
export function normalizePrefs(stored) {
  const p = stored !== null && typeof stored === 'object' ? stored : {};
  const bool = (name) => (typeof p[name] === 'boolean' ? p[name] : DEFAULTS[name]);
  const list = (name, valid) => (Array.isArray(p[name]) ? p[name].filter(valid) : []);
  return {
    sounds: bool('sounds'),
    timestamps: bool('timestamps'),
    rememberName: bool('rememberName'),
    lastName: text(p.lastName) ? p.lastName.slice(0, 16) : '',
    style: normalizeStyle(p.style),
    collapsed: list('collapsed', text),
    awayMessages: list('awayMessages', (m) => text(m?.title) && text(m?.text)).map(({ title, text: body }) => ({
      title,
      text: body,
    })),
    awayChoice: text(p.awayChoice) ? p.awayChoice : '',
  };
}

const KEY = 'aimoxide.prefs';

/** Storage may be full or forbidden; preferences then last for the page. */
export function createPrefs(storage) {
  const read = () => {
    try {
      return normalizePrefs(JSON.parse(storage.getItem(KEY)));
    } catch {
      return normalizePrefs(null);
    }
  };
  let values = read();
  const listeners = new Set();
  return {
    get values() {
      return values;
    },
    set(change) {
      values = normalizePrefs({ ...values, ...change });
      try {
        storage.setItem(KEY, JSON.stringify(values));
      } catch {
        // Kept in memory.
      }
      for (const listener of listeners) listener(values);
    },
    subscribe(listener) {
      listeners.add(listener);
    },
  };
}
