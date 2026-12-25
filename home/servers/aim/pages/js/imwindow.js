// One IM window: the conversation with one person.

import { button, h, icon } from './dom.js';
import { cleanText, putBack } from './format.js';
import { createLog } from './imlog.js';
import { createTools } from './imtools.js';
import { applyStyle } from './render.js';
import { findBuddy, isBlocked } from './store.js';
import { TypingNotifier } from './typing.js';

const MAX_IM = 2000;

const TYPING = {
  typing: (name) => `${name} is typing...`,
  paused: (name) => `${name} has entered text.`,
};

/** `focus` says whether the window may take the keyboard focus. */
export function openImWindow(app, key, { focus, onClose, onActivate }) {
  const { store, api, prefs, people } = app;
  const talk = () => store.state.talks[key];
  const name = () => talk()?.name ?? key;

  const log = createLog(name());
  const status = h('span', { class: 'im-status' });
  const warning = h('span', { class: 'im-warning' });
  const statusIcon = h('span', { class: 'im-status-icon' });
  const typing = h('div', { class: 'im-typing', role: 'status', testid: 'im-typing' });
  const input = h('textarea', { class: 'im-input sunken', rows: 3, maxlength: MAX_IM, 'aria-label': `Message to ${name()}`, enterkeyhint: 'send', testid: 'im-input', 'data-autofocus': true });
  let style = prefs.values.style;

  const notifier = new TypingNotifier((state) => {
    // A courtesy: failing to say that one is typing is not worth a word.
    api.typing(name(), state).catch(() => {});
  });

  // Leaving or reloading the page takes the text with it.
  const leave = () => notifier.stop();
  addEventListener('pagehide', leave);

  function restyle(next) {
    style = next;
    applyStyle(input, style);
  }
  const tools = createTools({
    style,
    onStyle: (next) => {
      restyle(next);
      prefs.set({ style: next });
    },
    onSmiley: (code) => {
      const before = input.value.slice(0, input.selectionStart);
      const space = before && !/\s$/.test(before) ? ' ' : '';
      input.setRangeText(`${space}${code} `, input.selectionStart, input.selectionEnd, 'end');
      input.focus();
      input.dispatchEvent(new Event('input'));
    },
  });

  async function deliver(text) {
    const lid = store.state.nextLine;
    const to = name();
    store.dispatch({ type: 'send', name: to, text, style, now: Date.now() });
    try {
      const data = await api.im(to, text, style);
      store.dispatch({ type: 'sent', name: to, lid, data });
    } catch (error) {
      store.dispatch({ type: 'sendFailed', name: to, lid, message: error.message, now: Date.now() });
      if (!win.el.isConnected) return;
      // Give the text back: after others that failed, before what was typed since.
      ({ returned, value: input.value } = putBack(input.value, returned, text));
      notifier.input(input.value);
    }
  }
  // One at a time, so that messages arrive in the order they were typed.
  let queue = Promise.resolve();
  // Text that failed to send and was put back into the input.
  let returned = '';
  function send() {
    const text = cleanText(input.value).trimEnd();
    input.focus();
    if (text.trim() === '') return;
    input.value = '';
    returned = '';
    notifier.stop();
    queue = queue.then(() => deliver(text));
  }

  input.addEventListener('input', () => notifier.input(input.value));
  input.addEventListener('keydown', (event) => {
    // While an input method is composing, Enter belongs to it.
    if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
    event.preventDefault();
    send();
  });

  const block = button('Block', { icon: 'block', class: 'tool', testid: 'im-block', onClick: () => people.toggleBlock(name()) });
  const add = button('Add', { icon: 'add', class: 'tool', testid: 'im-add', 'aria-label': 'Add Buddy', title: 'Add Buddy', onClick: () => people.addBuddy(name()) });
  const sendButton = button('Send', { icon: 'send', class: 'tool im-send is-default', testid: 'im-send', onClick: send });
  // Pressing it must not close the keyboard of a phone.
  sendButton.addEventListener('pointerdown', (event) => event.preventDefault());

  const content = h('div', { class: 'im' },
    h('div', { class: 'im-head' }, statusIcon, status, warning),
    log.el,
    typing,
    tools,
    input,
    h('div', { class: 'im-actions tools', role: 'group', 'aria-label': 'Actions' },
      button('Warn', { icon: 'warn', class: 'tool', testid: 'im-warn', onClick: () => people.warn(name()) }),
      block, add,
      button('Info', { icon: 'info', class: 'tool', testid: 'im-info', 'aria-label': 'Get Info', title: 'Get Info', onClick: () => people.getInfo(name()) })),
    sendButton);

  function describe(state) {
    const buddy = findBuddy(state, key);
    if (isBlocked(state, key)) return ['block', 'Blocked'];
    if (!buddy) return ['person', 'Not on your Buddy List'];
    if (buddy.status === 'offline') return ['person-off', 'Signed off'];
    if (buddy.status === 'away') return ['away', 'Away'];
    return buddy.idleSince === null ? ['person', 'Online'] : ['idle', 'Idle'];
  }

  let win = null;
  let shown = null;
  function update(state = store.state, before = null) {
    const current = state.talks[key];
    if (!current) return;
    if (current !== shown) {
      if (current.lines !== shown?.lines) log.update(current.lines, state.me?.screenName ?? '');
      typing.textContent = current.typing ? TYPING[current.typing](current.name) : '';
      warning.textContent = current.warning === null ? '' : `Warning level: ${current.warning}%`;
      warning.classList.toggle('is-warned', current.warning > 0);
      win?.setTitle(`${current.name} - Instant Message`);
      shown = current;
    }
    if (!before || state.groups !== before.groups || state.blocked !== before.blocked) {
      const [image, text] = describe(state);
      statusIcon.replaceChildren(icon(image));
      status.textContent = text;
      block.lastChild.textContent = isBlocked(state, key) ? 'Unblock' : 'Block';
      add.disabled = findBuddy(state, key) !== null;
    }
  }

  restyle(style);
  win = app.wm.open({
    id: `im:${key}`,
    title: `${name()} - Instant Message`,
    icon: 'im',
    content,
    class: 'win-im',
    width: 424,
    height: 366,
    minWidth: 300,
    minHeight: 300,
    resizable: true,
    maximizable: true,
    activate: focus,
    under: !focus,
    testid: `im-window-${key}`,
    place: (room) => ({ x: Math.min(150, Math.max(0, room.w - 724)), y: 14 }),
    onActivate,
    onClose: (reason) => {
      removeEventListener('pagehide', leave);
      // Signed off already means that nobody is waiting to hear it.
      if (reason === 'user') notifier.stop();
      onClose(reason);
    },
  });
  update();
  log.toBottom();
  return { win, update };
}
