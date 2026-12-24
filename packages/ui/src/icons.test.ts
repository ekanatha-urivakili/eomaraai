// @ts-expect-error The app does not install the types of Node, and only this test needs it.
import { existsSync, readFileSync } from 'node:fs';
import { expect, test } from 'vitest';

const read = (path: string): string => readFileSync(path, 'utf8');
const sizeOf = (path: string) => { const png = readFileSync(path); return `${png.readUInt32BE(16)}x${png.readUInt32BE(20)}`; };
const inPublic = (url: string) => 'public/' + url.replace(/^\/(app\/)?/, '');

test('every icon that the page, its style and its code name is there', () => {
  const named = [read('index.html'), read('src/styles.css')].flatMap((text) => text.match(/\/(?:app\/)?icons\/[\w.-]+/g) ?? []);
  expect(named.length).toBeGreaterThan(5);
  for (const url of [...named, '/app/icons/apple-touch-icon-dark.png']) expect(existsSync(inPublic(url)), url).toBe(true);
});

test('the pictures have the sizes that the page and the manifest promise', () => {
  const { icons } = JSON.parse(read('public/manifest.webmanifest')) as { icons: { src: string; sizes: string }[] };
  for (const icon of icons) expect(sizeOf(inPublic(icon.src)), icon.src).toBe(icon.sizes);
  for (const [, sizes = '', href = ''] of read('index.html').matchAll(/sizes="(\d+x\d+)" href="([^"]+)"/g)) expect(sizeOf(inPublic(href)), href).toBe(sizes);
});

test('VS Code finds the picture of the extension', () => {
  const { icon } = JSON.parse(read('../../apps/vscode/package.json')) as { icon: string };
  expect(sizeOf('../../apps/vscode/' + icon)).toBe('256x256');
});
