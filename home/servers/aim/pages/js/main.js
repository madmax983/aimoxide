// Puts the pieces together.

import { createApi } from './api.js';
import { openBuddyList } from './buddylist.js';
import { createConversations } from './conversations.js';
import { createBanner, createIcons } from './desktop.js';
import { createAwayWindow } from './dialogs/away.js';
import { tell } from './dialogs/message.js';
import { h } from './dom.js';
import { IdleWatch, watchActivity } from './idle.js';
import { createPeople } from './people.js';
import { createLayout, persistTalks } from './persist.js';
import { createPrefs } from './prefs.js';
import { createSession } from './session.js';
import { createSounds } from './sounds.js';
import { createStore } from './store.js';
import { createTaskbar } from './taskbar.js';
import { createWm } from './wm.js';

const root = document.getElementById('root');
const app = {};
app.store = createStore();
app.prefs = createPrefs(localStorage);
app.sounds = createSounds({ enabled: () => app.prefs.values.sounds });
app.api = createApi({ onNotSignedOn: () => app.session.lost() });
app.layout = createLayout(sessionStorage);
persistTalks(app.store, sessionStorage);

const desktop = h('main', { class: 'desktop' });
const taskbar = createTaskbar(app);
const icons = createIcons(app);
desktop.append(icons, createBanner(app.store));
root.replaceChildren(desktop, taskbar.el);

app.wm = createWm({ desktop, others: [taskbar.el, icons], layout: app.layout });
app.wm.subscribe(taskbar.showTasks);
app.people = createPeople(app);
app.conversations = createConversations(app);
app.session = createSession(app);
createAwayWindow(app);

const idle = new IdleWatch((isIdle, seconds) => {
  app.api.idle(isIdle, seconds).catch(() => {});
});
watchActivity(idle);

const showTimes = ({ timestamps }) => document.body.classList.toggle('show-times', timestamps);
app.prefs.subscribe(showTimes);
showTimes(app.prefs.values);

app.store.subscribe((state, before) => {
  if (state.phase === before.phase) return;
  if (state.phase === 'on') {
    app.wm.get('signon')?.close('session');
    openBuddyList(app);
    idle.start();
  } else {
    idle.stop();
  }
});

app.store.onEffect((effect) => {
  if (effect.type === 'sound') {
    app.sounds.play(effect.name);
  } else if (effect.type === 'notice') {
    tell(app, { quiet: true, title: 'A word from the management', image: 'news', text: effect.text });
  } else if (effect.type === 'warned') {
    tell(app, {
      quiet: true,
      title: 'You have been warned',
      image: 'warn',
      text: `${effect.by ?? 'Somebody, anonymously,'} has warned you.\nYour warning level is now ${effect.level}%. The higher it gets, the slower you can send messages. It wears off with time.`,
    });
  }
});

// Browsers allow sound only after a click or a key.
for (const type of ['pointerdown', 'keydown']) addEventListener(type, () => app.sounds.unlock(), { capture: true });

// The part of the page that an on-screen keyboard leaves free.
const viewport = window.visualViewport;
function fitViewport() {
  const { height, offsetTop } = viewport;
  root.style.setProperty('--visible-height', `${height}px`);
  root.style.setProperty('--visible-top', `${offsetTop}px`);
  root.classList.toggle('has-keyboard', height < screen.height * 0.6 && matchMedia('(pointer: coarse)').matches && matchMedia('(orientation: portrait)').matches);
}
if (viewport) {
  viewport.addEventListener('resize', fitViewport);
  viewport.addEventListener('scroll', fitViewport);
  fitViewport();
}

app.session.begin();
