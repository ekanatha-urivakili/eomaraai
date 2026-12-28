import { expect, test, type Page } from '@playwright/test';

// What both files with tests share.

export const narrow = (page: Page) => (page.viewportSize()?.width ?? 0) <= 860;
export const box = (page: Page) => page.getByRole('combobox', { name: 'Message' });
export const reply = (page: Page) => page.getByRole('article', { name: 'Eomara AI', exact: true });

export async function signUp(page: Page) {
  const email = `t${Date.now()}${Math.random().toString(36).slice(2, 7)}@example.com`;
  await page.goto('/app/');
  await page.getByRole('button', { name: 'Create an account' }).click();
  await page.getByLabel('Email').fill(email);
  await page.getByLabel('Password', { exact: true }).fill('password1');
  await page.getByLabel('Repeat the password').fill('password1');
  await page.getByRole('button', { name: 'Create account' }).click();
  await atHome(page);
  return email;
}
export async function ask(page: Page, text: string) {
  await box(page).fill(text);
  await page.getByRole('button', { name: 'Send' }).click();
}

/** The app with an account: its tabs are there. */
export const tabs = (page: Page) => page.getByRole('navigation', { name: 'Main' }).filter({ visible: true });
export const atHome = (page: Page) => expect(tabs(page)).toBeVisible();
/** The list of chats and projects: beside the page, or on a phone in the menu that slides in. */
export async function menu(page: Page) {
  const list = page.locator('.drawer-inner').filter({ visible: true });
  if (narrow(page) && !(await list.count())) {
    const button = page.getByRole('button', { name: 'Open menu' }).filter({ visible: true });
    if (!(await button.count())) await tabs(page).getByRole('link', { name: 'Chat', exact: true }).click(); // the pages of the tools have no menu
    await button.click();
  }
  await expect(list).toBeVisible();
  return list;
}
/** Goes to a tab, to All tools, or to a tool that is listed there. */
export async function tab(page: Page, name: string) {
  if (['Chat', 'Projects', 'Code', 'Artifacts'].includes(name)) { await tabs(page).getByRole('link', { name, exact: true }).click(); return; }
  await (await menu(page)).getByRole('link', { name: 'All tools' }).click();
  await expect(page.getByRole('heading', { name: 'All tools', level: 1 })).toBeVisible();
  if (name !== 'All tools') await page.getByRole('main').getByRole('button', { name: new RegExp('^' + name) }).first().click();
}
export async function newChat(page: Page) {
  await (await menu(page)).getByRole('button', { name: 'New chat' }).click();
  await expect(box(page)).toBeVisible();
}
/** Shows the model, the documents and the web below the message box. */
export async function tools(page: Page) {
  const model = page.getByRole('button', { name: /^Model / });
  if (await model.isVisible()) return;
  await page.getByRole('button', { name: 'Add attachments or tools' }).click();
  await page.getByRole('menuitemcheckbox', { name: 'Model and tools' }).click();
  await expect(model).toBeVisible();
}
/** Nothing is being written: Stop is gone, and the box takes the next message. */
export const idle = (page: Page) => expect(page.locator('.composer').getByRole('button', { name: /^(Send|Voice input)$/ })).toBeVisible();

/** Opens a part of the settings, from the list on a phone and from the side elsewhere. */
export async function section(page: Page, name: string) {
  const list = page.getByRole('navigation', { name: 'Settings' });
  if (narrow(page) && !(await list.isVisible())) await page.getByRole('button', { name: 'Settings', exact: true }).filter({ visible: true }).first().click();
  await list.getByRole('link').filter({ has: page.getByText(name, { exact: true }) }).click();
  await expect(page.getByRole('heading', { name, level: 2, exact: true })).toBeVisible();
}

// A blocked script or style, or an error in the code, fails any test. Each file calls this once.
export function watch(): string[] {
  const problems: string[] = [];
  test.beforeEach(async ({ page, context }) => {
    problems.length = 0;
    // Every test is another visitor, or the limit of 10 new accounts a minute would stop them.
    await context.setExtraHTTPHeaders({ 'X-Test-IP': '10.' + Array.from({ length: 3 }, () => Math.floor(Math.random() * 256)).join('.') });
    page.on('pageerror', (err) => problems.push(err.message));
    page.on('console', (msg) => { if (msg.type() === 'error' && !/Failed to load resource|ERR_|Fetch API cannot load|access control checks/i.test(msg.text())) problems.push(msg.text()); });
  });
  test.afterEach(() => expect(problems).toEqual([]));
  return problems;
}

/** A reader such as Touch ID, that always knows the person. */
export async function finger(page: Page) {
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('WebAuthn.enable');
  await cdp.send('WebAuthn.addVirtualAuthenticator', { options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true } });
}
