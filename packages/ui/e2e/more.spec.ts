import { readFile } from 'node:fs/promises';
import { expect, test, type Page } from '@playwright/test';
import { ask, narrow, reply, signUp, watch } from './kit';

watch();
const more = async (page: Page, name: string) => {
  await page.getByRole('link', { name: 'More' }).filter({ visible: true }).click();
  await page.getByRole('main').getByRole('link', { name }).or(page.getByRole('main').getByRole('button', { name })).first().click();
};
const signOut = async (page: Page) => {
  await page.goto('/app/more');
  await page.getByRole('button', { name: 'Sign out' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Sign out' }).click();
};

test('a passkey signs in, alone and after the password', async ({ page, context }) => {
  const cdp = await context.newCDPSession(page);
  await cdp.send('WebAuthn.enable');
  await cdp.send('WebAuthn.addVirtualAuthenticator', { options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true } });
  const email = await signUp(page);
  await page.goto('/app/security');
  await page.getByRole('button', { name: 'Add a passkey' }).click();
  await expect(page.getByRole('dialog')).toContainText(/recovery codes/i);
  await page.getByRole('dialog').getByRole('button', { name: 'I have them' }).click();
  await expect(page.getByText('not used yet')).toBeVisible();
  await signOut(page);
  await page.getByRole('button', { name: 'Use Touch ID or a passkey' }).click();
  await expect(page.getByRole('heading', { name: 'Chats' }).filter({ visible: true })).toBeVisible();
  await signOut(page);
  await page.getByLabel('Email').fill(email);
  await page.getByLabel('Password').fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Two-step verification' })).toBeVisible();
  await page.getByRole('button', { name: 'Use Touch ID or a passkey' }).click();
  await expect(page.getByRole('heading', { name: 'Chats' }).filter({ visible: true })).toBeVisible();
  await page.goto('/app/security');
  await expect(page.getByText(/last used/)).toBeVisible();
  await page.getByRole('button', { name: /^Remove (This|Phone)/ }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Remove' }).click();
  await expect(page.getByText('not enough')).toBeVisible(); // the second step is off again
});

test('Carousel Studio drafts, edits and exports slides', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/create');
  await page.getByRole('link', { name: 'Carousel Studio' }).click();
  await page.getByLabel('Brief', { exact: true }).fill('Three facts about tea');
  await page.getByRole('combobox', { name: 'Slides' }).selectOption('3');
  await page.getByRole('button', { name: 'Generate draft' }).click();
  await expect(page.getByText('3 slides ready to edit.')).toBeVisible();
  await expect(page.getByLabel('Title')).toHaveValue('Slide idea 1');
  await page.getByRole('button', { name: 'Slide 2' }).click();
  await page.getByLabel('Title').fill('Changed');
  await page.getByRole('combobox', { name: 'Theme' }).selectOption('midnight');
  await page.getByRole('button', { name: 'Prepare PNG downloads' }).click();
  const saved = page.waitForEvent('download');
  await page.getByRole('link', { name: 'Download slide 2' }).click();
  const png = await readFile(await (await saved).path());
  expect([png.readUInt32BE(16), png.readUInt32BE(20)]).toEqual([1080, 1350]);
  await page.getByRole('link', { name: 'Back to the app' }).click();
  await expect(page.getByRole('heading', { name: 'Create' })).toBeVisible();
});

test('chats go out as a file and come in again', async ({ page }) => {
  await signUp(page);
  await ask(page, 'hello walrus');
  await expect(reply(page)).toContainText('fake:1b');
  await page.goto('/app/data');
  await page.evaluate(() => { navigator.canShare = () => false; }); // Chrome on a Mac would open its share sheet
  const saved = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Export all chats' }).click();
  const path = await (await saved).path();
  const file = JSON.parse(await readFile(path, 'utf8'));
  file.conversations[0].title = 'From the earlier app';
  await signOut(page);
  await signUp(page); // another account
  await page.goto('/app/data');
  const put = () => page.getByLabel('File with chats').setInputFiles({ name: 'chats.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(file)) });
  await put();
  await expect(page.getByText('1 chat was added.')).toBeVisible();
  await put();
  await expect(page.getByText('0 chats were added. 1 were here already.')).toBeVisible();
  await page.goto('/app/');
  await page.getByRole('link', { name: /From the earlier app/ }).filter({ visible: true }).click();
  await expect(reply(page)).toContainText('fake:1b');
});

test('connects Buffer and saves a draft there', async ({ page }) => {
  await signUp(page);
  await more(page, 'Tool servers');
  await page.getByRole('region', { name: 'Buffer' }).getByRole('button', { name: 'Connect' }).click();
  await expect(page.getByText('Connected', { exact: true })).toBeVisible();
  await expect(page).toHaveURL(/\/app\/plugins$/);
  await page.goto('/app/');
  if (narrow(page)) await page.getByRole('button', { name: 'New chat' }).filter({ visible: true }).first().click();
  await ask(page, '/generate-image a red boat');
  await reply(page).last().getByRole('img', { name: /boat/ }).click();
  await page.getByRole('button', { name: 'Post with Buffer' }).click();
  await expect(page.getByLabel('Channel')).toContainText('My Instagram');
  await page.getByLabel('Text').fill('Look');
  await page.getByRole('button', { name: 'Save draft in Buffer' }).click();
  await expect(page.getByText('The draft is in Buffer')).toBeVisible();
  await page.goto('/app/plugins');
  await page.getByRole('button', { name: 'Disconnect' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Disconnect' }).click();
  await expect(page.getByText('Not connected')).toBeVisible();
});

test('the digest of a job search arrives under Mail', async ({ page }) => {
  await signUp(page);
  const send = (path: string, method: string, data: unknown) => page.evaluate(async ([p, m, d]) => { const r = await fetch(p as string, { method: m as string, headers: { 'content-type': 'application/json' }, body: JSON.stringify(d) }); return [r.status, await r.text()]; }, [path, method, data] as const);
  await more(page, 'Mail');
  await expect(page.getByText('No mail yet.')).toBeVisible();
  const jobs = await page.evaluate(() => fetch('/api/jobs').then((r) => r.json()));
  expect((await send('/api/jobs/settings', 'PUT', { search: { ...jobs.search, titles: ['Rust Engineer'], skills: ['Rust'] }, schedule: jobs.schedule, mail_digest: true }))[0]).toBe(200);
  expect((await send('/api/jobs/import', 'POST', [{ title: 'Rust Engineer', company: 'Example Ltd', location: jobs.search.location || 'London', url: 'https://example.com/1', description: 'Rust', posted: new Date().toISOString() }]))[0]).toBe(200);
  const ran = await send('/api/jobs/runs', 'POST', {});
  expect(ran[1]).toContain('"mail":"sent"');
  await page.getByRole('button', { name: 'Check' }).click();
  await page.getByRole('button', { name: /1 new job for you/ }).click();
  await expect(page.getByRole('region', { name: 'Text of the mail' })).toContainText('Example Ltd');
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByText('No mail yet.')).toBeVisible();

});

test('signs in to a tool server on the web', async ({ page }, info) => {
  await page.goto('/app/');
  await page.getByLabel('Email').fill(`admin-${info.project.name}@example.com`);
  await page.getByLabel('Password').fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await more(page, 'Tool servers');
  const name = 'Web ' + info.project.name;
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByLabel('Name', { exact: true }).fill(name);
  await dialog.getByLabel('Kind').selectOption('streamable_http');
  await dialog.getByRole('textbox', { name: 'Address' }).fill(process.env.E2E_MODEL + '/tools');
  await dialog.getByRole('button', { name: 'Add', exact: true }).click();
  const card = page.getByRole('article', { name });
  await card.getByRole('button', { name: 'Sign in' }).click();
  await expect(page.getByText(`Signed in to ${name}.`)).toBeVisible();
  await expect(card).toContainText('look_up'); // its tools are shown at once
  await card.getByRole('button', { name: 'Sign out' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Sign out' }).click();
  await expect(card.getByRole('button', { name: 'Sign in' })).toBeVisible();
});

test('connects an app of the catalog in one go: consent, sign-in, tools, on', async ({ page }, info) => {
  const name = 'Example ' + info.project.name;
  // A stand-in for a known app, because no test may reach a real one.
  await page.route('**/api/connectors/catalog', (r) => r.fulfill({ json: { connectors: [{ id: 'x', name, category: 'Projects', transport: 'streamable_http', access: 'sign_in', policy: 'ask', description: 'Only for the test.', endpoint: process.env.E2E_MODEL + '/tools?' + info.project.name }] } }));
  await page.goto('/app/');
  await page.getByLabel('Email').fill(`admin-${info.project.name}@example.com`);
  await page.getByLabel('Password').fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await more(page, 'Tool servers');
  await page.getByRole('button', { name: 'Connect ' + name }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Connect and sign in' }).click();
  await expect(page.getByText(`Signed in to ${name}.`)).toBeVisible();
  const card = page.getByRole('article', { name });
  await expect(card).toContainText('look_up');
  await expect(card.getByRole('switch')).not.toBeChecked();
  await card.getByRole('button', { name: 'Save and switch on' }).click();
  await expect(card.getByRole('switch')).toBeChecked();
  await expect(page.getByRole('button', { name: 'Connect ' + name })).toHaveCount(0); // no longer offered
  await card.getByRole('button', { name: 'Remove' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Remove' }).click();
  await expect(card.getByRole('switch')).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Connect ' + name })).toBeVisible(); // offered again
});
