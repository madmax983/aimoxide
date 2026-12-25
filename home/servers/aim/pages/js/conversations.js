// Keeps IM windows in step with the open talks in the state, and says so when
// there is something unread.

import { h, reducedMotion } from './dom.js';
import { openImWindow } from './imwindow.js';
import { totalUnread } from './selectors.js';

const TITLE = 'aimoxide';
const BLINK_MS = 1200;

export function createConversations(app) {
  const { store } = app;
  const windows = new Map();
  // For screen readers: the log announces only what is in the window one is in.
  const announcer = h('div', { class: 'sr-only', role: 'status', 'aria-live': 'polite' });
  document.body.append(announcer);

  const beingRead = (key) => windows.get(key)?.win.active && document.hasFocus();

  function markRead(key) {
    if (store.state.talks[key]?.unread && beingRead(key)) store.dispatch({ type: 'readTalk', key });
  }

  function openWindow(key, focus) {
    const entry = openImWindow(app, key, {
      focus,
      onActivate: () => markRead(key),
      onClose: (reason) => {
        windows.delete(key);
        if (reason === 'user') store.dispatch({ type: 'closeTalk', key });
      },
    });
    windows.set(key, entry);
    return entry;
  }

  function sync(state, before) {
    if (state.phase !== 'on') return;
    for (const key of Object.keys(state.talks)) {
      if (!windows.has(key)) openWindow(key, false);
      windows.get(key).update(state, before);
      windows.get(key).win.setFlashing(state.talks[key].unread > 0 && !beingRead(key));
    }
    for (const [key, { win }] of [...windows]) if (!state.talks[key]) win.close('session');
  }

  // The page title: how many are waiting, blinking while one looks elsewhere.
  let blink = null;
  let lit = true;
  function showTitle() {
    const unread = totalUnread(store.state);
    const text = unread > 0 ? `(${unread}) New message${unread === 1 ? '' : 's'}!` : TITLE;
    document.title = lit ? text : `${TITLE} (${unread})`;
  }
  function retitle() {
    const wanted = totalUnread(store.state) > 0 && !document.hasFocus() && !reducedMotion();
    if (wanted && blink === null) {
      blink = setInterval(() => {
        lit = !lit;
        showTitle();
      }, BLINK_MS);
    } else if (!wanted && blink !== null) {
      clearInterval(blink);
      blink = null;
    }
    lit = true;
    showTitle();
  }

  store.subscribe((state, before) => {
    sync(state, before);
    if (state.talks !== before.talks) retitle();
  });
  store.onEffect((effect) => {
    if (effect.type !== 'incoming') return;
    if (beingRead(effect.key)) markRead(effect.key);
    else announcer.textContent = `New message from ${store.state.talks[effect.key].name}`;
  });
  const lookAgain = () => {
    for (const key of windows.keys()) markRead(key);
    retitle();
  };
  addEventListener('focus', lookAgain);
  addEventListener('blur', retitle);

  return {
    /** Raise the window of an open talk and focus its input. */
    focus: (key) => windows.get(key)?.win.focus(),
  };
}
