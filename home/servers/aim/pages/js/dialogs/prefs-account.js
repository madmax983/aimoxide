// Preferences, Account: password, and leaving for good.

import { button, field, FormError, h, onSubmit } from '../dom.js';
import { keyOf } from '../format.js';
import { askForm } from './message.js';

const MIN_PASSWORD = 8;

const password = (autocomplete, testid) => h('input', { type: 'password', autocomplete, maxlength: 128, required: true, testid });

/** Check a new password and its repetition. */
export function checkNewPassword(first, second) {
  if ([...first].length < MIN_PASSWORD) throw new FormError(`A password needs at least ${MIN_PASSWORD} characters.`);
  if (first !== second) throw new FormError('The two passwords are not the same.');
}

function openDelete(app) {
  const { screenName } = app.store.state.me;
  const name = h('input', { type: 'text', autocomplete: 'off', autocapitalize: 'none', spellcheck: 'false', required: true, 'data-autofocus': true, testid: 'delete-name' });
  const secret = password('current-password', 'delete-password');
  return askForm(app, {
    title: 'Delete Screen Name',
    image: 'warn',
    text: `This deletes ${screenName}, your Buddy List and your profile, at once and for good. Anyone can then register the name.`,
    fields: [field('Type your screen name to confirm:', name), field('Password:', secret)],
    ok: 'Delete Forever',
    testid: 'delete',
    accept: async () => {
      if (keyOf(name.value) !== keyOf(screenName)) throw new FormError('That is not your screen name.');
      await app.api.deleteAccount(secret.value);
      app.prefs.set({ lastName: '' });
      app.session.ended(`${screenName} is gone. So long, and thanks for all the IMs.`);
    },
  });
}

export function accountPage(app) {
  const current = password('current-password', 'password-current');
  const first = password('new-password', 'password-new');
  const second = password('new-password', 'password-confirm');
  const done = h('p', { class: 'form-ok', role: 'status' });
  const form = h('form', { class: 'form flush' },
    h('input', { type: 'text', autocomplete: 'username', value: app.store.state.me.screenName, hidden: true, readonly: true }),
    field('Current password:', current),
    field('New password:', first),
    field('New password again:', second),
    done,
    h('div', { class: 'dialog-buttons' }, h('button', { type: 'submit', class: 'btn' }, 'Change Password')));
  onSubmit(form, async () => {
    done.textContent = '';
    checkNewPassword(first.value, second.value);
    await app.api.password(current.value, first.value);
    form.reset();
    done.textContent = 'Your password has been changed.';
  });
  return h('div', { class: 'form' },
    h('fieldset', null, h('legend', null, 'Change password'), form),
    h('fieldset', null, h('legend', null, 'Delete screen name'),
      h('div', { class: 'row' }, h('p', { class: 'grow' }, 'Leave, and take everything with you.'), button('Delete...', { onClick: () => openDelete(app), testid: 'delete-open' }))));
}
