// Menus and palettes that float over everything. One is open at a time.

import { h, icon } from './dom.js';
import { step } from './roving.js';

let current = null;

export function closePopup({ refocus = false } = {}) {
  const popup = current;
  if (!popup) return;
  current = null;
  popup.el.remove();
  document.removeEventListener('pointerdown', popup.outside, true);
  popup.resizing.disconnect();
  popup.anchor?.setAttribute('aria-expanded', 'false');
  if (refocus) popup.opener?.focus({ preventScroll: true });
}

/** Where a box of `size` goes: under `rect`, or above it if there is no room. */
export function popupPosition(rect, size, room) {
  const below = rect.bottom + size.h <= room.h;
  const y = below ? rect.bottom : Math.max(0, rect.top - size.h);
  return { x: Math.max(0, Math.min(rect.left, room.w - size.w)), y: Math.min(y, Math.max(0, room.h - size.h)) };
}

/**
 * Show `el` at an element, or at a point `{x, y}`. When the page changes its
 * size, as with a phone's keyboard, it stays at the element.
 */
export function openPopup(el, { anchor = null, point = null }) {
  closePopup();
  const root = document.getElementById('root');
  let size = root.getBoundingClientRect();
  function place() {
    const rect = point ? { left: point.x, top: point.y, bottom: point.y } : anchor.getBoundingClientRect();
    const at = popupPosition(rect, { w: el.offsetWidth, h: el.offsetHeight }, { w: innerWidth, h: innerHeight });
    el.style.left = `${at.x}px`;
    el.style.top = `${at.y}px`;
  }
  const popup = {
    el,
    anchor,
    opener: document.activeElement,
    outside: (event) => {
      if (el.contains(event.target)) return;
      closePopup();
      // The press that closes a menu must not reopen it from its own button.
      if (anchor?.contains(event.target)) {
        anchor.addEventListener('click', (click) => click.stopImmediatePropagation(), { capture: true, once: true });
      }
    },
    // Like the window manager's, which came first and has moved the windows.
    resizing: new ResizeObserver(() => {
      const before = size;
      size = root.getBoundingClientRect();
      if (size.width === before.width && size.height === before.height) return;
      if (anchor && anchor.getClientRects().length > 0) place();
      else closePopup();
    }),
  };
  current = popup;
  el.classList.add('popup');
  document.body.append(el);
  place();
  anchor?.setAttribute('aria-expanded', 'true');
  document.addEventListener('pointerdown', popup.outside, true);
  popup.resizing.observe(root);
  el.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' || event.key === 'Tab') {
      event.preventDefault();
      event.stopPropagation();
      closePopup({ refocus: true });
    }
  });
}

/**
 * A menu. Items are `{label, icon, action, disabled, testid}` or `null` for a
 * separator; those that are `false` are left out.
 */
export function showMenu(items, where, { label = 'Menu', side = null } = {}) {
  const entries = items.filter((item) => item !== false).map((item) =>
    item === null
      ? h('div', { class: 'menu-line', role: 'separator' })
      : h('button', {
        type: 'button',
        class: 'menu-item',
        role: 'menuitem',
        tabIndex: -1,
        disabled: item.disabled,
        testid: item.testid,
        onClick: () => {
          closePopup({ refocus: true });
          item.action();
        },
      }, item.icon ? icon(item.icon) : h('span', { class: 'menu-gap' }), h('span', null, item.label)));
  const list = h('div', { class: 'menu-items', role: 'menu', 'aria-label': label }, entries);
  const el = h('div', { class: 'menu' }, side, list);
  const buttons = () => [...list.querySelectorAll('button:not(:disabled)')];
  list.addEventListener('keydown', (event) => {
    const next = step(event.key, buttons(), document.activeElement);
    if (!next) return;
    event.preventDefault();
    next.focus();
  });
  list.addEventListener('pointerover', (event) => event.target.closest('button:not(:disabled)')?.focus({ preventScroll: true }));
  openPopup(el, where);
  buttons()[0]?.focus({ preventScroll: true });
}
