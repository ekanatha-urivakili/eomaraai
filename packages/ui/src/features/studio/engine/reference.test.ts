import { expect, test } from 'vitest';
import { contrastRatio } from './contrast';
import { autoPaginateText } from './paginator';
import { contentOf, formatFor, themeOf, toReference } from './reference';
import type { Look } from './types';

const look = (more: Partial<Look> = {}): Look => ({
  width: 595, height: 842, unit: 'pt', pages: 11, paper: 'lined', frame: 'double', binding: 'spiral', details: [],
  colors: [
    { hex: '#f4f0ec', role: 'background', share: 80 }, { hex: '#1a1a8c', role: 'text', share: 9 },
    { hex: '#fae65a', role: 'highlight', share: 2 }, { hex: '#e11d48', role: 'accent', share: 1 },
  ],
  fonts: [
    { role: 'heading', name: 'Caveat Brush', kind: 'handwritten', size: 60, color: '#1a1a8c', bold: true, estimated: true },
    { role: 'text', name: 'Kalam', kind: 'handwritten', size: 14, color: '#1a1a8c', bold: false, estimated: true },
  ],
  ...more,
});

test('the style of a file becomes a theme', () => {
  const reference = toReference('notes.pdf', look());
  const theme = themeOf('reference', { reference });
  expect(theme).toMatchObject({ name: 'notes.pdf', bg: '#f4f0ec', ink: '#1a1a8c', accent: '#e11d48', motif: 'reference', dark: false });
  expect(theme.headingFont).toContain('"Caveat Brush", "Chalkboard SE"');
  expect(reference).toMatchObject({ paper: 'lined', frame: 'double', spiral: true, highlight: '#fae65a', titleSize: 109 });
  expect(reference.titleInk).toBeUndefined();
  const blue = look();
  blue.colors.unshift({ hex: '#9c9bd3', role: 'accent', share: 2 });
  expect(toReference('a', blue).accent).toBe('#e11d48'); blue.fonts[0]!.color = '#0c0b8b';
  expect(toReference('a', blue)).toMatchObject({ ink: '#1a1a8c', titleInk: '#0c0b8b' });
  expect(contrastRatio(theme.bg, theme.muted)).toBeGreaterThanOrEqual(4.5);
});
test('a file without a usable style still gives readable slides', () => {
  const r = toReference('a', look({ colors: [{ hex: '#101010', role: 'background', share: 9 }, { hex: '#222222', role: 'text', share: 1 }], fonts: [], paper: 'photo', frame: 'odd', binding: '' }));
  expect(contrastRatio(r.bg, r.ink)).toBeGreaterThanOrEqual(4.5);
  expect(r).toMatchObject({ paper: 'plain', frame: 'none', spiral: false, accent: r.ink });
  expect(themeOf('reference', {}).id).toBe('editorial');
  expect(themeOf('reference', { reference: { ...r, bg: 'red;x' } }).id).toBe('editorial');
  expect(toReference('a', look({ fonts: [{ role: 'heading', name: 'A"; } b', kind: 'sans', size: 0, color: '', bold: false, estimated: false }] })).headingFont).toMatch(/^"A {2}b", ui-sans/);
});
test('the format follows the shape of the page', () => {
  expect(formatFor(look())).toBe('portrait');
  expect(formatFor(look({ width: 960, height: 540 }))).toBe('landscape');
  expect(formatFor(look({ width: 500, height: 500 }))).toBe('square');
  expect(formatFor(look({ width: 1080, height: 1920 }))).toBe('story');
  expect(formatFor(look({ width: 0, height: 0 }))).toBeNull();
});
test('each page of a file becomes a slide', () => {
  const text = contentOf('[page 1]\n# Agentic AI\n\n## From **LLMs** to agents\n\n[page 2]\n[This page is a picture. Its text has not been read.]\n\n[page 3]\n# Memory\n\n| Kind | Use |\n| --- | --- |\n| Short | Chat |\n---\nEnd');
  expect(text).toBe('# Agentic AI\n\nFrom LLMs to agents\n\n---\n\n# Memory\n\n- Kind · Use\n\n- Short · Chat\n\nEnd');
  expect(autoPaginateText(text, 'portrait', 'balanced').map((s) => s.title)).toEqual(['Agentic AI', 'Memory']);
});
test('the head of each page does not become the title of each slide', () => {
  const page = (n: number, title: string) => `[page ${n}]\n# IG: @someone\nPage ${n} of 4 Notes\n\n## ${title}\nText ${title}`;
  const text = contentOf([page(1, 'One'), page(2, 'Two'), page(3, 'Three'), page(4, 'Four')].join('\n\n'));
  expect(text).toBe('# One\nText One\n\n---\n\n# Two\nText Two\n\n---\n\n# Three\nText Three\n\n---\n\n# Four\nText Four');
  // Two pages with the same line can be meant that way.
  expect(contentOf('[page 1]\n# A\nBuy now\n[page 2]\n# B\nBuy now')).toContain('Buy now\n\n---');
});
