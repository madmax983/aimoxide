// Keep other people's colour choices readable (WCAG 2 contrast). Pure.

const HEX = /^#[0-9a-f]{6}$/i;

const channels = (hex) => [1, 3, 5].map((i) => Number.parseInt(hex.slice(i, i + 2), 16));

const toHex = (rgb) => `#${rgb.map((c) => Math.round(c).toString(16).padStart(2, '0')).join('')}`;

export function luminance(hex) {
  const [r, g, b] = channels(hex).map((c) => {
    const s = c / 255;
    return s <= 0.040_45 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrast(a, b) {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

/**
 * `color` on `background`, moved towards black or white only as far as needed
 * to reach `minimum`, so the hue the sender picked survives.
 */
export function readableColor(color, background, minimum = 4.5) {
  const back = HEX.test(background ?? '') ? background : '#ffffff';
  const fore = HEX.test(color ?? '') ? color : '#000000';
  if (contrast(fore, back) >= minimum) return fore.toLowerCase();
  const target = contrast('#000000', back) >= contrast('#ffffff', back) ? 0 : 255;
  const from = channels(fore);
  for (let step = 1; step < 20; step += 1) {
    const mixed = toHex(from.map((c) => c + ((target - c) * step) / 20));
    if (contrast(mixed, back) >= minimum) return mixed;
  }
  return target === 0 ? '#000000' : '#ffffff';
}
