// @ts-expect-error The app does not install the types of Node, and only this test needs it.
import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';

const THIN_WEBKIT = /::-webkit-scrollbar\s*\{\s*width:\s*8px;\s*height:\s*8px;?\s*\}/;
const WIDE_WEBKIT = /::-webkit-scrollbar\s*\{\s*(?:width|height):\s*(?:1[4-9]|[2-9]\d)px/;

test('scrollbars are thin everywhere: web app, PWA, desktop, standalone pages, and VS Code panel', () => {
  const css = readFileSync('src/styles.css', 'utf8');
  expect(css).toMatch(THIN_WEBKIT);
  expect(css).toMatch(/::-webkit-scrollbar-button\s*\{\s*display:\s*none;/);
  expect(css).toMatch(/::-webkit-scrollbar-track,\s*::-webkit-scrollbar-corner\s*\{\s*background:\s*transparent;?\s*\}/);
  expect(css).toMatch(/::-webkit-scrollbar-thumb:hover/);
  expect(css).toMatch(/::-webkit-scrollbar-thumb:active/);
  expect(css).toMatch(/--scroll-thumb:/);
  expect(css).toMatch(/scrollbar-width:\s*thin/);
  expect(css).not.toMatch(WIDE_WEBKIT);

  const page = readFileSync('../../apps/vscode/src/page.ts', 'utf8');
  expect(page).toMatch(THIN_WEBKIT);
  expect(page).toMatch(/::-webkit-scrollbar-button\{display:none;width:0;height:0\}/);
  expect(page).toMatch(/var\(--vscode-foreground,#888\)/);
  expect(page).toMatch(/::-webkit-scrollbar-thumb:active/);
  expect(page).toMatch(/scrollbar-width:thin/);
  expect(page).not.toMatch(WIDE_WEBKIT);

  for (const file of ['public/carousel/index.html', 'public/diagrams/edit.html']) {
    const html = readFileSync(file, 'utf8');
    expect(html, file).toMatch(THIN_WEBKIT);
    expect(html, file).toMatch(/scrollbar-width:\s*thin/);
    expect(html, file).not.toMatch(WIDE_WEBKIT);
  }
});
