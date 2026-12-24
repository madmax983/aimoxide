// The only way this client makes elements: createElement and text nodes.
// Strings are always text, never markup.

const PROPERTIES = new Set(['value', 'checked', 'selected', 'disabled', 'hidden', 'tabIndex', 'htmlFor', 'className']);

/**
 * An element. In `props`, `onX` adds a listener, `testid` sets `data-testid`,
 * `true` a bare attribute, and `null`, `undefined` and `false` are left out.
 */
export function h(tag, props, ...children) {
  const el = document.createElement(tag);
  for (const [name, value] of Object.entries(props ?? {})) {
    if (value === undefined || value === null || value === false) continue;
    if (typeof value === 'function') el.addEventListener(name.slice(2).toLowerCase(), value);
    else if (PROPERTIES.has(name)) el[name] = value;
    else if (name === 'testid') el.dataset.testid = value;
    else el.setAttribute(name, value === true ? '' : String(value));
  }
  el.append(...children.flat().filter((child) => child !== null && child !== undefined && child !== false));
  return el;
}

let lastId = 0;
/** An id for label/for and aria-labelledby pairs. */
export const newId = (prefix) => `${prefix}-${(lastId += 1)}`;

/** A decorative picture from img/icons. */
export function icon(name, size = 16) {
  return h('img', { src: `/img/icons/${name}.svg`, alt: '', width: size, height: size, class: 'icon', draggable: 'false' });
}

/** A push button with an optional icon. */
export function button(label, { icon: iconName, class: className = '', ...props } = {}) {
  return h('button', { type: 'button', class: `btn ${className}`.trim(), ...props }, iconName && icon(iconName), h('span', null, label));
}

/** A labelled field, label first. */
export function field(label, control, hint) {
  control.id ||= newId('field');
  const hintEl = hint && h('p', { class: 'hint', id: newId('hint') }, hint);
  if (hintEl) control.setAttribute('aria-describedby', hintEl.id);
  return h('div', { class: 'field' }, h('label', { htmlFor: control.id }, label), control, hintEl);
}

/** A check box or radio button with its label after it. */
export function choice(type, label, props) {
  const input = h('input', { type, ...props });
  input.id ||= newId('choice');
  return { input, el: h('div', { class: 'choice' }, input, h('label', { htmlFor: input.id }, label)) };
}

export const isPhone = () => matchMedia('(max-width: 640px)').matches;
export const reducedMotion = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
export const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * Run `action` when `form` is submitted: controls are off meanwhile, and what
 * it throws is shown in the form.
 */
export function onSubmit(form, action) {
  const error = h('p', { class: 'form-error', role: 'alert', hidden: true });
  form.querySelector('.dialog-buttons')?.before(error);
  if (!error.isConnected && !error.parentNode) form.append(error);
  let busy = false;
  form.addEventListener('submit', async (event) => {
    event.preventDefault();
    if (busy) return;
    busy = true;
    error.hidden = true;
    form.setAttribute('aria-busy', 'true');
    try {
      await action(new FormData(form));
    } catch (problem) {
      error.textContent = problem.message;
      error.hidden = false;
    } finally {
      busy = false;
      form.removeAttribute('aria-busy');
    }
  });
  return error;
}

/** Thrown by form handlers for what the form itself can tell is wrong. */
export class FormError extends Error {}
