import { expect, test, type Page } from '@playwright/test';
import { watch } from './kit';

watch();
const signIn = async (page: Page, project: string) => {
  await page.goto('/app/');
  await page.getByLabel('Email').fill(`admin-${project}@example.com`);
  await page.getByLabel('Password').fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Chats' }).filter({ visible: true })).toBeVisible();
};
const fits = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth <= innerWidth);

test('plans, carries the plan out in a copy, takes the changes and commits them', async ({ page }, info) => {
  const folder = 'work-' + info.project.name;
  await signIn(page, info.project.name);
  await page.goto('/app/agents');
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByRole('button', { name: 'Choose in a window' })).toBeVisible(); // not pressed: it opens a window of the system
  await dialog.getByRole('button', { name: folder, exact: true }).click();
  await dialog.getByText('Read and change').click();
  await dialog.getByRole('button', { name: `Allow “${folder}”` }).click();
  await page.getByLabel('Agent role').selectOption('engineer');
  await page.getByLabel('Project folder', { exact: true }).selectOption({ label: folder });

  // An @ finds files.
  await page.getByLabel('Goal').fill('See @not');
  await page.getByRole('group', { name: 'Files' }).getByRole('button', { name: 'notes.txt' }).click();
  await expect(page.getByLabel('Goal')).toHaveValue('See @notes.txt ');

  await page.getByLabel('Goal').fill('write made.txt: by the plan');
  await page.getByRole('radio', { name: 'Plan first' }).check();
  await page.getByRole('button', { name: 'Run agent' }).click();
  const active = page.getByRole('region', { name: 'Active agent run' });
  await expect(active.getByRole('heading', { name: 'Plan' })).toBeVisible();
  await active.getByRole('button', { name: 'Edit the plan' }).click();
  await active.getByLabel('Your version of the plan').fill('1. Do it carefully');
  await active.getByLabel('How much the next step asks').selectOption('ask');
  await active.getByRole('button', { name: 'Carry out this plan' }).click();
  await expect(active.locator('.callout')).toContainText('+by the plan');
  await active.getByRole('button', { name: 'Reject' }).click();
  await expect(active.getByRole('textbox', { name: 'Next step' })).toBeVisible();

  // The same in a separate copy, with edits accepted.
  await page.getByRole('radio', { name: 'Accept edits' }).check();
  await page.getByText('Work in a separate copy').click();
  await page.getByRole('button', { name: 'Run agent' }).click();
  const copy = active.getByRole('region', { name: 'Separate copy' });
  await expect(copy.getByLabel('Stage made.txt')).toBeVisible();
  await expect(copy.locator('.diff')).toContainText('+by the plan');
  expect(await fits(page)).toBe(true);
  await copy.getByRole('button', { name: 'Take the changes into my folder' }).click();
  await expect(copy.getByRole('button', { name: 'Take the changes again' })).toBeVisible();
  await copy.getByRole('button', { name: 'Delete the copy' }).click();
  await dialog.getByRole('button', { name: 'Delete', exact: true }).click();
  await expect(copy).toHaveCount(0);

  await page.goto('/app/work');
  await page.getByLabel('Folder').selectOption({ label: folder });
  const changes = page.getByRole('region', { name: 'Changes' });
  await changes.getByLabel('Stage made.txt').click();
  await expect(changes.getByLabel('Stage made.txt')).toBeChecked();
  await changes.getByLabel('Commit message').fill('Add made.txt');
  await changes.getByRole('button', { name: 'Commit 1' }).click();
  await expect(changes).toContainText('nothing to commit');

  await page.getByRole('radio', { name: 'Files' }).check();
  await page.getByRole('button', { name: 'made.txt' }).click();
  await expect(page.getByLabel('Content')).toHaveValue('by the plan\nsecond line');
  await page.getByLabel('Content').fill('by hand\n');
  await page.getByRole('button', { name: 'Save' }).click();
  await page.getByRole('radio', { name: 'Terminal' }).check();
  await page.getByLabel('Command').fill('cat made.txt && git log --oneline | wc -l');
  await page.getByRole('button', { name: 'Run', exact: true }).click();
  await expect(page.locator('.code-mini')).toContainText(/exit code: 0[\s\S]*by hand\s+2/);
  await page.getByLabel('Command').fill('sleep 60');
  await page.getByRole('button', { name: 'Run', exact: true }).click();
  await page.getByRole('button', { name: 'Stop' }).click();
  await expect(page.getByText('Stopped.')).toBeVisible();
  expect(await fits(page)).toBe(true);

  // A planned task starts now, and is deleted.
  await page.goto('/app/planned');
  await page.getByLabel('Name').fill('Morning look');
  await page.getByRole('combobox', { name: /^Agent/ }).selectOption('explorer');
  await page.getByLabel('Folder').selectOption({ label: folder });
  await page.getByLabel('Goal').fill('read notes.txt');
  await page.getByRole('button', { name: 'Plan it' }).click();
  await expect(page.getByText(/Monday to Friday at 09:00/)).toBeVisible();
  expect(await fits(page)).toBe(true);
  await page.getByRole('button', { name: 'Run now' }).click();
  await expect(page.getByRole('region', { name: 'Active agent run' })).toContainText('explorer');
  await page.goto('/app/planned');
  await page.getByRole('button', { name: 'Delete Morning look' }).click();
  await dialog.getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByText('Morning look')).toHaveCount(0);
});

test('downloads a model, chooses one for reviews, and shows the editors', async ({ page }, info) => {
  await signIn(page, info.project.name);
  await page.goto('/app/models');
  const name = info.project.name === 'phone' ? 'tiny-a:1b' : 'tiny-b:1b';
  await page.getByLabel('Another model').fill(name);
  await page.getByRole('button', { name: 'Download', exact: true }).click();
  const pull = page.getByRole('group', { name: 'Download of ' + name });
  await expect(pull).toContainText('0.5 GB of 1.0 GB');
  await expect(pull).toContainText('Ready');
  await page.getByLabel('Model for review').selectOption('fake:1b');
  await expect(page.getByLabel('Download qwen3-coder:30b')).toBeVisible();
  expect(await fits(page)).toBe(true);
  await page.goto('/app/agents');
  await page.getByLabel('Agent role').selectOption('code-reviewer');
  await expect(page.getByLabel('Agent model')).toContainText('Automatic (fake:1b)');
  await page.goto('/app/computer');
  await expect(page.getByRole('heading', { name: 'Command line', exact: true })).toBeVisible();
  expect(await fits(page)).toBe(true);
});
