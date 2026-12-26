import { expect, test, type Page } from '@playwright/test';
import { watch } from './kit';

// A person and an agent work together: a question, a correction, words meanwhile, a plan, and a note for later tasks.
watch();
const fits = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth <= innerWidth);

test('an agent plans, asks, takes a correction and suggests a note that the next task reads', async ({ page }, info) => {
  await page.goto('/app/');
  await page.getByLabel('Email').fill(`admin-${info.project.name}@example.com`);
  await page.getByLabel('Password').fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Chats' }).filter({ visible: true })).toBeVisible();
  const folder = 'talk-' + info.project.name;
  expect((await page.request.post('/api/workspace/folders', { data: { path: folder, access: 'write' } })).ok()).toBe(true);

  await page.goto('/app/agents');
  await page.getByLabel('Agent role').selectOption('engineer');
  await page.getByLabel('Project folder').selectOption({ label: folder });
  await page.getByLabel('Limit for tokens').selectOption('100000');
  await page.getByLabel('Goal').fill('Write a greeting in the right language');
  await page.getByRole('button', { name: 'Run agent' }).click();
  const active = page.getByRole('region', { name: 'Active agent run' });
  const wait = active.getByRole('alert');

  // The question, with a plan above it that says where the agent is.
  await expect(wait).toContainText('Which language should it be?');
  await expect(active.locator('.pill').first()).toHaveText('Has a question');
  const plan = active.getByRole('region', { name: 'Plan of the agent' });
  await expect(plan).toContainText('0 of 2 done');
  await expect(active.getByRole('status')).toContainText('Waits for your answer to its question');
  await expect(wait.getByRole('button', { name: 'Answer', exact: true })).toBeDisabled();
  expect(await fits(page)).toBe(true);
  await wait.getByRole('button', { name: 'Telugu' }).click();

  // A no with a reason. While there is a reason, nothing can be approved by mistake.
  await expect(wait).toContainText('+Hello in Telugu');
  await wait.getByLabel('What should it do instead?').fill('Name it greeting.txt');
  await expect(wait.getByRole('button', { name: 'Approve' })).toBeDisabled();
  expect(await fits(page)).toBe(true);
  await wait.getByRole('button', { name: 'Reject and correct' }).click();
  await expect(active.locator('.step-list')).toContainText('The person said no: Name it greeting.txt');
  await expect(wait.getByRole('button', { name: 'Approve' })).toBeEnabled();
  await wait.getByRole('button', { name: 'Approve' }).click();

  // Words while it works.
  await active.getByLabel('Say something to the agent').fill('Thank you');
  await active.getByRole('button', { name: 'Send' }).click();
  await expect(active.locator('.agent-answer')).toContainText('You also said: Thank you');
  await expect(plan).toContainText('2 of 2 done');
  await expect(active.getByRole('note', { name: 'Recorded by the engine' })).toContainText('Changed greeting.txt. You refused one action.');
  await expect(active).toContainText('of 100,000 tokens');

  // The note counts only after a yes, and can be deleted again.
  await active.getByRole('region', { name: 'Suggested notes' }).getByRole('button', { name: 'Keep' }).click();
  await expect(active.getByRole('region', { name: 'Suggested notes' })).toHaveCount(0);
  expect(await fits(page)).toBe(true);
  await page.goto('/app/space');
  await page.getByRole('button', { name: 'Notes for ' + folder }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('Greetings in this project are in Telugu');
  await dialog.getByLabel('New note').fill('Use tabs');
  await dialog.getByRole('button', { name: 'Add' }).click();
  await dialog.getByRole('button', { name: 'Delete the note: Use tabs' }).click();
  await expect(dialog.getByText('Use tabs')).toHaveCount(0);
  expect(await fits(page)).toBe(true);
});
