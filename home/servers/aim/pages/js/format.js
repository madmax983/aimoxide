// Names, times and percent tokens. Pure.

/** The identity of a screen name: `Sk8er Boi` and `sk8erboi` are one person. */
export function keyOf(name) {
  return String(name).toLowerCase().replaceAll(' ', '');
}

const plural = (n, unit) => `${n} ${unit}${n === 1 ? '' : 's'}`;

/** A duration in the two largest units: "2 hours, 5 minutes". */
export function formatDuration(ms) {
  const minutes = Math.max(0, Math.floor(ms / 60_000));
  const days = Math.floor(minutes / 1440);
  const hours = Math.floor((minutes % 1440) / 60);
  const rest = minutes % 60;
  const parts = [
    days > 0 && plural(days, 'day'),
    hours > 0 && plural(hours, 'hour'),
    rest > 0 && plural(rest, 'minute'),
  ].filter(Boolean);
  return parts.slice(0, 2).join(', ') || 'less than a minute';
}

export function formatTime(ms, locale) {
  return new Date(ms).toLocaleTimeString(locale, { hour: 'numeric', minute: '2-digit' });
}

export function formatDate(ms, locale) {
  return new Date(ms).toLocaleDateString(locale, { year: 'numeric', month: 'long', day: 'numeric' });
}

/**
 * Expand `%n` (reader), `%d` (date) and `%t` (time), once: text that an
 * expansion brings in is not expanded again.
 */
export function expandTokens(text, { name, now, locale }) {
  return text.replace(/%[ndt]/g, (token) => {
    if (token === '%n') return name;
    return token === '%d' ? formatDate(now, locale) : formatTime(now, locale);
  });
}

/** Text the server accepts: no control characters but newline and tab. */
export function cleanText(text) {
  return text.replace(/\r\n?/g, '\n').replace(/[\u0000-\u0008\u000b-\u001f\u007f-\u009f]/g, '');
}

/**
 * Put `text`, which could not be sent, back into an input holding `value`:
 * after `returned`, what earlier failures put back, and before what was typed
 * since. Gives the new `value` and `returned`.
 */
export function putBack(value, returned, text) {
  const untouched = returned !== '' && value.startsWith(returned);
  const typed = untouched ? value.slice(returned.length) : value;
  const all = untouched ? `${returned}\n${text}` : text;
  return { returned: all, value: all + (typed !== '' && !typed.startsWith('\n') ? '\n' : '') + typed };
}
