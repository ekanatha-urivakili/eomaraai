import { expect, test, vi } from 'vitest';
import type { Message } from '../api/types';

// The state of the app reads the address and the storage of a browser when it is loaded.
vi.stubGlobal('window', { addEventListener: () => undefined, setTimeout: () => 0 });
vi.stubGlobal('getComputedStyle', () => ({ getPropertyValue: () => '' }));
vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => undefined }));
vi.stubGlobal('document', { addEventListener: () => undefined, documentElement: { dataset: {}, style: { setProperty: () => undefined, removeProperty: () => undefined }, classList: { toggle: () => undefined } }, querySelector: () => null, querySelectorAll: () => [], hidden: false });
vi.stubGlobal('location', { pathname: '/app/' });
vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => undefined, removeItem: () => undefined });
const { app, leave, openVideoEditor } = await import('./app');
const { answerAgain, chat } = await import('./chat');

test('the video of one profile does not stay open for the next one', () => {
  openVideoEditor({ src: '/api/uploads/1', alt: 'clip' });
  expect(app.get().editingVideo).not.toBeNull();
  leave();
  expect(app.get().editingVideo).toBeNull();
});

test('another answer searches the web too when that is switched on', async () => {
  const sent: Record<string, unknown>[] = [];
  vi.stubGlobal('fetch', async (_: string, init?: RequestInit) => {
    if (init?.body) sent.push(JSON.parse(String(init.body)) as Record<string, unknown>);
    return new Response('{"error":"no"}', { status: 500, headers: { 'content-type': 'application/json' } });
  });
  const answer: Message = { id: 'm2', role: 'assistant', content: 'x', status: 'complete', created_at: '' };
  for (const web of [true, false]) {
    chat.set({ conv: { id: 'c1' } as NonNullable<ReturnType<typeof chat.get>['conv']>, messages: [answer], busy: false, web });
    await answerAgain(answer);
  }
  expect(sent.map((b) => b.web)).toEqual([true, undefined]);
});
