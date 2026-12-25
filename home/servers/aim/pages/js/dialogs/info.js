// Get Info: what a person says about themselves.

import { button, h, icon } from '../dom.js';
import { expandTokens, formatDate, formatDuration, keyOf } from '../format.js';
import { richNodes } from '../render.js';
import { findBuddy } from '../store.js';
import { askText } from './message.js';

const STATUS = { online: 'Online', away: 'Away', offline: 'Offline' };

function facts(info, now) {
  const rows = [['Status', STATUS[info.status] ?? info.status]];
  if (info.signedOnAt) rows.push(['Online for', formatDuration(now - info.signedOnAt)]);
  if (info.idleSince) rows.push(['Idle for', formatDuration(now - info.idleSince)]);
  rows.push(['Warning level', `${info.warning}%`]);
  if (info.memberSince) rows.push(['Member since', formatDate(info.memberSince)]);
  return h('dl', { class: 'facts' }, rows.map(([name, value]) => h('div', null, h('dt', null, `${name}:`), h('dd', null, value))));
}

export function openInfo(app, name) {
  const body = h('div', { class: 'info-body', 'aria-live': 'polite' });
  const reader = app.store.state.me.screenName;
  const text = (value) => richNodes(expandTokens(value, { name: reader, now: Date.now() }));

  async function load() {
    body.replaceChildren(h('p', { class: 'hint' }, `Looking up ${name}...`));
    try {
      const info = await app.api.info(name);
      name = info.screenName;
      win.setTitle(`Info: ${name}`);
      body.replaceChildren(...[
        h('div', { class: 'row info-head' }, icon(info.status === 'away' ? 'away' : 'person', 32), h('strong', { class: 'info-name' }, name)),
        facts(info, Date.now()),
        info.awayMessage !== null && h('h3', null, 'Away message'),
        info.awayMessage !== null && h('div', { class: 'sunken rich' }, text(info.awayMessage)),
        h('h3', null, 'Profile'),
        h('div', { class: 'sunken rich info-profile' }, info.profile ? text(info.profile) : h('span', { class: 'hint' }, `${name} has not written a profile. Mysterious.`)),
      ].filter(Boolean));
    } catch (error) {
      body.replaceChildren(h('div', { class: 'row' }, icon('error', 32), h('p', null, error.message)));
    }
  }

  const { state } = app.store;
  const self = keyOf(name) === keyOf(reader);
  const content = h('div', { class: 'form info' }, body,
    h('div', { class: 'dialog-buttons' },
      !self && button('IM', { icon: 'im', onClick: () => app.people.openIm(name) }),
      !self && !findBuddy(state, name) && button('Add Buddy', { icon: 'add', onClick: () => app.people.addBuddy(name) }),
      button('Refresh', { onClick: load }),
      button('Close', { onClick: () => win.close() })));
  const win = app.wm.open({
    id: `info:${keyOf(name)}`,
    title: `Info: ${name}`,
    icon: 'info',
    content,
    width: 360,
    height: 400,
    minWidth: 280,
    minHeight: 260,
    resizable: true,
    maximizable: true,
    escape: true,
    testid: 'info-window',
  });
  load();
}

export function askInfo(app) {
  return askText(app, {
    title: 'Get Member Info',
    image: 'info',
    text: 'Whose info would you like to see?',
    label: 'Screen name:',
    maxLength: 24,
    ok: 'Get Info',
    accept: async (name) => openInfoLater(app, name),
  });
}

// After the question has closed and given the focus back.
const openInfoLater = (app, name) => setTimeout(() => openInfo(app, name));
