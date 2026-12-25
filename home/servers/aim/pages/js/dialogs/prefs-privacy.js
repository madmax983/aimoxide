// Preferences, Privacy: who can see me, and the block list.

import { button, choice, field, h, onSubmit } from '../dom.js';

export function privacyPage(app, onCleanup) {
  const { store, api } = app;
  const problem = h('p', { class: 'form-error', role: 'alert', hidden: true });
  const attempt = async (action) => {
    problem.hidden = true;
    try {
      await action();
    } catch (error) {
      problem.textContent = error.message;
      problem.hidden = false;
    }
  };

  const modes = [
    ['everyone', 'Everyone (except people I block)'],
    ['buddies', 'Only people on my Buddy List'],
  ].map(([mode, label]) => ({
    mode,
    ...choice('radio', label, {
      name: 'privacy',
      testid: `privacy-${mode}`,
      onChange: () => attempt(() => api.privacy(mode)).then(showMode),
    }),
  }));
  const showMode = () => {
    for (const { mode, input } of modes) input.checked = store.state.me?.privacy === mode;
  };

  const blocked = h('select', { size: 5, 'aria-label': 'Blocked people', class: 'grow', testid: 'block-list' });
  const unblock = button('Unblock', { onClick: () => attempt(() => app.people.block(blocked.value, false)) });
  const showBlocked = () => {
    const { value } = blocked;
    blocked.replaceChildren(...store.state.blocked.map((name) => h('option', { value: name, selected: name === value }, name)));
    unblock.disabled = !blocked.value;
  };
  blocked.addEventListener('change', () => {
    unblock.disabled = !blocked.value;
  });

  const name = h('input', { type: 'text', maxlength: 24, required: true, autocomplete: 'off', autocapitalize: 'none', spellcheck: 'false', testid: 'block-name' });
  const add = h('form', { class: 'row block-add' }, field('Block a screen name:', name), h('button', { type: 'submit', class: 'btn', testid: 'block-submit' }, 'Block'));
  onSubmit(add, async () => {
    await app.people.block(name.value.trim(), true);
    name.value = '';
  });

  showMode();
  showBlocked();
  onCleanup(store.subscribe((state, before) => {
    if (state.me?.privacy !== before.me?.privacy) showMode();
    if (state.blocked !== before.blocked) showBlocked();
  }));
  return h('div', { class: 'form' },
    h('fieldset', null, h('legend', null, 'Who can see me and write to me'), modes.map((mode) => mode.el)),
    h('fieldset', null, h('legend', null, 'Blocked'),
      h('div', { class: 'row' }, blocked, unblock), add,
      h('p', { class: 'hint' }, 'To someone you block you look signed off, and they look signed off to you.')),
    problem);
}
