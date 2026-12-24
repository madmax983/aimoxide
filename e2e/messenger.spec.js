// Two people, a crab and a server: the whole thing through real browsers.
const net = require('node:net');
const { test, expect } = require('@playwright/test');

const tag = Date.now().toString(36).slice(-5);
const ALICE = { name: `Alice ${tag}`, password: 'correct horse' };
const BOB = { name: `Bob ${tag}`, password: 'battery staple' };
const key = (name) => name.toLowerCase().replaceAll(' ', '');

// Any console error, uncaught exception or CSP violation fails the test.
function watch(page, problems) {
  page.on('pageerror', (e) => problems.push(`${e}`));
  page.on('console', (m) => {
    if (m.type() === 'error' && !/Failed to load resource/.test(m.text())) problems.push(m.text());
  });
}

async function person(browser, problems) {
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
  const page = await context.newPage();
  watch(page, problems);
  await page.goto('/');
  return page;
}

async function register(page, who) {
  await page.getByTestId('register-open').click();
  await page.getByTestId('register-name').fill(who.name);
  await page.getByTestId('register-password').fill(who.password);
  await page.getByTestId('register-confirm').fill(who.password);
  await page.getByTestId('register-submit').click();
  await expect(page.getByTestId('buddylist')).toBeVisible();
}

async function signOn(page, who) {
  await page.getByTestId('signon-name').fill(who.name);
  await page.getByTestId('signon-password').fill(who.password);
  await page.getByTestId('signon-submit').click();
  await expect(page.getByTestId('buddylist')).toBeVisible();
}

async function addBuddy(page, who) {
  await page.getByTestId('add-buddy-open').click();
  await page.getByTestId('add-buddy-name').fill(who.name);
  await page.getByTestId('add-buddy-submit').click();
  await expect(page.getByTestId(`buddy-${key(who.name)}`)).toBeVisible();
}

/** Opens a conversation with someone who may not be on the list, or blocked. */
async function talkTo(page, who) {
  const row = page.getByTestId(`buddy-${key(who.name)}`);
  if (await row.count() === 0) await addBuddy(page, who);
  await row.dblclick();
  const block = im(page, who).getByTestId('im-block');
  if (await block.textContent() === 'Unblock') await block.click();
  await expect(block).toHaveText('Block');
}

const im = (page, who) => page.getByTestId(`im-window-${key(who.name ?? who)}`);

async function say(page, who, text) {
  const w = im(page, who);
  await w.getByTestId('im-input').fill(text);
  await w.getByTestId('im-send').click();
  await expect(w.getByTestId('im-log')).toContainText(text);
}

test('two people talk, go away, warn, block and come back', async ({ browser }) => {
  const problems = [];
  const alice = await person(browser, problems);
  const bob = await person(browser, problems);
  await register(alice, ALICE);
  await register(bob, BOB);
  await addBuddy(alice, BOB);

  // A conversation, with markup that must stay text.
  await alice.getByTestId(`buddy-${key(BOB.name)}`).dblclick();
  await say(alice, BOB, 'hey <b>bob</b> :-)');
  const atBob = im(bob, ALICE).getByTestId('im-log');
  await expect(atBob).toContainText('hey <b>bob</b>');
  await expect(atBob.locator('b', { hasText: /^bob$/ })).toHaveCount(0);
  await say(bob, ALICE, 'a/s/l');
  await expect(im(alice, BOB).getByTestId('im-log')).toContainText('a/s/l');

  // Typing notice.
  await im(alice, BOB).getByTestId('im-input').pressSequentially('hmm');
  await expect(im(bob, ALICE).getByTestId('im-typing')).toContainText('typing');

  // A reload loses neither the session nor the conversation, nor what arrives meanwhile.
  await alice.goto('about:blank');
  await expect(im(bob, ALICE).getByTestId('im-typing')).toHaveText('');
  await say(bob, ALICE, 'sent while you were reloading');
  await alice.goto('/');
  await expect(alice.getByTestId('buddylist')).toBeVisible();
  await expect(im(alice, BOB).getByTestId('im-log')).toContainText('sent while you were reloading');
  await expect(im(alice, BOB).getByTestId('im-log')).toContainText('a/s/l');

  // Away: answered automatically, with the reader's name filled in.
  await bob.getByTestId('away-open').click();
  await bob.getByTestId('away-set').click();
  await expect(bob.getByTestId('away-back')).toBeVisible();
  await say(alice, BOB, 'you there?');
  await expect(im(alice, BOB).getByTestId('im-log')).toContainText(/auto response/i);
  await bob.getByTestId('away-back').click();

  // Blocked people see an offline buddy and cannot send.
  await im(bob, ALICE).getByTestId('im-block').click();
  const confirm = bob.getByRole('button', { name: /^(block|yes|ok)$/i });
  if (await confirm.last().isVisible().catch(() => false)) await confirm.last().click();
  await im(alice, BOB).getByTestId('im-input').fill('hello?');
  await im(alice, BOB).getByTestId('im-send').click();
  await expect(im(alice, BOB).getByTestId('im-log')).toContainText('not currently signed on');

  expect(problems).toEqual([]);
});

