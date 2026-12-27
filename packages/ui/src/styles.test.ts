// @ts-expect-error The app does not install the types of Node, and only this test needs it.
import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';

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
