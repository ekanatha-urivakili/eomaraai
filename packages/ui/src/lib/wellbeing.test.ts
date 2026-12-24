import { expect, it } from 'vitest';
import { CALM, counter, isQuiet } from './wellbeing';

const at = (text: string) => new Date(text); // the time of this computer
const night = { ...CALM, quiet: true, days: [5], from: '22:00', to: '07:00' }; // Friday

it('keeps a night with the day on which it begins', () => {
  expect(isQuiet(night, at('2026-12-25T23:00:00'))).toBe(true); // a Friday
  expect(isQuiet(night, at('2026-12-26T06:59:00'))).toBe(true);
  expect(isQuiet(night, at('2026-12-26T07:00:00'))).toBe(false);
  expect(isQuiet(night, at('2026-12-26T23:00:00'))).toBe(false);
  expect(isQuiet(night, at('2026-12-25T06:00:00'))).toBe(false);
  expect(isQuiet({ ...night, days: [7] }, at('2026-12-28T01:00:00'))).toBe(true); // Monday, of the night from Sunday
  expect(isQuiet({ ...night, quiet: false }, at('2026-12-25T23:00:00'))).toBe(false);
});

it('knows hours within one day, and a whole day', () => {
  const lunch = { ...night, from: '12:00', to: '13:00' };
  expect(isQuiet(lunch, at('2026-12-25T12:30:00'))).toBe(true);
  expect(isQuiet(lunch, at('2026-12-25T13:00:00'))).toBe(false);
  expect(isQuiet({ ...night, from: '00:00', to: '00:00' }, at('2026-12-25T15:00:00'))).toBe(true);
});

it('counts the time at work, and a real pause starts it again', () => {
  const c = counter();
  for (let i = 0; i < 60; i++) c.tick(true, 30);
  expect(c.tick(true, 30)).toBe(30.5);
  c.tick(false, 120);
  expect(c.tick(true, 30)).toBe(31);
  c.tick(false, 300);
  expect(c.tick(true, 30)).toBe(0.5);
  c.again(30, 10);
  expect(c.tick(true, 60)).toBe(21);
});
