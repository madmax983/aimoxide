// The yellow tooltip of the buddy list. Its text is also in aria-description.

import { h } from './dom.js';

const DELAY_MS = 450;

export function createTooltip() {
  const el = h('div', { class: 'tooltip', 'aria-hidden': 'true' });
  let timer = null;
  let anchor = null;
  function hide() {
    clearTimeout(timer);
    anchor = null;
    el.remove();
  }
  function place() {
    if (!anchor?.isConnected) return hide();
    document.body.append(el);
    const box = anchor.getBoundingClientRect();
    const left = Math.max(4, Math.min(box.left + 28, innerWidth - el.offsetWidth - 4));
    const below = box.bottom + 4 + el.offsetHeight <= innerHeight;
    el.style.left = `${left}px`;
    el.style.top = `${below ? box.bottom + 4 : box.top - el.offsetHeight - 4}px`;
  }
  return {
    hide,
    show(target, lines) {
      if (target === anchor) return;
      hide();
      anchor = target;
      el.replaceChildren(...lines.map((line, index) => h(index === 0 ? 'strong' : 'div', null, line)));
      timer = setTimeout(place, DELAY_MS);
    },
  };
}
