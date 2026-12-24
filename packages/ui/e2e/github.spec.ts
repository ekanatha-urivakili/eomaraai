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

test('connects for a time, opens a repository, publishes a change and reviews a pull request', async ({ page }, info) => {
  test.setTimeout(90_000);
  const repo = 'else/shop-' + info.project.name;
  const dialog = page.getByRole('dialog');
  await signIn(page, info.project.name);
  await page.goto('/app/github');

  // A wrong key says so. The right one gives a connection with an end.
  const connect = page.getByRole('form', { name: 'Connect GitHub' });
  await connect.getByLabel('Token', { exact: true }).fill('not-the-right-key');
  await connect.getByRole('button', { name: 'Connect', exact: true }).click();
  await expect(connect.getByRole('alert')).toContainText('does not accept this token');
  await connect.getByLabel('Token', { exact: true }).fill('stand-in-key-for-tests');
  await expect(connect.getByLabel('How long').locator('option')).toHaveCount(5); // none is without an end
  await connect.getByLabel('How long').selectOption('1');
  await connect.getByRole('button', { name: 'Connect', exact: true }).click();
  const connection = page.getByRole('region', { name: 'Connection' });
  await expect(connection).toContainText('ann');
  await expect(connection).toContainText(/(1 h|59 min) left/);

  // A repository is chosen from the list, and its licence is explained.
  await page.getByRole('button', { name: 'Open a repository' }).click();
  await dialog.getByRole('button', { name: repo }).click();
  await expect(dialog).toContainText('licence GPL-3.0');
  await dialog.getByText('Read and change').click();
  await dialog.getByRole('button', { name: 'Open', exact: true }).click();
  const card = page.getByRole('article', { name: repo });
  await expect(card).toContainText('Licence: GPL-3.0');
  await expect(card.getByRole('note')).toContainText('About the licence');
  await expect(card).toContainText(/(8 h|7 h 59 min) left/);
  expect(await fits(page)).toBe(true);

  // The agent tells what it does, and each step out of the folder waits with exactly what it will do.
  await card.getByRole('button', { name: 'Change and pull request' }).click();
  await expect(page.getByLabel('Agent role')).toHaveValue('github-engineer');
  await expect(page.getByLabel('Goal')).toHaveValue(/working style of this repository/);
  await page.getByLabel('Goal').fill('publish more.txt: from an agent');
  await page.getByText('It may ask to open web pages').click();
  await page.getByRole('button', { name: 'Run agent' }).click();
  const active = page.getByRole('region', { name: 'Active agent run' });
  const wait = active.getByRole('alert');
  await expect(active).toContainText('May ask for web pages');
  await expect(wait).toContainText('+from an agent');
  await expect(active.getByRole('status')).toContainText('Waits for your answer: ');
  await wait.getByRole('button', { name: 'Approve' }).click();
  await expect(wait).toContainText('git_commit');
  await expect(wait).toContainText('docs: add more.txt');
  await expect(wait).toContainText('add-notes');
  expect(await fits(page)).toBe(true);
  await wait.getByRole('button', { name: 'Approve' }).click();
  await expect(wait).toContainText('git_push');
  await expect(wait).toContainText(repo);
  await wait.getByRole('button', { name: 'Approve' }).click();
  await expect(wait).toContainText('github_open_pr');
  await expect(wait).toContainText('What it is for.');
  await wait.getByRole('button', { name: 'Approve' }).click();
  await expect(active.locator('.pill.done')).toBeVisible();
  await active.getByText(/^Steps \(4\)/).click();
  await expect(active.locator('.step-list')).toContainText('Opens the pull request “Add more.txt”');
  await expect(active.locator('.step-list')).toContainText('Part 4 of 4.');

  // The new pull request is there. The other one is reviewed, and the finding is sent after a question.
  await page.goto('/app/github');
  await card.getByRole('button', { name: 'Show open pull requests' }).click();
  await expect(card.getByRole('list', { name: 'Pull requests of ' + repo })).toContainText('Add more.txt');
  await card.getByRole('button', { name: 'Review #7' }).click();
  await expect(page.getByLabel('Number of the pull request')).toHaveValue('7');
  await page.getByRole('button', { name: 'Review', exact: true }).click();
  const review = page.getByRole('region', { name: 'Review', exact: true });
  await expect(review).toContainText('Wrong word');
  await expect(review.getByRole('button', { name: 'Apply' })).toHaveCount(0);
  await review.getByRole('button', { name: 'Send the finding to GitHub' }).click();
  await expect(dialog).toContainText('under your name');
  await dialog.getByRole('button', { name: 'Send to GitHub' }).click();
  await expect(review.getByRole('link', { name: 'See the comments' })).toHaveAttribute('href', /pull\/7#review-1$/);
  expect(await fits(page)).toBe(true);

  // Without the connection the folder stays, and pull requests are closed.
  await page.goto('/app/github');
  await page.getByRole('button', { name: 'Disconnect' }).click();
  await dialog.getByRole('button', { name: 'Disconnect' }).click();
  await expect(connect).toBeVisible();
  await expect(card.getByRole('button', { name: 'Show open pull requests' })).toBeDisabled();
  await card.getByRole('button', { name: 'Remove ' + repo }).click();
  await dialog.getByRole('button', { name: 'Remove' }).click();
  await expect(card).toHaveCount(0);
});

test('a folder has a time, which can be changed', async ({ page }, info) => {
  const folder = 'timed-' + info.project.name;
  await signIn(page, info.project.name);
  await page.goto('/app/space');
  await page.getByRole('button', { name: 'Add folder' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('button', { name: folder, exact: true }).click();
  await expect(dialog.getByLabel('How long')).toHaveValue('8');
  await dialog.getByLabel('How long').selectOption('1');
  await dialog.getByRole('button', { name: `Allow “${folder}”` }).click();
  const cell = page.locator('.folder-cell').filter({ hasText: folder });
  await expect(cell).toContainText(/(1 h|59 min) left/);
  await page.getByLabel('How long agents may use ' + folder).selectOption('168');
  await expect(cell).toContainText(/(7|6) days left/);
  await page.getByLabel('How long agents may use ' + folder).selectOption('0');
  await expect(cell).not.toContainText('left');
});
