import { afterEach, expect, it, vi } from 'vitest';
import { ApiError, actAs, api, checkFetchError, currentUserHeader, whenSignedOut } from './client';

const reply = (status: number, body: unknown) => new Response(JSON.stringify(body), { status });
afterEach(() => { actAs(''); whenSignedOut(() => {}); vi.unstubAllGlobals(); });

it('says whose page a request comes from', async () => {
  const sent = vi.fn(async (_path: string, _init: RequestInit) => reply(200, {}));
  vi.stubGlobal('fetch', sent);
  await api('/api/projects');
  expect(sent.mock.calls[0]![1].headers).toEqual({});
  actAs('ann');
  await api('/api/projects', 'POST', { name: 'x' });
  expect(sent.mock.calls[1]![1].headers).toEqual({ 'X-Eomara-User': 'ann', 'Content-Type': 'application/json' });
});

it('leaves the page when another window opened another profile', async () => {
  const left = vi.fn();
  whenSignedOut(left);
  actAs('ann');
  vi.stubGlobal('fetch', async () => reply(401, { error: 'That is not your password.' }));
  await expect(api('/api/auth/reauth', 'POST', {})).rejects.toThrow();
  expect(left).not.toHaveBeenCalled(); // only an answer about a password
  vi.stubGlobal('fetch', async () => reply(401, { error: 'Another profile is open now.', code: 'other_profile' }));
  await expect(api('/api/auth/mfa')).rejects.toThrow('Another profile');
  expect(left).toHaveBeenCalledOnce();
});

it('a late answer for the profile before does not close the next one', async () => {
  const left = vi.fn();
  whenSignedOut(left);
  let answer = (_: Response) => {};
  vi.stubGlobal('fetch', () => new Promise<Response>((ok) => { answer = ok; }));
  actAs('ann');
  const late = api('/api/conversations');
  actAs('bob');
  answer(reply(401, { code: 'other_profile' }));
  await expect(late).rejects.toThrow();
  expect(left).not.toHaveBeenCalled();
});

it('knows how the person can confirm a change', async () => {
  vi.stubGlobal('fetch', async () => reply(403, { error: 'Confirm that it is you to continue.', code: 'reauth', password: false, passkey: true }));
  const err = await api('/api/auth/pair', 'POST', {}).catch((e: unknown) => e) as ApiError;
  expect([err.code, err.password, err.passkey]).toEqual(['reauth', false, true]);
});

it('checkFetchError signs out on 401 for the active profile only', async () => {
  const left = vi.fn();
  whenSignedOut(left);
  actAs('ann');
  const who = currentUserHeader();
  await expect(checkFetchError(reply(401, { error: 'Another profile is open now.', code: 'other_profile' }), who)).rejects.toThrow('Another profile');
  expect(left).toHaveBeenCalledOnce();
  left.mockClear();
  actAs('bob');
  await expect(checkFetchError(reply(401, { code: 'other_profile' }), who)).rejects.toThrow();
  expect(left).not.toHaveBeenCalled();
});
