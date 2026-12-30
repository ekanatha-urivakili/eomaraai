import { expect, test, type Page } from '@playwright/test';
import { atHome, watch } from './kit';

watch();
const signIn = async (page: Page, project: string) => {
  await page.goto('/app/');
  await page.getByLabel('Email').fill(`admin-${project}@example.com`);
  await page.getByLabel('Password').fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await atHome(page);
};
// A choice is saved a moment after the click.
const saved = (page: Page, text: string) => page.waitForResponse((r) => r.url().endsWith('/api/settings') && r.request().method() === 'PUT' && r.request().postData()!.includes(text) && r.ok());
const fits = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth <= innerWidth);
const allow = async (page: Page, folder: string, write = true) => {
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('button', { name: folder, exact: true }).click();
  if (write) await dialog.getByText('Read and change').click();
  await dialog.getByRole('button', { name: `Allow “${folder}”` }).click();
  await expect(dialog).toHaveCount(0);
};

test('a team gets from a goal to a result in the folder', async ({ page }, info) => {
  const folder = 'team-' + info.project.name;
  await signIn(page, info.project.name);
  await page.goto('/app/agents');
  await page.getByRole('radio', { name: 'Team', exact: true }).click();
  await expect(page).toHaveURL(/\/app\/agents\/team$/);
  await allow(page, folder);
  await expect(page.getByLabel('Folder', { exact: true }).locator('option:checked')).toHaveText(folder);
  await expect(page.getByLabel('Is the folder ready')).toContainText('Ready');

  // A model makes the plan, and nothing starts before the person says so.
  await page.getByLabel('What should be done?').fill('Make two files');
  await page.getByRole('radio', { name: /^Feature/ }).check();
  expect(await fits(page)).toBe(true);
  await page.getByRole('button', { name: 'Make a plan' }).click();
  await expect(page.getByRole('button', { name: 'Start 2 tasks' })).toBeVisible();
  await expect(page.getByText('Both files are there')).toBeVisible();

  // One task is changed, and one is put under Later and taken back.
  await page.getByRole('button', { name: 'Task 2', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Put under Later' }).click();
  await expect(page.getByRole('button', { name: 'Start 1 task', exact: true })).toBeVisible();
  await page.getByText('Later, 1 task').click();
  await page.getByRole('button', { name: 'Task 2', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Do it in this round' }).click();
  await page.getByRole('button', { name: /^1 write one\.txt/ }).click();
  await page.getByLabel('What should be done?').fill('write one.txt: changed by hand');
  await page.getByLabel('More about it').fill('');
  await page.getByRole('button', { name: 'Save' }).click();
  await page.getByRole('button', { name: 'Start 2 tasks' }).click();

  const result = page.getByRole('region', { name: 'Result' });
  await expect(result).toBeVisible({ timeout: 30_000 });
  await expect(result).toContainText('2 tasks are done.');
  await expect(result.locator('.diff .add').filter({ hasText: '+changed by hand' })).toBeVisible();
  await expect(result.getByRole('region', { name: 'What you asked for' })).toContainText('Both files are there');
  expect(await fits(page)).toBe(true);
  // A branch with one commit for each task. Its words can be changed, and the folder stays as it is.
  await result.getByRole('button', { name: 'Make a branch…' }).click();
  const branch = page.getByRole('dialog', { name: 'Make a branch' });
  await branch.getByLabel('Name of the branch').fill('two files');
  await branch.getByRole('button', { name: 'Make the branch' }).click();
  await expect(branch.getByRole('alert')).toContainText('Git does not allow this name');
  await branch.getByLabel('Name of the branch').fill('two-files');
  await branch.getByLabel(/^Task 2/).fill('The second file');
  expect(await fits(page)).toBe(true);
  await branch.getByRole('button', { name: 'Make the branch' }).click();
  await expect(branch).toContainText('two-files has 2 commits');
  await branch.getByRole('button', { name: 'Done' }).click();
  await result.getByRole('button', { name: 'Take into my folder' }).click();
  await expect(result).toContainText('Nothing is committed.');
  await expect(result.getByText('The result is in')).toBeInViewport();

  // The task still says what it did.
  await page.getByText('The tasks', { exact: true }).click();
  if (info.project.name === 'phone') await page.getByRole('tab', { name: /^Done/ }).click();
  await page.getByRole('button', { name: /^1 write one\.txt/ }).click();
  const panel = page.getByRole('dialog', { name: 'Task 1' });
  await panel.getByRole('tab', { name: /What it does/ }).click();
  await expect(panel).toContainText('Writes one.txt');
  await page.keyboard.press('Escape');
  await expect(panel).toHaveCount(0);

  // The next round, and a review that names a mistake.
  await page.getByLabel('A task for the next round').fill('write three.txt: three');
  await page.getByRole('button', { name: 'Next round, 1 task' }).click();
  await expect(page.getByRole('button', { name: 'Start 1 task', exact: true })).toBeVisible();
});

test('a question of an agent is answered on the board, also with one key', async ({ page }, info) => {
  const folder = 'asks-' + info.project.name;
  await signIn(page, info.project.name);
  await page.goto('/app/settings/keyboard');
  const kept = saved(page, '"single_keys":true');
  await page.getByRole('switch', { name: 'Single keys' }).check();
  await kept;
  await page.goto('/app/agents/team');
  await allow(page, folder);
  await page.getByLabel('What should be done?').fill('Ask me');
  await page.getByRole('radio', { name: /^My own tasks/ }).check();
  await page.getByLabel('Tasks, one on each line').fill('write asked.txt: yes\nwrite never.txt: no');
  await page.getByText('Options', { exact: false }).first().click();
  await page.getByLabel('How much agents ask').selectOption('ask');
  await page.getByLabel('A second agent reads each change').uncheck();
  await page.getByRole('button', { name: 'Show the tasks' }).click();
  await page.getByRole('button', { name: 'Start 2 tasks' }).click();

  // The number on the tab says it too.
  await expect(page.getByRole('navigation', { name: 'Main' }).filter({ visible: true }).getByLabel(/needs? you/)).toBeVisible({ timeout: 15_000 });
  // The column of the board. Above it there can be a list with the same name, for what other tasks of this person ask.
  const needs = page.getByRole('region', { name: 'Needs you', exact: true }).and(page.locator('.column'));
  await expect(needs).toBeVisible();
  const board = page.url();
  // The Code tab shows it too, so nobody has to know where teams are.
  await page.goto('/app/code');
  await expect(page.getByRole('region', { name: 'Needs you', exact: true }).getByRole('button', { name: /^1 write asked\.txt/ })).toBeVisible();
  await page.goto(board);
  await needs.getByRole('button', { name: /^1 write asked\.txt/ }).click();
  const panel = page.getByRole('dialog', { name: 'Task 1' });
  await expect(panel.locator('.diff .add').filter({ hasText: '+yes' })).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Allow once (Y)' })).toBeVisible();
  // Immediate single-key press within the 500 ms cooldown is ignored so unseen actions cannot be approved.
  await page.keyboard.press('y');
  await expect(panel.getByRole('button', { name: 'Allow once (Y)' })).toBeVisible();
  await page.waitForTimeout(550);
  await page.keyboard.press('y');
  await expect(panel.getByRole('button', { name: 'Allow once (Y)' })).toHaveCount(0);
  await page.keyboard.press('Escape');

  await needs.getByRole('button', { name: /^2 write never\.txt/ }).click();
  const second = page.getByRole('dialog', { name: 'Task 2' });
  await second.getByRole('button', { name: 'Refuse (N)' }).click();
  await page.keyboard.press('Escape');
  const result = page.getByRole('region', { name: 'Result' });
  await expect(result).toBeVisible({ timeout: 30_000 });
  await expect(result).toContainText('asked.txt');
  await expect(result).not.toContainText('never.txt');
  await page.goto('/app/settings/keyboard');
  const off = saved(page, '"single_keys":false');
  await page.getByRole('switch', { name: 'Single keys' }).uncheck();
  await off;
});

test('a folder without git gets it with one button, and a change is reviewed', async ({ page }, info) => {
  await signIn(page, info.project.name);
  await page.goto('/app/agents/team');
  await allow(page, 'nogit-' + info.project.name, false);
  const line = page.getByLabel('Is the folder ready');
  await expect(line).toContainText('A team needs git');
  await line.getByRole('button', { name: 'Allow changes' }).click();
  await line.getByRole('button', { name: 'Set up git here' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('1 file');
  await expect(dialog).not.toContainText('.env');
  await dialog.getByRole('button', { name: 'Set up git' }).click();
  await expect(line).toContainText('Ready');

  // A review of what is not committed in another folder. It needs only read access.
  await allow(page, 'change-' + info.project.name, false);
  await page.getByLabel('Folder', { exact: true }).selectOption({ label: `change-${info.project.name} (read only)` });
  await page.getByRole('radio', { name: /^Review only/ }).check();
  await page.getByRole('radio', { name: 'Quick', exact: true }).click();
  await page.getByRole('button', { name: 'Start the review' }).click();
  const report = page.getByRole('region', { name: 'Report', exact: true });
  await expect(report).toContainText('Wrong word', { timeout: 20_000 });
  await expect(report).toContainText('notes.txt:2');
  // A part whose answer had the wrong form says so, and shows what the model wrote as plain text.
  const part = report.getByRole('group', { name: 'Parts of the report' }).getByRole('button', { name: /test/i });
  await part.click();
  await expect(report).toContainText('Not all was read');
  await report.getByText('An answer that could not be read').click();
  await expect(report.getByText('No test covers <b>line 2</b>.')).toBeVisible();
  expect(await fits(page)).toBe(true);
  await part.click();
  await report.getByRole('button', { name: 'Make a task of it' }).click();
  await expect(page.getByRole('region', { name: 'Tasks from this review' })).toContainText('Wrong word');
  expect(await fits(page)).toBe(true);
});

test('review changes directly from a completed agent run', async ({ page }, info) => {
  await signIn(page, info.project.name);
  await page.goto('/app/agents');
  await allow(page, 'change-' + info.project.name, false);
  await page.getByLabel('Agent role').selectOption('explorer');
  await page.getByLabel('Project folder').selectOption({ label: `change-${info.project.name} (read only)` });
  await page.getByLabel('Goal').fill('Summarize the current notes');
  await page.getByRole('button', { name: 'Run agent' }).click();
  await expect(page.getByRole('button', { name: 'Review changes' })).toBeVisible({ timeout: 20_000 });
  await page.getByRole('button', { name: 'Review changes' }).click();
  const report = page.getByRole('region', { name: 'Report', exact: true });
  await expect(report).toContainText('Wrong word', { timeout: 20_000 });
  await report.getByRole('button', { name: 'Make a task of it' }).click();
  await expect(page.getByRole('region', { name: 'Tasks from this review' })).toContainText('Wrong word');
  expect(await fits(page)).toBe(true);
});
