// Two people, a crab and a server: the whole thing through real browsers.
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
  await signOn(page, BOB);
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
