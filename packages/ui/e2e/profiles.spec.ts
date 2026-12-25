import { expect, test, type Page } from '@playwright/test';
import { atHome, finger, watch } from './kit';

watch();
const farFrom = (url: string) => url.replace('localhost', 'mac.localhost'); // as a phone or a tunnel reaches it
const fits = async (page: Page) => expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
const signOut = async (page: Page) => {
  await page.goto(new URL('/app/more', page.url()).href);
  await page.getByRole('button', { name: 'Sign out' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Sign out' }).click();
  await expect(page.getByRole('heading', { name: 'Welcome back' })).toBeVisible();
};

test('from another device, everyone can sign up, without a setup token', async ({ page }, info) => {
  const email = `far-${info.project.name}-${Date.now()}@example.com`;
  await page.goto(farFrom(process.env.BASE_URL!) + '/app/');
  await page.getByRole('button', { name: 'Create an account' }).click();
  await expect(page.getByLabel(/setup token/i)).toHaveCount(0);
  await page.getByLabel('Email').fill(email);
  await page.getByLabel('Password', { exact: true }).fill('password1');
  await page.getByLabel('Repeat the password').fill('password1');
  await page.getByRole('button', { name: 'Create account' }).click();
  await atHome(page);
  // What belongs to the owner at the computer is not offered.
  await page.goto(farFrom(process.env.BASE_URL!) + '/app/security');
  await expect(page.getByText('The lock is on')).toBeVisible();
  await expect(page.getByRole('button', { name: /Turn off lock|Get code|New profile/ })).toHaveCount(0);
});

test('an account with a passkey and no password', async ({ page }, info) => {
  await finger(page);
  const email = `key-${info.project.name}-${Date.now()}@example.com`;
  await page.goto('/app/');
  await page.getByRole('button', { name: 'Create an account' }).click();
  await page.getByRole('button', { name: 'Use Touch ID instead of a password' }).click();
  await expect(page.getByRole('alert')).toHaveText('Enter a valid email address.');
  await page.getByLabel('Email').fill(email);
  await page.getByRole('button', { name: 'Use Touch ID instead of a password' }).click();
  await atHome(page);
  await signOut(page);
  await page.getByRole('button', { name: 'Use Touch ID or a passkey' }).click();
  await atHome(page);

  await page.goto('/app/security');
  await fits(page);
  await expect(page.getByText('Every device has to sign in with a passkey.')).toBeVisible();
  await expect(page.getByLabel('Current password')).toHaveCount(0);
  // The only way in cannot be removed.
  await page.getByRole('button', { name: 'Remove Touch ID on Mac' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Remove' }).click();
  await expect(page.getByRole('status')).toContainText(/password/i);
  // An old session is asked for the passkey, because there is no password.
  let asked = 0;
  await page.route('**/api/auth/change-password', (route) => (asked++ ? route.continue() : route.fulfill({ status: 403, json: { error: 'Confirm', code: 'reauth', password: false, passkey: true } })));
  await page.getByLabel('New password', { exact: true }).fill('password2');
  await page.getByLabel('Repeat the new password').fill('password2');
  await page.getByRole('button', { name: 'Set a password' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByRole('heading', { name: 'Confirm that it is you' })).toBeVisible();
  await expect(dialog.getByLabel('Password')).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Use Touch ID or a passkey' }).click();
  await expect(dialog.getByRole('heading', { name: 'Recovery codes' })).toBeVisible(); // now there are two steps
  await dialog.getByRole('button', { name: 'I have them' }).click();
  await expect(page.getByLabel('Current password')).toBeVisible();
});

test('a new installation: no sign-in, profiles, a phone, and a lock with a passkey', async ({ page, browser, context }, info) => {
  test.setTimeout(90_000);
  const home = process.env['NEW_URL_' + info.project.name]!, dialog = page.getByRole('dialog');
  await finger(page);
  await page.goto(home + '/app/');
  await atHome(page);
  await page.goto(home + '/app/more');
  await expect(page.getByRole('button', { name: 'Sign out' })).toHaveCount(0); // it would open again by itself
  await page.goto(home + '/app/security');
  await fits(page);
  await expect(page.getByText('No email set yet')).toBeVisible();
  await page.getByRole('button', { name: 'Set email' }).filter({ visible: true }).click();
  await dialog.getByRole('textbox').fill('one@example.com');
  await dialog.getByRole('button', { name: 'Save email' }).click();
  await expect(page.getByRole('status')).toContainText('one@example.com');

  // Another profile, while a second window still shows the first one.
  const other = await context.newPage();
  await other.goto(home + '/app/');
  await atHome(other);
  await page.getByRole('button', { name: 'New profile' }).click();
  await dialog.getByRole('textbox').fill('two@example.com');
  await dialog.getByRole('button', { name: 'Create profile' }).click();
  await page.getByRole('button', { name: 'Switch to two@example.com' }).click();
  await expect(page.getByRole('button', { name: 'Switch to one@example.com' })).toBeVisible();
  await other.evaluate(() => { history.pushState(null, '', '/app/security'); dispatchEvent(new PopStateEvent('popstate')); });
  await other.getByRole('button', { name: 'Open the profile without a lock' }).click();
  await expect(other.getByRole('button', { name: 'Switch to one@example.com' })).toBeVisible();
  await other.close();

  // A phone comes in with a code, and gets a passkey of its own.
  await page.getByRole('button', { name: 'Get code' }).click();
  const code = (await page.getByText('It works once').locator('strong').textContent())!;
  expect(code).toMatch(/^[A-Z0-9]{4}-[A-Z0-9]{4}$/);
  const phone = await (await browser.newContext()).newPage();
  await finger(phone);
  await phone.goto(farFrom(home) + '/app/');
  await expect(phone.getByRole('heading', { name: 'Welcome back' })).toBeVisible(); // it never opens by itself
  await phone.getByRole('button', { name: 'Use pairing code' }).click();
  await phone.getByLabel(/Pairing code/).fill(code.toLowerCase());
  await phone.getByRole('button', { name: 'Connect device' }).click();
  await phone.getByRole('dialog').getByRole('button', { name: 'Set it up' }).click();
  await expect(phone.getByText('Passkey added')).toBeVisible();
  await signOut(phone);
  await phone.getByRole('button', { name: 'Use Touch ID or a passkey' }).click();
  await atHome(phone);
  await phone.context().close();

  // The lock, with a passkey alone.
  await page.reload();
  await expect(page.getByText('For mac.localhost')).toBeVisible();
  await page.getByRole('button', { name: 'Add a lock' }).click();
  await fits(page);
  await dialog.getByRole('button', { name: 'Use Touch ID' }).click();
  await expect(page.getByText('The lock is on', { exact: true }).first()).toBeVisible();
  await expect(page.getByText('For localhost')).toBeVisible();
  await signOut(page);
  await page.getByRole('button', { name: 'Use Touch ID or a passkey' }).click();
  await atHome(page);

  // The open profile stays within reach, and the locked one asks for its sign-in.
  await page.goto(home + '/app/security');
  await page.getByRole('button', { name: 'Switch to one@example.com' }).click();
  await page.getByRole('button', { name: 'Sign in as two@example.com' }).click();
  await expect(page.getByLabel('Email')).toHaveValue('two@example.com');
  await page.getByRole('button', { name: 'Open the profile without a lock' }).click();
  await page.getByRole('button', { name: 'Sign in as two@example.com' }).click();
  await page.getByRole('button', { name: 'Use Touch ID or a passkey' }).click();
  await page.getByRole('button', { name: 'Turn off lock' }).click();
  await dialog.getByRole('button', { name: 'Turn off lock' }).click();
  await expect(page.getByText('No lock on this computer')).toBeVisible();
});
