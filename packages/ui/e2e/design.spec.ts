import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { ask, box, narrow, reply, signUp, watch } from './kit';

// Diagrams that can be changed, architecture documents beside the chat, memory, and models that can be switched off.

watch();
const diagram = (page: Page) => page.getByRole('img', { name: 'Diagram' });
const drawn = async (page: Page) => expect.poll(() => diagram(page).first().evaluate((el: HTMLImageElement) => el.complete && el.naturalWidth)).toBeGreaterThan(100);

test('changes a diagram in the chat', async ({ page }) => {
  await signUp(page);
  await ask(page, 'sketch');
  await drawn(page);
  await page.getByRole('button', { name: 'Edit', exact: true }).last().click();
  const editor = page.getByRole('dialog', { name: 'Edit diagram' });
  const save = editor.getByRole('button', { name: 'Save' });
  await expect(save).toBeDisabled();
  await editor.getByRole('button', { name: 'Add storage' }).click();
  const stage = editor.frameLocator('iframe');
  await expect(stage.getByText('Storage', { exact: true })).toBeVisible();
  await editor.getByRole('button', { name: 'Rename' }).click();
  await expect(stage.locator('.mxCellEditor')).toBeFocused();
  await page.keyboard.press('ControlOrMeta+A');
  await page.keyboard.type('Ledger & more');
  await save.click();
  await expect(editor).toHaveCount(0);
  const text = async () => Buffer.from((await diagram(page).first().getAttribute('src'))!.split(',')[1]!, 'base64').toString();
  await expect.poll(text).toContain('Ledger &amp; more');
  await page.reload(); // it was saved, and not only shown
  await drawn(page);
  expect(await text()).toContain('Ledger &amp; more');
});

test('leaves a diagram as it was', async ({ page }) => {
  await signUp(page);
  await ask(page, 'sketch');
  await drawn(page);
  await page.getByRole('button', { name: 'Edit', exact: true }).last().click();
  const editor = page.getByRole('dialog', { name: 'Edit diagram' });
  await editor.getByRole('button', { name: 'Add box' }).click();
  await editor.getByRole('button', { name: 'Undo' }).click();
  await expect(editor.getByRole('button', { name: 'Save' })).toBeDisabled();
  await editor.getByRole('button', { name: 'Redo' }).click();
  await editor.getByRole('button', { name: 'Cancel' }).click();
  await page.getByRole('button', { name: 'Discard' }).click();
  await expect(editor).toHaveCount(0);
  await expect(diagram(page)).toHaveCount(1);
});

test('writes an architecture document, shows it at the side and saves it', async ({ page }) => {
  await signUp(page);
  await ask(page, 'Create the architecture for an e-commerce platform with HLD, LLD in sequence diagrams and phasewise implementation details');
  const card = reply(page).getByRole('group', { name: 'Document' });
  await expect(card.getByRole('button', { name: 'Save .md' })).toBeVisible();
  await expect(card).toContainText('Shop platform');
  await expect(card).toContainText('Small services around one order log.');
  if (narrow(page)) await card.getByRole('button', { name: 'Preview' }).click(); // it does not cover the chat by itself
  const panel = page.getByRole('complementary', { name: 'Preview of the document' });
  await expect(panel.getByRole('heading', { name: '3.1 Checkout' })).toBeAttached();
  await expect(panel.getByRole('img', { name: 'Diagram' })).toHaveCount(4); // the overview, the flow with its numbers, the data model, and the schedule
  await page.evaluate(() => { navigator.canShare = () => false; }); // a phone would open its share sheet
  const download = page.waitForEvent('download');
  await panel.getByRole('button', { name: 'Save .md' }).click();
  const md = await download;
  expect(md.suggestedFilename()).toBe('shop-platform.md');
  expect(readFileSync(await md.path(), 'utf8')).toMatch(/^# Shop platform[\s\S]+sequenceDiagram\n {2}autonumber[\s\S]+## \d\. Implementation phases[\s\S]+### Phase 2: Launch/);
  const second = page.waitForEvent('download');
  await panel.getByRole('button', { name: 'Save PDF' }).click();
  const pdf = await second;
  expect(pdf.suggestedFilename()).toBe('shop-platform.pdf');
  const bytes = readFileSync(await pdf.path());
  expect(bytes.subarray(0, 5).toString()).toBe('%PDF-');
  expect(bytes.toString('latin1').match(/\/DCTDecode/g)).toHaveLength(4); // the diagrams are pictures in it
  await panel.getByRole('radio', { name: 'Markdown' }).check();
  await expect(panel.locator('pre')).toContainText('# Shop platform');
  await panel.getByRole('button', { name: 'Close preview' }).click();
  await expect(panel).toHaveCount(0);
});

test('remembers what it is told, in another chat too, and forgets it', async ({ page }) => {
  await signUp(page);
  await ask(page, '/remember I work with Rust and Postgres');
  await expect(reply(page)).toHaveCount(1);
  await page.goto('/app/');
  await ask(page, 'what do you know about my work with Rust?');
  await expect(reply(page)).toContainText('I work with Rust and Postgres');
  await expect(page.getByText(/Used 1 saved memory/)).toBeVisible();
  await page.goto('/app/memory');
  await expect(page.getByText('I work with Rust and Postgres', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: /^Change: I work/ }).click();
  await page.getByRole('textbox', { name: 'Change this entry' }).fill('I work with Go');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByText('I work with Go')).toBeVisible();
  await page.getByRole('button', { name: /^Forget: I work/ }).click();
  await expect(page.getByText('Nothing yet.')).toBeVisible();
  await expect(box(page)).toHaveCount(0);
});
