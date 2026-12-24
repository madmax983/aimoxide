// The client's state and how events change it.
//
// `reduce(state, action)` is pure: no clock (actions carry `now`), no DOM, no
// I/O. It returns the next state and the effects the page should produce
// (sounds, windows to open), so that everything about them is testable here.

import { keyOf } from './format.js';
import { addLine, emptyTalk, hasMessage, note, withTalk } from './talks.js';

/** How long the door stays visible after someone comes or goes. */
export const DOOR_MS = 10_000;

export const initialState = () => ({
  phase: 'off',
  connection: 'closed',
  me: null,
  // Whose talks these are while signed off, so they come back to them only.
  lastName: null,
  groups: [],
  blocked: [],
  motd: '',
  talks: {},
  doors: {},
  nextLine: 1,
  // The id of the last event of the stream that is part of this state.
  lastEvent: null,
});

const only = (state) => ({ state, effects: [] });
const sound = (name) => ({ type: 'sound', name });

export function findBuddy(state, name) {
  const key = keyOf(name);
  for (const group of state.groups) {
    const buddy = group.buddies.find((b) => keyOf(b.screenName) === key);
    if (buddy) return { ...buddy, group: group.name };
  }
  return null;
}

export function isBlocked(state, name) {
  const key = keyOf(name);
  return state.blocked.some((other) => keyOf(other) === key);
}

const isMe = (state, name) => state.me !== null && keyOf(state.me.screenName) === keyOf(name);

function hello(state, { data, now }) {
  const owner = state.me?.screenName ?? state.lastName;
  const same = owner !== null && keyOf(owner) === keyOf(data.me.screenName);
  const reconnected = state.phase === 'on' && same;
  let next = {
    ...state,
    phase: 'on',
    me: data.me,
    lastName: data.me.screenName,
    groups: data.groups,
    blocked: data.blocked,
    motd: data.motd ?? '',
    talks: same ? state.talks : {},
    doors: reconnected ? state.doors : {},
  };
  for (const { name } of Object.values(next.talks)) {
    next = withTalk(next, name, () => ({ typing: null }));
    if (data.missed) {
      next = addLine(next, name, note('The connection was lost for a while. Some messages may be missing.', now));
    }
  }
  return { state: next, effects: [{ type: 'signedOn', first: !reconnected }] };
}

const COMINGS = {
  offline: (name) => `${name} has signed off.`,
  away: (name) => `${name} is away.`,
  back: (name) => `${name} is back.`,
  online: (name) => `${name} has signed on.`,
};

function presenceNote(before, after) {
  if (before.status === after.status) return null;
  if (after.status === 'offline') return COMINGS.offline(after.screenName);
  if (before.status === 'offline') return COMINGS.online(after.screenName);
  return after.status === 'away' ? COMINGS.away(after.screenName) : COMINGS.back(after.screenName);
}

function presence(state, { data, now }) {
  const before = findBuddy(state, data.screenName);
  if (!before) return only(state);
  const key = keyOf(data.screenName);
  const groups = state.groups.map((group) =>
    group.name === before.group
      ? { ...group, buddies: group.buddies.map((b) => (keyOf(b.screenName) === key ? data : b)) }
      : group,
  );
  let next = { ...state, groups };
  const effects = [];
  // Someone one has just blocked goes "offline"; that is not news.
  if (isBlocked(state, data.screenName)) {
    const { [key]: _, ...doors } = next.doors;
    return only({ ...next, doors });
  }
  const came = before.status === 'offline' && data.status !== 'offline';
  const left = before.status !== 'offline' && data.status === 'offline';
  if (came || left) {
    next.doors = { ...next.doors, [key]: { way: came ? 'in' : 'out', until: now + DOOR_MS } };
    effects.push(sound(came ? 'doorOpen' : 'doorClose'), { type: came ? 'arrived' : 'departed', key });
  }
  const text = presenceNote(before, data);
  if (text) next = addLine(next, data.screenName, note(text, now));
  next = withTalk(next, data.screenName, (talk) => ({
    typing: left ? null : talk.typing,
    warning: left ? talk.warning : data.warning,
  }));
  return { state: next, effects };
}

function im(state, { data }) {
  const key = keyOf(data.from);
  if (hasMessage(state.talks[key], data)) return only(state);
  const isNew = !state.talks[key];
  const line = {
    kind: 'im',
    mine: false,
    name: data.from,
    text: data.text,
    style: data.style,
    auto: data.auto,
    at: data.at,
    id: data.id,
  };
  let next = addLine(state, data.from, line, { create: true });
  next = withTalk(next, data.from, (talk) => ({
    name: data.from,
    unread: talk.unread + 1,
    typing: null,
    warning: data.warning,
  }));
  return { state: next, effects: [sound('receive'), { type: 'incoming', key, isNew }] };
}

