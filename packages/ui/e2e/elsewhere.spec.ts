import { expect, test, type Page, type TestInfo } from '@playwright/test';
import { signUp, watch } from './kit';

watch();
// The same engine under another name, as a phone or a tunnel reaches it. Chrome leads *.localhost to this computer.
const far = (path: string) => new URL(path, process.env.BASE_URL!.replace('localhost', 'mac.localhost')).href;

async function signIn(page: Page, info: TestInfo, at: string) {
  await page.goto(at);
  await page.getByLabel('Email').fill(`admin-${info.project.name}@example.com`);
  await page.getByLabel('Password', { exact: true }).fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Chats' }).filter({ visible: true })).toBeVisible();
}

test('at another address, the owner is led to the one that works', async ({ page }, info) => {
  await page.goto(far('/app/'));
  await page.getByLabel('Email').fill(`admin-${info.project.name}@example.com`);
  await page.getByLabel('Password', { exact: true }).fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Chats' }).filter({ visible: true })).toBeVisible();

  const notice = page.getByRole('note', { name: 'Only at the computer' });
  for (const again of [false, true]) { // right after signing in, and after the page was opened again
    for (const path of ['/app/computer', '/app/settings/desktop']) {
      if (again) await page.goto(far(path)); else await page.evaluate((p) => { history.pushState(null, '', p); dispatchEvent(new PopStateEvent('popstate')); }, path);
      await expect(notice).toContainText('nothing to do with your models or keys');
      await expect(notice.getByRole('link')).toHaveAttribute('href', process.env.BASE_URL + path);
      await expect(page.getByRole('button', { name: 'Try again' })).toHaveCount(0);
      expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
    }
  }
  // The link leads to the page that works, after signing in there.
  await page.goto(far('/app/computer'));
  const [local] = await Promise.all([page.waitForEvent('popup'), notice.getByRole('link').click()]);
  await local.getByLabel('Email').fill(`admin-${info.project.name}@example.com`);
  await local.getByLabel('Password', { exact: true }).fill('password1');
  await local.getByRole('button', { name: 'Sign in', exact: true }).click();
  await expect(local.getByRole('heading', { name: 'Editor extension' })).toBeVisible();
  await expect(local.getByRole('note', { name: 'Only at the computer' })).toHaveCount(0);
  await local.close();
});

test('a program becomes a tool server only at the computer itself', async ({ page }, info) => {
  const name = 'Far ' + info.project.name, dialog = page.getByRole('dialog'), card = page.getByRole('article', { name });
  await signIn(page, info, '/app/');
  await page.goto('/app/plugins');
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await dialog.getByLabel('Name', { exact: true }).fill(name);
  await dialog.getByLabel('Command').fill('node ' + process.env.E2E_MCP);
  await dialog.getByRole('button', { name: 'Add', exact: true }).click();
  await card.getByRole('switch').click();
  await expect(card.getByRole('switch')).toBeChecked();
  // Elsewhere it can be switched off, and nothing more.
  await signIn(page, info, far('/app/'));
  await page.goto(far('/app/plugins'));
  await expect(card).toContainText('only there, at ' + new URL(process.env.BASE_URL!).host);
  await expect(card.getByLabel('Policy of ' + name)).toBeDisabled();
  await expect(card.getByRole('button', { name: 'Edit' })).toHaveCount(0);
  await card.getByRole('switch').click();
  await expect(card.getByRole('switch')).not.toBeChecked();
  await expect(card.getByRole('switch')).toBeDisabled();
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  // A new server is one on the web, and the engine refuses a program whatever the page offers.
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(dialog.getByLabel('Kind')).toHaveValue('streamable_http');
  await expect(dialog.getByRole('textbox', { name: 'Address' })).toBeVisible();
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  const refused = await page.evaluate(async () => (await fetch('/api/plugins', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ name: 'No', transport: 'stdio', config: { command: 'true' } }) })).json());
  expect(refused.code).toBe('only_here');
  await card.getByRole('button', { name: 'Remove' }).click();
  await dialog.getByRole('button', { name: 'Remove' }).click();
  await expect(card).toHaveCount(0);
});

test('a paired phone gives the password before it changes the email address', async ({ page }, info) => {
  await signIn(page, info, '/app/');
  const { code } = await page.evaluate(async () => (await fetch('/api/auth/pair', { method: 'POST', headers: { 'content-type': 'application/json' }, body: '{}' })).json());
  await page.goto(far('/app/'));
  await page.getByRole('button', { name: 'Use pairing code' }).click();
  await page.getByRole('textbox').fill(code);
  await page.getByRole('button', { name: 'Connect device' }).click();
  await expect(page.getByRole('heading', { name: 'Chats' }).filter({ visible: true })).toBeVisible();
  await page.goto(far('/app/security'));
  await page.getByRole('button', { name: 'Change', exact: true }).click();
  await page.getByRole('button', { name: 'Save email' }).click(); // the same address, so that the other tests can still sign in
  const dialog = page.getByRole('dialog', { name: 'Enter your password' });
  await dialog.getByLabel('Password', { exact: true }).fill('password1');
  await dialog.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByText(`Profile linked to admin-${info.project.name}@example.com`)).toBeVisible();
});

test('GitHub offers no button that cannot work', async ({ page }) => {
  await signUp(page); // as if this were the owner, so that no other test is disturbed
  await page.route('**/api/auth/me', async (r) => { const got = await r.fetch(); await r.fulfill({ json: { ...await got.json(), is_admin: true, local_url: 'http://localhost:5310' } }); });
  await page.route('**/api/github', (r) => r.fulfill({ json: { connection: null, can_manage: true, has_gh: true, place: null } }));
  await page.goto('/app/github');
  await expect(page.getByRole('note', { name: 'Only at the computer' }).getByRole('link')).toHaveAttribute('href', 'http://localhost:5310/app/github');
  await expect(page.getByRole('button', { name: 'Connect', exact: true })).toHaveCount(0);
});
