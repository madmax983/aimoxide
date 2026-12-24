// Away: choosing a message, and the little window while away.

import { button, choice, field, FormError, h, icon, onSubmit } from '../dom.js';
import { cleanText, expandTokens } from '../format.js';
import { richNodes } from '../render.js';

const PRESETS = [
  { title: 'Be right back', text: 'brb, %n! The microwave just beeped.' },
  { title: 'Out to lunch', text: 'Out foraging for lunch. Back when the tide comes in.' },
  { title: 'On the phone', text: 'Somebody picked up the phone, so I am offline in spirit. Leave me a message!' },
  { title: 'Homework', text: 'Doing homework. Really. Please distract me later. :-\\' },
  { title: 'Asleep', text: 'zzzZZZzzz... it was already late when you wrote this at %t. Talk tomorrow!' },
  { title: 'Deep thoughts', text: '~*~ the modem sang its lonely song ~*~\n~*~ and the moon signed off before too long ~*~' },
];

const MAX = 1024;

export function openAway(app) {
  const own = () => app.prefs.values.awayMessages;
  const all = () => [...own(), ...PRESETS];
  const select = h('select', { size: 6, 'aria-label': 'Away messages', testid: 'away-list', class: 'away-list' });
  const title = h('input', { type: 'text', maxlength: 32, autocomplete: 'off' });
  const text = h('textarea', { rows: 4, maxlength: MAX, testid: 'away-message', 'data-autofocus': true });
  const save = choice('checkbox', 'Save this message for later', {});
  const remove = button('Delete', { onClick: () => forget() });

  function fill(selected) {
    select.replaceChildren(...all().map((message) => h('option', { value: message.title, selected: message.title === selected }, message.title)));
    if (select.selectedIndex < 0) select.selectedIndex = 0;
    show();
  }
  function show() {
    const message = all()[select.selectedIndex];
    title.value = message.title;
    text.value = message.text;
    save.input.checked = false;
    remove.disabled = !own().includes(message);
  }
  function forget() {
    const gone = select.value;
    app.prefs.set({ awayMessages: own().filter((message) => message.title !== gone) });
    fill();
  }
  select.addEventListener('change', show);

  const form = h('form', { class: 'form' },
    h('div', { class: 'row away-row' }, select, remove),
    field('Title:', title),
    field('Message:', text, 'Shown to whoever writes to you. %n is their screen name, %d the date and %t the time.'),
    save.el,
    h('div', { class: 'dialog-buttons' },
      h('button', { type: 'submit', class: 'btn is-default', testid: 'away-set' }, "I'm Away"),
      button('Cancel', { onClick: () => win.close() })));
  onSubmit(form, async () => {
    const message = cleanText(text.value).trim();
    if (!message) throw new FormError('Say something, or nobody will know where you went.');
    const name = title.value.trim() || 'My message';
    if (save.input.checked) {
      app.prefs.set({ awayMessages: [{ title: name, text: message }, ...own().filter((m) => m.title !== name)] });
    }
    app.prefs.set({ awayChoice: name });
    await app.api.away(message);
    win.close();
  });
  const win = app.wm.open({ id: 'awaysetup', title: 'Set Away Message', icon: 'away', content: form, width: 360, escape: true });
  fill(app.prefs.values.awayChoice);
}

/** Keeps the "I'm away" window in step with the state. */
export function createAwayWindow(app) {
  let win = null;
  let count = 0;
  const message = h('div', { class: 'away-text sunken' });
  const received = h('p', { class: 'hint', 'aria-live': 'polite' });

  const showCount = () => {
    received.textContent = count === 0 ? 'No messages so far.' : `${count} ${count === 1 ? 'message' : 'messages'} while you were away.`;
  };

  async function back() {
    try {
      await app.api.away(null);
    } catch (error) {
      received.textContent = error.message;
    }
  }

  function update() {
    const { phase, me } = app.store.state;
    const away = phase === 'on' ? me.awayMessage : null;
    if (away === null) {
      win?.close('session');
      win = null;
      return;
    }
    message.replaceChildren(...richNodes(expandTokens(away, { name: me.screenName, now: Date.now() })));
    if (win) return;
    count = 0;
    showCount();
    win = app.wm.open({
      id: 'away',
      title: "I'm away",
      icon: 'away',
      width: 270,
      closable: false,
      content: h('div', { class: 'form' },
        h('div', { class: 'row' }, icon('away', 32), h('p', null, 'You are away. People who write to you get this answer:')),
        message,
        received,
        h('div', { class: 'dialog-buttons' }, button("I'm Back", { class: 'is-default', testid: 'away-back', onClick: back }))),
      place: (room, size) => ({ x: 120, y: room.h - size.h - 24 }),
    });
  }

  app.store.subscribe((state, before) => {
    if (state.me?.awayMessage !== before.me?.awayMessage || state.phase !== before.phase) update();
  });
  app.store.onEffect((effect) => {
    if (effect.type !== 'incoming' || !win) return;
    count += 1;
    showCount();
  });
}
