import { expect, test } from '@playwright/test';
import { ask, atHome, box, idle, menu, narrow, reply, signUp, tab, tabs, tools, watch } from './kit';

watch();

// The four tabs, the menu, and what the redesign may not hide.

test('the menu keeps the keyboard, closes with Escape, and gives the focus back', async ({ page }) => {
  test.skip(!narrow(page), 'a wide window has the list beside the page');
  await signUp(page);
  const list = await menu(page);
  for (let i = 0; i < 25; i++) await page.keyboard.press('Tab');
  expect(await page.evaluate(() => document.activeElement === document.body || !!document.activeElement?.closest('dialog'))).toBe(true);
  await page.keyboard.press('Escape');
  await expect(list).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Open menu' })).toBeFocused();
  await page.keyboard.press('Control+k'); // the search is in the menu here
  await expect(page.getByRole('searchbox', { name: 'Search chats and projects' })).toBeFocused();
});

test('the shortcuts reach the search and the files', async ({ page }) => {
  test.skip(narrow(page), 'for a keyboard');
  await signUp(page);
  await page.keyboard.press('Control+k');
  await expect(page.getByRole('searchbox', { name: 'Search chats and projects' })).toBeFocused();
  const chooser = page.waitForEvent('filechooser');
  await page.keyboard.press('Control+u');
  expect((await chooser).isMultiple()).toBe(true);
});

test('chats and projects keep their options in the list', async ({ page }) => {
  await signUp(page);
  await ask(page, 'hello there');
  await expect(reply(page)).toContainText('Reply from');
  await idle(page);
  await (await menu(page)).getByRole('button', { name: 'Options for hello there' }).click();
  await page.getByRole('button', { name: 'Pin', exact: true }).click();
  await expect((await menu(page)).getByRole('button', { name: 'Pinned' })).toBeVisible();
  await (await menu(page)).getByRole('button', { name: 'Options for hello there' }).click();
  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete', exact: true }).click();
  await expect(page).toHaveURL('/app/'); // it was open
  await expect((await menu(page)).getByText('No chats yet.')).toBeVisible();
});

test('the + menu works with the keyboard', async ({ page }) => {
  await signUp(page);
  const plus = page.getByRole('button', { name: 'Add attachments or tools' });
  await plus.focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('menuitem', { name: 'Camera' })).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(page.getByRole('menuitem', { name: 'Photos' })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(plus).toBeFocused();
});

test.describe('with a cloud model', () => {
  test.use({ serviceWorkers: 'block' }); // so that the made-up reply reaches the page
  test('the chat says who gets the messages, and shows the model without being asked', async ({ page }) => {
    await page.route('**/api/models', async (route) => {
      const answer = await route.fetch(), all = await answer.json();
      const name = 'openai/example';
      await route.fulfill({ response: answer, json: { ...all, default: name, models: [name, ...all.models], installed: [{ ...all.installed[0], name, provider: 'OpenAI' }, ...all.installed] } });
    });
    await signUp(page);
    await expect(page.getByText('Your messages are sent to OpenAI for a reply.')).toBeVisible();
    await expect(page.getByRole('button', { name: /^Model example/ })).toBeVisible();
  });
});

test('artifacts: what replies and the studio made is found, and opens where it belongs', async ({ page }) => {
  await signUp(page);
  await ask(page, '/generate-image a red boat');
  await expect(reply(page).getByRole('img', { name: 'a red boat' })).toBeVisible();
  const chat = page.url();
  for (const title of ['Tea rituals', 'Garden notes']) {
    await page.goto('/app/create');
    await page.getByRole('radio', { name: 'Use my text' }).check();
    await page.getByLabel('Carousel content').fill(`# ${title}\n\nWater first.\n\n## Then\nWait a little.`);
    await page.getByRole('button', { name: 'Save draft' }).click();
    await expect(page.getByText('Carousel saved to your account')).toBeVisible();
  }

  await page.goto('/app/artifacts');
  const cards = page.locator('.artifact-card');
  await expect(cards).toHaveCount(3);
  await expect(cards.filter({ hasText: 'a red boat' })).toContainText('Made by AI');
  await expect.poll(() => cards.locator('img').evaluate((el: HTMLImageElement) => el.naturalWidth)).toBeGreaterThan(0);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);

  await page.getByRole('button', { name: 'Search artifacts' }).click();
  await page.getByRole('searchbox').filter({ visible: true }).last().fill('tea');
  await expect(cards).toHaveCount(1);
  await page.getByRole('button', { name: 'Search artifacts' }).click(); // closing the search shows everything again
  await expect(cards).toHaveCount(3);

  await cards.filter({ hasText: 'a red boat' }).click();
  await expect(page).toHaveURL(chat);
  await tab(page, 'Artifacts');
  await cards.filter({ hasText: 'Tea rituals' }).click(); // that deck, and not only the studio
  await expect(page).toHaveURL('/app/create');
  await expect(page.getByLabel('Slide title')).toHaveValue('Tea rituals');
});

