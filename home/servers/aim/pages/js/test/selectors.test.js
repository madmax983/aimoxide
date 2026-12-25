import assert from 'node:assert/strict';
import { test } from 'node:test';
import { buddyIcon, buddyView, describeBuddy, nextDoorChange, totalUnread } from '../selectors.js';
import { initialState } from '../store.js';
import { buddy, offline } from './helpers.js';

const state = {
  ...initialState(),
  groups: [
    { name: 'Buddies', buddies: [buddy('On'), offline('Off'), offline('Just Left')] },
    { name: 'Family', buddies: [offline('Mum')] },
  ],
  doors: { justleft: { way: 'out', until: 50 }, on: { way: 'in', until: 40 } },
};

test('offline buddies are gathered, those just gone stay a while', () => {
  const view = buddyView(state);
  assert.deepEqual(view.groups.map((g) => [g.name, g.online, g.total, g.rows.map((r) => r.key)]), [
    ['Buddies', 1, 3, ['on', 'justleft']],
    ['Family', 0, 1, []],
  ]);
  assert.deepEqual(view.offline.map((r) => r.key), ['off', 'mum']);
  assert.equal(view.total, 4);
});

test('icons', () => {
  const of = (b, door = null) => buddyIcon({ buddy: b, door });
  assert.equal(of(buddy('A'), 'in'), 'door-open');
  assert.equal(of(offline('A'), 'out'), 'door-closed');
  assert.equal(of(offline('A')), 'person-off');
  assert.equal(of(buddy('A', { status: 'away' })), 'away');
  assert.equal(of(buddy('A', { idleSince: 1 })), 'idle');
  assert.equal(of(buddy('A')), 'person');
});

test('descriptions', () => {
  assert.deepEqual(describeBuddy(offline('A'), 0), ['Offline']);
  assert.deepEqual(describeBuddy(buddy('A', { status: 'away', signedOnAt: 0, idleSince: 60_000, warning: 20 }), 120_000), ['Away', 'Online for: 2 minutes', 'Idle for: 1 minute', 'Warning level: 20%']);
});

test('doors and unread', () => {
  assert.equal(nextDoorChange(state), 40);
  assert.equal(nextDoorChange(initialState()), null);
  assert.equal(totalUnread({ talks: { a: { unread: 2 }, b: { unread: 1 } } }), 3);
});
