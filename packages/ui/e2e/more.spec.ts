import { readFile } from 'node:fs/promises';
import { expect, test, type Page } from '@playwright/test';
import { ask, box, finger, narrow, reply, signUp, watch } from './kit';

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

test('a passkey signs in, alone and after the password', async ({ page }) => {
  await finger(page);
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
  await page.getByRole('button', { name: /^Remove (Touch ID on Mac|Phone)/ }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Remove' }).click();
  await expect(page.getByText('not enough')).toBeVisible(); // the second step is off again
});

test('a file gives the Carousel Studio its style and its text, and a saved draft keeps them', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/create');
  await page.getByRole('button', { name: 'Template from file' }).click();
  await page.getByLabel('Bring its text into the slides too').check();
  const html = '<style>body{background:#fff8e7;color:#1b1b3a;font-family:Lora,serif;font-size:18px}h1{font-family:Poppins;font-size:44px;color:#0c0b8b}a{color:#b3261e}</style><h1>Paper kites</h1><p>They fly well in a light wind.</p>';
  await page.getByLabel('Template file').setInputFiles({ name: 'kites.html', mimeType: 'text/html', buffer: Buffer.from(html) });
  const theme = page.getByRole('radio', { name: /kites\.html/ });
  await expect(theme).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByLabel('Carousel content')).toHaveValue(/Paper kites[^]*light wind/);
  await expect(page.getByLabel('Carousel content')).not.toHaveValue(/font-family/);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await page.getByRole('button', { name: 'Save Draft' }).click();
  await expect(page.getByText('Saved Drafts (1)')).toBeVisible();

  await page.reload();
  await expect(theme).toHaveAttribute('aria-checked', 'false');
  await page.getByText('Saved Drafts (1)').click();
  await page.locator('.studio-saved-item > button').first().click();
  await expect(theme).toHaveAttribute('aria-checked', 'true');

  // Editing the saved template auto-saves and persists across reloads.
  await page.getByRole('button', { name: 'Edit template' }).click();
  await page.getByLabel('Template paper').selectOption('grid');
  await expect(page.getByText('Saved automatically')).toBeVisible();
  await page.reload();
  await theme.click();
  await page.getByRole('button', { name: 'Edit template' }).click();
  await expect(page.getByLabel('Template paper')).toHaveValue('grid');
});
test('an uploaded short video plays inside a saved chat', async ({ page }) => {
  await signUp(page);
  if (narrow(page)) await page.getByRole('button', { name: 'New chat' }).filter({ visible: true }).first().click();
  const buffer = await readFile(new URL('../../../docs/assets/social-cli-tui.mp4', import.meta.url));
  await page.locator('input[type=file]').setInputFiles({ name: 'preview.mp4', mimeType: 'video/mp4', buffer });
  await box(page).fill('What is shown in this upload?');
  await page.getByRole('button', { name: 'Send' }).click();
  const video = page.getByLabel('preview.mp4', { exact: true });
  await expect(video).toHaveAttribute('src', /^\/api\/uploads\//);
  await expect.poll(() => video.evaluate((node: HTMLVideoElement) => node.duration)).toBeGreaterThan(0);
  await expect(reply(page)).toContainText('Reply from');
});

test('saving a theme twice keeps both templates', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/create');
  for (const n of [1, 2]) {
    await page.getByRole('radio', { name: /Warm paper/ }).click();
    const panel = page.getByRole('button', { name: 'Customize', exact: true }); // with an own template it has another name
    await expect(panel).toBeVisible();
    if ((await panel.getAttribute('aria-expanded')) !== 'true') await panel.click();
    await page.getByRole('button', { name: 'Save as editable template' }).click();
    await expect(page.getByRole('radio', { name: / Custom/ })).toHaveCount(n);
  }
  await expect(page.getByRole('radio', { name: / Custom \(2\)/ })).toHaveAttribute('aria-checked', 'true');
});
test('a link that cannot be read is named below the answer', async ({ page }) => {
  await signUp(page);
  if (narrow(page)) await page.getByRole('button', { name: 'New chat' }).filter({ visible: true }).first().click();
  await ask(page, 'What does http://127.0.0.1:9/secret say?');
  await expect(page.getByText(/Links that were not read: http:\/\/127\.0\.0\.1:9\/secret \(This address is not on the public internet\)/)).toBeVisible();
});

