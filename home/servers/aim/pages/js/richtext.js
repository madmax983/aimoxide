// Message text to tokens: text, links and smileys. Pure; the DOM side is
// render.js. Joining the tokens' `text` gives back the input exactly.

import { CODES } from './smileys.js';

const URL_START = /\bhttps?:\/\/[^\s<>"\u0000-\u001f\u007f\u200b-\u200f\u2028-\u202f\u2060-\u2069]+/gi;
const TRAILING = /[.,;:!?'*_~]$/;
const PAIRS = { ')': '(', ']': '[', '}': '{' };
const WORD = /[\p{L}\p{N}]/u;

const count = (text, char) => text.split(char).length - 1;

/** Drop punctuation that belongs to the sentence, not to the address. */
function trimUrl(url) {
  for (;;) {
    const last = url.at(-1);
    const unbalanced = PAIRS[last] && count(url, last) > count(url, PAIRS[last]);
    if (!unbalanced && !TRAILING.test(url)) return url;
    url = url.slice(0, -1);
  }
}

/**
 * The address to link to, or null. Addresses with a user name are refused:
 * `http://bank.example@evil.example` exists only to mislead.
 */
export function safeHref(text) {
  let url;
  try {
    url = new URL(text);
  } catch {
    return null;
  }
  const web = url.protocol === 'http:' || url.protocol === 'https:';
  return web && url.hostname && !url.username && !url.password ? url.href : null;
}

/** A code counts only when it does not run into a word: not in `8:00pm` or `foo:Path`. */
function standsAlone(text, start, code) {
  const before = text[start - 1] ?? ' ';
  const after = text[start + code.length] ?? ' ';
  const nose = code.length > 2;
  if (WORD.test(code[0]) && WORD.test(before)) return false;
  if (WORD.test(code.at(-1)) && WORD.test(after)) return false;
  // Short codes made of a digit's neighbours: `2:(`, `x<3`, `C:\`, `://`.
  if (!nose && /[0-9]/.test(before)) return false;
  if (code === '<3') return !WORD.test(before) && !WORD.test(after);
  if (/[\\/]$/.test(code)) return !WORD.test(before) && !WORD.test(after) && !/[\\/]/.test(after);
  return true;
}

function pushText(tokens, text) {
  if (!text) return;
  const last = tokens.at(-1);
  if (last?.type === 'text') last.text += text;
  else tokens.push({ type: 'text', text });
}

function pushSmileys(tokens, text) {
  let from = 0;
  let at = 0;
  while (at < text.length) {
    const hit = CODES.find(({ code }) => text.startsWith(code, at) && standsAlone(text, at, code));
    if (hit) {
      pushText(tokens, text.slice(from, at));
      tokens.push({ type: 'smiley', text: hit.code, name: hit.smiley.name, label: hit.smiley.label });
      at += hit.code.length;
      from = at;
    } else {
      at += 1;
    }
  }
  pushText(tokens, text.slice(from));
}

/** Split `text` into `{type: 'text'|'link'|'smiley', text, ...}` tokens. */
export function tokenize(text) {
  const tokens = [];
  let from = 0;
  for (const match of text.matchAll(URL_START)) {
    const shown = trimUrl(match[0]);
    const href = safeHref(shown);
    if (!href) continue;
    pushSmileys(tokens, text.slice(from, match.index));
    tokens.push({ type: 'link', text: shown, href });
    from = match.index + shown.length;
  }
  pushSmileys(tokens, text.slice(from));
  return tokens;
}
