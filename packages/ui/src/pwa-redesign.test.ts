import { describe, expect, test, vi } from 'vitest';

vi.stubGlobal('location', { pathname: '/app/', hash: '' });
vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => {}, removeItem: () => {} });
vi.stubGlobal('window', { addEventListener: () => {}, setTimeout, clearTimeout });
vi.stubGlobal('document', { addEventListener: () => {}, hidden: false });
vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {} }));

describe('PWA redesign routing and greeting', () => {
  test('primary navigation exposes the four tabs in order', async () => {
    const { TABS, tabRoot } = await import('./state/app');
    expect(TABS).toEqual(['chats', 'projects', 'code', 'artifacts']);
    expect(tabRoot('chats')).toBe('/app/');
    expect(tabRoot('projects')).toBe('/app/projects');
    expect(tabRoot('code')).toBe('/app/code');
    expect(tabRoot('artifacts')).toBe('/app/artifacts');
  });

  test('routeOf maps primary tabs, projects, code, artifacts, and legacy pages', async () => {
    const { routeOf } = await import('./state/app');
    expect(routeOf('/app/')).toEqual({ tab: 'chats' });
    expect(routeOf('/app/new')).toEqual({ tab: 'chats', chat: 'new' });
    expect(routeOf('/app/temporary')).toEqual({ tab: 'chats', chat: 'temporary' });
    expect(routeOf('/app/projects')).toEqual({ tab: 'projects' });
    expect(routeOf('/app/p/proj-1')).toEqual({ tab: 'projects', project: 'proj-1' });
    expect(routeOf('/app/p/proj-1/new')).toEqual({ tab: 'chats', chat: 'new', project: 'proj-1' });
    expect(routeOf('/app/code')).toEqual({ tab: 'code' });
    expect(routeOf('/app/agents')).toEqual({ tab: 'code', page: 'agents' });
    expect(routeOf('/app/artifacts')).toEqual({ tab: 'artifacts' });
    expect(routeOf('/app/create')).toEqual({ tab: 'artifacts', page: 'create' });
    expect(routeOf('/app/settings/appearance')).toEqual({ tab: 'chats', page: 'settings', section: 'appearance' });
    expect(routeOf('/app/planned')).toEqual({ tab: 'chats', page: 'planned' });
    expect(routeOf('/app/plugins')).toEqual({ tab: 'chats', page: 'plugins' });
  });

  test('timeGreeting returns Morning, Afternoon, or Evening by local hour', async () => {
    const { timeGreeting } = await import('./features/ChatView');
    expect(timeGreeting(8)).toBe('Morning');
    expect(timeGreeting(14)).toBe('Afternoon');
    expect(timeGreeting(21)).toBe('Evening');
    expect(timeGreeting(2)).toBe('Evening');
  });
});
