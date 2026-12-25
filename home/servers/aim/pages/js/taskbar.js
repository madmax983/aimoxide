// The taskbar: start button and menu, window buttons, sound switch, clock.

import { openAway } from './dialogs/away.js';
import { openReadme, openShutdown } from './dialogs/desktop.js';
import { askInfo } from './dialogs/info.js';
import { openPrefs } from './dialogs/prefs.js';
import { h, icon } from './dom.js';
import { formatTime } from './format.js';
import { showMenu } from './popup.js';

export function createTaskbar(app) {
  const start = h('button', { type: 'button', class: 'btn start', 'aria-haspopup': 'menu', 'aria-expanded': 'false', testid: 'start' }, icon('crab', 20), h('span', null, 'Scuttle'));
  const tasks = h('div', { class: 'tasks', role: 'group', 'aria-label': 'Windows' });
  const clock = h('time', { class: 'clock' });
  const speaker = h('button', { type: 'button', class: 'mini-btn', testid: 'sound-toggle', onClick: () => app.prefs.set({ sounds: !app.prefs.values.sounds }) });
  const el = h('footer', { class: 'taskbar' }, start, tasks, h('div', { class: 'tray sunken-thin' }, speaker, clock));

  start.addEventListener('click', () => {
    const on = app.store.state.phase === 'on';
    const open = (id) => () => app.wm.get(id)?.focus();
    showMenu([
      on ? { label: 'Buddy List', icon: 'person', action: open('buddylist') } : { label: 'Sign On', icon: 'key', action: open('signon') },
      on && { label: 'New Instant Message...', icon: 'im', action: () => app.people.askIm() },
      on && { label: 'Get Member Info...', icon: 'info', action: () => askInfo(app) },
      on && { label: 'Set Away Message...', icon: 'away', action: () => openAway(app) },
      on && { label: 'My Profile', icon: 'setup', action: () => openPrefs(app, 'profile') },
      on && { label: 'Preferences', icon: 'prefs', action: () => openPrefs(app) },
      null,
      { label: 'Read Me', icon: 'notepad', action: () => openReadme(app) },
      { label: 'About aimoxide', icon: 'help', action: () => window.open('/about.adp', '_blank', 'noopener') },
      { label: 'Show Desktop', icon: 'crab', action: () => app.wm.minimiseAll() },
      null,
      on && { label: 'Sign Off', icon: 'exit', action: () => app.session.signOff().catch(() => {}) },
      { label: 'Shut Down...', icon: 'shutdown', action: () => openShutdown(app) },
    ], { anchor: start }, { label: 'Start menu', side: h('div', { class: 'menu-side', 'aria-hidden': 'true' }, h('span', null, 'aimoxide', h('b', null, '99'))) });
  });

  function showTasks() {
    const buttons = app.wm.list().filter((win) => win.taskbar).map((win) => h('button', {
      type: 'button',
      class: `btn task${win.active ? ' is-pressed' : ''}${win.flashing ? ' is-flashing' : ''}`,
      'aria-pressed': String(win.active),
      title: win.title,
      'data-id': win.id,
      onClick: () => app.wm.toggle(win.id),
    }, icon(win.icon), h('span', null, win.title), win.flashing && h('span', { class: 'sr-only' }, ' (unread)')));
    const focused = tasks.contains(document.activeElement) ? document.activeElement.dataset.id : null;
    tasks.replaceChildren(...buttons);
    if (focused) buttons.find((b) => b.dataset.id === focused)?.focus();
    const wanted = buttons.find((b) => b.classList.contains('is-flashing')) ?? buttons.find((b) => b.classList.contains('is-pressed'));
    if (wanted) tasks.scrollLeft = wanted.offsetLeft - tasks.offsetLeft - 8;
  }

  function showSpeaker() {
    const { sounds } = app.prefs.values;
    speaker.replaceChildren(icon(sounds ? 'sound-on' : 'sound-off'));
    const label = sounds ? 'Turn sounds off' : 'Turn sounds on';
    speaker.title = label;
    speaker.setAttribute('aria-label', label);
  }

  function tick() {
    const now = Date.now();
    clock.textContent = formatTime(now);
    clock.title = new Date(now).toLocaleDateString(undefined, { dateStyle: 'full' });
    setTimeout(tick, 60_000 - (now % 60_000) + 50);
  }
  tick();
  showSpeaker();
  app.prefs.subscribe(showSpeaker);
  return { el, showTasks };
}
