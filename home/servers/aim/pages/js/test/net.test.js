import assert from 'node:assert/strict';
import { test } from 'node:test';
import { ApiError, createApi } from '../api.js';
import { backoff, createStream } from '../stream.js';
import { FakeTimers } from './helpers.js';

const json = (status, body) => new Response(JSON.stringify(body), { status });

function api(answer) {
  const calls = [];
  let lost = 0;
  return {
    calls,
    get lost() {
      return lost;
    },
    api: createApi({
      fetch: async (url, init) => {
        calls.push({ url, ...init, body: init.body && JSON.parse(init.body) });
        return answer();
      },
      onNotSignedOn: () => {
        lost += 1;
      },
    }),
  };
}

test('requests are as the design says', async () => {
  const t = api(() => json(200, { ok: 1 }));
  const { api: a } = t;
  await a.session();
  assert.deepEqual([t.calls[0].url, t.calls[0].method, t.calls[0].body], ['/api/session', 'GET', undefined]);
  const expected = [
    [a.register('A', 'p'), 'register', { screenName: 'A', password: 'p' }],
    [a.register('A', 'p', 'c'), 'register', { screenName: 'A', password: 'p', invite: 'c' }],
    [a.signOn('A', 'p'), 'signon', { screenName: 'A', password: 'p' }],
    [a.signOff(), 'signoff', {}],
    [a.im('B', 't', { bold: true }), 'im', { to: 'B', text: 't', style: { bold: true } }],
    [a.typing('B', 'paused'), 'typing', { to: 'B', state: 'paused' }],
    [a.away(null), 'away', { message: null }],
    [a.idle(true, 600), 'idle', { idle: true, seconds: 600 }],
    [a.idle(false, 0), 'idle', { idle: false }],
    [a.warn('B', true), 'warn', { screenName: 'B', anonymous: true }],
    [a.block('B', true), 'block', { screenName: 'B', blocked: true }],
    [a.privacy('buddies'), 'privacy', { mode: 'buddies' }],
    [a.addBuddy('B', 'G'), 'buddies', { action: 'add', screenName: 'B', group: 'G' }],
    [a.removeBuddy('B'), 'buddies', { action: 'remove', screenName: 'B' }],
    [a.moveBuddy('B', 'G'), 'buddies', { action: 'move', screenName: 'B', group: 'G' }],
    [a.addGroup('G'), 'buddies', { action: 'addGroup', group: 'G' }],
    [a.removeGroup('G'), 'buddies', { action: 'removeGroup', group: 'G' }],
    [a.renameGroup('G', 'H'), 'buddies', { action: 'renameGroup', group: 'G', to: 'H' }],
    [a.profile('x'), 'profile', { profile: 'x' }],
    [a.password('a', 'b'), 'password', { current: 'a', new: 'b' }],
    [a.deleteAccount('a'), 'delete', { password: 'a' }],
  ];
  await Promise.all(expected.map(([promise]) => promise));
  expected.forEach(([, path, body], i) => {
    const call = t.calls[i + 1];
    assert.deepEqual([call.url, call.method, call.body], [`/api/${path}`, 'POST', body]);
    assert.equal(call.headers['X-Aimoxide'], '1');
    assert.equal(call.headers['Content-Type'], 'application/json');
    // The last word about typing is said while the page goes away.
    assert.equal(call.keepalive, path === 'typing');
  });
  await a.info('Sk8er Boi&x=1');
  assert.equal(t.calls.at(-1).url, '/api/info?screenName=Sk8er%20Boi%26x%3D1');
});

test('errors carry the code and the message to show', async () => {
  const t = api(() => json(404, { error: 'not_online', message: 'Nope.' }));
  await assert.rejects(t.api.im('B', 'x', {}), (e) => e instanceof ApiError && e.code === 'not_online' && e.message === 'Nope.' && e.status === 404);
  assert.equal(t.lost, 0);
});

test('a lost session is reported, a wrong password is not', async () => {
  const lost = api(() => json(401, { error: 'not_signed_on', message: 'x' }));
  await assert.rejects(lost.api.away(null));
  assert.equal(lost.lost, 1);
  const wrong = api(() => json(401, { error: 'invalid_credentials', message: 'x' }));
  await assert.rejects(wrong.api.signOn('A', 'b'));
  assert.equal(wrong.lost, 0);
});

test('proxies, broken answers and dead networks', async () => {
  await assert.rejects(api(() => new Response('<h1>502</h1>', { status: 502 })).api.session(), { code: 'server_error', status: 502 });
  await assert.rejects(api(() => new Response('hm')).api.session(), { code: 'server_error' });
  await assert.rejects(api(() => { throw new TypeError('fetch failed'); }).api.session(), { code: 'network' });
});

class FakeEventSource extends EventTarget {
  static all = [];
  readyState = 0;
  constructor(url) {
    super();
    this.url = url;
    FakeEventSource.all.push(this);
  }
  close() {
    this.readyState = 2;
  }
  say(type, data, lastEventId = '') {
    this.dispatchEvent(Object.assign(new Event(type), { data: typeof data === 'string' ? data : JSON.stringify(data), lastEventId }));
  }
  fail(readyState) {
    this.readyState = readyState;
    this.dispatchEvent(new Event('error'));
  }
}

