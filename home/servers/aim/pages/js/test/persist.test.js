import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createLayout, persistTalks } from '../persist.js';
import { createStore } from '../store.js';
import { restoreTalks } from '../talks.js';
import { FakeStorage, FakeTimers, helloData, imData, STYLE } from './helpers.js';

function tab(storage) {
  const timers = new FakeTimers();
  const page = new EventTarget();
  const store = createStore();
  persistTalks(store, storage, { page, timers });
  return { timers, page, store };
}
const hello = { type: 'hello', data: helloData(), now: 1 };
const im = (more) => ({ type: 'im', data: imData(more), now: 1 });

test('a reload brings conversations back', () => {
  const storage = new FakeStorage();
  const first = tab(storage);
  first.store.dispatch(hello);
  first.store.dispatch(im());
  first.store.dispatch({ type: 'send', name: 'CrabbyPatti', text: 'pending', style: STYLE, now: 2 });
  first.timers.advance(1000);
  const second = tab(storage);
  assert.equal(second.store.state.phase, 'off');
  second.store.dispatch(hello);
  assert.deepEqual(second.store.state.talks.crabbypatti.lines.map((l) => l.text), ['hey']);
  // The stream repeats what it cannot know to have arrived; new lines get new ids.
  second.store.dispatch(im());
  second.store.dispatch(im({ id: 2 }));
  const lids = second.store.state.talks.crabbypatti.lines.map((l) => l.lid);
  assert.equal(new Set(lids).size, 2);
});

test('leaving the page saves at once, and only what is unsaved', () => {
  const storage = new FakeStorage();
  const { store, page } = tab(storage);
  store.dispatch(hello);
  page.dispatchEvent(new Event('pagehide'));
  assert.equal(storage.map.size, 0);
  store.dispatch(im());
  page.dispatchEvent(new Event('pagehide'));
  assert.equal(storage.map.size, 1);
});

test('signing off clears it at once', () => {
  const storage = new FakeStorage();
  const { store, timers } = tab(storage);
  store.dispatch(hello);
  store.dispatch(im());
  timers.advance(1000);
  store.dispatch(im({ id: 2 }));
  store.dispatch({ type: 'signedOff' });
  assert.equal(storage.map.size, 0);
  timers.advance(1000);
  assert.equal(storage.map.size, 0);
});

test('talks kept through an outage still belong to their owner', () => {
  const storage = new FakeStorage();
  const { store, timers } = tab(storage);
  store.dispatch(hello);
  store.dispatch(im());
  store.dispatch({ type: 'signedOff', keepTalks: true });
  timers.advance(1000);
  assert.equal(tab(storage).store.state.lastName, 'Sk8er Boi');
});

test('garbage in storage gives no talks', () => {
  for (const saved of [null, 3, {}, { me: 'x' }, { me: 'x', talks: [null] }, { me: 'x', talks: [{ name: 'a' }] }]) {
    assert.deepEqual(restoreTalks(saved), { talks: {}, nextLine: 1, lastName: null });
  }
  assert.deepEqual(tab(new FakeStorage({ 'aimoxide.talks': '{oops' })).store.state.talks, {});
});

test('a full storage does no harm', () => {
  const storage = new FakeStorage();
  storage.setItem = () => {
    throw new Error('QuotaExceededError');
  };
  const { store, timers } = tab(storage);
  store.dispatch(hello);
  store.dispatch(im());
  timers.advance(1000);
  assert.equal(store.state.talks.crabbypatti.lines.length, 1);
});

test('window places', () => {
  const storage = new FakeStorage();
  const rect = { x: 1, y: 2, w: 3, h: 4 };
  createLayout(storage).set('im:a', rect);
  const layout = createLayout(storage);
  assert.deepEqual(layout.get('im:a'), rect);
  assert.equal(layout.get('toString'), null);
  layout.set('bad', { x: 'left' });
  assert.equal(layout.get('bad'), null);
  layout.clear();
  assert.equal(layout.get('im:a'), null);
  assert.equal(storage.map.size, 0);
});
