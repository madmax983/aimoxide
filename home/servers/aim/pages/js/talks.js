// Open conversations ("talks"): pure helpers used by store.js.
//
// A line is `{lid, kind: 'im', mine, name, text, style, auto, at, id, pending}`
// or `{lid, kind: 'note', text, tone: 'info'|'error', at}`.  `lid` is unique
// for the life of the state.

import { keyOf } from './format.js';

/** Lines kept per conversation. */
export const MAX_LINES = 200;

export function emptyTalk(name) {
  return { key: keyOf(name), name, lines: [], unread: 0, typing: null, warning: null };
}

/** `state` with the talk with `name` changed by `change`, created if `create`. */
export function withTalk(state, name, change, { create = false } = {}) {
  const key = keyOf(name);
  const talk = state.talks[key] ?? (create ? emptyTalk(name) : null);
  if (!talk) return state;
  return { ...state, talks: { ...state.talks, [key]: { ...talk, ...change(talk) } } };
}

/** Append `line` to the talk with `name`. */
export function addLine(state, name, line, options) {
  const lid = state.nextLine;
  const next = withTalk(
    state,
    name,
    (talk) => ({ lines: [...talk.lines, { ...line, lid }].slice(-MAX_LINES) }),
    options,
  );
  return next === state ? state : { ...next, nextLine: lid + 1 };
}

export const note = (text, at, tone = 'info') => ({ kind: 'note', text, at, tone });

/** Whether this IM is already in the talk: a resumed stream may repeat one. */
export function hasMessage(talk, { id, at }) {
  return Boolean(talk?.lines.some((line) => !line.mine && line.id === id && line.at === at));
}

/** What to keep in sessionStorage: lines still being sent are not known to have been. */
export function snapshotTalks(state) {
  return {
    me: state.me?.screenName ?? state.lastName,
    nextLine: state.nextLine,
    lastEvent: state.lastEvent,
    talks: Object.values(state.talks).map(({ key, name, lines, warning, unread }) => ({
      key,
      name,
      warning,
      unread,
      lines: lines.filter((line) => !line.pending),
    })),
  };
}

/** The inverse of `snapshotTalks`; anything malformed gives no talks. */
export function restoreTalks(snapshot) {
  const none = { talks: {}, nextLine: 1, lastName: null, lastEvent: null };
  if (typeof snapshot?.me !== 'string' || !Array.isArray(snapshot.talks)) return none;
  const talks = {};
  for (const saved of snapshot.talks) {
    if (typeof saved?.name !== 'string' || !Array.isArray(saved.lines)) return none;
    const talk = { ...emptyTalk(saved.name), lines: saved.lines.slice(-MAX_LINES) };
    talk.warning = Number.isInteger(saved.warning) ? saved.warning : null;
    talk.unread = Number.isInteger(saved.unread) ? saved.unread : 0;
    talks[talk.key] = talk;
  }
  const highest = Math.max(0, ...Object.values(talks).flatMap((t) => t.lines.map((l) => l.lid ?? 0)));
  const lastEvent = /^\d+-\d+$/.test(snapshot.lastEvent) ? snapshot.lastEvent : null;
  return { talks, nextLine: highest + 1, lastName: snapshot.me, lastEvent };
}