test('signing on elsewhere ends the first session', async ({ browser }) => {
  const problems = [];
  const first = await person(browser, problems);
  await signOn(first, ALICE);
  const second = await person(browser, problems);
  await signOn(second, ALICE);
  await expect(first.getByTestId('signon-form')).toBeVisible();
  await expect(first.getByText(/another location|somewhere else|elsewhere/i).first()).toBeVisible();
  await second.getByTestId('signoff').click();
  await expect(second.getByTestId('signon-form')).toBeVisible();
  expect(problems).toEqual([]);
});

test('the crab answers', async ({ browser }) => {
  const problems = [];
  const page = await person(browser, problems);
  // Thinks better of a second screen name; that window goes as well.
  await page.getByTestId('register-open').click();
  await page.getByTestId('signon-name').fill(BOB.name);
  await page.getByTestId('signon-password').fill(BOB.password);
  await page.getByTestId('signon-password').press('Enter');
  await expect(page.getByTestId('buddylist')).toBeVisible();
  await expect(page.getByTestId('register-form')).toHaveCount(0);
  await page.getByTestId('buddy-smartercrab').dblclick();
  await say(page, 'smartercrab', 'tell me a joke');
  await expect(im(page, 'smartercrab').getByTestId('im-log')).toContainText('Knock knock');
  expect(problems).toEqual([]);
});

test('it works on a phone', async ({ browser }) => {
  const problems = [];
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  const page = await context.newPage();
  watch(page, problems);
  await page.goto('/');
  await signOn(page, BOB);
  await page.getByTestId('buddy-smartercrab').tap();
  await say(page, 'smartercrab', 'help');
  await expect(im(page, 'smartercrab').getByTestId('im-log')).toContainText('8ball');
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  expect(overflow).toBeLessThanOrEqual(0);
  expect(problems).toEqual([]);
});

test('the about page counts its visitors', async ({ page }) => {
  await page.goto('/about.adp');
  await expect(page.getByText('You are visitor number')).toBeVisible();
  await expect(page.locator('.counter')).toHaveText(/^\s*\d{6}\s*$/);
  const csp = (await page.request.get('/about.adp')).headers()['content-security-policy'];
  expect(csp).toContain("default-src 'none'");
});

