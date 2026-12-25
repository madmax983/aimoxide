import assert from 'node:assert/strict';
import { test } from 'node:test';
import { IDLE_MS, IdleWatch, reportIdle, RETRY_MS, watchActivity } from '../idle.js';
import { PAUSE_MS, TypingNotifier } from '../typing.js';
import { createStore } from '../store.js';
import { FakeTimers, helloData, me } from './helpers.js';

function typist() {
  const timers = new FakeTimers();
  const sent = [];
  return { timers, sent, notifier: new TypingNotifier((state) => sent.push(state), timers) };
}

test('typing is said once however much one types', () => {
  const { timers, sent, notifier } = typist();
  for (const text of ['h', 'he', 'hey']) {
    notifier.input(text);
    timers.advance(1000);
  }
  assert.deepEqual(sent, ['typing']);
});

test('a pause, going on, and emptying', () => {
  const { timers, sent, notifier } = typist();
  notifier.input('h');
  timers.advance(PAUSE_MS - 1);
  assert.equal(notifier.state, 'typing');
  timers.advance(1);
  assert.equal(notifier.state, 'paused');
  notifier.input('he');
  notifier.input('');
  timers.advance(PAUSE_MS * 2);
  assert.deepEqual(sent, ['typing', 'paused', 'typing', 'stopped']);
});

test('sending stops, and stopping twice says nothing', () => {
  const { timers, sent, notifier } = typist();
  notifier.stop();
  notifier.input('');
  assert.deepEqual(sent, []);
  notifier.input('hey');
  notifier.stop();
  notifier.stop();
  timers.advance(PAUSE_MS);
  assert.deepEqual(sent, ['typing', 'stopped']);
});

function watched() {
  const timers = new FakeTimers();
  const calls = [];
  const watch = new IdleWatch((...args) => calls.push(args), { now: () => timers.now, timers });
  return { timers, calls, watch };
}

test('idle after ten quiet minutes, back on activity', () => {
  const { timers, calls, watch } = watched();
  watch.start();
  timers.advance(IDLE_MS - 1);
  assert.deepEqual(calls, []);
  timers.advance(1);
  assert.deepEqual(calls, [[true, 600]]);
  assert.equal(watch.idle, true);
  timers.advance(IDLE_MS * 3);
  watch.activity();
  watch.activity();
  assert.deepEqual(calls, [[true, 600], [false, 0]]);
  timers.advance(IDLE_MS);
  assert.equal(calls.length, 3);
});

test('activity puts it off', () => {
  const { timers, calls, watch } = watched();
  watch.start();
  timers.advance(IDLE_MS - 1000);
  watch.activity();
  timers.advance(IDLE_MS - 1);
  assert.deepEqual(calls, []);
  timers.advance(1);
  assert.deepEqual(calls, [[true, 600]]);
});

test('a machine that slept reports how long', () => {
  const timers = new FakeTimers();
  let now = 0;
  const calls = [];
  const watch = new IdleWatch((...args) => calls.push(args), { now: () => now, timers });
  watch.start();
  now = 3 * IDLE_MS;
  timers.advance(IDLE_MS);
  assert.deepEqual(calls, [[true, 1800]]);
});

test('stopped means silent', () => {
  const { timers, calls, watch } = watched();
  watch.start();
  timers.advance(IDLE_MS);
  watch.stop();
  watch.activity();
  timers.advance(IDLE_MS * 2);
  assert.equal(calls.length, 1);
  assert.equal(timers.pending, 0);
});

test('the page feeds the watch', () => {
  const { timers, calls, watch } = watched();
  const page = new EventTarget();
  watchActivity(watch, page);
  watch.start();
  timers.advance(IDLE_MS);
  page.dispatchEvent(new Event('keydown'));
  assert.deepEqual(calls.at(-1), [false, 0]);
});

/** A page signed on, whose server does as it is told unless `down`. */
function reporting({ idleSince = null } = {}) {
  const timers = new FakeTimers();
  const store = createStore();
  const page = new EventTarget();
  const server = { calls: [], down: false };
  const say = (data) => store.dispatch({ type: 'self', data, now: 0 });
  const api = {
    idle: async (idle, seconds) => {
      server.calls.push([idle, seconds]);
      if (server.down) throw new Error('network');
      say(me('Sk8er Boi', { idleSince: idle ? 1 : null }));
    },
  };
  reportIdle({ store, api }, { page, timers, now: () => timers.now });
  const connection = (value) => store.dispatch({ type: 'connection', value });
  connection('open');
  store.dispatch({ type: 'hello', data: helloData({ me: me('Sk8er Boi', { idleSince }) }), now: 0 });
  return { timers, server, connection, touch: () => page.dispatchEvent(new Event('keydown')) };
}
const settled = () => new Promise((resolve) => setImmediate(resolve));

test('the server is told of idling and of the return, once each', async () => {
  const { timers, server, touch } = reporting();
  timers.advance(IDLE_MS);
  await settled();
  timers.advance(IDLE_MS);
  touch();
  await settled();
  touch();
  timers.advance(RETRY_MS * 3);
  assert.deepEqual(server.calls, [[true, 600], [false, 0]]);
});

test('a page loaded again by someone idle says that they are back', async () => {
  const { server } = reporting({ idleSince: 1 });
  await settled();
  assert.deepEqual(server.calls, [[false, 0]]);
});

test('a return that was not heard is said again, but not at every key', async () => {
  const { timers, server, touch } = reporting();
  timers.advance(IDLE_MS);
  await settled();
  server.down = true;
  touch();
  await settled();
  for (let i = 0; i < 50; i += 1) touch();
  assert.equal(server.calls.length, 2);
  server.down = false;
  timers.advance(RETRY_MS);
  await settled();
  assert.deepEqual(server.calls.slice(1), [[false, 0], [false, 0]]);
  timers.advance(RETRY_MS * 3);
  assert.equal(server.calls.length, 3);
});

test('without a connection it waits for one; a tab that was replaced has no say', async () => {
  const { timers, server, connection, touch } = reporting();
  connection('reconnecting');
  timers.advance(IDLE_MS + 5000);
  await settled();
  assert.deepEqual(server.calls, []);
  connection('open');
  await settled();
  assert.deepEqual(server.calls, [[true, 605]]);
  connection('closed');
  touch();
  timers.advance(IDLE_MS * 2);
  await settled();
  assert.equal(server.calls.length, 1);
  // Back here, which takes a click.
  connection('connecting');
  connection('open');
  await settled();
  assert.deepEqual(server.calls.at(-1), [false, 0]);
});
