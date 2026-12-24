// Answers like GitHub, as far as this app uses it. The repositories are real, and git serves them: node fake-github.mjs <port> <folder>
// Their only key is not a real one. A push, a pull request and a comment stay in the folder of the test.
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';

const [port, root] = process.argv.slice(2);
const TOKEN = 'stand-in-key-for-tests', at = `http://127.0.0.1:${port}`;
const opened = new Map(); // by repository
const names = ['else/shop-phone', 'else/shop-desktop'];
const about = (name) => ({ full_name: name, private: false, size: 12, permissions: { push: true }, license: { spdx_id: 'GPL-3.0' }, description: 'A small shop' });
const DIFF = 'diff --git a/notes.txt b/notes.txt\n--- a/notes.txt\n+++ b/notes.txt\n@@ -1 +1,2 @@\n start\n+teh end\n';
const shout = (name) => ({ number: 7, title: 'Shout at the end', user: { login: 'bob' }, state: 'open', draft: false, body: 'Adds the end.', updated_at: '2026-01-05T10:00:00Z',
  head: { ref: 'shout', sha: 'aa11bb22' }, base: { ref: 'main' }, html_url: `https://github.test/${name}/pull/7` });

function git(req, res, raw, url) {
  if (req.headers.authorization !== 'Basic ' + Buffer.from('x-access-token:' + TOKEN).toString('base64')) { res.writeHead(401); return res.end(); }
  const child = spawn('git', ['http-backend'], { env: { ...process.env, GIT_PROJECT_ROOT: root, GIT_HTTP_EXPORT_ALL: '1', REMOTE_USER: 'ann', PATH_INFO: url.pathname.slice(4), QUERY_STRING: url.search.slice(1),
    REQUEST_METHOD: req.method, CONTENT_TYPE: req.headers['content-type'] ?? '', CONTENT_LENGTH: String(raw.length), HTTP_CONTENT_ENCODING: req.headers['content-encoding'] ?? '', HTTP_GIT_PROTOCOL: req.headers['git-protocol'] ?? '' } });
  const parts = [];
  child.stdout.on('data', (d) => parts.push(d));
  child.on('close', () => {
    const all = Buffer.concat(parts), end = all.indexOf('\r\n\r\n');
    for (const line of all.subarray(0, end).toString().split('\r\n')) {
      const [name, value] = line.split(/: (.*)/);
      if (name === 'Status') res.statusCode = Number(value.slice(0, 3)); else res.setHeader(name, value);
    }
    res.end(all.subarray(end + 4));
  });
  child.stdin.on('error', () => undefined);
  child.stdin.end(raw);
}

createServer(async (req, res) => {
  const parts = [];
  for await (const part of req) parts.push(part);
  const raw = Buffer.concat(parts), url = new URL(req.url, at);
  const json = (v, status = 200) => { res.writeHead(status, { 'content-type': 'application/json' }); res.end(JSON.stringify(v)); };
  if (url.pathname.startsWith('/git/')) return git(req, res, raw, url);
  if (req.headers.authorization !== 'Bearer ' + TOKEN) return json({ message: 'Bad credentials' }, 401);
  if (url.pathname === '/user') return json({ login: 'ann' });
  if (url.pathname === '/user/repos') return json(names.map(about));
  const [, name, rest = ''] = url.pathname.match(/^\/repos\/([^/]+\/[^/]+)(\/.*)?$/) ?? [];
  if (!names.includes(name)) return json({ message: 'Not Found' }, 404);
  if (!rest) return json(about(name));
  if (req.method === 'POST' && rest === '/pulls') {
    const asked = JSON.parse(raw);
    const made = { ...shout(name), number: 8, title: asked.title, user: { login: 'ann' }, head: { ref: asked.head, sha: 'cc33' }, html_url: `https://github.test/${name}/pull/8` };
    opened.set(name, made);
    return json(made, 201);
  }
  if (req.method === 'POST' && rest === '/pulls/7/reviews') return json({ id: 1, html_url: `https://github.test/${name}/pull/7#review-${JSON.parse(raw).comments.length}` });
  if (rest === '/pulls') return json([opened.get(name), shout(name)].filter(Boolean));
  if (rest === '/pulls/7') return /diff/.test(req.headers.accept) ? (res.setHeader('content-type', 'text/plain'), res.end(DIFF)) : json(shout(name));
  if (/check-runs$/.test(rest)) return json({ check_runs: [{ name: 'tests', status: 'completed', conclusion: 'success' }] });
  return json({ message: 'Not Found' }, 404);
}).listen(Number(port), '127.0.0.1');
