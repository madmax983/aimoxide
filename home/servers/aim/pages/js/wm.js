// The window manager: stacking, focus, moving, minimising, modality.
//
// Below 640px the style sheet shows only the `is-front` window, full screen;
// nothing here depends on that except what is focused on opening.

import { h, isPhone, newId } from './dom.js';
import { fitRect, placeRect, resizeRect } from './geometry.js';

const FOCUSABLE = 'input:not([type=hidden]):not(:disabled), textarea:not(:disabled), select:not(:disabled), button:not(:disabled), a[href], [tabindex="0"]';

const isTextField = (el) => el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && !['checkbox', 'radio', 'button', 'submit'].includes(el.type));

const titleButton = (name, label, onClick) =>
  h('button', { type: 'button', class: `title-btn title-${name}`, 'aria-label': label, title: label, onClick },
    h('img', { src: `/img/ui/${name}.svg`, alt: '', width: 9, height: 8, draggable: 'false' }));

/**
 * `desktop` is the element windows live in; `others` are made inert while a
 * modal window is open; `layout` remembers rectangles by window id.
 */
export function createWm({ desktop, others = [], layout }) {
  const windows = new Map();
  // Ids from bottom to top.
  let stack = [];
  let activeId = null;
  const listeners = new Set();
  const shade = h('div', { class: 'shade', hidden: true });
  desktop.append(shade);

  const area = () => ({ w: desktop.clientWidth, h: desktop.clientHeight });
  const changed = () => listeners.forEach((listener) => listener());

  function restack() {
    const visible = stack.filter((id) => !windows.get(id).minimised);
    const modal = visible.findLast((id) => windows.get(id).modal) ?? null;
    // What a phone shows: the top window, and message boxes over it.
    const front = visible.findLast((id) => !windows.get(id).modal && !windows.get(id).overlay) ?? null;
    if (activeId !== null && !visible.includes(activeId)) activeId = null;
    stack.forEach((id, index) => {
      const win = windows.get(id);
      win.el.style.zIndex = String(10 + index * 2);
      win.el.hidden = win.minimised;
      win.el.inert = modal !== null && id !== modal;
      win.el.classList.toggle('is-active', id === activeId);
      win.el.classList.toggle('is-front', id === front || id === modal || win.overlay);
    });
    shade.hidden = modal === null;
    if (modal !== null) shade.style.zIndex = String(9 + stack.indexOf(modal) * 2);
    for (const el of others) el.inert = modal !== null;
    desktop.classList.toggle('has-windows', front !== null);
    changed();
  }

  function applyRect(win) {
    if (win.maximised) return;
    const rect = fitRect(win.rect, area());
    win.el.style.left = `${Math.round(rect.x)}px`;
    win.el.style.top = `${Math.round(rect.y)}px`;
    win.el.style.width = `${Math.round(rect.w)}px`;
    if (win.sized) win.el.style.height = `${Math.round(rect.h)}px`;
  }

  const remember = (win) => layout.set(win.id, { ...win.rect, max: win.maximised });

  /** Follow the pointer from `event` until released. */
  function track(event, win, onMove) {
    const target = event.currentTarget;
    const from = { x: event.clientX, y: event.clientY };
    const start = fitRect(win.rect, area());
    target.setPointerCapture(event.pointerId);
    const move = (e) => {
      win.rect = onMove(start, { dx: e.clientX - from.x, dy: e.clientY - from.y });
      applyRect(win);
    };
    const end = () => {
      target.removeEventListener('pointermove', move);
      target.removeEventListener('pointerup', end);
      target.removeEventListener('pointercancel', end);
      remember(win);
    };
    target.addEventListener('pointermove', move);
    target.addEventListener('pointerup', end);
    target.addEventListener('pointercancel', end);
  }

  function setMaximised(win, value) {
    win.maximised = value;
    win.el.classList.toggle('is-max', value);
    const label = value ? 'Restore' : 'Maximise';
    const image = win.maxButton.querySelector('img');
    image.src = `/img/ui/${value ? 'restore' : 'max'}.svg`;
    win.maxButton.title = label;
    win.maxButton.setAttribute('aria-label', label);
    applyRect(win);
    remember(win);
  }

  function build(win, options) {
    const titleId = newId('title');
    win.titleText = h('h2', { id: titleId, class: 'title-text' }, options.title);
    win.maxButton = options.maximizable ? titleButton('max', 'Maximise', () => setMaximised(win, !win.maximised)) : null;
    const bar = h('div', { class: 'title-bar' },
      h('img', { src: `/img/icons/${options.icon}.svg`, alt: '', width: 16, height: 16, draggable: 'false' }),
      win.titleText,
      h('div', { class: 'title-btns' },
        win.minimizable && titleButton('min', 'Minimise', () => win.minimise()),
        win.maxButton,
        win.closable && titleButton('close', 'Close', () => win.close())));
    bar.addEventListener('pointerdown', (event) => {
      if (event.button !== 0 || event.target.closest('button') || win.maximised || isPhone()) return;
      track(event, win, (start, { dx, dy }) => fitRect({ ...start, x: start.x + dx, y: start.y + dy }, area()));
    });
    if (options.maximizable) {
      bar.addEventListener('dblclick', (event) => {
        if (!event.target.closest('button') && !isPhone()) setMaximised(win, !win.maximised);
      });
    }
    const grips = options.resizable
      ? ['e', 's', 'se'].map((edges) => h('div', {
        class: `grip grip-${edges}`,
        onPointerdown: (event) => {
          event.preventDefault();
          const min = { w: options.minWidth ?? 200, h: options.minHeight ?? 160 };
          track(event, win, (start, delta) => resizeRect(start, edges, delta, min, area()));
        },
      }))
      : [];
    win.el = h('section', {
      class: ['win', win.overlay && 'is-overlay', options.class].filter(Boolean).join(' '),
      role: options.role ?? 'dialog',
      'aria-labelledby': titleId,
      'aria-modal': win.modal ? 'true' : null,
      tabIndex: -1,
      testid: options.testid,
    }, bar, h('div', { class: 'win-body' }, options.content), ...grips);
    // Capture, so that the window is active before its controls react.
    win.el.addEventListener('pointerdown', () => activate(win), true);
    win.el.addEventListener('focusin', (event) => {
      if (event.target !== win.el) win.lastFocus = event.target;
      activate(win);
    });
    win.el.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && options.escape && win.closable && !event.defaultPrevented) {
        event.preventDefault();
        win.close();
      }
    });
  }

  /** Mark active and raise, without touching the keyboard focus. */
  function activate(win) {
    if (win.closed || (activeId === win.id && stack.at(-1) === win.id)) return;
    stack = [...stack.filter((id) => id !== win.id), win.id];
    win.minimised = false;
    activeId = win.id;
    restack();
    win.onActivate?.();
  }

  function takeFocus(win) {
    // On a phone, focusing a field would throw up the keyboard uninvited.
    const last = win.lastFocus?.isConnected ? win.lastFocus : null;
    const target = isPhone() ? null : last ?? win.el.querySelector('[data-autofocus]') ?? win.el.querySelector(`.win-body :is(${FOCUSABLE})`);
    (target ?? win.el).focus({ preventScroll: true });
  }

  function open(options) {
    const existing = windows.get(options.id);
    if (existing) {
      if (options.activate !== false) existing.focus();
      return existing;
    }
    const saved = layout.get(options.id);
    const opener = document.activeElement;
    const win = {
      id: options.id,
      icon: options.icon,
      title: options.title,
      modal: options.modal === true,
      // News over whatever a phone shows; elsewhere a window like any other.
      overlay: options.overlay === true,
      taskbar: options.modal !== true,
      minimizable: options.minimizable ?? options.modal !== true,
      closable: options.closable ?? true,
      onActivate: options.onActivate,
      minimised: false,
      maximised: false,
      flashing: false,
      closed: false,
      sized: options.height !== undefined,
      lastFocus: null,
      get active() {
        return activeId === win.id;
      },
      focus() {
        activate(win);
        takeFocus(win);
      },
      minimise() {
        win.minimised = true;
        const wasActive = win.active;
        restack();
        if (wasActive) focusTop();
      },
      close(reason = 'user') {
        if (win.closed) return;
        win.closed = true;
        const hadFocus = win.active;
        windows.delete(win.id);
        stack = stack.filter((id) => id !== win.id);
        win.el.remove();
        restack();
        options.onClose?.(reason);
        if (hadFocus && reason === 'user') {
          const back = opener?.isConnected && opener !== document.body && opener.closest('.win, .taskbar, .desk-icons');
          if (back && !back.hidden && !back.inert && !isPhone()) opener.focus();
          else focusTop();
        }
      },
      setTitle(title) {
        if (title === win.title) return;
        win.title = title;
        win.titleText.textContent = title;
        changed();
      },
      setFlashing(value) {
        if (value === win.flashing) return;
        win.flashing = value;
        win.el.classList.toggle('is-flashing', value);
        changed();
      },
    };
    build(win, options);
    // A conversation that must not interrupt goes under the window in use.
    const behind = options.under === true && activeId !== null && (isPhone() || isTextField(document.activeElement));
    windows.set(win.id, win);
    stack = behind ? stack.toSpliced(stack.indexOf(activeId), 0, win.id) : [...stack, win.id];
    desktop.append(win.el);
    win.el.style.width = `${options.width}px`;
    if (win.sized) win.el.style.height = `${options.height}px`;
    const size = { w: options.width, h: options.height ?? win.el.offsetHeight };
    const room = area();
    const centre = { x: (room.w - size.w) / 2, y: (room.h - size.h) * 0.4 };
    const at = options.place?.(room, size) ?? centre;
    const othersThere = [...windows.values()].filter((w) => w !== win && !w.minimised).map((w) => fitRect(w.rect, room));
    win.rect = saved ?? (options.modal ? fitRect({ ...at, ...size }, room) : placeRect({ ...at, ...size }, othersThere, room));
    if (saved && !win.sized) win.rect = { ...win.rect, ...size };
    if (saved?.max && options.maximizable) setMaximised(win, true);
    applyRect(win);
    restack();
    if (options.activate !== false) win.focus();
    return win;
  }

  /** Focus the topmost window, if any. */
  function focusTop() {
    const top = stack.findLast((id) => !windows.get(id).minimised);
    if (top) windows.get(top).focus();
    else document.body.focus();
  }

  // Not the window's resize event: the desktop also follows the on-screen keyboard.
  new ResizeObserver(() => windows.forEach((win) => applyRect(win))).observe(desktop);

  return {
    open,
    focusTop,
    get: (id) => windows.get(id) ?? null,
    get active() {
      return activeId;
    },
    /** In the order they were opened. */
    list: () => [...windows.values()],
    /** The taskbar's button: raise, or minimise what is already in front. */
    toggle(id) {
      const win = windows.get(id);
      if (!win) return;
      if (win.active && !win.minimised && win.minimizable) win.minimise();
      else win.focus();
    },
    closeAll(reason) {
      for (const win of [...windows.values()]) win.close(reason);
    },
    minimiseAll() {
      for (const win of windows.values()) win.minimised = win.minimizable && !win.modal;
      restack();
    },
    subscribe(listener) {
      listeners.add(listener);
    },
  };
}
