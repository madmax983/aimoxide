// Tokens and message styles to DOM.

import { readableColor } from './contrast.js';
import { h } from './dom.js';
import { tokenize } from './richtext.js';

const SIZES = [12, 13, 14, 17, 21, 27, 34];

const FONT_STACKS = {
  Arial: 'Arial, Helvetica, sans-serif',
  'Times New Roman': '"Times New Roman", Times, serif',
  'Courier New': '"Courier New", Courier, monospace',
  'Comic Sans MS': '"Comic Sans MS", "Comic Neue", "Chalkboard SE", cursive',
  Verdana: 'Verdana, Geneva, sans-serif',
  Georgia: 'Georgia, serif',
};

/** Show `el` in `style` (complete, see prefs.js), on a white ground. */
export function applyStyle(el, style) {
  el.style.fontWeight = style.bold ? 'bold' : 'normal';
  el.style.fontStyle = style.italic ? 'italic' : 'normal';
  el.style.textDecoration = style.underline ? 'underline' : 'none';
  el.style.fontSize = `${SIZES[style.size - 1]}px`;
  el.style.fontFamily = FONT_STACKS[style.font] ?? '';
  el.style.backgroundColor = style.background ?? '';
  el.style.color = readableColor(style.color, style.background);
}

/** A picture only; whoever shows it supplies the words. */
export function smileyImage({ name, label }) {
  return h('img', { src: `/img/smileys/${name}.svg`, alt: '', title: label, width: 18, height: 18, class: 'smiley', draggable: 'false' });
}

function tokenNode(token) {
  // The code stays in the text, for copying, searching and screen readers.
  if (token.type === 'smiley') return h('span', { class: 'emote' }, smileyImage(token), h('span', { class: 'sr-only' }, token.text));
  if (token.type === 'link') {
    // The title shows the address as the browser reads it (punycode and all).
    return h('a', { href: token.href, title: token.href, target: '_blank', rel: 'noopener noreferrer nofollow' }, token.text);
  }
  return document.createTextNode(token.text);
}

/** Nodes for `text`, with links and smileys. */
export function richNodes(text) {
  return tokenize(text).map(tokenNode);
}