/** A server between the browser and the real one whose line can be cut. */
async function unreliableLine(target) {
  const { hostname, port } = new URL(target);
  const state = { swallow: false, sockets: new Set() };
  const server = net.createServer((near) => {
    const far = net.connect(Number(port), hostname);
    state.sockets.add(near);
    near.on('close', () => state.sockets.delete(near));
    // Taken from the server, which believes it delivered; lost on the way.
    far.on('data', (chunk) => {
      if (!state.swallow) near.write(chunk);
    });
    near.pipe(far);
    for (const [one, other] of [[near, far], [far, near]]) {
      one.on('error', () => other.destroy());
      one.on('close', () => other.destroy());
    }
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  return {
    url: `http://localhost:${server.address().port}`,
    swallow: (value) => {
      state.swallow = value;
    },
    cut: () => state.sockets.forEach((socket) => socket.destroy()),
    close: () => {
      server.close();
      state.sockets.forEach((socket) => socket.destroy());
    },
  };
}

test('no message is lost with the connection, a reload or another tab', async ({ browser, baseURL }) => {
  const problems = [];
  const line = await unreliableLine(baseURL);
  const context = await browser.newContext({ baseURL: line.url });
  const alice = await context.newPage();
  watch(alice, problems);
  await alice.goto('/');
  await signOn(alice, ALICE);
  const bob = await person(browser, problems);
  await signOn(bob, BOB);
  await talkTo(bob, ALICE);

  const log = im(alice, BOB).getByTestId('im-log');
  await say(bob, ALICE, 'number one');
  await expect(log).toContainText('number one');
  line.swallow(true);
  await say(bob, ALICE, 'number two');
  await bob.waitForTimeout(300);
  line.swallow(false);
  line.cut();
  // The browser is told that the network is back while it still waits.
  await alice.evaluate(() => dispatchEvent(new Event('online')));
  await say(bob, ALICE, 'number three');
  await expect(log).toContainText('number three');
  await expect(log).toContainText('number two');

  // Swallowed again, and the page is loaded again instead.
  line.swallow(true);
  await say(bob, ALICE, 'number four');
  await bob.waitForTimeout(300);
  line.swallow(false);
  line.cut();
  await alice.reload();
  await expect(log).toContainText('number four');

  // A second tab takes over, and the first takes back.
  const other = await context.newPage();
  await other.goto('/');
  await expect(other.getByTestId('buddylist')).toBeVisible();
  await expect(alice.getByTestId('replaced-window')).toBeVisible();
  await say(bob, ALICE, 'number five');
  await expect(im(other, BOB).getByTestId('im-log')).toContainText('number five');
  await alice.getByTestId('replaced-take-back').click();
  await expect(log).toContainText('number five');
  for (const word of ['one', 'two', 'three', 'four', 'five']) {
    await expect(log.getByText(`number ${word}`)).toHaveCount(1);
  }
  line.close();
  // Requests cut off on purpose are not problems of the page.
  expect(problems.filter((problem) => !/net::ERR_/.test(problem))).toEqual([]);
});

test('an emoji does not hurt the crab', async ({ browser }) => {
  const problems = [];
  const page = await person(browser, problems);
  await signOn(page, BOB);
  await page.getByTestId('buddy-smartercrab').dblclick();
  await say(page, 'smartercrab', '\u{1f980} HELP \u{1f980}');
  await expect(im(page, 'smartercrab').getByTestId('im-log')).toContainText('8ball');
  await expect(im(page, 'smartercrab').getByTestId('im-log')).toContainText('\u{1f980}');
  expect(problems).toEqual([]);
});

test('groups are made, renamed and moved to', async ({ browser }) => {
  const problems = [];
  const page = await person(browser, problems);
  await signOn(page, BOB);
  await page.getByTestId('setup-open').click();
  const setup = page.getByTestId('setup-window');
  const chosen = setup.locator('[role=option][aria-selected=true]');
  await setup.getByRole('button', { name: 'Add Group...' }).click();
  await page.getByTestId('add-group-input').fill('Penpals');
  await page.getByTestId('add-group-ok').click();
  // The new one is selected, ready to be renamed.
  await expect(chosen).toHaveText('Penpals');
  await setup.getByRole('button', { name: 'Rename...' }).click();
  await page.getByLabel('Group name:').fill('Old Friends');
  await page.getByRole('button', { name: 'OK' }).click();
  await expect(chosen).toHaveText('Old Friends');
  // To a group that does not exist yet.
  await setup.getByRole('option', { name: 'SmarterCrab' }).click();
  await setup.getByRole('button', { name: 'Move...' }).click();
  await page.getByLabel('Group:', { exact: true }).selectOption({ label: 'New group...' });
  await page.getByLabel('Name of the new group:').fill('Shellfish');
  await page.getByRole('button', { name: 'Move', exact: true }).click();
  await expect(page.getByTestId('group-Shellfish')).toContainText('SmarterCrab');
  expect(problems).toEqual([]);
});

test('a warning on a phone leaves the conversation in place', async ({ browser }) => {
  const problems = [];
  const bob = await person(browser, problems);
  await signOn(bob, BOB);
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  const alice = await context.newPage();
  watch(alice, problems);
  await alice.goto('/');
  await signOn(alice, ALICE);
  await talkTo(bob, ALICE);
  await say(bob, ALICE, 'psst');
  await alice.getByTestId(`buddy-${key(BOB.name)}`).tap();
  await say(alice, BOB, 'what');
  await expect(im(bob, ALICE).getByTestId('im-log')).toContainText('what');
  await im(bob, ALICE).getByTestId('im-warn').click();
  await bob.getByRole('alertdialog').getByRole('button', { name: /^warn/i }).click();
  const news = alice.getByRole('alertdialog', { name: 'You have been warned' });
  await expect(news).toBeVisible();
  // The conversation is still there, behind the box.
  await expect(im(alice, BOB)).toBeVisible();
  await news.getByRole('button', { name: 'OK' }).tap();
  await expect(news).toHaveCount(0);
  await expect(im(alice, BOB)).toBeVisible();

  // The palette stays open while the page changes its size, as with a keyboard.
  await im(alice, BOB).getByRole('button', { name: /smil/i }).tap();
  await expect(alice.locator('.popup')).toBeVisible();
  await alice.setViewportSize({ width: 390, height: 600 });
  await expect(alice.locator('.popup')).toBeInViewport({ ratio: 1 });
  expect(problems).toEqual([]);
});