test('rapid edits to two saved templates both reach the library', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/create');
  const saved = await page.evaluate(async () => {
    const result = [];
    for (const name of ['Garden Notes', 'Evening Light']) {
      const response = await fetch('/api/studio/templates', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ name, config: {} }),
      });
      if (!response.ok) throw new Error(await response.text());
      result.push((await response.json()).template.id as string);
    }
    return result;
  });
  await page.reload();
  const first = page.getByRole('radio', { name: /Garden Notes/ });
  await first.click();
  await page.getByRole('button', { name: 'Edit template' }).click();
  const paper = page.getByLabel('Template paper');
  await paper.selectOption('grid');
  await page.getByRole('radio', { name: /Evening Light/ }).click();
  await paper.selectOption('dots');
  await expect.poll(async () => {
    return Promise.all(saved.map(async (id) => {
      const response = await page.request.get(`/api/studio/templates/${id}`);
      return (await response.json()).template.config.paper;
    }));
  }).toEqual(['grid', 'dots']);
});

test('Carousel Studio auto-fits pasted text, switches themes, drafts with AI, saves and exports', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/create');
  await expect(page.getByRole('heading', { name: 'Create Studio' })).toBeVisible();

  // Paste long structured text into the big textbox -> instant auto-fit into multiple slides
  const bigBox = page.getByLabel('Carousel content');
  await bigBox.fill('# Tea Rituals\n\nBrewing better tea at home.\n\n## 01. Water Temp\nGreen tea shines at 80 degrees Celsius.\n\n## 02. Timing\nSteep for two to three minutes.');
  await expect(page.getByText(/Auto-fitted into 3 slides/)).toBeVisible();

  // Switch theme to Dark Mode Tech and format to Square
  await page.getByRole('radio', { name: /Dark Mode Tech/ }).click();
  await page.getByRole('button', { name: /1:1 Square/ }).click();

  // Save draft to SQLite under current account
  await page.getByRole('button', { name: 'Save Draft' }).click();
  await expect(page.getByText('Saved Drafts (1)')).toBeVisible();

  // Switch back to Portrait and test AI restructure
  await page.getByRole('button', { name: /4:5 Portrait/ }).click();
  await page.getByRole('button', { name: /AI Restructure/ }).click();
  await page.getByLabel('AI slide count').selectOption('3');
  await page.getByRole('button', { name: 'Restructure with AI' }).click();
  await expect(page.getByText('3 AI slides ready to edit.')).toBeVisible();

  // Edit slide 2 and export PNG + ZIP + PDF
  await page.getByRole('tab', { name: 'Slide 2' }).click();
  await page.getByLabel('Slide title').fill('Changed');
  const saved = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Slide 2 PNG' }).click();
  const png = await readFile(await (await saved).path());
  expect([png.readUInt32BE(16), png.readUInt32BE(20)]).toEqual([1080, 1350]);

  const zipDl = page.waitForEvent('download');
  await page.getByRole('button', { name: /Download All \(\.zip\)/ }).click();
  const zip = await readFile(await (await zipDl).path());
  expect(zip.subarray(0, 4)).toEqual(Buffer.from([0x50, 0x4b, 0x03, 0x04]));

  const pdfDl = page.waitForEvent('download');
  await page.getByRole('button', { name: 'LinkedIn PDF' }).click();
  const pdf = await readFile(await (await pdfDl).path());
  expect(pdf.subarray(0, 8).toString('utf8')).toBe('%PDF-1.4');
});

test('Carousel Studio themes and slide previews work with the keyboard', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/create');
  await page.getByLabel('Carousel content').fill('# Tea\n\n## Water\nHeat the water.\n\n## Timing\nSteep for two minutes.');

  const chosen = page.getByRole('radio', { checked: true });
  const themes = page.getByRole('radiogroup', { name: 'Carousel themes' });
  await expect(themes.locator('[tabindex="0"]')).toHaveCount(1);
  await chosen.press('ArrowRight');
  await expect(themes.getByRole('radio').nth(1)).toBeFocused();
  await expect(themes.getByRole('radio').nth(1)).toHaveAttribute('aria-checked', 'true');

  const slides = page.getByRole('tablist', { name: 'Slides' });
  await expect(slides.getByRole('tab')).toHaveCount(3);
  await expect(slides.locator('[tabindex="0"]')).toHaveCount(1);
  await slides.getByRole('tab', { name: 'Slide 1' }).press('ArrowLeft');
  const last = slides.getByRole('tab', { name: 'Slide 3', selected: true });
  await expect(last).toBeFocused();
  await expect(page.getByRole('tabpanel', { name: 'Slide 3' })).toBeVisible();
  await last.press('Tab');
  await expect(page.getByRole('tabpanel', { name: 'Slide 3' })).toBeFocused();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  if (narrow(page)) {
    const format = page.getByRole('group', { name: 'Aspect ratio' }).getByRole('button').first();
    expect((await format.boundingBox())?.height).toBeGreaterThanOrEqual(44);
  } else {
    await page.setViewportSize({ width: 1060, height: 800 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  }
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
