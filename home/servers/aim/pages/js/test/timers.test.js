import assert from 'node:assert/strict';
import { test } from 'node:test';
import { IDLE_MS, IdleWatch, watchActivity } from '../idle.js';
import { PAUSE_MS, TypingNotifier } from '../typing.js';
import { FakeTimers } from './helpers.js';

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
