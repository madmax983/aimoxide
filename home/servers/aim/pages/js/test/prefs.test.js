import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createPrefs, DEFAULT_STYLE, normalizePrefs, normalizeStyle } from '../prefs.js';
import { FakeStorage } from './helpers.js';

test('styles are always ones the server takes', () => {
  assert.deepEqual(normalizeStyle(null), DEFAULT_STYLE);
  assert.deepEqual(normalizeStyle({ bold: 1, color: 'red', background: '#FFF000', size: 9, font: 'Papyrus', extra: 1 }), { ...DEFAULT_STYLE, background: '#fff000' });
  const good = { bold: true, italic: true, underline: true, color: '#112233', background: null, size: 7, font: 'Georgia' };
  assert.deepEqual(normalizeStyle(good), good);
});

test('garbage becomes the defaults', () => {
  const defaults = normalizePrefs(null);
  assert.equal(defaults.sounds, true);
  assert.deepEqual(normalizePrefs({ sounds: 'yes', collapsed: 'x', awayMessages: [1, { title: 'a' }], lastName: 4 }), defaults);
  assert.deepEqual(createPrefs(new FakeStorage({ 'aimoxide.prefs': '{oops' })).values, defaults);
});

test('settings are kept and announced', () => {
  const storage = new FakeStorage();
  const prefs = createPrefs(storage);
  const seen = [];
  prefs.subscribe((values) => seen.push(values.sounds));
  prefs.set({ sounds: false, awayMessages: [{ title: 't', text: 'x', junk: 1 }] });
  assert.deepEqual(seen, [false]);
  assert.deepEqual(createPrefs(storage).values.awayMessages, [{ title: 't', text: 'x' }]);
  assert.equal(createPrefs(storage).values.sounds, false);
});

test('without storage they last for the page', () => {
  const prefs = createPrefs({ getItem: () => null, setItem: () => { throw new Error('denied'); } });
  prefs.set({ timestamps: true });
  assert.equal(prefs.values.timestamps, true);
});
