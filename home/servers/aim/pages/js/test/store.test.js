import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createStore, DOOR_MS, findBuddy, initialState, isBlocked, reduce } from '../store.js';
import { MAX_LINES } from '../talks.js';
import { buddy, helloData, imData, me, offline, STYLE } from './helpers.js';

const NOW = 100_000;

/** Run actions from the initial state; returns the last state and all effects. */
function run(...actions) {
  return from(initialState(), ...actions);
}
function from(state, ...actions) {
  const effects = [];
  for (const action of actions) {
    const result = reduce(state, { now: NOW, ...action });
    state = result.state;
    effects.push(...result.effects);
  }
  return { state, effects };
}
const hello = (more) => ({ type: 'hello', data: helloData(more) });
const im = (more) => ({ type: 'im', data: imData(more) });
const presence = (data) => ({ type: 'presence', data });
const lines = (state, key = 'crabbypatti') => state.talks[key].lines;
const sounds = (effects) => effects.filter((e) => e.type === 'sound').map((e) => e.name);

test('hello signs on', () => {
  const { state, effects } = run(hello({ motd: 'hi' }));
  assert.equal(state.phase, 'on');
  assert.equal(state.me.screenName, 'Sk8er Boi');
  assert.equal(state.motd, 'hi');
  assert.deepEqual(effects, [{ type: 'signedOn', first: true }]);
});

test('hello after a reconnect replaces state but keeps conversations', () => {
  const before = run(hello(), im(), { type: 'typing', data: { from: 'CrabbyPatti', state: 'typing' } }).state;
  const { state, effects } = from(before, hello({ groups: [], blocked: ['X Y Z'] }));
  assert.deepEqual(state.groups, []);
  assert.deepEqual(state.blocked, ['X Y Z']);
  assert.equal(lines(state).length, 1);
  assert.equal(state.talks.crabbypatti.typing, null);
  assert.equal(effects[0].first, false);
});

test('missed events are owned up to', () => {
  const { state } = run(hello(), im(), hello({ missed: true }));
  assert.match(lines(state)[1].text, /may be missing/);
});

test('conversations never pass to another screen name', () => {
  assert.deepEqual(run(hello(), im(), hello({ me: me('CrabbyPatti') })).state.talks, {});
  const away = run(hello(), im(), { type: 'signedOff', keepTalks: true }).state;
  assert.deepEqual(from(away, hello({ me: me('Aunt Marge') })).state.talks, {});
  assert.equal(lines(from(away, hello({ me: me('sk8erboi') })).state).length, 1);
});

test('signing off forgets everything', () => {
  assert.deepEqual(run(hello(), im(), { type: 'signedOff' }).state, initialState());
});

test('self and roster', () => {
  const { state } = run(hello(), { type: 'self', data: me('Sk8er Boi', { awayMessage: 'brb' }) }, { type: 'roster', data: { groups: [{ name: 'A', buddies: [] }], blocked: ['Bob'] } });
  assert.equal(state.me.awayMessage, 'brb');
  assert.equal(state.groups[0].name, 'A');
  assert.equal(isBlocked(state, 'b o b'), true);
  assert.equal(isBlocked(state, 'Rob'), false);
});

test('someone arrives: door, sound, a line in the open conversation', () => {
  const { state, effects } = run(hello(), { type: 'openTalk', name: 'moonpiejr' }, presence(buddy('MoonPie Jr', { warning: 10 })));
  assert.equal(findBuddy(state, 'moonpie jr').status, 'online');
  assert.equal(findBuddy(state, 'moonpie jr').group, 'Buddies');
  assert.deepEqual(state.doors.moonpiejr, { way: 'in', until: NOW + DOOR_MS });
  assert.deepEqual(sounds(effects), ['doorOpen']);
  assert.ok(effects.some((e) => e.type === 'arrived'));
  assert.equal(lines(state, 'moonpiejr')[0].text, 'MoonPie Jr has signed on.');
  assert.equal(state.talks.moonpiejr.warning, 10);
});

