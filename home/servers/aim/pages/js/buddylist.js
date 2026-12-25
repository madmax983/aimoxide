// The Buddy List window.

import { openAway } from './dialogs/away.js';
import { askInfo } from './dialogs/info.js';
import { openPrefs } from './dialogs/prefs.js';
import { openSetup } from './dialogs/setup.js';
import { button, h, icon, isPhone } from './dom.js';
import { closePopup, showMenu } from './popup.js';
import { step, typeahead } from './roving.js';
import { buddyIcon, buddyView, describeBuddy, isBlocked, nextDoorChange } from './selectors.js';
import { beach } from './signon.js';
import { createTooltip } from './tooltip.js';

const OFFLINE = 'Offline';
const LONG_PRESS_MS = 550;

/** Keep the list window open while signed on. */
export function openBuddyList(app) {
  const { store, prefs, people } = app;
  const scene = beach();
  const tooltip = createTooltip();
  let selected = null;

  const myName = h('span', { class: 'my-name' });
  const myState = h('span', { class: 'my-state' });
  const motd = h('div', { class: 'motd', hidden: true }, h('span', { class: 'motd-text' }),
    h('button', { type: 'button', class: 'mini-btn', 'aria-label': 'Dismiss', onClick: () => store.dispatch({ type: 'dismissMotd' }) }, h('img', { src: '/img/ui/close.svg', alt: '', width: 9, height: 8 })));
  const tree = h('ul', { class: 'buddies sunken', role: 'tree', 'aria-label': 'Buddies' });
  const items = () => [...tree.querySelectorAll('[role=treeitem]')];

  function select(id, { focus = false, scroll = true } = {}) {
    selected = id;
    const all = items();
    const target = all.find((item) => item.dataset.id === id) ?? all[0];
    for (const item of all) {
      item.setAttribute('aria-selected', String(item.dataset.id === id));
      item.tabIndex = item === target ? 0 : -1;
    }
    if (focus) target?.focus({ preventScroll: !scroll });
  }

  function buddyRow({ key, buddy, door }) {
    const now = Date.now();
    const quiet = buddy.idleSince !== null && buddy.status !== 'offline';
    return h('li', {
      role: 'treeitem',
      class: `buddy is-${buddy.status}${quiet ? ' is-idle' : ''}${door ? ` is-${door}` : ''}`,
      'data-id': `b:${key}`,
      'data-name': buddy.screenName,
      'data-status': buddy.status,
      'aria-selected': 'false',
      'aria-description': [...describeBuddy(buddy, now), isBlocked(store.state, buddy.screenName) && 'Blocked'].filter(Boolean).join('. '),
      tabIndex: -1,
      testid: `buddy-${key}`,
    }, icon(buddyIcon({ buddy, door })), h('span', { class: 'buddy-name' }, buddy.screenName),
    isBlocked(store.state, buddy.screenName) && icon('block'));
  }

  function groupRow(name, id, count, rows) {
    const open = !prefs.values.collapsed.includes(id);
    return h('li', { role: 'treeitem', class: 'group', 'aria-expanded': String(open), 'aria-selected': 'false', 'aria-label': `${name} (${count})`, 'data-id': id, tabIndex: -1, testid: `group-${name}` },
      h('div', { class: 'group-head' }, h('span', { class: 'twisty', 'aria-hidden': 'true' }), `${name} (${count})`),
      open && rows.length > 0 && h('ul', { role: 'group' }, rows.map(buddyRow)));
  }

  function renderTree() {
    const view = buddyView(store.state);
    const hadFocus = tree.contains(document.activeElement);
    const { scrollTop } = tree;
    tooltip.hide();
    tree.replaceChildren(
      ...view.groups.map((group) => groupRow(group.name, `g:${group.name}`, `${group.online}/${group.total}`, group.rows)),
      groupRow(OFFLINE, 'offline', `${view.offline.length}/${view.total}`, view.offline),
    );
    tree.scrollTop = scrollTop;
    select(selected, { focus: hadFocus, scroll: false });
  }

  function renderMe() {
    const { me, motd: text } = store.state;
    if (!me) return;
    myName.textContent = me.screenName;
    myState.textContent = [me.awayMessage !== null && 'Away', me.warning > 0 && `Warning level: ${me.warning}%`].filter(Boolean).join(' - ');
    motd.hidden = text === '';
    motd.firstChild.textContent = text;
    win?.setTitle(`${me.screenName}'s Buddy List`);
  }

  function setOpen(item, open) {
    const { id } = item.dataset;
    const others = prefs.values.collapsed.filter((other) => other !== id);
    prefs.set({ collapsed: open ? others : [...others, id] });
    renderTree();
  }

  const nameOf = (item) => item?.dataset.name ?? null;
  const selectedName = () => nameOf(items().find((item) => item.dataset.id === selected));

  function openMenu(item, where) {
    const name = nameOf(item);
    if (!name) return;
    const blocked = isBlocked(store.state, name);
    showMenu([
      { label: 'Send Instant Message', icon: 'im', action: () => people.openIm(name) },
      { label: 'Get Info', icon: 'info', action: () => people.getInfo(name) },
      null,
      { label: 'Warn...', icon: 'warn', action: () => people.warn(name) },
      { label: blocked ? 'Unblock' : 'Block', icon: 'block', action: () => people.toggleBlock(name) },
      null,
      { label: 'List Setup...', icon: 'setup', action: () => openSetup(app) },
    ], where, { label: name });
  }

  let pointer = 'mouse';
  let press = null;
  let pressed = false;
  const endPress = () => {
    clearTimeout(press);
    press = null;
  };
  tree.addEventListener('pointerdown', (event) => {
    pointer = event.pointerType;
    pressed = false;
    tooltip.hide();
    const item = event.target.closest('.buddy');
    if (pointer === 'mouse' || !item) return;
    // iOS has no contextmenu event for a long press.
    press = setTimeout(() => {
      pressed = true;
      openMenu(item, { point: { x: event.clientX, y: event.clientY } });
    }, LONG_PRESS_MS);
  });
  for (const type of ['pointerup', 'pointercancel', 'pointerleave']) tree.addEventListener(type, endPress);
  tree.addEventListener('click', (event) => {
    const item = event.target.closest('.buddy') ?? event.target.closest('.group-head')?.parentNode;
    if (!item) return;
    if (pressed) {
      pressed = false;
      return;
    }
    select(item.dataset.id, { focus: true });
    if (item.classList.contains('group')) setOpen(item, item.getAttribute('aria-expanded') !== 'true');
    else if (pointer !== 'mouse' || isPhone()) people.openIm(nameOf(item));
  });
  tree.addEventListener('dblclick', (event) => {
    const name = nameOf(event.target.closest('.buddy'));
    if (name && pointer === 'mouse' && !isPhone()) people.openIm(name);
  });
  tree.addEventListener('contextmenu', (event) => {
    const item = event.target.closest('.buddy');
    if (!item) return;
    event.preventDefault();
    endPress();
    if (pressed) return;
    pressed = pointer !== 'mouse';
    select(item.dataset.id, { focus: true });
    const box = item.getBoundingClientRect();
    const point = event.clientX || event.clientY ? { x: event.clientX, y: event.clientY } : { x: box.left + 24, y: box.bottom };
    openMenu(item, { point });
  });
  tree.addEventListener('keydown', (event) => {
    const current = document.activeElement.closest('[role=treeitem]');
    if (!current) return;
    const isGroup = current.classList.contains('group');
    const open = current.getAttribute('aria-expanded') === 'true';
    const all = items();
    let next = null;
    if (event.key === 'Enter' || event.key === ' ') {
      if (isGroup) setOpen(current, !open);
      else people.openIm(nameOf(current));
    } else if (event.key === 'ArrowRight' && isGroup) {
      if (open) next = current.querySelector('.buddy');
      else setOpen(current, true);
    } else if (event.key === 'ArrowLeft') {
      if (!isGroup) next = current.closest('.group');
      else if (open) setOpen(current, false);
    } else {
      next = step(event.key, all, current, { wrap: false }) ?? (event.ctrlKey || event.metaKey || event.altKey ? null : typeahead(event.key, all, current, (item) => nameOf(item) ?? item.getAttribute('aria-label')));
      if (!next) return;
    }
    event.preventDefault();
    if (next) select(next.dataset.id, { focus: true });
  });
  tree.addEventListener('pointerover', (event) => {
    const item = event.target.closest('.buddy');
    if (event.pointerType !== 'mouse' || !item) return tooltip.hide();
    const buddy = store.state.groups.flatMap((group) => group.buddies).find((b) => b.screenName === nameOf(item));
    if (buddy) tooltip.show(item, [buddy.screenName, ...describeBuddy(buddy, Date.now())]);
  });
  tree.addEventListener('pointerleave', () => tooltip.hide());

  const orAsk = (action, ask) => () => {
    const name = selectedName();
    if (name) action(name);
    else ask();
  };
  const tool = (label, image, onClick, testid) => button(label, { icon: image, class: 'tool', onClick, testid });
  const content = h('div', { class: 'buddylist', testid: 'buddylist' },
    scene.el,
    h('div', { class: 'me-row' },
      h('div', { class: 'me-names' }, myName, myState),
      button('Sign Off', { testid: 'signoff', onClick: () => app.session.signOff().catch(() => {}) })),
    motd,
    tree,
    h('div', { class: 'tools', role: 'group', 'aria-label': 'Actions' },
      tool('IM', 'im', orAsk(people.openIm, people.askIm), 'im-open'),
      tool('Get Info', 'info', orAsk(people.getInfo, () => askInfo(app)), 'info-open'),
      tool('Away', 'away', () => openAway(app), 'away-open'),
      tool('Add Buddy', 'add', () => people.addBuddy(''), 'add-buddy-open'),
      tool('Setup', 'setup', () => openSetup(app), 'setup-open'),
      tool('Prefs', 'prefs', () => openPrefs(app), 'prefs-open')));

  // Doors close by themselves.
  let doorTimer = null;
  function armDoors() {
    clearTimeout(doorTimer);
    const at = nextDoorChange(store.state);
    if (at !== null) doorTimer = setTimeout(() => store.dispatch({ type: 'closeDoors', now: Date.now() }), Math.max(50, at - Date.now() + 20));
  }
  const unsubscribe = store.subscribe((state, before) => {
    if (state.phase !== 'on') return;
    if (state.groups !== before.groups || state.doors !== before.doors || state.blocked !== before.blocked) renderTree();
    if (state.doors !== before.doors) armDoors();
    if (state.me !== before.me || state.motd !== before.motd) renderMe();
  });
  const unhook = store.onEffect((effect) => {
    if (effect.type !== 'arrived') return;
    // A lap of honour for whoever has just signed on.
    scene.el.classList.remove('is-running');
    void scene.el.offsetWidth;
    scene.el.classList.add('is-running');
  });
  scene.crab.addEventListener('animationend', (event) => {
    if (event.animationName === 'crab-lap') scene.el.classList.remove('is-running');
  });

  let win = null;
  renderMe();
  renderTree();
  armDoors();
  win = app.wm.open({
    id: 'buddylist',
    title: 'Buddy List',
    icon: 'crab',
    content,
    class: 'win-buddylist',
    width: 264,
    height: Math.min(600, Math.max(420, innerHeight - 90)),
    minWidth: 230,
    minHeight: 340,
    resizable: true,
    closable: false,
    place: (room, size) => ({ x: room.w - size.w - 16, y: 14 }),
    onClose: () => {
      unsubscribe();
      unhook();
      tooltip.hide();
      closePopup();
      clearTimeout(doorTimer);
    },
  });
  renderMe();
  if (!isPhone()) tree.querySelector('[tabindex="0"]')?.focus();
}
