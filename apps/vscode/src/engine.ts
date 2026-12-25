// The engine on this computer. It proves who it is with the token file that only this user can read, as the command line does.
import { readFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { workspace } from 'vscode';

const setting = <T>(name: string) => workspace.getConfiguration('eomara').get<T>(name);
export const port = () => setting<number>('port') || 5310;
export const model = () => setting<string>('model') || undefined;

/** How much work the model puts into an answer. Without a choice here, the setting of the app counts. */
export const LEVELS = [
  ['low', 'Low', 'Short and quick'], ['medium', 'Medium', 'A balance of speed and care'], ['high', 'High', 'Thinks first, and checks more'],
  ['xhigh', 'Extra', 'For long and hard tasks'], ['max', 'Max', 'As thorough as the model can be'],
] as const;
export const effort = () => LEVELS.find(([id]) => id === setting<string>('effort'))?.[0];
const base = () => `http://127.0.0.1:${port()}`;

const home = () => (process.platform === 'win32' && process.env.LOCALAPPDATA ? join(process.env.LOCALAPPDATA, 'EomaraAI', 'data') : join(homedir(), '.local/share/eomara'));

async function send(path: string, method: string, body?: unknown, signal?: AbortSignal, raw?: { bytes: Uint8Array; contentType: string }): Promise<Response> {
  let token: string;
  try {
    token = (await readFile(join(setting<string>('dataFolder') || home(), 'cli.token'), 'utf8')).trim();
  } catch { throw new Error('The engine was never started on this computer. Open the Eomara AI app, or run ./start.sh in its folder.'); }
  let answer: Response;
  try {
    const headers: Record<string, string> = { authorization: `Bearer ${token}` };
    let payload: string | Uint8Array | undefined;
    if (raw) {
      headers['content-type'] = raw.contentType;
      payload = raw.bytes;
    } else if (body !== undefined) {
      headers['content-type'] = 'application/json';
      payload = JSON.stringify(body);
    }
    answer = await fetch(base() + path, { method, signal, headers, body: payload as never });
  } catch (err) {
    if (signal?.aborted) throw err;
    throw new Error('The engine does not answer. Open the Eomara AI app, or run ./start.sh in its folder.');
  }
  if (!answer.ok) {
    const said = await answer.json().catch(() => null) as { error?: string } | null;
    throw new Error(said?.error || `The engine answered with ${answer.status}.`);
  }
  return answer;
}
export async function api<T>(path: string, method = 'GET', body?: unknown): Promise<T> {
  return (await send(path, method, body)).json() as Promise<T>;
}
export async function apiRaw<T>(path: string, method: string, bytes: Uint8Array, contentType: string): Promise<T> {
  return (await send(path, method, undefined, undefined, { bytes, contentType })).json() as Promise<T>;
}

/** Lets the engine make a PDF of a text. */
export async function pdf(title: string, markdown: string): Promise<Uint8Array> {
  return new Uint8Array(await (await send('/api/documents/pdf', 'POST', { title, markdown, pictures: [] })).arrayBuffer());
}

/** Reads a stream of server-sent events until it ends. */
export async function* events(path: string, signal: AbortSignal): AsyncGenerator<{ name: string; data: Record<string, unknown> }> {
  const answer = await send(path, 'GET', undefined, signal);
  let held = '';
  const text = new TextDecoder();
  for await (const part of answer.body!) {
    held += text.decode(part, { stream: true });
    for (let end = held.indexOf('\n\n'); end >= 0; end = held.indexOf('\n\n')) {
      const lines = held.slice(0, end).split('\n');
      held = held.slice(end + 2);
      const of = (key: string) => lines.filter((l) => l.startsWith(key + ':')).map((l) => l.slice(key.length + 1).trimStart()).join('\n');
      if (!of('data')) continue;
      const said = JSON.parse(of('data')) as { type?: string; data?: Record<string, unknown> };
      yield { name: of('event'), data: said.type ? said.data ?? {} : said }; // a snapshot has no cover around it
    }
  }
}
