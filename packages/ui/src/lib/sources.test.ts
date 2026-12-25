import { expect, it } from 'vitest';
import type { Sources } from '../api/types';
import { readOf } from './sources';

const s = (b: Partial<Sources>) => ({ id: 'k', name: 'Handbook', strict: true, state: 'found', passages: [], ...b }) as Sources;

it('counts passages as passages, and characters as characters', () => {
  expect(readOf(s({ sent: 1200, whole: 48000, not_sent: 2 }))).toBe('The model read 1,200 of the 48,000 characters in these documents. 2 more passages were found, but there was no room for them.');
  expect(readOf(s({ sent: 1200, whole: 48000, not_sent: 1 }))).toContain('One more passage was found, but there was no room for it.');
  expect(readOf(s({ sent: 1200, whole: 48000, not_sent: 0 }))).not.toContain('room');
  // A short document that was read as a whole needs no word about it.
  expect(readOf(s({ sent: 900, whole: 900, not_sent: 0 }))).toBe('');
  expect(readOf(s({}))).toBe('');
});
