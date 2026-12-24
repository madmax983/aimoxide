// The life of a session: finding one at load, signing on and off, and every
// way it can end.

import { button, h, wait } from './dom.js';
import { keyOf } from './format.js';
import { createStream } from './stream.js';
import { openSignOn } from './signon.js';

const ENDINGS = {
  signed_on_elsewhere: 'You have signed on from somewhere else, so you were signed off here.',
  kicked: 'You have been signed off by the management.',
  server_shutdown: 'The server is restarting. Give it a moment and sign on again.',
};
// After these the same person may well be back in a minute: keep their talks.
const TEMPORARY = new Set(['server_shutdown']);
const SHARED = 'aimoxide.session';

export function createSession(app) {
  const { store, api, wm } = app;
  let details = { registration: 'closed', online: 0, bot: '' };

  const stream = createStream({
    checkSession: () => api.session(),
    resumeFrom: () => store.state.lastEvent,
    onEvent: (type, data, id) => {
      if (type === 'bye') bye(data);
      else store.dispatch({ type, data, id, now: Date.now() });
    },
    onStatus: (value) => store.dispatch({ type: 'connection', value }),
    onSignedOut: () => ended('You were signed off while the connection was down. Sign on to pick up where you left off.', { keepTalks: true }),
  });
  addEventListener('online', () => stream.retryNow());

  /** To the Sign On window, with an explanation if there is one. */
  function ended(message, { keepTalks = false } = {}) {
    stream.stop();
    const name = store.state.me?.screenName;
    store.dispatch({ type: 'signedOff', keepTalks });
    wm.closeAll('session');
    if (!keepTalks) app.layout.clear();
    if (name) announce(null);
    openSignOn(app, details, message);
    api.session().then((fresh) => {
      details = fresh;
      wm.get('signon')?.refresh?.(fresh);
    }, () => {});
  }

  function bye({ reason, message }) {
    if (reason === 'replaced') {
      replaced();
      return;
    }
    // Signed off on purpose, here or in another tab: nothing to explain.
    const why = reason === 'signed_off' ? null : message || ENDINGS[reason];
    ended(why, { keepTalks: TEMPORARY.has(reason) });
  }

  function replaced() {
    const win = wm.open({
      id: 'replaced',
      title: 'Opened in another tab',
      icon: 'crab',
      modal: true,
      closable: false,
      role: 'alertdialog',
      width: 330,
      testid: 'replaced-window',
      content: h('div', { class: 'form' },
        h('p', null, 'aimoxide was opened in another tab or window, and one crab can only be on one beach.'),
        h('div', { class: 'dialog-buttons' }, button('Use It Here', { class: 'is-default', testid: 'replaced-take-back', onClick: () => {
          win.close();
          stream.start();
        } }))),
    });
  }

  /** Tell this browser's other tabs who is signed on: they share the cookie. */
  function announce(name) {
    try {
      localStorage.setItem(SHARED, JSON.stringify({ name, at: Date.now() }));
    } catch {
      // Then the other tabs find out from the server.
    }
  }
  addEventListener('storage', (event) => {
    if (event.key !== SHARED || store.state.phase !== 'on') return;
    let name = null;
    try {
      name = JSON.parse(event.newValue)?.name ?? null;
    } catch {
      return;
    }
    // Anything sent from here would now go out under the other name.
    if (name !== null && keyOf(name) !== keyOf(store.state.me.screenName)) {
      ended(`${name} has signed on in another tab, so you were signed off here.`);
    }
  });

  return {
    stream,
    ended,
    /** Sign on; throws what the server refuses. The stream's `hello` does the rest. */
    async signOn(screenName, password) {
      const { screenName: name } = await api.signOn(screenName, password);
      app.prefs.set({ lastName: app.prefs.values.rememberName ? name : '' });
      announce(name);
      stream.start();
    },
    /** From the register dialog: through the Sign On window, so that it looks the same. */
    signOnAs(screenName, password) {
      wm.get('signon')?.signOnAs?.(screenName, password);
    },
    async signOff() {
      if (store.state.phase !== 'on') return;
      try {
        await api.signOff();
      } catch (error) {
        // Not reached: the server signs us off by itself when the stream is gone.
        if (error.code !== 'network' && error.code !== 'not_signed_on') throw error;
      }
      if (store.state.phase === 'on') ended(null);
    },
    /** The server no longer knows us. */
    lost() {
      if (store.state.phase === 'on') ended('You are no longer signed on. Please sign on again.', { keepTalks: true });
    },
    /** At page load: resume the session there is, or ask to sign on. */
    async begin() {
      for (let attempt = 0; ; attempt += 1) {
        try {
          details = await api.session();
          break;
        } catch {
          store.dispatch({ type: 'connection', value: 'reconnecting' });
          await wait(Math.min(15_000, 1000 * 2 ** attempt));
        }
      }
      if (details.signedOn) {
        stream.start();
      } else {
        store.dispatch({ type: 'connection', value: 'closed' });
        openSignOn(app, details);
      }
    },
  };
}
