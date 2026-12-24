// The formatting toolbar of an IM window.

import { h } from './dom.js';
import { closePopup, openPopup } from './popup.js';
import { FONTS } from './prefs.js';
import { smileyImage } from './render.js';
import { step } from './roving.js';
import { SMILEYS } from './smileys.js';

const COLORS = [
  ['Black', '#000000'], ['Grey', '#808080'], ['Maroon', '#800000'], ['Red', '#ff0000'], ['Rust', '#d9541e'], ['Orange', '#ff9900'],
  ['Yellow', '#ffff00'], ['Lime', '#00ff00'], ['Green', '#008000'], ['Teal', '#008080'], ['Aqua', '#00ffff'], ['Sky', '#99ccff'],
  ['Blue', '#0000ff'], ['Navy', '#000080'], ['Purple', '#800080'], ['Magenta', '#ff00ff'], ['Pink', '#ffc0cb'], ['White', '#ffffff'],
];

/** A grid of buttons; arrow keys walk through it. */
function palette(label, cells) {
  const el = h('div', { class: 'palette', role: 'group', 'aria-label': label }, cells);
  el.addEventListener('keydown', (event) => {
    const all = [...el.querySelectorAll('button')];
    const next = step(event.key, all, document.activeElement, { horizontal: true }) ?? step(event.key, all, document.activeElement);
    if (!next) return;
    event.preventDefault();
    next.focus();
  });
  return el;
}

function colorPalette(label, none, current, onPick) {
  const pick = (value) => {
    closePopup({ refocus: true });
    onPick(value);
  };
  const cells = COLORS.map(([name, value]) => {
    const cell = h('button', { type: 'button', class: 'swatch', 'aria-label': name, title: name, 'aria-pressed': String(value === current), onClick: () => pick(value) });
    cell.style.backgroundColor = value;
    return cell;
  });
  return h('div', { class: 'palette-box' }, palette(label, cells),
    h('button', { type: 'button', class: 'btn', onClick: () => pick(null) }, none));
}

/**
 * `onStyle(style)` gets the complete new style, `onSmiley(code)` the code to
 * insert. The toolbar starts from `style`.
 */
export function createTools({ style, onStyle, onSmiley }) {
  let now = style;
  const change = (part) => {
    now = { ...now, ...part };
    show();
    onStyle(now);
  };
  const toggle = (name, letter, label) => h('button', { type: 'button', class: `tool-btn tool-${name}`, title: label, 'aria-label': label, testid: `im-${name}`, onClick: () => change({ [name]: !now[name] }) }, letter);
  const toggles = [toggle('bold', 'B', 'Bold'), toggle('italic', 'I', 'Italic'), toggle('underline', 'U', 'Underline')];

  const opener = (label, className, content, popup) => {
    const el = h('button', { type: 'button', class: `tool-btn ${className}`, title: label, 'aria-label': label, 'aria-haspopup': 'true', 'aria-expanded': 'false', testid: `im-${className}` }, content);
    el.addEventListener('click', () => {
      const box = popup();
      openPopup(box, { anchor: el });
      (box.querySelector('[aria-pressed=true]') ?? box.querySelector('button')).focus({ preventScroll: true });
    });
    return el;
  };
  const inkBar = h('span', { class: 'ink' });
  const ink = opener('Text colour', 'text-color', [h('span', { class: 'ink-letter' }, 'A'), inkBar],
    () => colorPalette('Text colour', 'Default', now.color, (color) => change({ color })));
  const paperBar = h('span', { class: 'paper' });
  const paper = opener('Background colour', 'back-color', [paperBar, h('span', { class: 'ink-letter' }, 'A')],
    () => colorPalette('Background colour', 'None', now.background, (background) => change({ background })));

  const font = h('select', { class: 'tool-select', 'aria-label': 'Font', title: 'Font', testid: 'im-font', onChange: () => change({ font: font.value || null }) },
    h('option', { value: '' }, 'Font'), FONTS.map((name) => h('option', { value: name }, name)));
  const size = h('select', { class: 'tool-select tool-size', 'aria-label': 'Size', title: 'Size', testid: 'im-size', onChange: () => change({ size: Number(size.value) }) },
    [1, 2, 3, 4, 5, 6, 7].map((n) => h('option', { value: n }, String(n))));

  const smileys = opener('Insert a smiley', 'smileys', smileyImage({ name: 'smile', label: 'Insert a smiley' }), () =>
    palette('Smileys', SMILEYS.map(({ name, label, codes }) => h('button', {
      type: 'button',
      class: 'smiley-btn',
      title: `${label}  ${codes[0]}`,
      'aria-label': label,
      onClick: () => {
        closePopup();
        onSmiley(codes[0]);
      },
    }, smileyImage({ name, label: null })))));

  function show() {
    ['bold', 'italic', 'underline'].forEach((name, index) => toggles[index].setAttribute('aria-pressed', String(now[name])));
    inkBar.style.backgroundColor = now.color ?? '#000000';
    paperBar.style.backgroundColor = now.background ?? '#ffffff';
    font.value = now.font ?? '';
    size.value = String(now.size);
  }
  show();
  const line = () => h('span', { class: 'tool-line' });
  return h('div', { class: 'im-tools', role: 'toolbar', 'aria-label': 'Formatting' }, font, size, line(), toggles, line(), ink, paper, line(), smileys);
}
