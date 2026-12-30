import { readFile } from 'node:fs/promises';
import { expect, test, type Page } from '@playwright/test';
import { ask, atHome, box, finger, menu, narrow, reply, signUp, tab, watch } from './kit';

watch();
const more = async (page: Page, name: string) => {
  await tab(page, 'All tools');
  await page.getByRole('main').getByRole('link', { name }).or(page.getByRole('main').getByRole('button', { name })).first().click();
};
const tool = (page: Page, name: string) => page.getByRole('tablist', { name: 'Studio tools' }).getByRole('tab', { name }).click();
const ownText = async (page: Page, text: string) => {
  await tool(page, 'Write');
  await page.getByRole('radio', { name: 'Use my text' }).check();
  await page.getByLabel('Carousel content').fill(text);
};
const download = async (page: Page, item: string) => {
  await page.getByRole('button', { name: 'Download', exact: true }).click();
  const file = page.waitForEvent('download');
  await page.getByRole('dialog').getByRole('button', { name: item }).click();
  const made = await file;
  return { name: made.suggestedFilename(), bytes: await readFile(await made.path()) };
};
const sideways = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth > innerWidth);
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
  await atHome(page);
  await signOut(page);
  await page.getByLabel('Email').fill(email);
  await page.getByLabel('Password').fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Two-step verification' })).toBeVisible();
  await page.getByRole('button', { name: 'Use Touch ID or a passkey' }).click();
  await atHome(page);
  await page.goto('/app/security');
  await expect(page.getByText(/last used/)).toBeVisible();
  await page.getByRole('button', { name: /^Remove (Touch ID on Mac|Phone)/ }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Remove' }).click();
  await expect(page.getByText('not enough')).toBeVisible(); // the second step is off again
});

test('a file gives the Carousel Studio its style and its text, and a saved draft keeps them', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/create');
  await tool(page, 'Design');
  await page.getByRole('button', { name: 'Template from file' }).click();
  await page.getByLabel('Bring its text into the slides too').check();
  const html = '<style>body{background:#fff8e7;color:#1b1b3a;font-family:Lora,serif;font-size:18px}h1{font-family:Poppins;font-size:44px;color:#0c0b8b}a{color:#b3261e}</style><h1>Paper kites</h1><p>They fly well in a light wind.</p>';
  await page.getByLabel('Template file').setInputFiles({ name: 'kites.html', mimeType: 'text/html', buffer: Buffer.from(html) });
  const theme = page.getByRole('radio', { name: /kites\.html/ });
  await expect(theme).toHaveCount(1);
  await expect(theme).toHaveAttribute('aria-checked', 'true');
  expect(await sideways(page)).toBe(false);
  await tool(page, 'Write');
  await expect(page.getByLabel('Carousel content')).toHaveValue(/Paper kites[^]*light wind/);
  await expect(page.getByLabel('Carousel content')).not.toHaveValue(/font-family/);
  await page.getByRole('button', { name: 'Save draft' }).click();
  await expect(page.getByRole('tab', { name: 'Drafts (1)' })).toBeVisible();

  await page.reload();
  await tool(page, 'Design');
  await expect(theme).toHaveAttribute('aria-checked', 'false');
  await tool(page, 'Drafts');
  await page.getByRole('list', { name: 'Saved drafts' }).getByRole('button', { name: /^Paper kites/ }).click();
  await tool(page, 'Design');
  await expect(theme).toHaveAttribute('aria-checked', 'true');

  // Editing the saved template auto-saves and persists across reloads.
  await page.getByLabel('Template paper').selectOption('grid');
  await expect(page.getByText('Saved automatically')).toBeVisible();
  await page.reload();
  await tool(page, 'Design');
  await theme.click();
  await expect(page.getByLabel('Template paper')).toHaveValue('grid');
});
test('an uploaded short video plays inside a saved chat', async ({ page }) => {
  await signUp(page);
  const buffer = await readFile(new URL('../../../docs/assets/social-cli-tui.mp4', import.meta.url));
  await page.locator('.composer input.attach').setInputFiles({ name: 'preview.mp4', mimeType: 'video/mp4', buffer });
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
  await tool(page, 'Design');
  for (const n of [1, 2]) {
    await page.getByRole('radio', { name: 'Editorial Magazine', exact: true }).click();
    await page.getByRole('button', { name: 'Save as my template' }).click();
    await expect(page.getByRole('radio', { name: / Custom/ })).toHaveCount(n);
  }
  await expect(page.getByRole('radio', { name: / Custom \(2\)/ })).toHaveAttribute('aria-checked', 'true');
});

