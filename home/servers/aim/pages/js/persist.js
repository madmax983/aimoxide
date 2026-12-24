// What survives a reload of this tab: conversations, how far the stream was,
// and window places.
// Both live in sessionStorage and are cleared at sign-off.

import { restoreTalks, snapshotTalks } from './talks.js';

const TALKS = 'aimoxide.talks';
const LAYOUT = 'aimoxide.layout';
const SAVE_AFTER_MS = 400;

function readJson(storage, key) {
  try {
    return JSON.parse(storage.getItem(key));
  } catch {
    return null;
  }
}

function writeJson(storage, key, value) {
  try {
    storage.setItem(key, JSON.stringify(value));
  } catch {
    // Full or forbidden: a reload then starts afresh.
  }
}

const isRect = (r) => [r?.x, r?.y, r?.w, r?.h].every(Number.isFinite);

/** Window rectangles by id. */
export function createLayout(storage) {
  let rects = readJson(storage, LAYOUT) ?? {};
  return {
    get: (id) => (Object.hasOwn(rects, id) && isRect(rects[id]) ? rects[id] : null),
    set(id, rect) {
      rects = { ...rects, [id]: rect };
      writeJson(storage, LAYOUT, rects);
    },
    clear() {
      rects = {};
      storage.removeItem(LAYOUT);
    },
  };
}

/**
 * Restore the talks now, and save them whenever they change; with them, and
 * never without them, the last event they contain.
 */
export function persistTalks(store, storage, { page = globalThis, timers = globalThis } = {}) {
  store.dispatch({ type: 'restore', saved: restoreTalks(readJson(storage, TALKS)) });
  let timer = null;
  const save = () => {
    if (timer !== null) timers.clearTimeout(timer);
    timer = null;
    const snapshot = snapshotTalks(store.state);
    if (snapshot.talks.length > 0 || snapshot.lastEvent !== null) writeJson(storage, TALKS, snapshot);
    else storage.removeItem(TALKS);
  };
  store.subscribe((state, before) => {
    if (state.talks === before.talks && state.lastEvent === before.lastEvent) return;
    // Signed off: nothing is to be left behind.
    if (Object.keys(state.talks).length === 0 && state.lastEvent === null) save();
    else timer ??= timers.setTimeout(save, SAVE_AFTER_MS);
  });
  page.addEventListener('pagehide', () => {
    if (timer !== null) save();
  });
}
