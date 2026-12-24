// List Setup: groups, and who is in them.

import { button, h, icon } from '../dom.js';
import { keyOf } from '../format.js';
import { step, typeahead } from '../roving.js';
import { groupField } from './addbuddy.js';
import { askForm, askText, tell } from './message.js';

const groupId = (name) => `g:${name}`;
const buddyId = (name) => `b:${keyOf(name)}`;

export function openSetup(app) {
  const { store, api } = app;
  let selected = null;

  const list = h('div', { class: 'setup-list sunken', role: 'listbox', 'aria-label': 'Groups and buddies', testid: 'setup-list' });
  const options = () => [...list.children];

  /** The roster that brings a new one may still be on its way. */
  function select(id, { focus = false } = {}) {
    selected = id;
    for (const option of options()) {
      const on = option.dataset.id === id;
      option.setAttribute('aria-selected', String(on));
      option.tabIndex = on ? 0 : -1;
      if (on && focus) option.focus();
    }
    const item = chosen();
    buttons.rename.disabled = item?.kind !== 'group';
    buttons.move.disabled = item?.kind !== 'buddy';
    buttons.remove.disabled = item === null;
  }

  /** What is selected: `{kind, name, group}` or null. */
  function chosen() {
    for (const group of store.state.groups) {
      if (groupId(group.name) === selected) return { kind: 'group', name: group.name, group: group.name, size: group.buddies.length };
      for (const buddy of group.buddies) {
        if (buddyId(buddy.screenName) === selected) return { kind: 'buddy', name: buddy.screenName, group: group.name };
      }
    }
    return null;
  }

  function option(id, kind, name, image) {
    return h('div', { role: 'option', class: `setup-${kind}`, 'data-id': id, tabIndex: -1, onClick: () => select(id, { focus: true }) }, icon(image), name);
  }

  function render() {
    const hadFocus = list.contains(document.activeElement);
    list.replaceChildren(...store.state.groups.flatMap((group) => [
      option(groupId(group.name), 'group', group.name, 'setup'),
      ...group.buddies.map((buddy) => option(buddyId(buddy.screenName), 'buddy', buddy.screenName, 'person')),
    ]));
    const exists = options().some((o) => o.dataset.id === selected);
    select(exists ? selected : options()[0]?.dataset.id ?? null, { focus: hadFocus });
  }

  list.addEventListener('keydown', (event) => {
    if (event.key === 'Delete') return void remove();
    const current = document.activeElement;
    const next = step(event.key, options(), current, { wrap: false }) ?? typeahead(event.key, options(), current, (o) => o.textContent);
    if (!next) return;
    event.preventDefault();
    select(next.dataset.id, { focus: true });
  });

  const addGroup = () => askText(app, {
    title: 'Add Group', image: 'setup', text: 'What should the new group be called?', label: 'Group name:', maxLength: 32, testid: 'add-group',
    accept: async (name) => {
      await api.addGroup(name);
      select(groupId(name));
    },
  });

  function rename() {
    const { name } = chosen();
    askText(app, {
      title: 'Rename Group', image: 'setup', text: `A new name for ${name}:`, label: 'Group name:', value: name, maxLength: 32,
      accept: async (to) => {
        await api.renameGroup(name, to);
        select(groupId(to));
      },
    });
  }

  function move() {
    const { name, group } = chosen();
    const target = groupField(store.state.groups, group);
    askForm(app, {
      title: 'Move Buddy', image: 'person', text: `Where should ${name} go?`, fields: [target.el], ok: 'Move',
      accept: async () => {
        const to = target.value;
        if (!store.state.groups.some((other) => other.name === to)) await api.addGroup(to);
        await api.moveBuddy(name, to);
      },
    });
  }

  function remove() {
    const item = chosen();
    if (!item) return;
    if (item.kind === 'group' && item.size > 0) {
      tell(app, { title: 'Remove Group', image: 'error', text: `${item.name} still has buddies in it. Move or remove them first.` });
      return;
    }
    askForm(app, {
      title: 'Remove', text: `Remove ${item.name} from your list?`, ok: 'Remove',
      accept: () => (item.kind === 'group' ? api.removeGroup(item.name) : api.removeBuddy(item.name)),
    });
  }

  const buttons = {
    rename: button('Rename...', { onClick: rename }),
    move: button('Move...', { onClick: move }),
    remove: button('Remove', { onClick: remove }),
  };
  const content = h('div', { class: 'form setup' },
    h('div', { class: 'setup-main' }, list,
      h('div', { class: 'setup-buttons' },
        button('Add Buddy...', { onClick: () => app.people.addBuddy('', chosen()?.group) }),
        button('Add Group...', { onClick: addGroup }),
        buttons.rename, buttons.move, buttons.remove)),
    h('div', { class: 'dialog-buttons' }, button('Close', { onClick: () => win.close() })));
  const unsubscribe = store.subscribe((state, before) => {
    if (state.groups !== before.groups) render();
  });
  render();
  const win = app.wm.open({
    id: 'setup', title: 'List Setup', icon: 'setup', content, width: 360, height: 380, minWidth: 300, minHeight: 300, resizable: true, escape: true, testid: 'setup-window',
    onClose: unsubscribe,
  });
}
