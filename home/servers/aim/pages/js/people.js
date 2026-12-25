// Things to do with a person, shared by the buddy list, IM windows and dialogs.

import { openAddBuddy } from './dialogs/addbuddy.js';
import { openInfo } from './dialogs/info.js';
import { askText, tell } from './dialogs/message.js';
import { openWarn } from './dialogs/warn.js';
import { checkScreenName } from './dialogs/register.js';
import { keyOf } from './format.js';
import { isBlocked } from './store.js';

export function createPeople(app) {
  const { store, api } = app;
  const people = {
    /** Open (or raise) the IM window with `name` and focus its input. */
    openIm(name) {
      store.dispatch({ type: 'openTalk', name });
      app.conversations.focus(keyOf(name));
    },
    askIm() {
      return askText(app, {
        title: 'New Instant Message',
        image: 'im',
        text: 'Who would you like to write to?',
        label: 'To:',
        maxLength: 24,
        ok: 'Write',
        testid: 'im-to',
        accept: async (name) => {
          checkScreenName(name);
          // Once the question has closed and given back the focus.
          setTimeout(() => people.openIm(name));
        },
      });
    },
    getInfo: (name) => openInfo(app, name),
    addBuddy: (name, group) => openAddBuddy(app, { name, group }),
    warn: (name) => openWarn(app, name),
    /** Throws what the server refuses. */
    async block(name, blocked) {
      const before = isBlocked(store.state, name);
      // At once, so that the "offline" that follows is not announced as news.
      store.dispatch({ type: 'setBlocked', name, blocked });
      try {
        await api.block(name, blocked);
      } catch (error) {
        store.dispatch({ type: 'setBlocked', name, blocked: before });
        throw error;
      }
      people.note(name, blocked ? `You have blocked ${name}. You are now invisible to each other.` : `You have unblocked ${name}.`);
    },
    toggleBlock(name) {
      return people.block(name, !isBlocked(store.state, name)).catch((error) => {
        if (error.code !== 'not_signed_on') tell(app, { title: 'Block', image: 'error', text: error.message });
      });
    },
    /** A line in the conversation with `name`, if one is open. */
    note(name, text, tone = 'info') {
      store.dispatch({ type: 'note', name, text, tone, now: Date.now() });
    },
  };
  return people;
}
