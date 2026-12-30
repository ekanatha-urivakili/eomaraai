import type { Conversation } from '../api/types';

export type State = 'all' | 'active' | 'pinned' | 'archived';
export type Span = 'any' | 'today' | 'week' | 'month' | 'older';
/** project: an id, 'none' for chats outside of projects, or empty for all. */
export interface Filters { words: string; state: State; project: string; span: Span }
export const NO_FILTERS: Filters = { words: '', state: 'all', project: '', span: 'any' };

/** Whole days between the day of a chat and today, in the time of this place. */
function daysAgo(iso: string, now: Date): number {
  const start = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  return Math.round((start(now) - start(new Date(iso))) / 86_400_000);
}
const inSpan = (days: number, span: Span) => span === 'any' || (span === 'today' ? days <= 0 : span === 'week' ? days < 7 : span === 'month' ? days < 30 : days >= 30);
const inState = (c: Conversation, state: State) => state === 'all' || (state === 'archived' ? c.archived : state === 'pinned' ? !!c.pinned_at : !c.archived);

/** The chats that match, newest first. A chat that is in both lists, because it was just archived, counts once. */
export function matching(chats: Conversation[], f: Filters, now = new Date()): Conversation[] {
  const words = f.words.toLowerCase().split(/\s+/).filter(Boolean);
  return [...new Map(chats.map((c) => [c.id, c])).values()]
    .filter((c) => inState(c, f.state)
      && (!f.project || (f.project === 'none' ? !c.project_id : c.project_id === f.project))
      && inSpan(daysAgo(c.updated_at, now), f.span)
      && words.every((w) => (c.title || 'New chat').toLowerCase().includes(w)))
    .sort((a, b) => Date.parse(b.updated_at) - Date.parse(a.updated_at));
}

export function dayName(iso: string, now = new Date()): string {
  const days = daysAgo(iso, now);
  if (days <= 0) return 'Today';
  if (days === 1) return 'Yesterday';
  const date = new Date(iso);
  return date.toLocaleDateString([], { weekday: 'long', day: 'numeric', month: 'long', ...(date.getFullYear() === now.getFullYear() ? {} : { year: 'numeric' }) });
}

/** Sorted chats under the day of their last change. */
export function byDay(chats: Conversation[], now = new Date()): { day: string; chats: Conversation[] }[] {
  const groups: { day: string; chats: Conversation[] }[] = [];
  for (const c of chats) {
    const day = dayName(c.updated_at, now);
    const last = groups.at(-1);
    if (last?.day === day) last.chats.push(c);
    else groups.push({ day, chats: [c] });
  }
  return groups;
}
