import { contrastRatio, isDarkColor, readableInk } from './contrast';
import { THEMES } from './themes';
import type { BrandKitConfig, FormatId, Look, Reference, ThemeId, ThemeSpec } from './types';

const HEX = /^#[\da-f]{6}$/i;
const PAPERS = ['plain', 'lined', 'grid', 'dots'] as const;
const FALLBACK: Record<string, string> = {
  handwritten: '"Chalkboard SE", "Marker Felt", "Segoe Print", "Comic Sans MS", cursive',
  serif: 'Georgia, "Times New Roman", serif',
  slab: 'Rockwell, "Roboto Slab", Georgia, serif',
  mono: 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace',
  sans: 'ui-sans-serif, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif',
};

/** The font of the file first, and one of the same kind when this computer does not have it. */
function stack(name: string, kind: string): string {
  const safe = name.replace(/[^\p{L}\p{N} _-]/gu, '').trim().slice(0, 60);
  const rest = FALLBACK[kind] ?? FALLBACK.sans!;
  return safe ? `"${safe}", ${rest}` : rest;
}
function mix(a: string, b: string, part: number): string {
  const at = (hex: string, i: number) => parseInt(hex.slice(1 + i * 2, 3 + i * 2), 16);
  return '#' + [0, 1, 2].map((i) => Math.round(at(a, i) * (1 - part) + at(b, i) * part).toString(16).padStart(2, '0')).join('');
}

/** What the look of a file means for a slide. */
export function toReference(file: string, look: Look): Reference {
  const color = (role: string) => look.colors.find((c) => c.role === role && HEX.test(c.hex))?.hex;
  const bg = color('background') ?? '#ffffff';
  const ink = readableInk(bg, color('text') ?? (isDarkColor(bg) ? '#f8fafc' : '#111827'));
  const font = (role: string) => look.fonts.find((f) => f.role === role) ?? look.fonts[0];
  const heading = font('heading');
  const body = font('text');
  // A slide is 1080 wide, whatever the width of the page was.
  const size = heading && heading.size > 0 && look.width > 0 ? Math.round((heading.size / look.width) * 1080) : 0;
  // The strongest accent that is easy to read. One that nobody could read becomes the colour of the text.
  const accents = look.colors.filter((c) => c.role === 'accent' && HEX.test(c.hex));
  const accent = [4.5, 3].map((least) => accents.find((c) => contrastRatio(bg, c.hex) >= least)?.hex).find(Boolean) ?? ink;
  return {
    name: file.slice(0, 60),
    bg,
    ink,
    accent,
    surface: color('surface') ?? mix(bg, isDarkColor(bg) ? '#ffffff' : '#000000', 0.04),
    highlight: color('highlight'),
    titleInk: heading && HEX.test(heading.color) && heading.color !== ink ? readableInk(bg, heading.color) : undefined,
    headingFont: stack(heading?.name ?? '', heading?.kind ?? 'sans'),
    bodyFont: stack(body?.name ?? '', body?.kind ?? 'sans'),
    titleSize: size ? Math.min(132, Math.max(64, size)) : undefined,
    paper: PAPERS.find((p) => p === look.paper) ?? 'plain',
    frame: look.frame === 'single' || look.frame === 'double' ? look.frame : 'none',
    spiral: look.binding === 'spiral',
  };
}

/** Builds a ThemeSpec directly from a Reference config (used by saved templates). */
export function themeFromReference(r: Reference, tagline = 'Saved template'): ThemeSpec {
  return {
    id: 'reference',
    name: r.name,
    tagline,
    bg: r.bg,
    surface: r.surface,
    ink: r.ink,
    muted: readableInk(r.bg, mix(r.ink, r.bg, 0.25)),
    accent: r.accent,
    border: mix(r.bg, r.ink, 0.18),
    headingFont: r.headingFont,
    bodyFont: r.bodyFont,
    monoFont: FALLBACK.mono!,
    motif: 'reference',
    dark: isDarkColor(r.bg),
    reference: r,
  };
}

/** The theme to draw with. A template that is damaged or missing gives the first theme instead. */
export function themeOf(id: ThemeId, brand?: BrandKitConfig): ThemeSpec {
  if (id !== 'reference') return THEMES[id] ?? THEMES.editorial;
  const r = brand?.reference;
  if (!r || ![r.bg, r.ink, r.accent, r.surface].every((c) => HEX.test(c))) return THEMES.editorial;
  return themeFromReference(r, 'Style of your file');
}

/** The format whose shape is closest to the page. */
export function formatFor(look: Look): FormatId | null {
  if (!(look.width > 0 && look.height > 0)) return null;
  const ratio = look.width / look.height;
  if (ratio > 1.25) return 'landscape';
  if (ratio > 0.9) return 'square';
  return ratio > 0.62 ? 'portrait' : 'story';
}

/** The text of a file as the big textbox takes it: one slide for each page, without the signs of Markdown that a slide cannot show. */
export function contentOf(text: string): string {
  const parts = text.split(/^\[(?:page|slide|picture) \d+\]$/m);
  // The head and foot of each page: short lines that come back on most pages, apart from their numbers.
  const same = (line: string) => line.replace(/[#*_>|\d]/g, '').replace(/\s+/g, ' ').trim().toLowerCase();
  const seen = new Map<string, number>();
  for (const part of parts) for (const line of new Set(part.split('\n').map(same))) seen.set(line, (seen.get(line) ?? 0) + 1);
  const headOrFoot = (line: string) => line.length < 100 && !!line.trim()
    && (/^[^\p{L}\d]*page \d+ ?(?:of|\/) ?\d+/iu.test(line) || (parts.length > 3 && !!same(line) && seen.get(same(line))! >= parts.length * 0.4));
  const pages = parts
    .map((part) => part.split('\n').filter((line) => !headOrFoot(line)).join('\n'))
    .map((page) => {
      let titled = false;
      return page
        .replace(/^\[(?:This page|There is no text)[^\]\n]*\]$/gm, '')
        .replace(/^[ \t]*\|?(?:[ \t]*:?-{3,}:?[ \t]*\|)+[ \t]*(?::?-{3,}:?)?[ \t]*$/gm, '') // the line below the head of a table
        .replace(/^[ \t]*\|(.*)\|[ \t]*$/gm, (_, row: string) => '- ' + row.split('|').map((c) => c.trim()).filter(Boolean).join(' · '))
        .replace(/(\*\*|__)(.+?)\1/g, '$2')
        .replace(/^[ \t]*(?:-{3,}|\*{3,})[ \t]*$/gm, '')
        .replace(/^#{1,6}[ \t]+(.*)$/gm, (_, title: string) => { const first = !titled; titled = true; return first ? `# ${title}` : title; })
        .replace(/\n{3,}/g, '\n\n')
        .trim();
    })
    .filter(Boolean);
  return pages.join('\n\n---\n\n');
}
