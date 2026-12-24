// The rest of the desktop: Read Me, the bin, and shutting down.

import { button, h, icon } from '../dom.js';
import { askForm } from './message.js';

const README = `aimoxide INSTANT MESSENGER
==========================

Thank you for choosing aimoxide!

GETTING STARTED
 1. Get a Screen Name. All the good ones
    are still available.
 2. Add your buddies. Doors creak when
    they come and go.
 3. Double-click someone to send an
    Instant Message.
 4. No buddies yet? SmarterCrab is always
    up. He has nowhere else to be.

THINGS WORTH KNOWING
 * Your buddy must be signed on. There
   are no offline messages here.
 * Messages are passed along and never
   stored. Not on our disk, not in a log.
   This tab forgets them when you sign off.
 * %n in an away message becomes the name
   of whoever is reading it. Use it kindly.
 * Enter sends. Shift+Enter starts a new
   line.

SYSTEM REQUIREMENTS
 * A computer, or a telephone (!)
 * 16 MB of RAM. More is nice.
 * Nobody else needing the phone line.
`;

export function openReadme(app) {
  app.wm.open({
    id: 'readme',
    title: 'README.TXT',
    icon: 'notepad',
    width: 400,
    height: 420,
    minWidth: 240,
    minHeight: 160,
    resizable: true,
    maximizable: true,
    escape: true,
    content: h('pre', { class: 'readme', tabIndex: 0, 'aria-label': 'Read me' }, README),
  });
}

export function openBin(app) {
  const win = app.wm.open({
    id: 'bin',
    title: 'The Bin',
    icon: 'bin',
    width: 320,
    escape: true,
    content: h('div', { class: 'form' },
      h('div', { class: 'row' }, icon('bin', 32), h('p', { class: 'grow' }, 'The bin is empty. It always is: aimoxide never stores your messages, so there is nothing to throw away.')),
      h('div', { class: 'dialog-buttons' }, button('Neat', { class: 'is-default', onClick: () => win.close() }))),
  });
}

export async function openShutdown(app) {
  const sure = await askForm(app, {
    title: 'Shut Down',
    image: 'shutdown',
    text: app.store.state.phase === 'on' ? 'Sign off and shut down?' : 'Shut down?',
    ok: 'Shut Down',
    accept: () => app.session.signOff(),
  });
  if (!sure) return;
  const screen = h('button', { type: 'button', class: 'power-off', onClick: () => {
    screen.remove();
    app.wm.focusTop();
  } }, h('span', null, 'It is now safe to close this tab.'), h('small', null, '(or press any key to go back to 1999)'));
  screen.addEventListener('keydown', () => screen.click());
  document.body.append(screen);
  screen.focus();
}
