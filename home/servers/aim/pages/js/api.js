// The HTTP API of docs/design.md.

const TIMEOUT_MS = 20_000;

/** A request the server refused, or that never reached it (`code: 'network'`). */
export class ApiError extends Error {
  constructor(code, message, status = 0) {
    super(message);
    this.name = 'ApiError';
    this.code = code;
    this.status = status;
  }
}

async function errorFrom(response) {
  let body = null;
  try {
    body = await response.json();
  } catch {
    // Not from the application: a proxy's error page, say.
  }
  const code = typeof body?.error === 'string' ? body.error : 'server_error';
  const message = typeof body?.message === 'string' ? body.message : 'The server is having a bad day. Please try again.';
  return new ApiError(code, message, response.status);
}

/** `onNotSignedOn` is called when any request finds the session gone. */
export function createApi({ fetch = globalThis.fetch.bind(globalThis), onNotSignedOn = () => {} } = {}) {
  async function request(method, path, body, { keepalive = false } = {}) {
    const headers = method === 'POST' ? { 'Content-Type': 'application/json', 'X-Aimoxide': '1' } : {};
    let response;
    try {
      response = await fetch(`/api/${path}`, {
        method,
        headers,
        body: body === undefined ? undefined : JSON.stringify(body),
        credentials: 'same-origin',
        cache: 'no-store',
        keepalive,
        signal: AbortSignal.timeout(TIMEOUT_MS),
      });
    } catch {
      throw new ApiError('network', 'The server could not be reached. Check your connection and try again.');
    }
    if (!response.ok) {
      const error = await errorFrom(response);
      if (error.code === 'not_signed_on') onNotSignedOn(error);
      throw error;
    }
    try {
      return await response.json();
    } catch {
      throw new ApiError('server_error', 'The server sent an answer that makes no sense.', response.status);
    }
  }
  const post = (path, body = {}, options = {}) => request('POST', path, body, options);
  return {
    session: () => request('GET', 'session'),
    register: (screenName, password, invite) =>
      post('register', invite ? { screenName, password, invite } : { screenName, password }),
    signOn: (screenName, password) => post('signon', { screenName, password }),
    signOff: () => post('signoff'),
    im: (to, text, style) => post('im', { to, text, style }),
    // Also said when the page goes away.
    typing: (to, state) => post('typing', { to, state }, { keepalive: true }),
    away: (message) => post('away', { message }),
    idle: (idle, seconds) => post('idle', idle ? { idle, seconds } : { idle }),
    warn: (screenName, anonymous) => post('warn', { screenName, anonymous }),
    block: (screenName, blocked) => post('block', { screenName, blocked }),
    privacy: (mode) => post('privacy', { mode }),
    addBuddy: (screenName, group) => post('buddies', { action: 'add', screenName, group }),
    removeBuddy: (screenName) => post('buddies', { action: 'remove', screenName }),
    moveBuddy: (screenName, group) => post('buddies', { action: 'move', screenName, group }),
    addGroup: (group) => post('buddies', { action: 'addGroup', group }),
    removeGroup: (group) => post('buddies', { action: 'removeGroup', group }),
    renameGroup: (group, to) => post('buddies', { action: 'renameGroup', group, to }),
    info: (screenName) => request('GET', `info?screenName=${encodeURIComponent(screenName)}`),
    profile: (profile) => post('profile', { profile }),
    password: (current, next) => post('password', { current, new: next }),
    deleteAccount: (password) => post('delete', { password }),
  };
}
