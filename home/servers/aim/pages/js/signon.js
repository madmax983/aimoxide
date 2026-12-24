// The Sign On window.

import { openRegister } from './dialogs/register.js';
import { button, choice, field, h, onSubmit, reducedMotion, wait } from './dom.js';

const STEPS = ['Finding the server...', 'Checking your password...', 'Waking your buddies...'];
const STEP_MS = 300;

/** Beach, wordmark and crab. The crab runs while `is-running`. */
export function beach() {
  const crab = h('div', { class: 'crab' });
  return { crab, el: h('div', { class: 'beach', role: 'img', 'aria-label': 'aimoxide' }, crab) };
}

/** `details` is the answer of GET /api/session. */
export function openSignOn(app, details, message = null) {
  const { prefs } = app;
  const scene = beach();
  const notice = h('p', { class: 'signon-notice', role: 'alert', hidden: !message }, message ?? '');
  const online = h('p', { class: 'hint signon-online' });
  const name = h('input', { type: 'text', name: 'username', autocomplete: 'username', autocapitalize: 'none', spellcheck: 'false', maxlength: 24, required: true, value: prefs.values.lastName, testid: 'signon-name', 'data-autofocus': !prefs.values.lastName });
  const password = h('input', { type: 'password', name: 'password', autocomplete: 'current-password', maxlength: 128, required: true, testid: 'signon-password', 'data-autofocus': Boolean(prefs.values.lastName) });
  const remember = choice('checkbox', 'Remember my screen name', { checked: prefs.values.rememberName, onChange: (event) => prefs.set({ rememberName: event.target.checked }) });
  const register = button('Get a Screen Name', { icon: 'key', testid: 'register-open', onClick: () => openRegister(app, { invite: details.registration === 'invite' }) });
  const form = h('form', { class: 'form signon-form', testid: 'signon-form', method: 'post' },
    notice,
    field('Screen name:', name),
    field('Password:', password),
    remember.el,
    h('div', { class: 'dialog-buttons signon-buttons' },
      register,
      h('button', { type: 'submit', class: 'btn is-default', testid: 'signon-submit' }, 'Sign On')),
    online);
  const steps = h('ol', { class: 'steps' }, STEPS.map((text) => h('li', null, text)));
  const progress = h('div', { class: 'form progress', role: 'status', hidden: true }, h('p', { class: 'progress-name' }), steps, h('div', { class: 'progress-bar sunken' }, h('div', { class: 'progress-fill' })));

  function refresh(fresh) {
    details = fresh;
    register.hidden = details.registration === 'closed';
    online.textContent = details.online > 0 ? `${details.online} ${details.online === 1 ? 'person is' : 'people are'} signed on right now.` : '';
  }

  function step(number) {
    progress.dataset.step = String(number);
    [...steps.children].forEach((item, index) => {
      item.className = index < number ? 'is-done' : index === number ? 'is-now' : '';
    });
  }

  async function run(screenName, secret) {
    const brisk = reducedMotion();
    notice.hidden = true;
    form.hidden = true;
    progress.hidden = false;
    progress.querySelector('.progress-name').textContent = `Signing on as ${screenName}`;
    scene.el.classList.add('is-running');
    try {
      step(0);
      if (!brisk) await wait(STEP_MS);
      step(1);
      await Promise.all([app.session.signOn(screenName, secret), brisk ? null : wait(STEP_MS)]);
      step(2);
      // The stream's first event closes this window; see main.js.
    } catch (error) {
      progress.hidden = true;
      form.hidden = false;
      scene.el.classList.remove('is-running');
      password.value = '';
      (error.code === 'invalid_credentials' ? password : name).focus();
      throw error;
    }
  }
  const problem = onSubmit(form, () => run(name.value.trim(), password.value));

  const win = app.wm.open({
    id: 'signon',
    title: 'Sign On',
    icon: 'crab',
    width: 320,
    content: h('div', { class: 'signon' }, scene.el, form, progress),
    closable: false,
    testid: 'signon-window',
  });
  win.refresh = refresh;
  win.signOnAs = async (screenName, secret) => {
    name.value = screenName;
    problem.hidden = true;
    try {
      await run(screenName, secret);
    } catch (error) {
      problem.textContent = error.message;
      problem.hidden = false;
    }
  };
  refresh(details);
}
