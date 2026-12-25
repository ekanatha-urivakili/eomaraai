import { describe, expect, it } from 'vitest';
import type { UpdateState } from '../api/types';
import { announces, doing } from './updates';

const u = (more: Partial<UpdateState>): UpdateState => ({ current: '1.0.0', latest: '1.1.0', newer: true, page: 'https://example.test', install: 'yes', size: 30e6, auto: true, possible: true, checked_at: null, error: '', step: 'idle', percent: 0, ...more });

describe('updates', () => {
  it('“Later” hides one version, and not the next one, a running update or a problem', () => {
    expect(announces(u({}), '')).toBe(true);
    expect(announces(u({}), '1.1.0')).toBe(false);
    expect(announces(u({ latest: '1.2.0' }), '1.1.0')).toBe(true);
    expect(announces(u({ step: 'loading' }), '1.1.0')).toBe(true);
    expect(announces(u({ error: 'The disk is full.' }), '1.1.0')).toBe(true);
    expect(announces(u({ newer: false, latest: '1.0.0' }), '')).toBe(false);
    expect(announces(null, '')).toBe(false);
  });
  it('says what goes on', () => {
    expect(doing(u({ step: 'loading', percent: 40 }))).toContain('40%');
    expect(doing(u({ step: 'waiting' }))).toContain('waits');
    expect(doing(u({}))).toBe('');
  });
});
