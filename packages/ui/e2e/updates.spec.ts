import { expect, test, type Page } from '@playwright/test';
import { watch } from './kit';

// The engine never asks GitHub here. Its part is tested in crates/eomara-core/tests/api.rs, and this looks at what the page does with it.
watch();

const newer = { current: '1.1.0', latest: '9.1.0', newer: true, page: 'https://github.com/ekanatha-urivakili/eomaraai/releases/tag/9.1.0', install: 'yes', size: 21_000_000, auto: true, possible: true, checked_at: null, error: '', step: 'idle', percent: 0 };
async function owner(page: Page, project: string) {
  await page.goto('/app/');
  await page.getByLabel('Email').fill(`admin-${project}@example.com`);
  await page.getByLabel('Password').fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Chats' }).filter({ visible: true })).toBeVisible();
}

test('a newer version is offered on every page, can wait, and is installed after a press', async ({ page }, info) => {
  let now: object = newer;
  const pressed: string[] = [];
  await page.route('**/api/updates**', async (route) => {
    const what = new URL(route.request().url()).pathname.split('/')[3];
    if (what) pressed.push(what);
    if (what === 'install') now = { ...newer, step: 'loading', percent: 40 };
    await route.fulfill({ json: now });
  });
  await owner(page, info.project.name);
  const line = page.getByRole('status').filter({ hasText: 'Eomara AI 9.1.0 is available' });
  await expect(line).toBeVisible();
  await line.getByRole('button', { name: 'Later' }).click();
  await expect(line).toHaveCount(0);
  await page.reload();
  await expect(page.getByRole('heading', { name: 'Chats' }).filter({ visible: true })).toBeVisible();
  await expect(line).toHaveCount(0);
  expect(pressed).toEqual([]);
  await page.goto('/app/settings/updates');
  await expect(page.getByRole('heading', { name: 'Updates', level: 2 })).toBeVisible();
  const main = page.getByRole('main');
  await expect(main).toContainText('Version 9.1.0 is available');
  await expect(main.getByRole('link', { name: 'What is new' })).toHaveAttribute('href', newer.page);
  await main.getByRole('button', { name: 'Install and restart' }).click();
  await expect(main).toContainText('Downloading… 40%');
  await expect(main.getByRole('button', { name: 'Install and restart' })).toHaveCount(0);
  now = { ...newer, error: 'The disk is full.' };
  await expect(main.getByRole('alert')).toContainText('The disk is full.');
  await expect(main.getByRole('button', { name: 'Install and restart' })).toBeVisible();
  expect(pressed).toEqual(['install']);
});

test('an engine without the desktop app leads to the download, and the search can be switched off', async ({ page }, info) => {
  await page.route('**/api/updates', (route) => route.fulfill({ json: { ...newer, install: 'no' } }));
  await owner(page, info.project.name);
  await page.goto('/app/settings/updates');
  const main = page.getByRole('main');
  await expect(main.getByRole('link', { name: 'Download' })).toHaveAttribute('href', newer.page);
  await expect(main.getByRole('button', { name: 'Install and restart' })).toHaveCount(0);
  const saved = page.waitForRequest((r) => r.url().endsWith('/api/host/desktop') && r.method() === 'PUT');
  await main.getByRole('switch', { name: 'Look for updates by itself' }).click();
  expect((await saved).postDataJSON()).toEqual({ updates: false });
  await page.evaluate(() => fetch('/api/host/desktop', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: '{"updates":true}' }));
});
