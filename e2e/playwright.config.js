// Runs against an already running server: AIMOXIDE_TEST_URL or localhost:8000.
const { defineConfig } = require('@playwright/test');

module.exports = defineConfig({
  testDir: '.',
  timeout: 45_000,
  expect: { timeout: 10_000 },
  // Tests register screen names from one address, which is rate limited: they
  // share the accounts made in the first test.
  workers: 1,
  use: {
    baseURL: process.env.AIMOXIDE_TEST_URL || 'http://localhost:8000',
    trace: process.env.CI ? 'retain-on-failure' : 'off',
    launchOptions: process.env.PW_CHROMIUM ? { executablePath: process.env.PW_CHROMIUM } : {},
  },
});
