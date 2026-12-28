import { expect, test, type Page } from '@playwright/test';
import { ask, box, narrow, reply, section, signUp, tools, watch } from './kit';

watch();

// Effort, and the settings that came with it.

const saved = (page: Page, text: string) => page.waitForResponse((r) => r.url().endsWith('/api/settings') && r.request().method() === 'PUT' && r.request().postData()!.includes(text) && r.ok());
const button = (page: Page) => page.getByRole('button', { name: /^Model / });
const fits = async (page: Page) => expect(await page.evaluate(() => [...document.querySelectorAll('.page *, .pop *')].filter((el) => el.getBoundingClientRect().right > innerWidth + 1 && !el.closest('.chips, .code-mini, .codeblock, .sr-only')).map((el) => el.outerHTML.slice(0, 120)))).toEqual([]);

test('the effort is chosen beside the model, kept, and tried again one level higher', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/new');
  await tools(page);
  await expect(button(page)).toHaveAccessibleName('Model fake:1b, effort Medium');
  await button(page).click();
  await page.getByRole('menuitem', { name: /^Effort/ }).click();
  const menu = page.getByRole('menu', { name: 'Effort' });
  await expect(menu.getByRole('menuitemradio')).toHaveCount(3);
  await expect(menu).toContainText('This model can only think or not think.');
  await fits(page);
  let kept = saved(page, '"low"');
  await menu.getByRole('menuitemradio', { name: /^Low/ }).click();
  await kept;
  await expect(menu).toHaveCount(0);
  await expect(button(page)).toHaveAccessibleName('Model fake:1b, effort Low');

  await ask(page, 'hello');
  await expect(reply(page)).toContainText('Low');
  await expect(reply(page).getByText('Let me think.')).toHaveCount(0);
  await reply(page).getByRole('button', { name: /Answer again/ }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Try with effort Medium' }).click();
  await expect(reply(page)).toContainText('Medium');

  // The keyboard alone: down to Effort, into its menu, to High. Another device sees it, too.
  await button(page).focus();
  await page.keyboard.press('Enter');
  await page.keyboard.press('End');
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('ArrowRight');
  await expect(menu.getByRole('menuitemradio', { name: /^Low/ })).toBeFocused();
  await page.keyboard.press('ArrowLeft');
  await expect(page.getByRole('menuitem', { name: /^Effort/ })).toBeFocused();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  kept = saved(page, '"high"');
  await page.keyboard.press('Enter');
  await kept;
  await expect(button(page)).toBeFocused();
  await page.reload();
  await tools(page);
  await expect(button(page)).toHaveAccessibleName('Model fake:1b, effort High');
  await ask(page, 'hello again');
  await expect(reply(page).last()).toContainText('High');
  await expect(reply(page).last().locator('summary')).toBeVisible();

  // A number chooses a model, and Escape closes. This one cannot think, so the levels mean something else.
  await button(page).click();
  await page.keyboard.press('2');
  await expect(button(page)).toHaveAccessibleName(/^Model other:1b/);
  await button(page).click();
  await page.getByRole('menuitem', { name: /^Effort/ }).click();
  await expect(menu).toContainText('This model has no such setting.');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu')).toHaveCount(0);
});

test('a large task goes from the chat to the agents, planned and checked', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/new');
  await box(page).fill('Build a shop');
  await tools(page);
  await button(page).click();
  await page.getByRole('menuitem', { name: /^Effort/ }).click();
  await page.getByRole('menuitem', { name: /Plan, work, check/ }).click();
  await expect(page.getByLabel('Goal')).toHaveValue('Build a shop');
  await expect(page.getByRole('checkbox', { name: /Plan, work, check/ })).toBeChecked();
  await page.getByLabel('Effort', { exact: true }).selectOption('high');
  await fits(page);
});

test('what a transcript shows, and what a new task begins with', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/settings/code');
  const pick = (name: string) => page.locator('.segments label').filter({ hasText: name }).click();
  let kept = saved(page, 'thinking');
  await pick('Thinking');
  await kept;
  kept = saved(page, '"agent_workflow":true');
  await page.getByRole('switch', { name: 'Plan, work, check' }).check();
  await kept;
  await page.getByLabel('Branch prefix').fill('not allowed');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.locator('.toast')).toContainText('Could not save');
  await page.getByLabel('Branch prefix').fill('robin');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByText('is called robin/…')).toBeVisible();

  await page.goto('/app/new');
  await tools(page);
  await button(page).click();
  await page.getByRole('menuitem', { name: /^Effort/ }).click();
  await page.getByRole('menuitemradio', { name: /^High/ }).click();
  await ask(page, 'hello');
  await expect(reply(page).getByText('Let me think.')).toBeVisible();
  await page.goto('/app/settings/code');
  kept = saved(page, 'focus');
  await pick('Focus');
  await kept;
  await page.goBack();
  await expect(reply(page)).toContainText('Reply from');
  await expect(reply(page).locator('details.thinking, summary')).toHaveCount(0);
});