function streaming(checkSession = async () => ({ signedOn: true }), seen = null) {
  FakeEventSource.all = [];
  const timers = new FakeTimers();
  const log = [];
  const stream = createStream({
    EventSource: FakeEventSource,
    checkSession,
    resumeFrom: () => seen,
    onEvent: (type, data, id) => {
      log.push([type, data]);
      if (id) seen = id;
    },
    onStatus: (status) => log.push(status),
    onSignedOut: () => log.push('signed out'),
    timers,
    random: () => 1,
  });
  return { stream, timers, log, sources: FakeEventSource.all, last: () => FakeEventSource.all.at(-1) };
}
const settle = () => new Promise((resolve) => setImmediate(resolve));

test('events are parsed and passed on', () => {
  const { stream, log, last } = streaming();
  stream.start();
  last().dispatchEvent(new Event('open'));
  last().say('im', { id: 1 });
  last().say('im', '{broken');
  assert.deepEqual(log, ['connecting', 'open', ['im', { id: 1 }]]);
});

test('EventSource mends dropped connections itself', () => {
  const { stream, log, last, sources } = streaming();
  stream.start();
  last().dispatchEvent(new Event('open'));
  last().fail(0);
  last().dispatchEvent(new Event('open'));
  assert.deepEqual(log, ['connecting', 'open', 'reconnecting', 'open']);
  assert.equal(sources.length, 1);
});

test('after a fatal error: still signed on means again, with backoff', async () => {
  const { stream, timers, log, last, sources } = streaming();
  stream.start();
  for (const delay of [1000, 2000, 4000]) {
    const before = sources.length;
    last().fail(2);
    await settle();
    timers.advance(delay - 1);
    assert.equal(sources.length, before);
    timers.advance(1);
    assert.equal(sources.length, before + 1);
  }
  last().dispatchEvent(new Event('open'));
  assert.deepEqual(log, ['connecting', 'reconnecting', 'open']);
});

test('after a fatal error: signed off means so', async () => {
  const { stream, timers, log, last } = streaming(async () => ({ signedOn: false }));
  stream.start();
  last().fail(2);
  await settle();
  assert.deepEqual(log, ['connecting', 'reconnecting', 'closed', 'signed out']);
  assert.equal(timers.pending, 0);
});

test('an unreachable server is tried again; the network coming back hurries it', async () => {
  const { stream, last, sources } = streaming(async () => { throw new Error('offline'); });
  stream.start();
  last().fail(2);
  await settle();
  stream.retryNow();
  assert.equal(sources.length, 2);
  last().dispatchEvent(new Event('open'));
  stream.retryNow();
  assert.equal(sources.length, 2);
  assert.equal(stream.status, 'open');
});

test('every new source goes on where the last one was', async () => {
  const { stream, timers, last, sources } = streaming();
  stream.start();
  assert.equal(last().url, '/api/stream');
  last().say('hello', {}, '1700-1');
  last().say('im', { id: 1 }, '1700-2');
  // The browser's own attempt, cut short because the network is back.
  last().fail(0);
  stream.retryNow();
  assert.equal(last().url, '/api/stream?after=1700-2');
  last().say('im', { id: 2 }, '1700-3');
  // An HTTP error.
  last().fail(2);
  await settle();
  timers.advance(60_000);
  assert.equal(sources.length, 3);
  assert.equal(last().url, '/api/stream?after=1700-3');
  // Taking over from another tab, or a page that was loaded again.
  stream.stop();
  stream.start();
  assert.equal(last().url, '/api/stream?after=1700-3');
});

test('a resume point is only ever a value', () => {
  const { stream, last } = streaming(undefined, '1&x=2');
  stream.start();
  assert.equal(last().url, '/api/stream?after=1%26x%3D2');
});

test('bye ends it for good', () => {
  const { stream, log, last, sources, timers } = streaming();
  stream.start();
  const source = last();
  source.say('bye', { reason: 'kicked' });
  source.fail(2);
  assert.equal(source.readyState, 2);
  assert.deepEqual(log, ['connecting', 'closed', ['bye', { reason: 'kicked' }]]);
  assert.equal(sources.length, 1);
  assert.equal(timers.pending, 0);
});

test('an answer that comes after stopping is ignored', async () => {
  const { stream, log, last, timers } = streaming(async () => ({ signedOn: false }));
  stream.start();
  last().fail(2);
  stream.stop();
  await settle();
  assert.deepEqual(log, ['connecting', 'reconnecting', 'closed']);
  assert.equal(timers.pending, 0);
});

test('backoff grows, is capped and never zero', () => {
  assert.equal(backoff(0, () => 0), 500);
  assert.equal(backoff(3, () => 1), 8000);
  assert.equal(backoff(50, () => 1), 30_000);
});
