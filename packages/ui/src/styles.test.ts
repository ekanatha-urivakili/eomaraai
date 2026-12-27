// @ts-expect-error The app does not install the types of Node, and only this test needs it.
import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';

test('scrollbars are thin: an 8px slim thumb in the web app, and the same in the VS Code panel', () => {
  const css = readFileSync('src/styles.css', 'utf8');
  expect(css).toMatch(/::-webkit-scrollbar\s*\{\s*width:\s*8px;\s*height:\s*8px;?\s*\}/);
  expect(css).toMatch(/scrollbar-width:\s*thin/);
  expect(css).not.toMatch(/::-webkit-scrollbar\s*\{\s*width:\s*1[4-9]px|::-webkit-scrollbar\s*\{\s*width:\s*[2-9]\d px/);
  const page = readFileSync('../../apps/vscode/src/page.ts', 'utf8');
  expect(page).toMatch(/::-webkit-scrollbar\{width:8px;height:8px\}/);
});
