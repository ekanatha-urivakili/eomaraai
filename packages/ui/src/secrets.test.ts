// @ts-expect-error The app does not install the types of Node, and only this test needs it.
import { readdirSync, readFileSync } from 'node:fs';
import { expect, test } from 'vitest';

test('every field for a password or a key can show what was typed', () => {
  const files = (readdirSync('src', { recursive: true }) as string[]).filter((f) => f.endsWith('.tsx') && !f.endsWith('SecretField.tsx'));
  expect(files.length).toBeGreaterThan(20);
  for (const f of files) expect(readFileSync('src/' + f, 'utf8'), `${f}: use SecretField`).not.toMatch(/type(=|: )["']password["']/);
});
