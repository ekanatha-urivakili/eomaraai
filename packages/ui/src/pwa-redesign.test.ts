import { describe, expect, test, vi } from 'vitest';

vi.stubGlobal('location', { pathname: '/app/', hash: '' });
vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => {}, removeItem: () => {} });
vi.stubGlobal('window', { addEventListener: () => {}, setTimeout, clearTimeout });
vi.stubGlobal('history', { pushState: (_: unknown, __: string, path: string) => { location.pathname = path; }, replaceState: (_: unknown, __: string, path: string) => { location.pathname = path; } });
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
    for (const path of ['/app/history', '/app/archive']) expect(routeOf(path)).toEqual({ tab: 'chats', page: 'history' });
  });

  test('timeGreeting returns Morning, Afternoon, or Evening by local hour', async () => {
    const { timeGreeting } = await import('./features/ChatView');
    expect(timeGreeting(8)).toBe('Morning');
    expect(timeGreeting(14)).toBe('Afternoon');
    expect(timeGreeting(21)).toBe('Evening');
    expect(timeGreeting(2)).toBe('Evening');
  });

  test('a tab opens where it was left, and never on a page of the tools', async () => {
    const { app, navigate, openTab, tabOf } = await import('./state/app');
    expect(tabOf('/app/settings/privacy')).toBeNull();
    expect(tabOf('/app/code-review')).toBeNull();
    expect(tabOf('/app/agents')).toBe('code');
    navigate('/app/c/chat-1');
    navigate('/app/settings');
    openTab('chats');
    expect(app.get().path).toBe('/app/c/chat-1');
    openTab('chats'); // the current one goes to its first screen
    expect(app.get().path).toBe('/app/');
  });

  test('a page that opens closes the menu', async () => {
    const { app, navigate, openDrawer } = await import('./state/app');
    openDrawer();
    expect(app.get().drawerOpen).toBe(true);
    navigate('/app/projects');
    expect(app.get().drawerOpen).toBe(false);
  });

  test('a review that is ready opens the reviews, and not the tab for code', async () => {
    const { placeOf } = await import('./state/alerts');
    expect(placeOf({ resource_type: 'review', resource_id: 'r1' })).toBe('/app/code-review');
  });
});