test('@US-33 templates and themes are deleted, and stay so after a reload', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/create');
  await tool(page, 'Design');
  await page.getByRole('radio', { name: 'Editorial Magazine', exact: true }).click();
  await page.getByRole('button', { name: 'Save as my template' }).click();
  const mine = page.getByRole('radio', { name: / Custom/ });
  await expect(mine).toHaveAttribute('aria-checked', 'true');
  const name = (await mine.getAttribute('aria-label'))!;
  await page.getByRole('button', { name: 'Delete ' + name }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Cancel' }).click();
  await expect(mine).toHaveCount(1);
  await page.getByRole('button', { name: 'Delete ' + name }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
  await expect(mine).toHaveCount(0);
  await expect(page.getByRole('radio', { checked: true })).toHaveCount(1);

  const gone = page.getByRole('radio', { name: 'Dark Mode Tech' });
  await gone.click();
  const kept = page.waitForResponse((r) => r.url().endsWith('/api/settings') && r.request().method() === 'PUT');
  await page.getByRole('button', { name: 'Remove Dark Mode Tech' }).click();
  await expect(gone).toHaveCount(0);
  await expect(page.getByRole('radio', { checked: true })).toHaveCount(1);
  await kept;
  await page.evaluate(() => localStorage.removeItem('eai.prefs')); // it is in the account, not only in this browser
  await page.reload();
  await tool(page, 'Design');
  const restore = page.getByRole('button', { name: 'Restore removed themes (1)' });
  await expect(restore).toBeVisible();
  await expect(gone).toHaveCount(0);
  await expect(mine).toHaveCount(0);
  await restore.click();
  await expect(gone).toHaveCount(1);
});
test('a link that cannot be read is named below the answer', async ({ page }) => {
  await signUp(page);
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
  await tool(page, 'Design');
  const first = page.getByRole('radio', { name: /Garden Notes/ });
  await first.click();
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

test('Carousel Studio fits pasted text into slides, and saves it as a draft', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/create');
  await expect(page.getByRole('heading', { name: 'Create Studio' })).toBeVisible();
  await ownText(page, '# Tea Rituals\n\nBrewing better tea at home.\n\n## 01. Water Temp\nGreen tea shines at 80 degrees Celsius.\n\n## 02. Timing\nSteep for two to three minutes.');
  await expect(page.getByText('3 slides from your text.')).toBeVisible();
  await expect(page.getByLabel('Carousel title')).toHaveValue('Tea Rituals');
  await tool(page, 'Design');
  await page.getByRole('radio', { name: 'Dark Mode Tech' }).click();
  await page.getByLabel('Format').selectOption('square');
  await page.getByRole('button', { name: 'Save draft' }).click();
  await expect(page.getByRole('tab', { name: 'Drafts (1)' })).toBeVisible();

  // Text that is typed later does not replace a slide that was changed by hand.
  await page.getByLabel('Slide title').fill('My own title');
  await tool(page, 'Write');
  await page.getByLabel('Carousel content').fill('# Something else');
  await expect(page.getByLabel('Slide title')).toHaveValue('My own title');
  await page.getByRole('button', { name: 'Make slides from this text' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Replace' }).click();
  await expect(page.getByLabel('Slide title')).toHaveValue('Something else');

  await tool(page, 'Drafts');
  await page.getByRole('button', { name: 'Delete draft Tea Rituals' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByText('No drafts yet.')).toBeVisible();
});

test('@US-32 a model writes the slides, they are changed by hand, and go out as files', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/create');
  const make = page.getByRole('button', { name: 'Generate slides' });
  await expect(make).toBeDisabled();
  await page.getByLabel('Topic or notes').fill('Better tea at home');
  await page.getByLabel('Number of slides').selectOption('3');
  const asked = page.waitForRequest('**/api/carousel');
  await make.click();
  expect((await asked).postDataJSON()).toMatchObject({ source: 'brief', brief: 'Better tea at home', count: 3, tone: 'educational' });
  await expect(page.getByText('3 slides ready to edit.')).toBeVisible();
  const slides = page.getByRole('tablist', { name: 'Slides' });
  await expect(slides.getByRole('tab')).toHaveCount(3);
  await expect(page.getByLabel('Post text')).toHaveValue(/Slide idea 1[^]*Slide idea 3/);

  await slides.getByRole('tab', { name: 'Slide 2' }).click();
  await page.getByLabel('Slide title').fill('Changed');
  await expect(page.getByLabel('Post text')).toHaveValue(/Slide idea 1[^]*Changed[^]*Slide idea 3/);

  const png = await download(page, 'This slide (PNG)');
  expect(png.name).toBe('slide-idea-1-02.png');
  expect([png.bytes.readUInt32BE(16), png.bytes.readUInt32BE(20)]).toEqual([1080, 1350]);
  const zip = await download(page, 'All slides and text (ZIP)');
  expect(zip.bytes.subarray(0, 4)).toEqual(Buffer.from([0x50, 0x4b, 0x03, 0x04]));
  const inside = zip.bytes.toString('latin1');
  for (const file of ['slide-idea-1-01.png', 'slide-idea-1-03.png', 'post.txt', 'Changed']) expect(inside).toContain(file);
  expect((await download(page, 'PDF for LinkedIn')).bytes.subarray(0, 8).toString('utf8')).toBe('%PDF-1.4');
  expect((await download(page, 'Post text (TXT)')).bytes.toString('utf8')).toContain('Changed');

  // Work by hand is not lost without a question, and not at all when the model fails or is stopped.
  await make.click();
  await page.getByRole('dialog').getByRole('button', { name: 'Cancel' }).click();
  await expect(page.getByLabel('Slide title')).toHaveValue('Changed');
  await page.route('**/api/carousel', (route) => route.fulfill({ status: 503, json: { error: 'The model is away.' } }));
  await make.click();
  await page.getByRole('dialog').getByRole('button', { name: 'Replace' }).click();
  await expect(page.getByRole('alert').filter({ hasText: 'The model is away.' })).toBeVisible();
  await expect(page.getByLabel('Slide title')).toHaveValue('Changed');
  await page.unroute('**/api/carousel');
  await page.route('**/api/carousel', () => undefined); // never answers
  await make.click();
  await page.getByRole('dialog').getByRole('button', { name: 'Replace' }).click();
  await page.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(page.getByText('Stopped. Your slides are as they were.')).toBeVisible();
  await expect(page.getByLabel('Slide title')).toHaveValue('Changed');
  expect(await sideways(page)).toBe(false);

  // A slide that is changed while the model writes is kept too, until the person agrees.
  await page.unroute('**/api/carousel');
  let answer = () => {};
  const waiting = new Promise<void>((resolve) => { answer = resolve; });
  await page.route('**/api/carousel', async (route) => { await waiting; await route.continue(); });
  await make.click();
  await page.getByRole('dialog').getByRole('button', { name: 'Replace' }).click();
  await page.getByLabel('Slide title').fill('Changed again');
  answer();
  await page.getByRole('dialog').getByRole('button', { name: 'Cancel' }).click();
  await expect(page.getByLabel('Slide title')).toHaveValue('Changed again');
});

test('Carousel Studio themes and slide previews work with the keyboard', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/create');
  await ownText(page, '# Tea\n\n## Water\nHeat the water.\n\n## Timing\nSteep for two minutes.');
  await tool(page, 'Design');

  const themes = page.getByRole('radiogroup', { name: 'Carousel themes' });
  const chosen = themes.getByRole('radio', { checked: true });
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
  await page.getByRole('tabpanel', { name: 'Slide 3' }).focus();
  await expect(page.getByRole('tabpanel', { name: 'Slide 3' })).toBeFocused();
  expect(await sideways(page)).toBe(false);
  if (!narrow(page)) {
    await page.setViewportSize({ width: 1060, height: 800 });
    expect(await sideways(page)).toBe(false);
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
  await menu(page);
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
