import { createHmac } from 'node:crypto';
import { writeFileSync } from 'node:fs';
import { expect, test, type Locator, type Page } from '@playwright/test';
import { ask, box, narrow, reply, section, signUp, watch } from './kit';

watch();

// The pages behind More.

const open = async (page: Page, name: string, heading = name) => {
  await page.goto('/app/more');
  await page.getByRole('button', { name: new RegExp('^' + name) }).click();
  await expect(page.getByRole('heading', { name: heading, level: 1 })).toBeVisible();
};
const choose = (page: Page, label: string) => page.locator('.segments label').filter({ hasText: label }).click();
const fits = async (page: Page) => expect(await page.evaluate(() => [...document.querySelectorAll('.page *')].filter((el) => el.getBoundingClientRect().right > innerWidth + 1 && !el.closest('.chips, .code-mini, .sr-only')).map((el) => el.outerHTML.slice(0, 120)))).toEqual([]);

test('settings are kept in the account, and reach the model', async ({ page }) => {
  await signUp(page);
  await open(page, 'Settings');
  await fits(page);
  await section(page, 'Account');
  await page.getByLabel('Display name').fill('Robin');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Saved' })).toBeVisible();
  await section(page, 'Your AI');
  await page.getByLabel('How should Eomara AI answer?').fill('Always answer in verse');
  await page.getByRole('switch', { name: 'Use these instructions' }).check();
  const kept = page.waitForResponse((r) => r.request().method() === 'PUT' && r.request().postData()!.includes('verse'));
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await kept;
  await section(page, 'Appearance');
  const saved = page.waitForResponse((r) => r.url().endsWith('/api/settings') && r.request().method() === 'PUT' && r.request().postData()!.includes('sepia'));
  await page.getByLabel('Theme', { exact: true }).selectOption('sepia');
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'sepia');
  await saved;

  await section(page, 'Account');
  await page.reload();
  await expect(page.getByLabel('Display name')).toHaveValue('Robin');
  await section(page, 'Your AI');
  await expect(page.getByRole('switch', { name: 'Use these instructions' })).toBeChecked();
  await section(page, 'Appearance');
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'sepia');
  await choose(page, 'Dark');
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
});

test.describe('settings that arrive late', () => {
  test.use({ serviceWorkers: 'block' }); // WebKit cannot fake a reply while one is active

  // Saving writes whole documents, so a page that does not know them yet would erase them.
  test('cannot be edited before they are known, and a choice made earlier erases nothing', async ({ page }) => {
    await signUp(page);
    await open(page, 'Settings');
    await section(page, 'Account');
    await page.getByLabel('Display name').fill('Robin');
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(page.getByRole('status').filter({ hasText: 'Saved' })).toBeVisible();
    await section(page, 'Appearance');
    const sepia = page.waitForResponse((r) => r.request().method() === 'PUT' && r.request().postData()!.includes('sepia'));
    await page.getByLabel('Theme', { exact: true }).selectOption('sepia');
    await sepia;
    await section(page, 'Account');

    let release = () => {};
    const held = new Promise<void>((done) => { release = done; });
    let reads = 0;
    await page.route('**/api/settings', async (route) => {
      if (route.request().method() !== 'GET') return route.continue();
      if (++reads > 1) return route.continue();
      await held;
      return route.fulfill({ status: 500, json: { error: 'no' } });
    });
    await page.reload();
    await expect(page.getByRole('heading', { name: 'Account', exact: true })).toBeVisible();
    await expect(page.locator('.page [aria-busy]')).toHaveText('Loading…');
    await expect(page.getByLabel('Display name')).toHaveCount(0);
    release();
    await expect(page.getByText('Your settings could not be loaded.')).toBeVisible();
    await expect(page.getByLabel('Display name')).toHaveCount(0);

    await page.locator('nav').getByText('More', { exact: true }).filter({ visible: true }).first().click();
    const saved = page.waitForRequest((r) => r.url().endsWith('/api/settings') && r.method() === 'PUT');
    await page.getByRole('switch', { name: 'Show thinking' }).click();
    expect((await saved).postDataJSON()).toMatchObject({ preferences: { theme: 'sepia', expand_thinking: true } });
    await open(page, 'Settings');
    await section(page, 'Account');
    await expect(page.getByLabel('Display name')).toHaveValue('Robin');
  });
});

