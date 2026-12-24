// What is on the desktop itself: icons, and the banner about the connection.

import { openBin, openReadme } from './dialogs/desktop.js';
import { h, icon } from './dom.js';

// A blip that EventSource mends at once is nobody's business.
const BANNER_AFTER_MS = 700;

export function createIcons(app) {
  const entry = (label, image, action, testid) => h('button', { type: 'button', class: 'desk-icon', onClick: action, testid }, icon(image, 32), h('span', null, label));
  return h('nav', { class: 'desk-icons', 'aria-label': 'Desktop' },
    entry('aimoxide', 'crab', () => (app.wm.get('buddylist') ?? app.wm.get('signon'))?.focus(), 'icon-aimoxide'),
    entry('README.TXT', 'notepad', () => openReadme(app)),
    entry('The Bin', 'bin', () => openBin(app)),
    entry('About', 'help', () => window.open('/about.adp', '_blank', 'noopener')));
}

export function createBanner(store) {
  const el = h('div', { class: 'banner', role: 'status', testid: 'connection-banner', hidden: true }, icon('warn'), h('span', null, 'Connection lost. Reconnecting...'));
  let timer = null;
  store.subscribe((state, before) => {
    if (state.connection === before.connection) return;
    clearTimeout(timer);
    if (state.connection === 'reconnecting') {
      timer = setTimeout(() => {
        el.hidden = false;
      }, BANNER_AFTER_MS);
    } else {
      el.hidden = true;
    }
  });
  return el;
}
