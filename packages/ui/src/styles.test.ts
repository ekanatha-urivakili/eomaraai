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

test('Agents, Space, More, Settings, and Pilot share the wider page width across web and desktop', () => {
  const css = readFileSync('src/styles.css', 'utf8');
  const match = css.match(/--page-wide:\s*(\d+)px;/);
  expect(match, '--page-wide custom property should be defined').not.toBeNull();
  const width = Number(match![1]);
  expect(width).toBeGreaterThan(820);

  expect(css).toMatch(/\.page-wide\s*>\s*\*\s*\{\s*max-width:\s*var\(--page-wide\);?\s*\}/);
  expect(css).toMatch(/\.page-wide\s*>\s*\.back-link\s*\{\s*margin-left:\s*max\(-10px,\s*calc\(50%\s*-\s*var\(--page-wide\)\s*\/\s*2\s*-\s*10px\)\);?\s*\}/);
  expect(css).toMatch(/\.page-wide\s*>\s*\.segments\.who\s*\{\s*max-width:\s*100%;\s*margin-left:\s*max\(0px,\s*calc\(50%\s*-\s*var\(--page-wide\)\s*\/\s*2\)\);?\s*\}/);
  expect(css).toMatch(/#main\s*>\s*\.page\.settings\s*\{[^}]*grid-template-columns:\s*220px\s+minmax\(0,\s*var\(--page-wide\)\);[^}]*justify-content:\s*center;/);
  expect(css).toMatch(/\.page\.settings\s+\.settings-body\s*\{\s*max-width:\s*var\(--page-wide\);/);

  for (const file of ['src/features/More.tsx', 'src/features/Agents.tsx', 'src/features/Space.tsx', 'src/features/parts.tsx']) {
    const src = readFileSync(file, 'utf8');
    expect(src, `${file} should use page-wide`).toContain('page page-wide');
  }

  const desktop = readFileSync('../../apps/desktop/src-tauri/src/main.rs', 'utf8');
  expect(desktop).toContain('.inner_size(1280.0, 820.0)');
});

test('radio buttons, segmented radio groups, and toggles use normal compact sizes', () => {
  const css = readFileSync('src/styles.css', 'utf8');
  expect(css).toMatch(/\.choices input\s*\{\s*width:\s*16px;\s*height:\s*16px;/);
  expect(css).toMatch(/\.kinds input\s*\{\s*width:\s*16px;\s*height:\s*16px;/);
  expect(css).toMatch(/\.segments\s*\{\s*display:\s*flex;\s*width:\s*fit-content;/);
  expect(css).toMatch(/\.segments span\s*\{[^}]*min-height:\s*32px;/);
  expect(css).toMatch(/\.toggle\s*\{[^}]*width:\s*40px;\s*height:\s*24px;/);
});
