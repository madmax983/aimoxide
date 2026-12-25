// What the buddy list shows, computed from the state. Pure.

import { formatDuration, keyOf } from './format.js';

export { findBuddy, isBlocked } from './store.js';

/**
 * Groups with the buddies to list under each, and the offline ones gathered.
 * Someone who has just left stays in their group until the door has closed.
 */
export function buddyView(state) {
  const offline = [];
  let total = 0;
  const groups = state.groups.map(({ name, buddies }) => {
    const shown = [];
    let online = 0;
    for (const buddy of buddies) {
      const key = keyOf(buddy.screenName);
      const door = state.doors[key]?.way ?? null;
      const row = { key, buddy, door };
      total += 1;
      if (buddy.status !== 'offline') online += 1;
      if (buddy.status !== 'offline' || door === 'out') shown.push(row);
      else offline.push(row);
    }
    return { name, online, total: buddies.length, rows: shown };
  });
  return { groups, offline, total };
}

/** The icon that says what a buddy is doing. */
export function buddyIcon({ buddy, door }) {
  if (door === 'in') return 'door-open';
  if (door === 'out') return 'door-closed';
  if (buddy.status === 'offline') return 'person-off';
  if (buddy.status === 'away') return 'away';
  return buddy.idleSince === null ? 'person' : 'idle';
}

/** Lines about a buddy, for the tooltip and for screen readers. */
export function describeBuddy(buddy, now) {
  if (buddy.status === 'offline') return ['Offline'];
  const lines = [buddy.status === 'away' ? 'Away' : 'Online'];
  if (buddy.signedOnAt !== null) lines.push(`Online for: ${formatDuration(now - buddy.signedOnAt)}`);
  if (buddy.idleSince !== null) lines.push(`Idle for: ${formatDuration(now - buddy.idleSince)}`);
  lines.push(`Warning level: ${buddy.warning}%`);
  return lines;
}

export const totalUnread = (state) =>
  Object.values(state.talks).reduce((sum, talk) => sum + talk.unread, 0);

/** The next time a door icon has to change, or null. */
export function nextDoorChange(state) {
  const times = Object.values(state.doors).map((door) => door.until);
  return times.length ? Math.min(...times) : null;
}
