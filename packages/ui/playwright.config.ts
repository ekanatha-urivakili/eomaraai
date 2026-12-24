import { defineConfig } from '@playwright/test';

// run.sh starts the engine with a fake model, on this computer, so the app is on localhost. Service workers work there without https.
export default defineConfig({
  testDir: 'e2e',
  timeout: 30_000,
  expect: { timeout: 10_000 }, // the browsers share one model, so a reply can wait for the picture of another test
  workers: 4,
  fullyParallel: true,
  reporter: 'list',
  outputDir: 'test-results',
  use: { baseURL: process.env.BASE_URL, channel: 'chrome', screenshot: 'only-on-failure', trace: 'off' }, // the Chrome of this Mac
  projects: [
    { name: 'phone', use: { browserName: 'chromium', viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true } },
    { name: 'desktop', use: { browserName: 'chromium', viewport: { width: 1280, height: 800 } } },
  ],
});
