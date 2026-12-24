// Add Buddy, and the group chooser it shares with List Setup.

import { button, field, FormError, h, onSubmit } from '../dom.js';
import { keyOf } from '../format.js';
import { findBuddy } from '../store.js';

const NEW_GROUP = '\u0000new';

/** A drop-down of groups with "New group..." at the end, which asks for its name. */
export function groupField(groups, selected, testid) {
  const names = groups.map((group) => group.name);
  const select = h('select', { testid }, names.map((name) => h('option', { value: name, selected: name === selected }, name)),
    h('option', { value: NEW_GROUP }, 'New group...'));
  const input = h('input', { type: 'text', maxlength: 32, autocomplete: 'off', testid: testid && `${testid}-new` });
  const extra = field('Name of the new group:', input);
  const update = () => {
    extra.hidden = select.value !== NEW_GROUP;
  };
  select.addEventListener('change', () => {
    update();
    if (!extra.hidden) input.focus();
  });
  update();
  return {
    el: h('div', null, field('Group:', select), extra),
    get value() {
      const name = select.value === NEW_GROUP ? input.value.trim() : select.value;
      if (!name) throw new FormError('Give the new group a name.');
      return name;
    },
  };
}

export function openAddBuddy(app, { name = '', group } = {}) {
  app.wm.get('addbuddy')?.close();
  const { state } = app.store;
  const input = h('input', { type: 'text', value: name, maxlength: 24, required: true, autocomplete: 'off', autocapitalize: 'none', spellcheck: 'false', testid: 'add-buddy-name', 'data-autofocus': true });
  const groups = groupField(state.groups, group, 'add-buddy-group');
  const form = h('form', { class: 'form' },
    field('Screen name:', input),
    groups.el,
    h('div', { class: 'dialog-buttons' },
      h('button', { type: 'submit', class: 'btn is-default', testid: 'add-buddy-submit' }, 'Add Buddy'),
      button('Cancel', { onClick: () => win.close() })));
  onSubmit(form, async () => {
    const wanted = input.value.trim();
    const existing = findBuddy(app.store.state, wanted);
    if (existing) throw new FormError(`${existing.screenName} is already on your list, in ${existing.group}.`);
    if (keyOf(wanted) === keyOf(app.store.state.me.screenName)) throw new FormError('You are always with yourself. Add someone else.');
    await app.api.addBuddy(wanted, groups.value);
    win.close();
  });
  const win = app.wm.open({ id: 'addbuddy', title: 'Add Buddy', icon: 'add', content: form, width: 300, escape: true });
}
