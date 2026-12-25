import { expect, test } from '@playwright/test';
import { signUp, watch } from './kit';

watch();
// The same engine under another name, as a phone or a tunnel reaches it. Chrome leads *.localhost to this computer.
const far = (path: string) => new URL(path, process.env.BASE_URL!.replace('localhost', 'mac.localhost')).href;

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

test('GitHub offers no button that cannot work', async ({ page }) => {
  await signUp(page); // as if this were the owner, so that no other test is disturbed
  await page.route('**/api/auth/me', async (r) => { const got = await r.fetch(); await r.fulfill({ json: { ...await got.json(), is_admin: true, local_url: 'http://localhost:5310' } }); });
  await page.route('**/api/github', (r) => r.fulfill({ json: { connection: null, can_manage: true, has_gh: true, place: null } }));
  await page.goto('/app/github');
  await expect(page.getByRole('note', { name: 'Only at the computer' }).getByRole('link')).toHaveAttribute('href', 'http://localhost:5310/app/github');
  await expect(page.getByRole('button', { name: 'Connect', exact: true })).toHaveCount(0);
});
