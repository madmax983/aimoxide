import assert from 'node:assert/strict';
import { test } from 'node:test';
import { cleanText, expandTokens, formatDate, formatDuration, formatTime, keyOf, putBack } from '../format.js';

const MINUTE = 60_000;

test('names with the same key are the same person', () => {
  assert.equal(keyOf('Sk8er Boi'), 'sk8erboi');
  assert.equal(keyOf('sk8erboi'), keyOf('S k 8 e r B o i'));
});

test('durations use the two largest units', () => {
  assert.equal(formatDuration(0), 'less than a minute');
  assert.equal(formatDuration(-5), 'less than a minute');
  assert.equal(formatDuration(MINUTE), '1 minute');
  assert.equal(formatDuration(125 * MINUTE), '2 hours, 5 minutes');
  assert.equal(formatDuration(60 * MINUTE), '1 hour');
  assert.equal(formatDuration((1440 + 61) * MINUTE), '1 day, 1 hour');
});

test('tokens are expanded for the reader', () => {
  const now = new Date(1999, 11, 24, 17, 5).getTime();
  const text = expandTokens('hi %n, %d %t %x 100%', { name: 'Patti', now, locale: 'en-US' });
  assert.equal(text, `hi Patti, ${formatDate(now, 'en-US')} ${formatTime(now, 'en-US')} %x 100%`);
  assert.match(text, /December 24, 1999/);
});

test('what an expansion brings in is not expanded again', () => {
  assert.equal(expandTokens('%n', { name: '%t', now: 0 }), '%t');
  assert.equal(expandTokens('%n', { name: '$&', now: 0 }), '$&');
});

test('control characters are dropped, newlines and tabs kept', () => {
  assert.equal(cleanText('a\u0000b\tc\r\nd\re\u0007\u009f'), 'ab\tc\nd\ne');
});

test('unsent text goes back in order, before newer typing', () => {
  const first = putBack('', '', 'one');
  assert.deepEqual(first, { returned: 'one', value: 'one' });
  assert.equal(putBack(first.value, first.returned, 'two').value, 'one\ntwo');
  const typed = putBack('new', '', 'one');
  assert.equal(typed.value, 'one\nnew');
  assert.equal(putBack(typed.value, typed.returned, 'two').value, 'one\ntwo\nnew');
  assert.equal(putBack('edited', 'one', 'two').value, 'two\nedited');
});
