import { describe, expect, test, vi } from 'vitest';
import type { Team } from './team';

// The state of the app reads the address and the storage of a browser when it is loaded.
vi.stubGlobal('window', { addEventListener: () => undefined });
vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => undefined }));
vi.stubGlobal('document', { addEventListener: () => undefined, documentElement: { dataset: {}, style: {}, classList: { toggle: () => undefined } }, querySelector: () => null, hidden: false });
vi.stubGlobal('location', { pathname: '/app/' });
vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => undefined, removeItem: () => undefined });
const { placeOf } = await import('./alerts');
const { routeOf } = await import('./app');
const { pause, plural, solutions, STATES, tokens, wayOut } = await import('./team');

const card = (state: string, why_code: string | null = null) => ({ state, why_code, column: 'needs', files: [], digest: 'd' }) as unknown as Parameters<typeof solutions>[0];
const team = (state: string) => ({ state, reviews: [], cards: [] }) as unknown as Team;

describe('teams', () => {
  test('each problem of a task has a button, and one that leaves it out', () => {
    for (const why of ['tests', 'points', 'unclear', 'tests_ask', null]) expect(solutions(card('review', why)).map(([id]) => id)).toContain('drop');
    for (const why of ['conflict', 'needs', 'steps', 'loop', 'something new', null]) {
      const l = solutions(card('stuck', why));
      expect(l.length).toBeGreaterThan(1);
      expect(l.map(([id]) => id)).toContain('drop');
    }
    expect(solutions(card('review'))[0]).toEqual(['accept', 'It is good']);
    // Nothing that failed a check is called good.
    expect(solutions(card('review', 'tests'))[0]).toEqual(['accept', 'Take it as it is']);
    expect(solutions(card('working'))).toEqual([]);
  });
  test('a paused team says how it goes on', () => {
    for (const code of ['provider_key', 'ollama_down', 'model_missing', 'model_off', 'expired', 'read_only', 'cloud_locked', 'tokens', 'tests_before']) expect(wayOut(code)?.text).toBeTruthy();
    expect(wayOut('something new')).toBeNull();
    expect(wayOut(null)).toBeNull();
  });
  test('the page asks often only while something happens and someone looks', () => {
    expect(pause(team('running'), false)).toBeLessThan(2000);
    expect(pause(team('finished'), false)).toBeGreaterThan(pause(team('running'), false));
    expect(pause(team('running'), true)).toBeGreaterThan(pause(team('finished'), false));
  });
  test('addresses of a team, of a task and of the page that starts one', () => {
    const id = '01a2af84-43d6-7036-98b0-c360a34aec30';
    expect(routeOf('/app/agents')).toEqual({ tab: 'code', page: 'agents' });
    expect(routeOf('/app/agents/team')).toMatchObject({ tab: 'code', page: 'agents', team: '' });
    expect(routeOf(`/app/agents/team/${id}`)).toMatchObject({ team: id, card: 0 });
    expect(routeOf(`/app/agents/team/${id}/3`)).toMatchObject({ team: id, card: 3 });
    expect(routeOf('/app/agents/team/../x')).toMatchObject({ team: '' });
  });
  test('a notification opens its team', () => {
    expect(placeOf({ resource_type: 'team', resource_id: 'abc' })).toBe('/app/agents/team/abc');
    expect(placeOf({ resource_type: 'run' })).not.toContain('team');
    expect(placeOf({})).toBe('/app/dot');
  });
  test('words and numbers', () => {
    expect(plural(1, 'task')).toBe('1 task');
    expect(plural(2, 'task is', 'tasks are')).toBe('2 tasks are');
    expect([tokens(950), tokens(42_400), tokens(1_250_000)]).toEqual(['950', '42,000', expect.stringMatching(/^1\.[23] million$/)]);
    expect(Object.values(STATES).every(Boolean)).toBe(true);
  });
});
