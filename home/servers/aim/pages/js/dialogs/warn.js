// Warning someone.

import { choice } from '../dom.js';
import { askForm } from './message.js';

export function openWarn(app, name) {
  const anonymous = choice('checkbox', 'Warn anonymously (a gentler warning)', { testid: 'warn-anonymous' });
  return askForm(app, {
    title: `Warn ${name}`,
    image: 'warn',
    text: `Do you want to warn ${name}?\nA warning raises their warning level, which slows down how fast they can send messages. Only warn someone who has earned it.`,
    fields: [anonymous.el],
    ok: 'Warn',
    testid: 'warn',
    accept: async () => {
      const { screenName, level } = await app.api.warn(name, anonymous.input.checked);
      app.store.dispatch({ type: 'warningLevel', name, level });
      app.people.note(name, `You have warned ${screenName}. Their warning level is now ${level}%.`);
    },
  });
}
