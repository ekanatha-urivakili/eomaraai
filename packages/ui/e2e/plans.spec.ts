import { expect, test, type Page, type TestInfo } from '@playwright/test';
import { atHome, watch } from './kit';

// Multi-step Plans UI, triggers, and forbidden-word check (US-12, US-15, US-19, NF-10).
watch();

async function owner(page: Page, info: TestInfo) {
  await page.goto('/app/');
  await page.getByLabel('Email').fill(`admin-${info.project.name}@example.com`);
  await page.getByLabel('Password', { exact: true }).fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await atHome(page);
}
const fits = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth <= innerWidth);

test('edit a proposed Plan before starting it', { tag: '@US-14' }, async ({ page }, info) => {
  await owner(page, info);
  await page.goto('/app/plans');
  await page.getByLabel('Goal').fill('Inspect the project');
  await page.getByLabel('Let AI propose the steps').check();
  await page.getByRole('button', { name: 'Create Plan' }).click();
  await expect(page.getByText('Draft inspection', { exact: true })).toBeVisible();
  await expect(page.getByText('AI-proposed', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Edit Plan', exact: true }).click();
  const editor = page.getByRole('form', { name: 'Edit Plan' });
  await editor.getByLabel('Title', { exact: true }).fill('Inspect project notes');
  await editor.getByLabel('Waits for steps').fill('1');
  await editor.getByRole('button', { name: 'Save Plan' }).click();
  await expect(editor.getByRole('alert')).toBeVisible();
  await expect(editor.getByLabel('Title', { exact: true })).toHaveValue('Inspect project notes');
  await editor.getByLabel('Waits for steps').clear();
  await editor.getByRole('button', { name: 'Save Plan' }).click();
  await expect(page.getByText('Inspect project notes', { exact: true })).toBeVisible();
  await expect(page.getByText('ready', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Start', exact: true })).toBeEnabled();
  await page.reload();
  await expect(page.getByText('Inspect project notes', { exact: true })).toBeVisible();
});

test('create, start, inspect, trigger, and delete a Plan from Code tab', async ({ page }, info) => {
  await owner(page, info);
  const folder = `demo-${info.project.name}`;
  const post = (path: string, data: object) =>
    page.request.post(path, { data, headers: { origin: new URL(page.url()).origin } });
  expect((await post('/api/workspace/folders', { path: `${process.env.E2E_HOME}/${folder}`, access: 'write' })).ok()).toBe(true);

  await page.goto('/app/code');
  await expect(page.getByRole('heading', { name: 'Code' })).toBeVisible();
  await page.getByRole('button', { name: 'Plans', exact: true }).click();
  await expect(page).toHaveURL('/app/plans');
  await expect(page.getByRole('heading', { name: 'Plans', exact: true })).toBeVisible();
  expect(await fits(page)).toBe(true);

  // NF-10: never show forbidden internal terms "orchestrator" or "worktree" in the UI.
  const bodyText = (await page.locator('main').innerText()).toLowerCase();
  expect(bodyText).not.toContain('orchestrator');
  expect(bodyText).not.toContain('worktree');

  // Create a 1-step Plan with a folder and run it.
  await page.getByLabel('Goal').fill('Check project status');
  await page.getByLabel('Name (optional)').fill('Status Plan');
  await page.getByRole('combobox', { name: /^Folder/ }).selectOption({ label: folder });
  await page.getByLabel('Title', { exact: true }).fill('Summarize status');
  await page.getByRole('button', { name: 'Create Plan' }).click();

  await expect(page).toHaveURL(/\/app\/plans\/.+/);
  await expect(page.getByRole('heading', { name: 'Status Plan' })).toBeVisible();
  await expect(page.getByText('ready')).toBeVisible();
  expect(await fits(page)).toBe(true);

  // Start the Plan and wait for it to finish.
  await page.getByRole('button', { name: 'Start', exact: true }).click();
  await expect(page.locator('.pill', { hasText: 'finished' })).toBeVisible({ timeout: 15_000 });

  // Save as a schedule trigger from the Plan page (Phase 4, US-19).
  await page.getByRole('button', { name: 'Save as trigger' }).click();
  await page.getByLabel('Trigger name').fill('Daily Status Plan');
  await page.getByRole('combobox', { name: /^When to start/ }).selectOption('schedule');
  await page.getByRole('button', { name: 'Save trigger' }).click();

  // Delete the finished Plan and verify trigger appears and can be deleted.
  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete', exact: true }).click();
  await expect(page).toHaveURL('/app/plans');
  await expect(page.getByText('Daily Status Plan')).toBeVisible();
  await page.getByRole('region', { name: 'Plan triggers' }).getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByText('Daily Status Plan')).toHaveCount(0);
});
