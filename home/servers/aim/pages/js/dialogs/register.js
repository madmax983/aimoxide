// Get a Screen Name.

import { button, field, FormError, h, onSubmit } from '../dom.js';
import { checkNewPassword } from './prefs-account.js';

const NAME = /^[A-Za-z][A-Za-z0-9]*( [A-Za-z0-9]+)*$/;

/** Screen name rules of docs/design.md, said kindly. */
export function checkScreenName(name) {
  if (!/^[A-Za-z]/.test(name)) throw new FormError('A screen name starts with a letter.');
  if (!NAME.test(name)) throw new FormError('Only letters, digits and single spaces in between, please.');
  if (name.length > 16) throw new FormError('A screen name has at most 16 characters.');
  if (name.replaceAll(' ', '').length < 3) throw new FormError('A screen name has at least 3 letters or digits.');
}

export function openRegister(app, { invite: needsInvite }) {
  const name = h('input', { type: 'text', name: 'username', autocomplete: 'username', autocapitalize: 'none', spellcheck: 'false', maxlength: 16, required: true, testid: 'register-name', 'data-autofocus': true });
  const first = h('input', { type: 'password', autocomplete: 'new-password', maxlength: 128, required: true, testid: 'register-password' });
  const second = h('input', { type: 'password', autocomplete: 'new-password', maxlength: 128, required: true, testid: 'register-confirm' });
  const code = h('input', { type: 'text', autocomplete: 'off', autocapitalize: 'none', spellcheck: 'false', required: true, testid: 'register-invite' });
  const form = h('form', { class: 'form', testid: 'register-form' },
    field('Screen name:', name, '3 to 16 letters, digits and spaces. Choose well: this is who you are now.'),
    field('Password:', first, 'At least 8 characters.'),
    field('Password again:', second),
    needsInvite && field('Invitation code:', code, 'This server is by invitation. Ask whoever sent you here.'),
    h('div', { class: 'dialog-buttons' },
      h('button', { type: 'submit', class: 'btn is-default', testid: 'register-submit' }, 'Get It!'),
      button('Cancel', { onClick: () => win.close() })));
  onSubmit(form, async () => {
    const wanted = name.value.trim();
    checkScreenName(wanted);
    checkNewPassword(first.value, second.value);
    await app.api.register(wanted, first.value, needsInvite ? code.value.trim() : undefined);
    win.close('session');
    app.session.signOnAs(wanted, first.value);
  });
  const win = app.wm.open({ id: 'register', title: 'Get a Screen Name', icon: 'key', content: form, width: 330, escape: true });
}