/** The code that an authenticator app shows for a key. */
function totp(key: string): string {
  const bits = [...key.replace(/\s/g, '')].map((c) => 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'.indexOf(c).toString(2).padStart(5, '0')).join('');
  const secret = Buffer.from(bits.match(/.{8}/g)!.map((b) => parseInt(b, 2)));
  const counter = Buffer.alloc(8);
  counter.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30_000)));
  const hash = createHmac('sha1', secret).update(counter).digest();
  return String((hash.readUInt32BE(hash[19]! & 15) & 0x7fffffff) % 1_000_000).padStart(6, '0');
}

test.describe('with replies that the test makes up', () => {
  test.use({ serviceWorkers: 'block' }); // WebKit cannot fake a reply while one is active

  test('two-step verification: set up, sign in with a recovery code, and remove', async ({ page }) => {
    const email = await signUp(page);
    await open(page, 'Security');
    await fits(page);
    // An old session has to confirm the password first.
    let asked = 0;
    await page.route('**/api/auth/mfa/totp/setup', (route) => (asked++ ? route.continue() : route.fulfill({ status: 403, json: { error: 'enter your password again', code: 'reauth' } })));
    await page.getByRole('button', { name: 'Set up an authenticator app' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Password').fill('password1');
    await expect(dialog.getByRole('button', { name: 'Show password' })).toBeVisible();
    await dialog.getByRole('button', { name: 'Continue' }).click();
    await expect(dialog.getByRole('img', { name: 'QR code for the authenticator app' })).toBeVisible();
    await dialog.getByLabel('The code that the app shows').fill('000');
    await dialog.getByRole('button', { name: 'Turn on' }).click();
    await expect(dialog.getByRole('alert')).toBeVisible();
    await dialog.getByLabel('The code that the app shows').fill(totp((await dialog.locator('.code-mini').textContent())!));
    await dialog.getByRole('button', { name: 'Turn on' }).click();
    await expect(dialog.getByRole('heading', { name: 'Recovery codes' })).toBeVisible();
    const code = (await dialog.locator('.codes li').first().textContent())!;
    await dialog.getByRole('button', { name: 'I have them' }).click();
    await expect(page.getByText('Your password alone no longer signs you in.')).toBeVisible();

    await page.goto('/app/more');
    await page.getByRole('button', { name: 'Sign out' }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Sign out' }).click();
    await page.getByLabel('Email').fill(email);
    await page.getByLabel('Password').fill('password1');
    await page.getByRole('button', { name: 'Sign in', exact: true }).click();
    await page.getByLabel(/code/i).first().fill(code);
    await page.getByRole('button', { name: /^(Sign in|Continue|Verify)$/ }).click();
    await expect(page.getByRole('heading', { name: 'Chats' }).filter({ visible: true })).toBeVisible();
    await open(page, 'Security');
    await expect(page.getByText('9 of 10 left')).toBeVisible();
    await page.getByRole('button', { name: 'Remove the authenticator app' }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Remove' }).click();
    await expect(page.getByText('not enough')).toBeVisible();
  });
});

test('changes the password', async ({ page }) => {
  await signUp(page);
  await open(page, 'Security');
  await page.getByLabel('Current password').fill('password1');
  await page.getByLabel('New password', { exact: true }).fill('password2');
  await page.getByLabel('Repeat the new password').fill('other');
  await expect(page.getByRole('button', { name: 'Show password' })).toHaveCount(3);
  await page.getByRole('button', { name: 'Show password' }).nth(1).click();
  await expect(page.getByLabel('New password', { exact: true })).toHaveAttribute('type', 'text');
  await page.getByRole('button', { name: 'Change password' }).click();
  await expect(page.getByText('The new passwords do not match.')).toBeVisible();
  await page.getByLabel('Repeat the new password').fill('password2');
  await page.getByRole('button', { name: 'Change password' }).click();
  await expect(page.getByText('The password is changed.')).toBeVisible();
});

test('your data: counts, export and delete', async ({ page }) => {
  await signUp(page);
  await ask(page, 'keep this');
  await expect(reply(page)).toContainText('Reply from');
  await expect(page.getByRole('button', { name: 'Send' })).toBeVisible();
  await open(page, 'Your data');
  await expect(page.locator('.numbers div').filter({ hasText: 'Messages' })).toContainText('2');
  await fits(page);
  if (!narrow(page)) {
    await page.evaluate(() => { navigator.canShare = () => false; }); // Chrome on a Mac would open its share sheet
    const file = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Export all chats' }).click();
    const text = await (await (await file).createReadStream()).toArray().then((all) => Buffer.concat(all).toString());
    expect(JSON.parse(text).conversations[0].messages.map((m: { role: string }) => m.role)).toEqual(['user', 'assistant']);
  }
  await page.getByRole('button', { name: 'Delete all chats' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete all' }).click();
  await expect(page.locator('.numbers div').filter({ hasText: 'Messages' })).toContainText('0');
});

test('logs show the state and the own activity', async ({ page }) => {
  await signUp(page);
  await open(page, 'Logs');
  await expect(page.getByRole('region', { name: 'State' })).toContainText('Database');
  await choose(page, 'activity');
  await expect(page.getByRole('region', { name: 'Entries' }).getByRole('listitem').first()).toBeVisible();
  await fits(page);
  await expect(page.getByText('Ollama', { exact: true })).toBeVisible();
});

test('suggested tool servers fill in the form, and add nothing by themselves', async ({ page }, info) => {
  await page.goto('/app/');
  await page.getByLabel('Email').fill(`admin-${info.project.name}@example.com`);
  await page.getByLabel('Password').fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Chats' }).filter({ visible: true })).toBeVisible();
  await open(page, 'Tool servers');
  await page.getByRole('button', { name: /^Show all/ }).click();
  await expect(page.getByRole('article', { name: 'Files' })).toContainText('Built in');
  await page.getByLabel('Find an app').fill('linear');
  await expect(page.getByRole('region', { name: 'Connect an app' }).getByRole('article')).toHaveCount(1);
  await page.getByRole('button', { name: 'Connect Linear' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('https://mcp.linear.app/mcp');
  await dialog.getByLabel('Only let it read').check();
  await expect(dialog).toContainText('https://mcp.linear.app/mcp/readonly');
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  // An app that the person has to register is told where to send the browser back to.
  await page.getByLabel('Find an app').fill('slack');
  await page.getByRole('button', { name: 'Connect Slack' }).click();
  await expect(dialog).toContainText(new URL(page.url()).origin + '/app/connect/server');
  await expect(dialog.getByLabel('Client ID')).toHaveAttribute('required');
  await dialog.getByRole('button', { name: 'Show secret' }).click();
  await expect(dialog.getByLabel('Client secret')).toHaveAttribute('type', 'text');
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(page.getByRole('switch', { name: 'Use Slack' })).toHaveCount(0);
  // Servers of other apps are only offered, without the values of their secrets.
  await page.getByRole('button', { name: 'Look in other apps on this computer' }).click();
  await expect(page.getByRole('article', { name: 'Papers in Cursor' })).toContainText('npx -y papers@1.0.0 --api-key …');
  await expect(page.locator('body')).not.toContainText('not-to-be-seen');
  await fits(page);
  await page.getByRole('button', { name: 'Add Papers from Cursor' }).click();
  await expect(dialog.getByLabel('Name of the variable')).toHaveValue('PAPERS_TOKEN');
  await dialog.getByRole('button', { name: 'Show value' }).click();
  await expect(dialog.getByLabel('Value')).toHaveAttribute('type', 'text');
  await expect(dialog.getByRole('button', { name: 'Add', exact: true })).toBeDisabled();
  await dialog.getByLabel('Command').fill('npx -y papers@1.0.0');
  await expect(dialog.getByRole('button', { name: 'Add', exact: true })).toBeEnabled();
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(page.getByRole('switch', { name: 'Use Papers' })).toHaveCount(0);
});
test('tool servers: only an admin adds them, and a tool is seen before it is used', async ({ page }, info) => {
  await signUp(page);
  await open(page, 'Tool servers');
  await expect(page.getByText('No server yet.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Add', exact: true })).toHaveCount(0);
  await page.goto('/app/more');
  await page.getByRole('button', { name: 'Sign out' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Sign out' }).click();
  await page.getByLabel('Email').fill(`admin-${info.project.name}@example.com`);
  await page.getByLabel('Password').fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Chats' }).filter({ visible: true })).toBeVisible();
  await open(page, 'Tool servers');
  const name = 'Notes ' + info.project.name;
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByLabel('Name', { exact: true }).fill(name);
  const about = `${process.env.E2E_HOME}/about-${info.project.name}.txt`;
  writeFileSync(about, 'Deletes a note');
  await dialog.getByLabel('Command').fill(`node ${process.env.E2E_MCP} ${about}`);
  await dialog.getByRole('button', { name: 'Add', exact: true }).click();
  const card = page.getByRole('article', { name });
  await expect(card.getByRole('switch')).not.toBeChecked();
  await card.getByRole('button', { name: 'Tools and permissions' }).click();
  await expect(card).toContainText('find_note');
  await expect(card).toContainText('3 tools are new or changed');
  await expect(card).toContainText('note://1');
  await card.getByRole('button', { name: 'Use tidy' }).click();
  await page.getByRole('dialog').getByLabel('topic').fill('tea');
  await page.getByRole('dialog').getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByLabel('Goal')).toHaveValue('Tidy the notes about tea');
  await open(page, 'Tool servers');
  // Each tool has a permission of its own, and it holds only until the server changes the tool.
  await card.getByRole('button', { name: 'Tools and permissions' }).click();
  await card.getByLabel('Permission of drop_note').selectOption('allow');
  await fits(page);
  await card.getByRole('button', { name: 'Save and switch on' }).click();
  await expect(card.getByRole('switch')).toBeChecked();
  await expect(card.getByText('new or changed')).toHaveCount(0);
  await expect(card.getByLabel('Permission of drop_note')).toHaveValue('allow');
  writeFileSync(about, 'Deletes every note');
  await card.getByRole('button', { name: 'Tools and permissions' }).click();
  await expect(card).toContainText('1 tool is new or changed');
  await expect(card.getByText('Changed', { exact: true })).toBeVisible();
  await card.getByRole('button', { name: 'Edit' }).click();
  await dialog.getByLabel('Description').fill('My notes');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(card).toContainText('My notes');
  await expect(card.getByRole('switch')).toBeChecked();
  await card.getByRole('button', { name: 'Edit' }).click();
  await dialog.getByLabel('Command').fill('node ' + process.env.E2E_MCP);
  await expect(dialog).toContainText('This is another program');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(card.getByRole('switch')).not.toBeChecked();
  await card.getByLabel('Policy of ' + name).selectOption('blocked');
  await page.reload();
  await expect(card.getByLabel('Policy of ' + name)).toHaveValue('blocked');
  await fits(page);
  await card.getByRole('button', { name: 'Remove' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Remove' }).click();
  await expect(card).toHaveCount(0);
});

test('models and keys: a key that is wrong is not hidden, and never shown again', async ({ page }, info) => {
  test.skip(info.project.name !== 'desktop', 'All browsers share the keys of the engine');
  await page.goto('/app/');
  await page.getByLabel('Email').fill('admin-desktop@example.com');
  await page.getByLabel('Password').fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Chats' }).filter({ visible: true })).toBeVisible();
  await open(page, 'Models and keys');
  const card = page.getByRole('form', { name: 'OpenAI' });
  await card.getByText('Another address').click();
  await card.getByLabel('Address').fill(process.env.E2E_MODEL + '/v1');
  await card.getByLabel('API key').fill('test-key-for-the-fake-9876');
  await card.getByRole('button', { name: 'Show key' }).click();
  await expect(card.getByLabel('API key')).toHaveAttribute('type', 'text');
  await card.getByRole('button', { name: 'Save and check' }).click();
  await expect(card).toContainText('1 models are available');
  await expect(card).toContainText('Key ends in 9876');
  expect(await page.content()).not.toContain('test-key-for-the-fake');
  await card.getByRole('button', { name: 'Remove' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Remove' }).click();
  await expect(card).toContainText('No key');
});

test('a shared chat opens without an account, and is gone when sharing ends', async ({ page, browser }) => {
  await signUp(page);
  await ask(page, 'share this');
  await expect(page.getByRole('button', { name: 'Send' })).toBeVisible();
  await expect(reply(page)).toContainText('Reply from');
  const id = page.url().split('/').at(-1)!;
  const { path } = await page.evaluate(async (id) => (await fetch(`/api/conversations/${id}/share`, { method: 'POST' })).json(), id);
  const visitor = await (await browser.newContext()).newPage();
  const calls: string[] = [];
  visitor.on('request', (r) => { if (r.url().includes('/api/')) calls.push(new URL(r.url()).pathname.split('/')[2]!); });
  await visitor.goto(path);
  await expect(visitor.getByRole('article', { name: 'Eomara AI' })).toContainText('Reply from');
  await expect(visitor.getByRole('navigation')).toHaveCount(0);
  expect(calls.filter((c) => !['shared', 'auth', 'health'].includes(c))).toEqual([]); // nothing else is asked for without an account
  await page.evaluate((id) => fetch(`/api/conversations/${id}/share`, { method: 'DELETE' }), id);
  await visitor.reload();
  await expect(visitor.getByRole('heading', { name: 'This link is not available' })).toBeVisible();
  await visitor.context().close();
});

test('jobs: imports, sorts by the rules, and keeps what was marked', async ({ page }) => {
  await signUp(page);
  await open(page, 'Jobs');
  await page.getByRole('button', { name: 'Search now' }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Reed key' })).toBeVisible();
  await page.getByLabel('Job titles, with commas between').fill('Go engineer, Platform engineer');
  await page.getByLabel('Skills').fill('Go, Kubernetes');
  await page.getByLabel('Words that rule a job out').fill('gambling');
  await page.getByRole('checkbox', { name: 'Remote' }).check();
  await page.getByRole('switch', { name: 'Search every day' }).check();
  await page.getByRole('button', { name: 'Save' }).click();
  await expect(page.getByText(/^The next search is on/)).toBeVisible();
  await fits(page);
  const jobs = [
    { title: 'Senior Go engineer', company: 'Acme', location: 'Leeds', workMode: 'Remote', salaryMin: 70000, salaryMax: 80000, description: 'Go and Kubernetes <img src=x onerror=alert(1)>', url: 'https://example.com/1' },
    { title: 'Platform engineer', company: 'Betco', description: 'Online gambling' }, { title: 'Go engineer', company: 'Office Ltd', workMode: 'On-site' },
    { title: 'Go engineer', company: 'Link Ltd', url: 'javascript:alert(1)' },
  ];
  await page.getByLabel('File with jobs').setInputFiles({ name: 'jobs.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify({ jobs })) });
  await expect(page.getByText(/^4 imported/)).toBeVisible();
  await page.getByLabel('CV file').setInputFiles({ name: 'cv.txt', mimeType: 'text/plain', buffer: Buffer.from('Kubernetes engineer') });
  await expect(page.getByText('Your CV: cv.txt')).toBeVisible();
  await page.getByRole('button', { name: 'Search now' }).click();

  const list = page.locator('.jobs > li');
  await expect(list).toHaveCount(2);
  await expect(list.first()).toContainText('£70,000 to £80,000 a year');
  await expect(list.first()).toContainText('Recommended');
  await expect(list.first().getByRole('link', { name: 'Senior Go engineer' })).toHaveAttribute('href', 'https://example.com/1');
  await expect(list.nth(1).getByRole('link')).toHaveCount(0); // its address was not one
  await expect(page.getByText('Left out: 2')).toBeVisible();
  const left = (of: Locator) => of.evaluate((el) => Math.round(el.getBoundingClientRect().left));
  expect(await left(list.first())).toBe(await left(page.getByRole('heading', { name: 'Jobs' })));
  await fits(page);
  await list.first().getByRole('button', { name: 'Save' }).click();
  await expect(list.first().getByRole('button', { name: 'Saved' })).toBeVisible();
  await list.nth(1).getByRole('button', { name: 'Hide' }).click();
  await expect(list).toHaveCount(1);
  await page.reload();
  await expect(list).toHaveCount(1);
  await expect(list.first().getByRole('button', { name: 'Saved' })).toBeVisible();

  await choose(page, 'Your search');
  await page.getByLabel('Reed key').fill('a-key');
  await page.getByRole('button', { name: 'Show key' }).click();
  await expect(page.getByLabel('Reed key')).toHaveAttribute('type', 'text');
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(page.getByText('Your key is stored, encrypted.')).toBeVisible();
  await page.getByRole('button', { name: 'Remove' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Remove' }).click();
  await expect(page.getByLabel('Reed key')).toBeVisible();
});

test.describe('voice', () => {
  test.use({ serviceWorkers: 'block' }); // so that the answers below reach the page

  test('dictates into the message box', async ({ page, browserName }) => {
    test.skip(browserName !== 'chromium', 'WebKit for Linux cannot record');
    await page.route('**/api/models', async (route) => { const answer = await route.fetch(); await route.fulfill({ response: answer, json: { ...await answer.json(), voice: true } }); });
    let sent = Buffer.alloc(0);
    await page.route('**/api/voice/transcriptions', (route) => { sent = route.request().postDataBuffer()!; return route.fulfill({ json: { text: ' from the microphone ' } }); });
    await page.addInitScript(() => {
      navigator.mediaDevices.getUserMedia = async () => {
        const context = new AudioContext();
        const tone = context.createOscillator();
        const out = context.createMediaStreamDestination();
        tone.connect(out);
        tone.start();
        return out.stream;
      };
    });
    await signUp(page);
    if (narrow(page)) await page.getByRole('button', { name: 'New chat' }).filter({ visible: true }).first().click();
    await box(page).fill('Words');
    const mic = page.locator('.mic').filter({ visible: true });
    await mic.click();
    await expect(mic).toHaveClass(/recording/);
    await page.waitForTimeout(700); // something to hear
    await mic.click();
    await expect(box(page)).toHaveValue('Words from the microphone');
    expect(sent.subarray(0, 4).toString()).toBe('RIFF');
    expect(sent.readUInt32LE(24)).toBe(16000);
    await box(page).press('Escape');
  });
});
