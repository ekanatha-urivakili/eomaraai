import { expect, test, type Page, type TestInfo } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import { ask, atHome, reply, watch } from './kit';

// A result goes on to an agent without being copied. US-8, US-9 and US-10.
watch();

async function owner(page: Page, info: TestInfo) {
  await page.goto('/app/');
  await page.getByLabel('Email').fill(`admin-${info.project.name}@example.com`);
  await page.getByLabel('Password', { exact: true }).fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await atHome(page);
}
const fits = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth <= innerWidth);

test('an answer, a task and a review go on to an agent, which asks before it changes something', async ({ page }, info) => {
  const folder = 'handoff-WarehouseFulfilmentAndReturnLogistics-' + info.project.name;
  await owner(page, info);
  const api = (path: string, data: object) => page.request.post(path, { data, headers: { origin: new URL(page.url()).origin } });
  const home = process.env.E2E_HOME!;
  expect((await api('/api/workspace/folders', { path: `${home}/${folder}`, access: 'write' })).ok()).toBe(true);

  // US-8: from a chat.
  await ask(page, 'Say something short');
  await expect(reply(page)).toContainText('Reply from fake:1b');
  await reply(page).getByRole('button', { name: 'Continue with an agent' }).click();
  await expect(page).toHaveURL('/app/agents');
  const card = page.getByRole('group', { name: 'Begins with' });
  await expect(card).toContainText('Begins with an answer from the chat');
  await expect(card).toContainText('AI made this text');
  await expect(page.getByLabel('Goal')).toHaveValue('');
  await expect(page.getByLabel('Goal')).toBeFocused();
  await expect(page.getByRole('button', { name: 'Run agent' })).toBeDisabled();
  expect(await fits(page)).toBe(true);

  await page.getByLabel('Project folder', { exact: true }).selectOption({ label: folder });
  await page.getByRole('radio', { name: 'Auto' }).check();
  await page.getByLabel('Goal').fill('write made.txt: by hand');
  await page.getByRole('button', { name: 'Run agent' }).click();
  const active = page.getByRole('region', { name: 'Active agent run' });
  await expect(active.getByRole('alert')).toContainText('+by hand'); // also in the mode auto
  await expect(active).toContainText('Got an answer made by AI, from the chat');
  await expect(card).toHaveCount(0); // the next task begins without it
  await active.getByRole('button', { name: 'Approve' }).click();
  await expect(active.getByRole('heading', { name: 'Result' })).toBeVisible();

  // US-9: from a task, and the person changes their mind.
  await active.getByRole('button', { name: 'Continue with an agent' }).click();
  await expect(card).toContainText('Begins with the result of the task “write made.txt: by hand”');
  await expect(page.getByLabel('Project folder', { exact: true }).locator('option:checked')).toHaveText(folder);
  await card.getByRole('button', { name: 'Begin without it' }).press('Enter');
  await expect(card).toHaveCount(0);

  // US-9: from a review.
  await page.goto('/app/code-review');
  await page.getByRole('combobox', { name: /^Folder/ }).selectOption({ label: folder });
  await page.getByRole('button', { name: 'Review', exact: true }).click();
  const review = page.getByRole('region', { name: 'Review', exact: true });
  await expect(review.getByRole('heading', { name: 'Wrong word' })).toBeVisible();
  const continueReview = review.getByRole('button', { name: 'Continue with an agent' });
  await expect(continueReview).toBeVisible();
  expect.soft(await continueReview.evaluate((button) => button.getBoundingClientRect().right <= button.closest('section')!.getBoundingClientRect().right)).toBe(true);
  await continueReview.click();
  await expect(card).toContainText(`Begins with the code review of “${folder}”`);
  await page.getByRole('radio', { name: 'Ask first' }).check();
  await page.getByLabel('Goal').fill('Tell me what was found');
  // US-10: with a collection to look into.
  await expect(page.getByLabel('Collection')).toHaveCount(0);
  await api('/api/knowledge', { name: 'House rules' });
  await page.getByRole('button', { name: 'Run agent' }).click();
  await expect(active).toContainText('Got a code review made by AI');
  await expect(active.getByRole('heading', { name: 'Result' })).toBeVisible();
  await page.reload();
  await page.getByLabel('Collection').selectOption({ label: 'House rules' });
  await page.getByLabel('Project folder', { exact: true }).selectOption({ label: folder });
  await page.getByLabel('Goal').fill('read notes.txt');
  const sent = page.waitForRequest((r) => r.method() === 'POST' && r.url().endsWith('/api/agent/runs'));
  await page.getByRole('button', { name: 'Run agent' }).click();
  const body = (await sent).postDataJSON();
  expect(body.knowledge_id).toBeTruthy();
  expect(body.from).toBeUndefined();
  await page.screenshot({ path: info.outputPath('agents.png') });
});

test('a handoff card stays usable while another task starts', async ({ page }, info) => {
  const folder = 'handoff-form-' + info.project.name;
  const path = `${process.env.E2E_HOME!}/${folder}`;
  await mkdir(path, { recursive: true });
  await owner(page, info);
  expect((await page.request.post('/api/workspace/folders', { data: { path, access: 'write' }, headers: { origin: new URL(page.url()).origin } })).ok()).toBe(true);
  await page.goto('/app/agents');

  const goal = page.getByLabel('Goal');
  const start = page.getByRole('button', { name: 'Run agent' });
  const active = page.getByRole('region', { name: 'Active agent run' });
  const handoff = active.getByRole('button', { name: 'Continue with an agent' });
  const card = page.getByRole('group', { name: 'Begins with' });
  const remove = card.getByRole('button', { name: 'Begin without it' });
  const longTitle = 'W'.repeat(160);
  await page.getByLabel('Project folder', { exact: true }).selectOption({ label: folder });
  await goal.fill(longTitle);
  await start.click();
  await expect(active).toContainText(longTitle);
  await expect(active.getByRole('heading', { name: 'Result' })).toBeVisible();
  await handoff.click();
  await expect(card).toContainText(longTitle);
  const insideCard = await remove.evaluate((button) => button.getBoundingClientRect().right <= button.closest('[role="group"]')!.getBoundingClientRect().right);
  expect.soft(insideCard).toBe(true);
  await remove.press('Enter');
  await expect(card).toHaveCount(0);
  await expect.soft(goal).toBeFocused({ timeout: 1000 });

  await handoff.click();
  await goal.fill('Describe the first result');
  let release = () => {};
  const held = new Promise<void>((resolve) => { release = resolve; });
  await page.route('**/api/agent/runs', async (route) => {
    if (route.request().method() === 'POST') await held;
    await route.continue();
  });
  const sent = page.waitForRequest((request) => request.method() === 'POST' && request.url().endsWith('/api/agent/runs'));
  try {
    await start.click();
    await sent;
    await handoff.click();
    await expect(goal).toHaveValue('');
    await goal.fill('Give a second opinion');
  } finally {
    release();
  }
  await expect(active).toContainText('Describe the first result');
  await expect(card).toContainText(longTitle);
  await expect(goal).toHaveValue('Give a second opinion');
});
