// Preferences: a property sheet with tabs.

import { button, choice, field, FormError, h, newId, onSubmit } from '../dom.js';
import { cleanText } from '../format.js';
import { step } from '../roving.js';
import { accountPage } from './prefs-account.js';
import { privacyPage } from './prefs-privacy.js';

const PROFILE_MAX = 1024;

function generalPage(app) {
  const setting = (name, label, testid) => choice('checkbox', label, {
    checked: app.prefs.values[name],
    testid,
    onChange: (event) => app.prefs.set({ [name]: event.target.checked }),
  }).el;
  return h('div', { class: 'form' },
    h('fieldset', null, h('legend', null, 'Sounds'),
      setting('sounds', 'Play sounds (doors, messages, warnings)', 'prefs-sounds'),
      button('Hear the door', { onClick: () => app.sounds.play('doorOpen') })),
    h('fieldset', null, h('legend', null, 'Conversations'), setting('timestamps', 'Show the time of each message', 'prefs-timestamps')),
    h('fieldset', null, h('legend', null, 'Signing on'), setting('rememberName', 'Remember my screen name on this computer')),
    h('p', { class: 'hint' }, 'These settings are kept in this browser.'));
}

function profilePage(app) {
  const text = h('textarea', { rows: 9, maxlength: PROFILE_MAX, value: app.store.state.me.profile, testid: 'profile-text' });
  const saved = h('p', { class: 'form-ok', role: 'status' });
  text.addEventListener('input', () => {
    saved.textContent = '';
  });
  const form = h('form', { class: 'form' },
    field('Tell the world about yourself:', text, 'Quotes, inside jokes, links. %n shows the reader their own screen name.'),
    saved,
    h('div', { class: 'dialog-buttons' }, h('button', { type: 'submit', class: 'btn', testid: 'profile-save' }, 'Save Profile')));
  onSubmit(form, async () => {
    const profile = cleanText(text.value);
    if (profile.length > PROFILE_MAX) throw new FormError('That profile is too long.');
    saved.textContent = '';
    await app.api.profile(profile);
    saved.textContent = 'Saved. Looking good.';
  });
  return form;
}

const PAGES = [
  { id: 'general', label: 'General', page: generalPage },
  { id: 'profile', label: 'Profile', page: profilePage },
  { id: 'privacy', label: 'Privacy', page: privacyPage },
  { id: 'account', label: 'Account', page: accountPage },
];

export function openPrefs(app, start = 'general') {
  const cleanups = [];
  const tabs = PAGES.map(({ id, label, page }) => {
    const panelId = newId('panel');
    const tab = h('button', { type: 'button', role: 'tab', id: newId('tab'), 'aria-controls': panelId, class: 'tab', testid: `prefs-tab-${id}`, onClick: () => show(id) }, label);
    const panel = h('div', { role: 'tabpanel', id: panelId, 'aria-labelledby': tab.id, class: 'tab-panel' }, page(app, (cleanup) => cleanups.push(cleanup)));
    return { id, tab, panel };
  });
  function show(id, { focus = false } = {}) {
    for (const entry of tabs) {
      const on = entry.id === id;
      entry.panel.hidden = !on;
      entry.tab.setAttribute('aria-selected', String(on));
      entry.tab.tabIndex = on ? 0 : -1;
      if (on && focus) entry.tab.focus();
    }
  }
  const bar = h('div', { class: 'tabs', role: 'tablist', 'aria-label': 'Preferences' }, tabs.map((entry) => entry.tab));
  bar.addEventListener('keydown', (event) => {
    const next = step(event.key, tabs.map((entry) => entry.tab), document.activeElement, { horizontal: true });
    if (!next) return;
    event.preventDefault();
    show(tabs.find((entry) => entry.tab === next).id, { focus: true });
  });
  show(start);
  app.wm.get('prefs')?.close();
  const win = app.wm.open({
    id: 'prefs',
    title: 'Preferences',
    icon: 'prefs',
    width: 380,
    height: 474,
    escape: true,
    testid: 'prefs-window',
    content: h('div', { class: 'form prefs' }, bar, h('div', { class: 'tab-body' }, tabs.map((entry) => entry.panel)),
      h('div', { class: 'dialog-buttons' }, button('Close', { class: 'is-default', onClick: () => win.close() }))),
    onClose: () => cleanups.forEach((cleanup) => cleanup()),
  });
}
