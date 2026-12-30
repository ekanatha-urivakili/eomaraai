import { expect, test } from 'vitest';
import type { Conversation } from '../api/types';
import { byDay, matching, NO_FILTERS } from './history';

const now = new Date(2026, 11, 30, 15);
const at = (days: number, hour = 12) => new Date(2026, 11, 30 - days, hour).toISOString();
const chat = (id: string, days: number, more: Partial<Conversation> = {}): Conversation =>
  ({ id, title: id, archived: false, created_at: at(days), updated_at: at(days), pinned_at: null, generating: false, ...more });
const chats = [
  chat('Old plan', 45), chat('Tea notes', 1, { project_id: 'p1' }), chat('Rust review', 0, { pinned_at: at(0) }),
  chat('Tea archive', 6, { archived: true }), chat('Shop plan', 0, { updated_at: at(0, 9) }),
];
const ids = (f: Partial<typeof NO_FILTERS>) => matching(chats, { ...NO_FILTERS, ...f }, now).map((c) => c.id);

test('all chats are listed, newest first and each once', () => {
  expect(ids({})).toEqual(['Rust review', 'Shop plan', 'Tea notes', 'Tea archive', 'Old plan']);
  expect(matching([...chats, chats[0]!], NO_FILTERS, now)).toHaveLength(5);
});

test('filters work alone and together', () => {
  expect(ids({ state: 'archived' })).toEqual(['Tea archive']);
  expect(ids({ state: 'pinned' })).toEqual(['Rust review']);
  expect(ids({ state: 'active' })).not.toContain('Tea archive');
  expect(ids({ project: 'p1' })).toEqual(['Tea notes']);
  expect(ids({ project: 'none' })).not.toContain('Tea notes');
  expect(ids({ span: 'today' })).toEqual(['Rust review', 'Shop plan']);
  expect(ids({ span: 'week' })).toHaveLength(4);
  expect(ids({ span: 'older' })).toEqual(['Old plan']);
  expect(ids({ words: ' PLAN  shop' })).toEqual(['Shop plan']);
  expect(ids({ words: 'tea', state: 'active' })).toEqual(['Tea notes']);
});

test('chats stand under their day, and an earlier year is named', () => {
  const groups = byDay(matching([...chats, chat('Last year', 400)], NO_FILTERS, now), now);
  expect(groups.map((g) => g.chats.length)).toEqual([2, 1, 1, 1, 1]);
  expect(groups.slice(0, 2).map((g) => g.day)).toEqual(['Today', 'Yesterday']);
  expect(groups[2]!.day).not.toContain('2026');
  expect(groups.at(-1)!.day).toContain('2025');
});
