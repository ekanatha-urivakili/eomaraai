// Starts the engine with its own home folder and data, and a VS Code with its own profile. Yours is not touched.
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const root = resolve('../..');
const code = process.env.VSCODE ?? '/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code';
const work = realpathSync(mkdtempSync('/tmp/em-')); // short, because VS Code makes a socket in it
const port = 5440;
const demo = join(work, 'home/demo');
mkdirSync(demo, { recursive: true });
mkdirSync(join(work, 'user/User'), { recursive: true });
const git = (...a) => execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false', ...a], { cwd: demo });
writeFileSync(join(demo, 'notes.txt'), 'start\n');
git('init', '-q'); git('add', '.'); git('commit', '-qm', 'first');
writeFileSync(join(demo, 'notes.txt'), 'start\nteh end\n');
writeFileSync(join(work, 'user/User/settings.json'), JSON.stringify({ 'eomara.port': port, 'eomara.dataFolder': join(work, 'data'), 'telemetry.telemetryLevel': 'off', 'update.mode': 'none', 'extensions.autoUpdate': false, 'security.workspace.trust.enabled': false }));
const kids = [
  spawn('node', [join(root, 'packages/ui/e2e/fake-ollama.mjs'), String(port + 1)], { stdio: 'inherit' }),
  spawn(join(root, 'target/release/eomarad'), { stdio: 'ignore', env: { ...process.env, HOME: join(work, 'home'), EOMARA_DATA: join(work, 'data'), EOMARA_PORT: String(port), OLLAMA_URL: `http://127.0.0.1:${port + 1}`, EOMARA_MODEL: 'fake:1b' } }),
];
let result = 1;
try {
  for (let i = 0; i < 50; i++) { if (await fetch(`http://127.0.0.1:${port}/readyz`).then((r) => r.ok, () => false)) break; await new Promise((r) => setTimeout(r, 100)); }
  await fetch(`http://127.0.0.1:${port}/api/auth/register`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ email: 'a@example.com', password: 'password1' }) });
  const args = ['--user-data-dir', join(work, 'user'), '--extensions-dir', join(work, 'ext')];
  if (process.argv[2]) console.log(execFileSync(code, [...args, '--install-extension', resolve(process.argv[2])], { encoding: 'utf8' }).trim());
  // The command `code` returns at once, so the program itself is started. The tests write down how they ended.
  const app = resolve(code, '../../../../MacOS');
  const env = { ...process.env, EOMARA_TEST_RESULT: join(work, 'result') };
  for (const k of Object.keys(env)) if (/^(VSCODE_|ELECTRON_)/.test(k)) delete env[k];
  await new Promise((end) => spawn(join(app, readdirSync(app)[0]), [demo, ...args, '--disable-gpu', '--skip-welcome', '--skip-release-notes', '--extensionDevelopmentPath=' + resolve('.'), '--extensionTestsPath=' + resolve('test/suite.js')], { stdio: 'ignore', timeout: 90_000, env }).on('exit', end));
  const said = existsSync(env.EOMARA_TEST_RESULT) ? readFileSync(env.EOMARA_TEST_RESULT, 'utf8') : 'The tests did not run.';
  result = said === 'ok' ? 0 : 1;
  if (result) console.log(said);
  console.log(result === 0 ? 'The extension works.' : 'The test failed.');
} finally {
  kids.forEach((k) => k.kill());
  rmSync(work, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
process.exit(result);
