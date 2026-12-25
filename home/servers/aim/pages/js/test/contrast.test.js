import assert from 'node:assert/strict';
import { test } from 'node:test';
import { contrast, luminance, readableColor } from '../contrast.js';

test('the known extremes', () => {
  assert.equal(luminance('#000000'), 0);
  assert.equal(Math.round(contrast('#000000', '#ffffff')), 21);
  assert.equal(contrast('#123456', '#123456'), 1);
});

test('readable colours are left alone', () => {
  assert.equal(readableColor('#0000FF', null), '#0000ff');
  assert.equal(readableColor('#ffff00', '#000080'), '#ffff00');
  assert.equal(readableColor(null, null), '#000000');
});

test('unreadable ones move just far enough', () => {
  for (const [color, background] of [['#ffff00', null], ['#ffffff', '#ffffff'], ['#000000', '#000000'], [null, '#000000'], ['#808080', '#808080'], ['#ff0000', '#ff00ff'], ['nonsense', 'nonsense']]) {
    const shown = readableColor(color, background);
    assert.ok(contrast(shown, /^#/.test(background ?? '') ? background : '#ffffff') >= 4.5, `${color} on ${background}: ${shown}`);
  }
  // Still yellowish, not black.
  assert.match(readableColor('#ffff00', null), /^#([1-9a-f].)\1 ?00$/);
});

test('every background has a readable colour', () => {
  for (let c = 0; c < 256; c += 5) {
    const grey = `#${c.toString(16).padStart(2, '0').repeat(3)}`;
    assert.ok(contrast(readableColor(grey, grey), grey) >= 4.5, grey);
  }
});
