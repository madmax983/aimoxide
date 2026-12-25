import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fitRect, placeRect, resizeRect } from '../geometry.js';
import { step, typeahead } from '../roving.js';

const AREA = { w: 1000, h: 700 };

test('windows stay inside the desktop', () => {
  assert.deepEqual(fitRect({ x: -50, y: 900, w: 200, h: 100 }, AREA), { x: 0, y: 600, w: 200, h: 100 });
  assert.deepEqual(fitRect({ x: 10, y: 10, w: 2000, h: 900 }, AREA), { x: 0, y: 0, w: 1000, h: 700 });
});

test('resizing respects the minimum, the desktop and the edge held', () => {
  const start = { x: 800, y: 100, w: 150, h: 150 };
  const min = { w: 100, h: 100 };
  assert.deepEqual(resizeRect(start, 'se', { dx: 500, dy: 20 }, min, AREA), { x: 800, y: 100, w: 200, h: 170 });
  assert.deepEqual(resizeRect(start, 'e', { dx: -500, dy: 20 }, min, AREA), { x: 800, y: 100, w: 100, h: 150 });
  assert.deepEqual(resizeRect(start, 's', { dx: 9, dy: -500 }, min, AREA), { x: 800, y: 100, w: 150, h: 100 });
});

test('a new window goes where it wants if that is free', () => {
  const wanted = { x: 100, y: 10, w: 300, h: 300 };
  assert.deepEqual(placeRect(wanted, [], AREA), wanted);
  assert.deepEqual(placeRect(wanted, [{ x: 500, y: 10, w: 100, h: 100 }], AREA), wanted);
});

test('or lines up beside the window that is there', () => {
  const wanted = { x: 100, y: 10, w: 300, h: 300 };
  assert.deepEqual(placeRect(wanted, [wanted], AREA), { x: 408, y: 10, w: 300, h: 300 });
});

test('or cascades when the desktop is full', () => {
  const big = { x: 0, y: 0, w: 900, h: 600 };
  const second = placeRect(big, [big], AREA);
  assert.deepEqual([second.x, second.y], [28, 28]);
  const third = placeRect(big, [big, second], AREA);
  assert.deepEqual([third.x, third.y], [56, 56]);
  // No room to cascade at all.
  const full = { x: 0, y: 0, ...AREA };
  assert.deepEqual(placeRect(full, [full], AREA), full);
});

test('arrow keys', () => {
  const items = ['a', 'b', 'c'];
  assert.equal(step('ArrowDown', items, 'a'), 'b');
  assert.equal(step('ArrowDown', items, 'c'), 'a');
  assert.equal(step('ArrowDown', items, 'c', { wrap: false }), 'c');
  assert.equal(step('ArrowUp', items, 'a'), 'c');
  assert.equal(step('ArrowUp', items, 'a', { wrap: false }), 'a');
  assert.equal(step('ArrowRight', items, 'a', { horizontal: true }), 'b');
  assert.equal(step('ArrowLeft', items, 'b', { horizontal: true }), 'a');
  assert.equal(step('Home', items, 'c'), 'a');
  assert.equal(step('End', items, 'a'), 'c');
  assert.equal(step('x', items, 'a'), null);
  assert.equal(step('End', [], undefined), null);
});

test('typing a letter finds the next one', () => {
  const items = ['Ann', 'Bob', 'anna'];
  const find = (key, current) => typeahead(key, items, current, (x) => x);
  assert.equal(find('a', 'Ann'), 'anna');
  assert.equal(find('a', 'anna'), 'Ann');
  assert.equal(find('B', 'Ann'), 'Bob');
  assert.equal(find('z', 'Ann'), null);
  assert.equal(find('Enter', 'Ann'), null);
  assert.equal(find(' ', 'Ann'), null);
});
