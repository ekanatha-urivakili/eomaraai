import { expect, it } from 'vitest';
import type { AgentRun } from '../api/types';
import { timeLeft, workingOn } from './access';

it('says how long a permission lasts, and when it is over', () => {
  const now = Date.parse('2026-01-01T00:00:00Z');
  const after = (minutes: number) => timeLeft(new Date(now + minutes * 60_000).toISOString(), now);
  expect(timeLeft(null, now)).toBe('');
  expect(after(-1)).toBe('Ended');
  expect(after(0)).toBe('Ended');
  expect(after(0.5)).toBe('1 min left');
  expect(after(59)).toBe('59 min left');
  expect(after(60)).toBe('1 h left');
  expect(after(7 * 60 + 12)).toBe('7 h 12 min left');
  expect(after(24 * 60 + 5)).toBe('24 h left');
  expect(after(7 * 24 * 60)).toBe('7 days left');
  expect(timeLeft('nonsense', now)).toBe('Ended');
});

it('says what an agent does at every state', () => {
  const step = { id: 's', seq: 1, tool: 'read_file', args: {}, action_digest: '', decision: 'allow', says: 'Reads src/a.rs' };
  const run = (state: AgentRun['state'], steps = [step]) => ({ state, steps }) as unknown as AgentRun;
  expect(workingOn(run('thinking', []))).toBe('Reads your goal and decides how to start');
  expect(workingOn(run('executing'))).toBe('Reads src/a.rs');
  expect(workingOn(run('thinking'))).toContain('Last: Reads src/a.rs');
  expect(workingOn(run('waiting'))).toContain('Waits for its turn');
  expect(workingOn(run('awaiting_approval'))).toBe('Waits for your answer: Reads src/a.rs');
  expect(workingOn({ ...run('awaiting_approval'), pending_approval: { question: 'Which?' } } as unknown as AgentRun)).toBe('Waits for your answer to its question');
});
