import { expect, test, type Page, type TestInfo } from '@playwright/test';
import { ask, narrow, reply, signUp, watch } from './kit';

watch();

async function owner(page: Page, info: TestInfo) {
  await page.goto('/app/');
  await page.getByLabel('Email').fill(`admin-${info.project.name}@example.com`);
  await page.getByLabel('Password', { exact: true }).fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Chats' }).filter({ visible: true })).toBeVisible();
}

test('answers come from a collection, with sources that open and a warning for what is not in them', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/knowledge');
  await page.getByLabel('Name of a new collection').fill('Travel rules');
  await page.getByRole('button', { name: 'Create', exact: true }).click();
  await page.getByRole('button', { name: 'Write a text' }).click();
  await page.getByLabel('Name of the text').fill('Refunds');
  await page.getByLabel('Text', { exact: true }).fill('# Refunds\n\nRefunds are paid within 14 days after the request.');
  await page.getByRole('button', { name: 'Save the text' }).click();
  await expect(page.getByRole('button', { name: 'Take out: Refunds' })).toBeVisible();

  // Without a model: what a question finds.
  await page.getByLabel('Look into the documents').fill('When are refunds paid?');
  await page.getByRole('button', { name: 'Find', exact: true }).click();
  await page.locator('.hit summary').first().click();
  await expect(page.locator('.hit pre').first()).toContainText('within 14 days');

  await page.getByRole('button', { name: 'Ask about it' }).click();
  await expect(page.getByText('Answers come only from Travel rules')).toBeVisible();
  await ask(page, 'When are refunds paid?');
  await expect(reply(page)).toContainText('Refunds are paid within 14 days');
  await reply(page).getByRole('button', { name: /^Source 1: Refunds/ }).first().click();
  await expect(page.getByRole('dialog', { name: 'Source 1' })).toContainText('within 14 days after the request');
  await page.getByRole('dialog').getByRole('button', { name: 'Close' }).click();
  await expect(reply(page).getByRole('note')).toContainText('One statement is not fully in the sources');
  await expect(reply(page).getByRole('note')).toContainText('99');

  // All of it is still there after a reload, and a question that nothing answers gets no made-up answer.
  await page.reload();
  await expect(reply(page).getByRole('note')).toContainText('99');
  await expect(page.getByText('Answers come only from Travel rules')).toBeVisible();
  await ask(page, 'Which volcanoes erupted yesterday?');
  await expect(page.getByText(/Nothing in “Travel rules” fits this question/)).toBeVisible();
  await page.getByRole('button', { name: 'Stop answering from these documents' }).click();
  await expect(page.getByText('Answers come only from Travel rules')).toBeHidden();
  await ask(page, 'hello there');
  await expect(reply(page).last()).toContainText('Reply from fake:1b');
});

test('a collection is chosen beside the message box, and can be deleted', async ({ page }) => {
  await signUp(page);
  await page.evaluate(() => fetch('/api/knowledge', { method: 'POST', headers: { 'content-type': 'application/json' }, body: '{"name":"House"}' }));
  if (narrow(page)) await page.getByRole('button', { name: 'New chat' }).filter({ visible: true }).first().click();
  await page.getByRole('button', { name: 'Answer from my documents' }).click();
  await page.getByRole('menuitemradio', { name: /House/ }).click();
  await expect(page.getByText('Answers come only from House')).toBeVisible();
  await page.goto('/app/knowledge');
  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByText('How it works')).toBeVisible();
});

test('Pilot works on the practice computer, asks before it sends, and stops', async ({ page }, info) => {
  await owner(page, info);
  await page.goto('/app/pilot');
  await expect(page.getByText('It takes no pictures of your screen.')).toBeVisible();
  await page.getByRole('button', { name: 'Practise first' }).click();
  await expect(page.getByText('Practice computer: nothing real happens')).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  if (narrow(page)) { await page.getByRole('button', { name: 'Switch off' }).click(); await expect(page.getByRole('button', { name: 'Practise first' })).toBeVisible(); return; } // one request at a time, so only one browser goes on

  const goal = page.getByLabel('What to do');
  await goal.fill('Open Notes');
  await page.getByRole('button', { name: 'Do it' }).click();
  // It asks for a new app, and the person can allow it for good.
  await expect(page.getByRole('alert')).toContainText('Opens Notes?');
  await page.getByRole('button', { name: 'Yes, and always allow Notes' }).click();
  await expect(page.getByText('Done.', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Ask again for Notes' })).toBeVisible();

  const risky = page.getByRole('radio', { name: 'Ask for risky steps' });
  await risky.click(); // the engine keeps the choice, so it shows a moment later
  await expect(risky).toBeChecked();
  await goal.fill('Write Buy milk into my note and save it');
  await page.getByRole('button', { name: 'Do it' }).click();
  await expect(page.getByText('The note is written and saved.')).toBeVisible();
  await page.getByText(/^Steps \(/).click();
  await expect(page.getByRole('listitem').filter({ hasText: 'Presses “Save” in Notes' })).toContainText('allowed');

  await page.getByRole('button', { name: 'Start fresh' }).click();
  await goal.fill('Send a mail to Ann');
  await page.getByRole('button', { name: 'Do it' }).click();
  await expect(page.getByRole('alert')).toContainText('Opens Mail?');
  await page.getByRole('button', { name: 'Yes, do it' }).click();
  await expect(page.getByRole('alert')).toContainText('Presses “Send” in Mail?');
  await expect(page.getByRole('alert')).toContainText('A spoken yes does not count for this step.');
  await page.getByRole('alert').getByRole('button', { name: 'No' }).click();
  await expect(page.getByText('The mail is not sent, because you said no.')).toBeVisible();

  await goal.fill('Open Mail');
  await page.getByRole('button', { name: 'Do it' }).click();
  await expect(page.getByRole('alert')).toContainText('Opens Mail?');
  await page.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(page.getByText('Stopped', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Switch off' }).click();
  await expect(page.getByRole('button', { name: 'Practise first' })).toBeVisible();
});

test('somebody who does not own the computer cannot use Pilot', async ({ page }) => {
  await signUp(page);
  const said = await page.evaluate(async () => (await fetch('/api/pilot', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: '{"on":true}' })).status);
  expect(said).toBe(403);
});