test('every part of the settings opens, fits, and is found by its words', async ({ page }) => {
  test.setTimeout(60_000);
  await signUp(page);
  await page.goto('/app/settings');
  const links = page.getByRole('navigation', { name: 'Settings' }).getByRole('link');
  const names = ['Account', 'Models & keys', 'Usage', 'Appearance', 'Your Eomara', 'Capabilities', 'Notifications', 'Privacy', 'Wellbeing', 'Plugins', 'Code', 'Keyboard & shortcuts']; // the desktop app is for the one who runs it
  await expect(links.locator('.grow')).toHaveText(names);
  for (const name of names.filter((n) => n !== 'Plugins')) { // that one is a page of its own
    await section(page, name);
    await expect(page.locator('.settings-body [aria-busy], .settings-body [role=alert]')).toHaveCount(0);
    await fits(page);
  }
  if (narrow(page)) await page.getByRole('button', { name: 'Settings', exact: true }).filter({ visible: true }).first().click();
  await page.getByLabel('Find a setting').fill('quiet hours');
  await expect(links.locator('.grow')).toHaveText(['Wellbeing']);
  await page.getByLabel('Find a setting').press('Enter');
  await expect(page.getByRole('heading', { name: 'Wellbeing' })).toBeVisible();
});

test('the look: code themes, width, motion, and messages that stay', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/settings/appearance');
  const html = page.locator('html');
  await page.locator('.segments label').filter({ hasText: 'Light' }).click();
  await page.getByLabel('Code in light themes').selectOption('ocean-light');
  await expect(html).toHaveAttribute('data-code', 'ocean-light');
  await page.locator('.segments label').filter({ hasText: 'Dark' }).click();
  await expect(html).not.toHaveAttribute('data-code', 'ocean-light');
  await page.getByLabel('Width of a chat').selectOption('wide');
  await expect(html).toHaveAttribute('data-width', 'wide');
  await page.getByLabel('Motion').selectOption('reduced');
  await expect(html).toHaveAttribute('data-motion', 'reduced');
  await page.getByRole('switch', { name: 'Popups go away by themselves' }).uncheck();
  await page.getByRole('button', { name: 'Reset the look' }).click();
  await expect(html).toHaveAttribute('data-width', 'normal');
  await expect(page.locator('.toast.show')).toContainText('The look is as it was at first');
  await page.locator('.toast').getByRole('button', { name: 'Close' }).click();
  await expect(page.locator('.toast.show')).toHaveCount(0);
});

test('quiet hours say so, once', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/settings/wellbeing');
  let kept = saved(page, '"quiet":true');
  await page.getByRole('switch', { name: 'Use quiet hours' }).check();
  await kept;
  kept = saved(page, '"from":"00:00"');
  await page.getByLabel('Quiet from').fill('00:00');
  await kept;
  kept = saved(page, '"to":"23:59"');
  await page.getByLabel('Quiet until').fill('23:59');
  await kept;
  const days = page.getByRole('group', { name: 'Days on which they begin' }).getByRole('checkbox');
  await expect(days).toHaveCount(7);
  for (const day of await days.all()) if (!(await day.isChecked())) { await day.check(); await expect(day).toBeChecked(); }
  const banner = page.getByRole('status').filter({ hasText: 'These are your quiet hours' });
  await expect(banner).toBeVisible();
  await fits(page);
  await banner.getByRole('button', { name: 'Go on' }).click();
  await expect(banner).toHaveCount(0);
});

test('privacy lists what is shared, the account lists what is signed in, and memory comes from elsewhere', async ({ page, browser }) => {
  const email = await signUp(page);
  await ask(page, 'share this');
  await expect(reply(page)).toContainText('Reply from');
  const id = page.url().split('/').pop()!;
  await page.evaluate((c) => fetch(`/api/conversations/${c}/share`, { method: 'POST' }), id);
  await page.goto('/app/settings/privacy');
  await page.getByRole('button', { name: /^Stop sharing/ }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Stop sharing' }).click();
  await expect(page.getByText('No chat is shared.')).toBeVisible();

  const phone = await browser.newContext({ userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1' });
  const other = await phone.newPage();
  await other.goto(process.env.BASE_URL + '/app/');
  expect(await other.evaluate(async (who) => (await fetch('/api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ email: who, password: 'password1' }) })).status, email)).toBe(200);
  await page.goto('/app/settings/account');
  await expect(page.getByText('This one')).toBeVisible();
  await page.getByRole('button', { name: /^Sign out .*iPhone/ }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Sign out' }).click();
  await expect(page.getByRole('button', { name: /^Sign out .*iPhone/ })).toHaveCount(0);
  expect(await other.evaluate(async () => (await fetch('/api/settings')).status)).toBe(401);
  await phone.close();

  await page.goto('/app/memory');
  await page.getByLabel('Paste a list').fill('- I work with Rust\n- I like short answers\n');
  await page.getByRole('button', { name: 'Import memory' }).click();
  await expect(page.getByText('2 entries were added.')).toBeVisible();
  await expect(page.getByText('I like short answers').first()).toBeVisible();
  await fits(page);
});

test('single keys work when they are on, and never while someone writes', async ({ page }) => {
  await signUp(page);
  test.skip(narrow(page), 'for a keyboard');
  await page.goto('/app/settings/keyboard');
  await page.getByRole('heading', { name: 'Keyboard & shortcuts' }).click();
  await page.keyboard.press('n');
  await expect(page).toHaveURL(/settings\/keyboard/);
  const kept = saved(page, '"single_keys":true');
  await page.getByRole('switch', { name: 'Single keys' }).check();
  await kept;
  await page.getByRole('heading', { name: 'Keyboard & shortcuts' }).click();
  await page.keyboard.press('n');
  await expect(page).toHaveURL(/\/app\/new/);
  await box(page).fill('');
  await box(page).pressSequentially('nms?');
  await expect(box(page)).toHaveValue('nms?');
  await box(page).blur();
  await page.keyboard.press('m');
  await expect(page.getByRole('menu', { name: 'Model' })).toBeVisible();
  await page.keyboard.press('Escape');

  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await section(page, 'Usage');
  await expect(page.getByRole('heading', { name: 'Usage' })).toBeVisible();
});
