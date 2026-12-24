// The scrollback of an IM window.

import { h } from './dom.js';
import { expandTokens, formatTime } from './format.js';
import { applyStyle, richNodes } from './render.js';

const NEAR_BOTTOM_PX = 40;

function messageLine(line, reader) {
  const who = line.auto ? `Auto response from ${line.name}:` : `${line.name}:`;
  // Only automatic text has tokens; a %n that someone typed stays a %n.
  const text = line.auto ? expandTokens(line.text, { name: reader, now: line.at }) : line.text;
  const body = h('span', { class: 'said' }, richNodes(text));
  applyStyle(body, line.style);
  return h('div', { class: `line ${line.mine ? 'is-mine' : 'is-theirs'}${line.pending ? ' is-pending' : ''}` },
    h('span', { class: 'who' }, who),
    h('time', { class: 'when', datetime: new Date(line.at).toISOString() }, ` (${formatTime(line.at)})`),
    ' ', body);
}

const noteLine = (line) => h('div', { class: `line note note-${line.tone}` }, line.text, h('time', { class: 'when' }, ` (${formatTime(line.at)})`));

/** `update(lines, reader)` draws what changed and stays at the bottom if it was there. */
export function createLog(name) {
  const el = h('div', { class: 'im-log sunken', role: 'log', 'aria-live': 'polite', 'aria-label': `Conversation with ${name}`, tabIndex: 0, testid: 'im-log' });
  // By lid: the line as drawn, and its element.
  let drawn = new Map();
  const toBottom = () => {
    el.scrollTop = el.scrollHeight;
  };
  // A keyboard coming up, or a resize, must not hide the last line.
  let atBottom = true;
  el.addEventListener('scroll', () => {
    atBottom = el.scrollHeight - el.scrollTop - el.clientHeight < NEAR_BOTTOM_PX;
  });
  new ResizeObserver(() => {
    if (atBottom) toBottom();
  }).observe(el);
  return {
    el,
    toBottom,
    update(lines, reader) {
      const next = new Map();
      for (const line of lines) {
        const old = drawn.get(line.lid);
        const node = old?.line === line ? old.node : line.kind === 'im' ? messageLine(line, reader) : noteLine(line);
        if (old && old.node !== node) old.node.replaceWith(node);
        next.set(line.lid, { line, node });
      }
      for (const [lid, { node }] of drawn) if (!next.has(lid)) node.remove();
      let ownNew = false;
      for (const [lid, { line, node }] of next) {
        if (drawn.has(lid)) continue;
        el.append(node);
        ownNew ||= line.mine === true;
      }
      drawn = next;
      if (atBottom || ownNew) toBottom();
    },
  };
}
