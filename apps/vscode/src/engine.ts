// The engine on this computer. It proves who it is with the token file that only this user can read, as the command line does.
import { readFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { workspace } from 'vscode';

const setting = <T>(name: string) => workspace.getConfiguration('eminent').get<T>(name);
export const port = () => setting<number>('port') || 5310;
export const model = () => setting<string>('model') || undefined;
const base = () => `http://127.0.0.1:${port()}`;

async function send(path: string, method: string, body?: unknown, signal?: AbortSignal): Promise<Response> {
  let token: string;
  try {
    token = (await readFile(join(setting<string>('dataFolder') || join(homedir(), '.local/share/eminent'), 'cli.token'), 'utf8')).trim();
  } catch { throw new Error('The engine was never started on this computer. Run ./start.sh in the folder of EminentAI first.'); }
  let answer: Response;
  try {
    answer = await fetch(base() + path, { method, signal, headers: { authorization: `Bearer ${token}`, ...(body === undefined ? {} : { 'content-type': 'application/json' }) }, body: body === undefined ? undefined : JSON.stringify(body) });
  } catch (err) {
    if (signal?.aborted) throw err;
    throw new Error('The engine does not answer. Start it with ./start.sh.');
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
