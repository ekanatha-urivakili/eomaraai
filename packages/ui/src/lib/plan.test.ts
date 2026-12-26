import { expect, it } from 'vitest';
import { doneOf, LIMITS, tokensOf } from './plan';

it('counts a plan without the steps that were dropped', () => {
  expect(doneOf([{ text: 'a', state: 'done' }, { text: 'b', state: 'doing' }, { text: 'c', state: 'dropped' }])).toBe('1 of 2 done');
  expect(doneOf([{ text: 'a', state: 'dropped' }])).toBe('0 of 0 done');
});
it('says what a task used, with its limit', () => {
  expect(tokensOf({})).toBe('');
  expect(tokensOf({ input_tokens: 1200, output_tokens: 34 })).toBe('1,234 tokens');
  expect(tokensOf({ input_tokens: 1200, output_tokens: 34, token_limit: 20000 })).toBe('1,234 of 20,000 tokens');
});
it('offers only limits that the engine takes', () => {
  for (const [n] of LIMITS.slice(1)) expect(Number(n)).toBeGreaterThanOrEqual(5000);
});