test('someone leaves', () => {
  const { state, effects } = run(hello(), im({ warning: 20 }), { type: 'typing', data: { from: 'CrabbyPatti', state: 'typing' } }, presence(offline('CrabbyPatti')));
  assert.equal(state.doors.crabbypatti.way, 'out');
  assert.equal(sounds(effects).at(-1), 'doorClose');
  assert.equal(lines(state)[1].text, 'CrabbyPatti has signed off.');
  assert.equal(state.talks.crabbypatti.typing, null);
  assert.equal(state.talks.crabbypatti.warning, 20);
});

test('away and back are noted without a sound; idle is not noted', () => {
  const { state, effects } = run(hello(), { type: 'openTalk', name: 'CrabbyPatti' }, presence(buddy('CrabbyPatti', { status: 'away', awayMessage: 'x' })), presence(buddy('CrabbyPatti')), presence(buddy('CrabbyPatti', { idleSince: 5 })));
  assert.deepEqual(lines(state).map((l) => l.text), ['CrabbyPatti is away.', 'CrabbyPatti is back.']);
  assert.deepEqual(sounds(effects), []);
});

test('presence of someone not on the list changes nothing', () => {
  const before = run(hello()).state;
  assert.equal(from(before, presence(buddy('Stranger'))).state, before);
});

test('blocking is not announced as signing off', () => {
  const { state, effects } = run(hello(), im(), { type: 'setBlocked', name: 'CrabbyPatti', blocked: true }, presence(offline('CrabbyPatti')));
  assert.equal(findBuddy(state, 'CrabbyPatti').status, 'offline');
  assert.equal(lines(state).length, 1);
  assert.deepEqual(state.doors, {});
  assert.deepEqual(sounds(effects), ['receive']);
  const twice = from(state, { type: 'setBlocked', name: 'crabby patti', blocked: true }).state;
  assert.deepEqual(twice.blocked, ['crabby patti']);
  assert.deepEqual(from(twice, { type: 'setBlocked', name: 'CrabbyPatti', blocked: false }).state.blocked, []);
});

test('an IM opens a conversation, counts as unread and ends the typing notice', () => {
  const { state, effects } = run(hello(), { type: 'openTalk', name: 'crabbypatti' }, { type: 'typing', data: { from: 'CrabbyPatti', state: 'typing' } }, im({ warning: 30 }));
  const talk = state.talks.crabbypatti;
  assert.equal(talk.name, 'CrabbyPatti');
  assert.equal(talk.unread, 1);
  assert.equal(talk.typing, null);
  assert.equal(talk.warning, 30);
  assert.deepEqual(effects.slice(-2), [{ type: 'sound', name: 'receive' }, { type: 'incoming', key: 'crabbypatti', isNew: false }]);
  assert.equal(from(state, { type: 'readTalk', key: 'crabbypatti' }).state.talks.crabbypatti.unread, 0);
});

test('a repeated IM is dropped, but ids that start over are not', () => {
  const { state } = run(hello(), im(), im());
  assert.equal(lines(state).length, 1);
  assert.equal(lines(from(state, im({ at: 7000 })).state).length, 2);
});

test('scrollback is bounded', () => {
  const many = Array.from({ length: MAX_LINES + 5 }, (_, i) => im({ id: i, at: i }));
  const { state } = run(hello(), ...many);
  assert.equal(lines(state).length, MAX_LINES);
  assert.equal(lines(state)[0].id, 5);
});

test('typing shows typing and paused, and only in an open conversation', () => {
  const typing = (value) => ({ type: 'typing', data: { from: 'CrabbyPatti', state: value } });
  assert.deepEqual(run(hello(), typing('typing')).state.talks, {});
  const open = run(hello(), im()).state;
  assert.equal(from(open, typing('paused')).state.talks.crabbypatti.typing, 'paused');
  assert.equal(from(open, typing('typing'), typing('stopped')).state.talks.crabbypatti.typing, null);
});

