// Arrow-key movement within lists, menus and tabs.

/**
 * The item that `key` moves to from `current`, or null when the key does not
 * move. Up and down stop at the ends unless `wrap`.
 */
export function step(key, items, current, { wrap = true, horizontal = false } = {}) {
  if (items.length === 0) return null;
  const index = items.indexOf(current);
  const last = items.length - 1;
  const [back, forth] = horizontal ? ['ArrowLeft', 'ArrowRight'] : ['ArrowUp', 'ArrowDown'];
  if (key === 'Home') return items[0];
  if (key === 'End') return items[last];
  if (key === forth) return items[index === last ? (wrap ? 0 : last) : index + 1];
  if (key === back) return items[index <= 0 ? (wrap ? last : 0) : index - 1];
  return null;
}

/** The next item whose text starts with the letter typed, or null. */
export function typeahead(key, items, current, textOf) {
  if (key.length !== 1 || key === ' ') return null;
  const index = items.indexOf(current);
  const order = [...items.slice(index + 1), ...items.slice(0, index + 1)];
  return order.find((item) => textOf(item).toLowerCase().startsWith(key.toLowerCase())) ?? null;
}
