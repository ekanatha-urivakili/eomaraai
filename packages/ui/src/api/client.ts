export class ApiError extends Error {
  constructor(message: string, readonly status: number, readonly code?: string, readonly mode?: string, readonly passkey = false, readonly password = true) { super(message); }
  /** The gateway did not answer: the Mac sleeps, the tunnel is down, or the phone is offline. */
  get unreachable() { return this.status === 0 || this.status >= 520 || this.status === 502 || this.status === 504; }
}

let drawnFor = '';
/** The person whose page this is. Another window can open another profile, and the engine then refuses what this page still sends. */
export function actAs(user: string) { drawnFor = user; }
/** For a request that does not go through api(). */
export const asMe = (): Record<string, string> => (drawnFor ? { 'X-Eomara-User': drawnFor } : {});

let onSignedOut = () => {};
export function whenSignedOut(fn: () => void) { onSignedOut = fn; }

export async function api<T = unknown>(path: string, method = 'GET', body?: unknown, headers: Record<string, string> = {}): Promise<T> {
  const init: RequestInit = { method, headers: { ...headers, ...asMe() }, credentials: 'same-origin' };
  if (body !== undefined) {
    init.headers = { ...init.headers, 'Content-Type': 'application/json' };
    init.body = JSON.stringify(body);
  }
  return readReply<T>(fetch(path, init), path.startsWith('/api/auth/'));
}

/** signIn: here 401 is an answer about a password, and does not mean that the session ended. */
export async function readReply<T>(request: Promise<Response>, signIn = false): Promise<T> {
  const who = drawnFor;
  let resp: Response;
  try { resp = await request; } catch { throw new ApiError('Your Mac cannot be reached.', 0); }
  const data = await resp.json().catch(() => null) as { error?: string; code?: string; mode?: string; passkey?: boolean; password?: boolean } | null;
  if (!resp.ok) {
    // An answer that was still on its way when another profile was opened says nothing about that one.
    if (resp.status === 401 && who === drawnFor && (!signIn || data?.code === 'other_profile')) onSignedOut();
    const err = new ApiError(data?.error ?? `HTTP ${resp.status}`, resp.status, data?.code, data?.mode, data?.passkey, data?.password);
    if (!data && err.unreachable) err.message = 'Your Mac cannot be reached.'; // the error page of a tunnel
    throw err;
  }
  if (data === null) throw new ApiError('The answer was not readable.', resp.status);
  return data as T;
}

/** Handles 401/other_profile consistently for raw fetch() calls that stream or return binary data. */
export async function checkFetchError(resp: Response, who: string): Promise<void> {
  if (resp.ok) return;
  const data = await resp.json().catch(() => null) as { error?: string; code?: string; mode?: string; passkey?: boolean; password?: boolean } | null;
  if (resp.status === 401 && who === drawnFor) onSignedOut();
  throw new ApiError(data?.error ?? `HTTP ${resp.status}`, resp.status, data?.code, data?.mode, data?.passkey, data?.password);
}
export const currentUserHeader = () => drawnFor;

export const messageOf = (err: unknown) => (err instanceof Error ? err.message : String(err));
export const newKey = () => crypto.randomUUID?.() ?? Date.now().toString(36) + Math.random().toString(36).slice(2);