test('sending: pending, then confirmed', () => {
  const send = { type: 'send', name: 'crabbypatti', text: 'yo', style: STYLE };
  const pending = run(hello(), send).state;
  const [line] = lines(pending);
  assert.deepEqual([line.pending, line.mine, line.name], [true, true, 'Sk8er Boi']);
  const { state, effects } = from(pending, { type: 'sent', name: 'crabbypatti', lid: line.lid, data: { id: 9, at: 777, to: 'CrabbyPatti' } });
  assert.deepEqual([lines(state)[0].pending, lines(state)[0].id, lines(state)[0].at], [false, 9, 777]);
  assert.equal(state.talks.crabbypatti.name, 'CrabbyPatti');
  assert.deepEqual(sounds(effects), ['send']);
});

test('sending: refused', () => {
  const pending = run(hello(), { type: 'send', name: 'CrabbyPatti', text: 'yo', style: STYLE }).state;
  const { state } = from(pending, { type: 'sendFailed', name: 'CrabbyPatti', lid: lines(pending)[0].lid, message: 'nope' });
  assert.deepEqual(lines(state).map((l) => [l.kind, l.tone, l.text]), [['note', 'error', 'nope']]);
});

test('a refusal after the window was closed goes nowhere', () => {
  const closed = run(hello(), { type: 'send', name: 'CrabbyPatti', text: 'yo', style: STYLE }, { type: 'closeTalk', key: 'crabbypatti' }).state;
  assert.deepEqual(from(closed, { type: 'sendFailed', name: 'CrabbyPatti', lid: 1, message: 'nope' }).state.talks, {});
});

test('opening uses the name on the list, or as typed', () => {
  const { state } = run(hello(), { type: 'openTalk', name: 'crabbypatti' }, { type: 'openTalk', name: 'Some One' }, { type: 'openTalk', name: 'sk8erboi' });
  assert.deepEqual(Object.values(state.talks).map((t) => t.name), ['CrabbyPatti', 'Some One', 'Sk8er Boi']);
  assert.equal(from(state, { type: 'openTalk', name: 'CRABBY PATTI' }).state, state);
});

test('warned', () => {
  const { state, effects } = run(hello(), { type: 'warned', data: { level: 20, by: null } });
  assert.equal(state.me.warning, 20);
  assert.deepEqual(effects.slice(1), [{ type: 'sound', name: 'warned' }, { type: 'warned', level: 20, by: null }]);
});

test('notes, warning levels, notices, motd, connection', () => {
  const { state, effects } = run(hello({ motd: 'x' }), im(), { type: 'note', name: 'CrabbyPatti', text: 'n' }, { type: 'warningLevel', name: 'CrabbyPatti', level: 40 }, { type: 'dismissMotd' }, { type: 'connection', value: 'open' }, { type: 'notice', data: { text: 'party' } });
  assert.equal(lines(state)[1].tone, 'info');
  assert.equal(state.talks.crabbypatti.warning, 40);
  assert.equal(state.motd, '');
  assert.equal(state.connection, 'open');
  assert.deepEqual(effects.at(-1), { type: 'notice', text: 'party' });
  assert.equal(from(state, { type: 'connection', value: 'open' }).state, state);
});

test('doors close by themselves', () => {
  const { state } = run(hello(), presence(buddy('MoonPie Jr')));
  assert.equal(from(state, { type: 'closeDoors', now: NOW + DOOR_MS - 1 }).state, state);
  assert.deepEqual(from(state, { type: 'closeDoors', now: NOW + DOOR_MS }).state.doors, {});
});

test('unknown actions change nothing', () => {
  const state = initialState();
  for (const type of ['constructor', 'toString', 'newfangled']) assert.equal(reduce(state, { type }).state, state);
});

test('the store tells listeners and effect handlers', () => {
  const store = createStore();
  const seen = [];
  const effects = [];
  const stop = store.subscribe((state, before) => seen.push([before.phase, state.phase]));
  const stopEffects = store.onEffect((effect) => effects.push(effect.type));
  store.dispatch(hello());
  store.dispatch({ type: 'newfangled' });
  assert.deepEqual(seen, [['off', 'on']]);
  assert.deepEqual(effects, ['signedOn']);
  stop();
  stopEffects();
  store.dispatch({ type: 'signedOff' });
  assert.equal(seen.length, 1);
});
