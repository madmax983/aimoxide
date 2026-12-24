// Message boxes: tell, ask yes or no, ask for a line of text.

import { button, field, FormError, h, icon, onSubmit } from '../dom.js';

let count = 0;

const paragraphs = (text) => text.split('\n').map((line) => h('p', null, line));

/**
 * A modal box with a form. `accept(data)` runs on the main button and may
 * throw to keep the box open. Resolves to true, or false when dismissed.
 * A `quiet` box is news, not a question: it neither blocks nor takes the focus.
 */
export function askForm(app, { title, image = 'question', text, fields = [], ok = 'OK', cancel = 'Cancel', accept = async () => {}, testid, width = 340, quiet = false }) {
  return new Promise((resolve) => {
    let accepted = false;
    count += 1;
    const form = h('form', { class: 'message' },
      h('div', { class: 'message-main' }, icon(image, 32), h('div', { class: 'message-text' }, paragraphs(text), fields)),
      h('div', { class: 'dialog-buttons' },
        h('button', { type: 'submit', class: 'btn is-default', testid: testid && `${testid}-ok` }, ok),
        cancel && button(cancel, { onClick: () => win.close() })));
    onSubmit(form, async (data) => {
      await accept(data);
      accepted = true;
      win.close();
    });
    const win = app.wm.open({
      id: `message-${count}`,
      title,
      icon: image,
      content: form,
      width,
      modal: !quiet,
      minimizable: false,
      activate: !quiet,
      overlay: quiet,
      escape: true,
      role: 'alertdialog',
      testid,
      onClose: () => resolve(accepted),
    });
  });
}

export const tell = (app, options) => askForm(app, { image: 'info', cancel: null, ...options });

/** Ask for one line of text, e.g. a screen name. `accept(text)` as in `askForm`. */
export function askText(app, { label, value = '', maxLength, placeholder, accept, testid, ...options }) {
  const input = h('input', { type: 'text', name: 'answer', value, maxlength: maxLength, autocomplete: 'off', spellcheck: 'false', 'data-autofocus': true, testid: testid && `${testid}-input` });
  return askForm(app, {
    ...options,
    testid,
    fields: [field(label, input)],
    accept: async (data) => {
      const text = data.get('answer').trim();
      if (!text) throw new FormError('Please type something first.');
      await accept(text);
    },
  });
}