function typing(state, { data }) {
  const shown = data.state === 'stopped' ? null : data.state;
  return only(withTalk(state, data.from, () => ({ typing: shown })));
}

function warned(state, { data }) {
  const me = state.me && { ...state.me, warning: data.level };
  return {
    state: { ...state, me },
    effects: [sound('warned'), { type: 'warned', level: data.level, by: data.by }],
  };
}

function send(state, { name, text, style, now }) {
  const line = { kind: 'im', mine: true, name: state.me?.screenName ?? '', text, style, auto: false, at: now, id: null, pending: true };
  return only(addLine(state, name, line, { create: true }));
}

function sent(state, { name, lid, data }) {
  const change = (line) => (line.lid === lid ? { ...line, pending: false, id: data.id, at: data.at } : line);
  return {
    state: withTalk(state, name, (talk) => ({ name: data.to ?? talk.name, lines: talk.lines.map(change) })),
    effects: [sound('send')],
  };
}

function sendFailed(state, { name, lid, message, now }) {
  const without = withTalk(state, name, (talk) => ({ lines: talk.lines.filter((line) => line.lid !== lid) }));
  return only(addLine(without, name, note(message, now, 'error')));
}

function setBlocked(state, { name, blocked }) {
  const others = state.blocked.filter((other) => keyOf(other) !== keyOf(name));
  return only({ ...state, blocked: blocked ? [...others, name] : others });
}

function openTalk(state, { name }) {
  const key = keyOf(name);
  if (state.talks[key]) return only(state);
  const buddy = findBuddy(state, name);
  const display = buddy?.screenName ?? (isMe(state, name) ? state.me.screenName : name);
  const talk = { ...emptyTalk(display), warning: buddy?.warning ?? null };
  return only({ ...state, talks: { ...state.talks, [key]: talk } });
}

function closeTalk(state, { key }) {
  const { [key]: _, ...talks } = state.talks;
  return only({ ...state, talks });
}

function closeDoors(state, { now }) {
  const doors = Object.fromEntries(Object.entries(state.doors).filter(([, door]) => door.until > now));
  const changed = Object.keys(doors).length !== Object.keys(state.doors).length;
  return only(changed ? { ...state, doors } : state);
}

function signedOff(state, { keepTalks = false }) {
  const kept = keepTalks ? { talks: state.talks, nextLine: state.nextLine, lastName: state.lastName } : {};
  return only({ ...initialState(), ...kept });
}

const REDUCERS = {
  // From the stream; `data` is as in docs/design.md.
  hello,
  self: (state, { data }) => only({ ...state, me: data }),
  roster: (state, { data }) => only({ ...state, groups: data.groups, blocked: data.blocked }),
  presence,
  im,
  typing,
  warned,
  notice: (state, { data }) => ({ state, effects: [{ type: 'notice', text: data.text }] }),
  // From this page.
  connection: (state, { value }) => only(state.connection === value ? state : { ...state, connection: value }),
  openTalk,
  closeTalk,
  readTalk: (state, { key }) =>
    only(state.talks[key]?.unread ? withTalk(state, key, () => ({ unread: 0 })) : state),
  note: (state, { name, text, tone, now }) => only(addLine(state, name, note(text, now, tone))),
  warningLevel: (state, { name, level }) => only(withTalk(state, name, () => ({ warning: level }))),
  send,
  sent,
  sendFailed,
  setBlocked,
  closeDoors,
  dismissMotd: (state) => only({ ...state, motd: '' }),
  restore: (state, { saved }) => only({ ...state, ...saved }),
  signedOff,
};

/** Apply `action`; an action nobody knows (a newer server's event) changes nothing. */
export function reduce(state, action) {
  const reducer = Object.hasOwn(REDUCERS, action.type) ? REDUCERS[action.type] : null;
  const result = reducer ? reducer(state, action) : only(state);
  return action.id ? { ...result, state: { ...result.state, lastEvent: action.id } } : result;
}

/** Holds the state; listeners get `(state, previous)`, effect handlers each effect. */
export function createStore(state = initialState()) {
  const listeners = new Set();
  const handlers = new Set();
  return {
    get state() {
      return state;
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    onEffect(handler) {
      handlers.add(handler);
      return () => handlers.delete(handler);
    },
    dispatch(action) {
      const previous = state;
      const result = reduce(state, action);
      state = result.state;
      if (state !== previous) for (const listener of [...listeners]) listener(state, previous);
      for (const effect of result.effects) for (const handler of [...handlers]) handler(effect);
    },
  };
}
