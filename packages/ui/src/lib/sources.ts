import type { Sources } from '../api/types';

/** How much of the documents the model got. `not_sent` counts passages, the others count characters. */
export function readOf(s: Sources): string {
  if (!s.sent) return '';
  const n = (x: number) => x.toLocaleString('en-US');
  const part = s.whole && s.whole > s.sent ? `The model read ${n(s.sent)} of the ${n(s.whole)} characters in these documents.` : '';
  const more = s.not_sent ? `${s.not_sent === 1 ? 'One more passage was found' : `${n(s.not_sent)} more passages were found`}, but there was no room for ${s.not_sent === 1 ? 'it' : 'them'}.` : '';
  return [part, more].filter(Boolean).join(' ');
}
