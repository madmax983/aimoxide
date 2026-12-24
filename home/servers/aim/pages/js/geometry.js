// Where windows go. Pure; rectangles are `{x, y, w, h}` in CSS pixels.

const clamp = (value, low, high) => Math.max(low, Math.min(value, high));

/** `rect` made to fit inside `area` (`{w, h}`), shrinking only if it must. */
export function fitRect(rect, area) {
  const w = Math.min(rect.w, area.w);
  const h = Math.min(rect.h, area.h);
  return { x: clamp(rect.x, 0, area.w - w), y: clamp(rect.y, 0, area.h - h), w, h };
}

/** `start` resized from its right (`e`), bottom (`s`) or both edges by the pointer's movement. */
export function resizeRect(start, edges, { dx, dy }, min, area) {
  const w = edges.includes('e') ? clamp(start.w + dx, min.w, Math.max(min.w, area.w - start.x)) : start.w;
  const h = edges.includes('s') ? clamp(start.h + dy, min.h, Math.max(min.h, area.h - start.y)) : start.h;
  return { ...start, w, h };
}

const overlap = (a, b) =>
  Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)) *
  Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y));

const STEP = 28;
const GAP = 8;

/**
 * A place for a new window: the free spot nearest to `preferred`, or, on a
 * crowded desktop, a cascade step on from windows already at that corner.
 */
export function placeRect(preferred, others, area) {
  const wanted = fitRect(preferred, area);
  const free = (rect) => others.every((other) => overlap(rect, other) === 0);
  if (free(wanted)) return wanted;
  // Beside other windows first, so that windows line up; then anywhere.
  const range = (end) => Array.from({ length: Math.floor(Math.max(0, end) / STEP) + 1 }, (_, i) => i * STEP);
  const xs = [wanted.x, ...others.flatMap((o) => [o.x, o.x + o.w + GAP]), ...range(area.w - wanted.w)];
  const ys = [wanted.y, ...others.flatMap((o) => [o.y, o.y + o.h + GAP]), ...range(area.h - wanted.h)];
  const inside = (spot) => spot.x + spot.w <= area.w && spot.y + spot.h <= area.h;
  const spots = ys.flatMap((y) => xs.map((x) => ({ ...wanted, x, y }))).filter(inside);
  const distance = (spot) => Math.hypot(spot.x - wanted.x, spot.y - wanted.y);
  const best = spots.filter(free).sort((a, b) => distance(a) - distance(b))[0];
  if (best) return best;
  let rect = wanted;
  const taken = (r) => others.some((o) => Math.abs(o.x - r.x) < STEP / 2 && Math.abs(o.y - r.y) < STEP / 2);
  for (let i = 0; i < 20 && taken(rect); i += 1) {
    const next = fitRect({ ...rect, x: rect.x + STEP, y: rect.y + STEP }, area);
    if (next.x === rect.x && next.y === rect.y) break;
    rect = next;
  }
  return rect;
}