test('code: the review is one step away, and a session starts with its goal filled in', async ({ page }) => {
  await signUp(page);
  await tab(page, 'Code');
  await expect(page.getByText('No coding sessions yet.')).toBeVisible();
  await page.getByRole('button', { name: 'Code options' }).click();
  await page.getByRole('button', { name: 'Code review' }).click();
  await expect(page).toHaveURL('/app/code-review');
  await expect(page.getByRole('heading', { name: 'Code review', level: 1 })).toBeVisible();
  await tab(page, 'Code');
  for (const button of await page.locator('.hub-composer button').all()) { // large enough for a finger, and round
    const [size, corner] = await button.evaluate((el) => [Math.min(el.offsetWidth, el.offsetHeight), getComputedStyle(el).borderRadius]);
    expect(size).toBeGreaterThanOrEqual(44);
    expect(corner).not.toBe('0px');
  }
  await page.getByRole('textbox', { name: 'Start a coding session' }).fill('Write a test');
  await page.getByRole('button', { name: 'Start coding session' }).click();
  await expect(page).toHaveURL('/app/agents');
  await expect(page.getByLabel('Goal')).toHaveValue('Write a test');
  await expect(tabs(page).getByRole('link', { name: 'Code', exact: true })).toHaveAttribute('aria-current', 'page');
});

test('the settings close to the chat that was open, and signing out asks first', async ({ page }) => {
  await signUp(page);
  await ask(page, 'hello there');
  await expect(reply(page)).toContainText('Reply from');
  const chat = page.url();
  await (await menu(page)).getByRole('button', { name: 'Settings', exact: true }).click();
  expect(await page.locator('.settings-profile-card').evaluate((card) => [...card.querySelectorAll('b, small')].every((el) => el.getBoundingClientRect().right <= card.getBoundingClientRect().right))).toBe(true); // a long address stays inside
  await page.getByRole('button', { name: 'About Eomara AI' }).click();
  const about = page.getByRole('menu', { name: 'About Eomara AI' });
  const { version } = await page.evaluate(() => fetch('/api/health').then((r) => r.json()));
  await expect(about.getByRole('heading')).toHaveText('Eomara AI ' + version);
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Sign out', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Cancel' }).click();
  await page.getByRole('button', { name: 'Close settings' }).click();
  await expect(page).toHaveURL(chat);
  await atHome(page);
});

test('every theme fits, and the large sizes reach the message box', async ({ page }) => {
  await signUp(page);
  await tools(page);
  const size = () => box(page).evaluate((el) => parseFloat(getComputedStyle(el).fontSize));
  const width = async () => (await page.locator('.composer').boundingBox())!.width;
  const before = await width();
  await page.evaluate(() => { document.documentElement.dataset.font = 'huge'; document.documentElement.dataset.width = 'full'; });
  expect(await size()).toBeGreaterThanOrEqual(20);
  if (!narrow(page)) expect(await width()).toBeGreaterThan(before);
  for (const theme of ['light', 'dark', 'midnight']) {
    await page.evaluate((t) => { document.documentElement.dataset.theme = t; }, theme);
    const [text, back] = await page.locator('.plus-menu .pop-btn .ic').evaluate((el) => [getComputedStyle(el).color, getComputedStyle(el.parentElement!).backgroundColor]);
    expect(text, theme).not.toBe(back);
  }
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});
