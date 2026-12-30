import { THEME_LIST } from './themes';
import type { Slide, ThemeId, ThemeSpec } from './types';

/** The names of removed themes, as they come from the settings of the account. */
export const removedThemes = (saved: unknown): string[] => (Array.isArray(saved) ? saved.filter((id): id is string => typeof id === 'string') : []);

/** The built-in themes of the list. One that is in use stays in it, and one is always there. */
export function shownThemes(removed: string[], current?: ThemeId): ThemeSpec[] {
  const left = THEME_LIST.filter((t) => t.id === current || !removed.includes(t.id));
  return left.length ? left : THEME_LIST.slice(0, 1);
}
/** What a new carousel begins with, and what follows after a theme was removed. */
export const firstTheme = (removed: string[]): ThemeId => shownThemes(removed)[0]!.id;

const words = (lines?: string[]) => (lines ?? []).map((l) => l.trim()).filter(Boolean);
/** The words of the slides as a text to post. */
export function postText(slides: Slide[]): string {
  return slides
    .map((s) => [
      s.title, s.layout === 'big_stat' ? s.stat : '',
      ...(s.layout === 'comparison_split' ? [s.leftTitle, ...words(s.leftLines).map((l) => '- ' + l), s.rightTitle, ...words(s.rightLines).map((l) => '- ' + l)] : words(s.lines)),
      s.quoteAuthor ? `— ${s.quoteAuthor}` : '', s.url,
    ].filter(Boolean).join('\n'))
    .filter(Boolean)
    .join('\n\n');
}
/** The short line that a draft keeps when the person wrote no text of their own. */
export const titlesOf = (slides: Slide[]) => slides.map((s) => s.title).filter(Boolean).join(' · ');

export const fileName = (title: string) => title.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-+|-+$/g, '').slice(0, 60).replace(/-+$/, '') || 'carousel';
