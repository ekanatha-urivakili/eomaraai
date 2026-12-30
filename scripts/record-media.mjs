#!/usr/bin/env node
// Records the films (.mp4) and their still pictures (.jpg) of README.md into docs/assets: node scripts/record-media.mjs [name...]
// Several can run at once, each with a RECORD_PORT of its own. With RECORD_KEEP=<folder> the stills stay there, for the films that are made of several: social, hero.
// It uses the real app, the real command line, the real page of the VS Code extension, and stand-ins for Ollama and Claude with prepared answers.
// voice-control has sound: a voice of the system speaks into the page, and the real Whisper hears it.
// The engine is a separate one with its own data and ports. Build first: cargo build --release, and npm run build in packages/ui.
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { hostname, homedir, tmpdir } from 'node:os';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const { chromium } = createRequire(join(root, 'packages/ui/package.json'))('@playwright/test');
const only = process.argv.slice(2);
const work = realpathSync(mkdtempSync('/tmp/eomara-media-'));
const outDir = join(root, 'docs/assets');
const PORT = Number(process.env.RECORD_PORT ?? 5455), MODEL_PORT = PORT + 1, MODEL = 'qwen3.5:9b';
const base = `http://localhost:${PORT}`;
const pause = (ms) => new Promise((done) => setTimeout(done, ms));

// ---- A small project, with a mistake in a change that is not committed yet ----

const repo = join(work, 'shop');
mkdirSync(repo, { recursive: true });
const RIGHT = '  return sum + sum * tax;', WRONG = '  return sum + sum * tax + tax;';
const invoice = (line) => `export function total(lines, tax) {\n  const sum = lines.reduce((all, line) => all + line.price, 0);\n${line}\n}\n`;
writeFileSync(join(repo, 'package.json'), '{ "name": "shop", "type": "module" }\n');
writeFileSync(join(repo, 'greet.js'), 'export function greet(name) {\n  return `Hello, ${name}!`;\n}\n');
writeFileSync(join(repo, 'invoice.js'), invoice(RIGHT));
const git = (...a) => execFileSync('git', ['-c', 'user.name=Dev', '-c', 'user.email=dev@example.com', '-c', 'commit.gpgsign=false', ...a], { cwd: repo });
git('init', '-q', '-b', 'main'); git('config', 'user.name', 'Dev'); git('config', 'user.email', 'dev@example.com'); git('add', '.'); git('commit', '-qm', 'First version');
writeFileSync(join(repo, 'invoice.js'), invoice(WRONG));

// ---- The stand-in for Ollama ----

const ANSWERS = [
  [/travel/i, 'Everything stays on this computer:\n\n```mermaid\nflowchart LR\n  you["You"] --> app["Web app"]\n  app --> engine["Engine (Rust)"]\n  engine --> model["Ollama"]\n  engine --> db[("SQLite")]\n```\n\nThe **engine** checks your sign-in, adds the context, and streams the answer of the model back word by word. The chat is saved in one local database file.'],
  [/rate limit/i, 'Take a **token bucket** for each tenant.\n\n| | Token bucket | Sliding window |\n|---|---|---|\n| Short bursts | allowed, up to a limit | refused |\n| Memory for each tenant | two numbers | one entry for each request |\n\nDecide first what happens when the store is down: let requests through, or refuse them.'],
  [/refunds/i, 'Refunds are paid within **14 days** after the request [1]. Standard shipping is free on orders over 50 euros [1].'],
  [/leave/i, 'By default, **nothing**. A message goes to a cloud only when:\n\n1. you stored a key for that company, and\n2. you chose one of its models, such as `anthropic/…`.\n\nA key alone never moves a local chat.'],
];
// A team: the plan of the model, and what the agent of each task does.
const TEAM = { goal: 'Customers can pay with a voucher', points: ['A voucher takes its amount off the total', 'The total never goes below zero', 'A wrong code is refused'], tasks: [
  { title: 'Look up a voucher', detail: 'Find a voucher by its code, and refuse a wrong one.', role: 'engineer', needs: [], paths: ['voucher.js'], points: ['A wrong code is refused'] },
  { title: 'Take the voucher off the total', detail: 'Use the voucher when the customer pays.', role: 'engineer', needs: [1], paths: ['checkout.js'], points: ['The total never goes below zero'] },
  { title: 'Test the vouchers', detail: 'Test a right code, a wrong code and a voucher above the total.', role: 'test-writer', needs: [1, 2], paths: ['voucher.test.js'], points: ['Each of the three cases has a test'] },
] };
const writes = (n, path, content, answer) => ({ goal: new RegExp(`It is task ${n}\\.`), steps: [['list_files', { path: '.' }], ['read_file', { path: 'invoice.js' }], ['write_file', { path, content }]], answer });
const TEAM_WORK = [
  writes(1, 'voucher.js', "const vouchers = new Map([['WELCOME', 10]]);\n\nexport function voucher(code) {\n  const amount = vouchers.get(code.trim().toUpperCase());\n  if (!amount) throw new Error('There is no such voucher');\n  return amount;\n}\n", '`voucher(code)` finds the amount, and refuses a wrong code.'),
  writes(2, 'checkout.js', "import { total } from './invoice.js';\nimport { voucher } from './voucher.js';\n\nexport function pay(lines, tax, code) {\n  const sum = total(lines, tax);\n  return code ? Math.max(0, sum - voucher(code)) : sum;\n}\n", '`pay` takes the voucher off, and never goes below zero.'),
  writes(3, 'voucher.test.js', "import assert from 'node:assert/strict';\nimport test from 'node:test';\nimport { voucher } from './voucher.js';\n\ntest('a right code gives its amount', () => assert.equal(voucher('welcome'), 10));\ntest('a wrong code is refused', () => assert.throws(() => voucher('NOPE')));\n", 'The cases have a test.'),
];
// The workflow comes first, because its plan and its check also hold the words of the task.
const AGENTS = [
  { goal: /^Make a plan for the task below/m, steps: [['list_files', { path: '.' }], ['read_file', { path: 'invoice.js' }]],
    answer: '1. Add `discount(total, percent)` below `total` in `invoice.js`.\n2. Refuse a percentage that is not between 0 and 100.\n3. Leave `total` as it is, because other files use it.\n\nCheck it with 0, 100 and 101.' },
  { goal: /^Another agent changed these files/m, steps: [['read_file', { path: 'discount.js' }]],
    answer: '`discount.js:2` lets a negative percentage through, so the price would go up. Refuse numbers below 0 too.' },
  { goal: /discount/, steps: [
    ['read_file', { path: 'invoice.js' }],
    ['write_file', { path: 'discount.js', content: "export function discount(total, percent) {\n  if (percent > 100) throw new RangeError('A percentage is between 0 and 100');\n  return total * (1 - percent / 100);\n}\n" }],
  ], answer: 'I added `discount` in `discount.js`. It refuses more than 100 %.', checked: [
    ['edit_file', { path: 'discount.js', old_text: 'if (percent > 100)', new_text: 'if (percent < 0 || percent > 100)' }],
  ], final: '`discount(total, percent)` is in `discount.js`. The check found that a negative percentage was let through. That is corrected: only 0 to 100 is allowed.' },
  { goal: /greet/, steps: [
    ['read_file', { path: 'greet.js' }],
    ['edit_file', { path: 'greet.js', old_text: '  return `Hello, ${name}!`;', new_text: "  const clean = name.trim();\n  if (!clean) throw new Error('A name is required');\n  return `Hello, ${clean}!`;" }],
  ], answer: '`greet` now trims the name, and refuses an empty one with a clear error. Nothing else changed.' },
  { goal: /README/, steps: [
    ['list_files', { path: '.' }],
    ['read_file', { path: 'invoice.js' }],
    ['write_file', { path: 'README.md', content: '# Shop\n\n- `greet.js` greets a customer by name.\n- `invoice.js` adds up an invoice, with tax.\n' }],
  ], answer: 'I read the project and wrote `README.md`, with one line for each module.' },
];
const yes = { supported: true };
const CLAUDE = { data: [{ id: 'claude-opus-5-6', max_input_tokens: 200000, max_tokens: 64000, capabilities: { image_input: yes, thinking: { types: { adaptive: yes } }, effort: { ...yes, low: yes, medium: yes, high: yes, xhigh: yes, max: yes } } }] };
const THOUGHTS = 'A token bucket allows short bursts, up to its size. A sliding window counts exactly, but it stores each request. The question is about many tenants, so memory for each one matters.';
const demo = createServer(async (req, res) => {
  let raw = '';
  for await (const part of req) raw += part;
  const json = (v) => { res.setHeader('Content-Type', 'application/json'); res.end(JSON.stringify(v)); };
  const all = ['completion', 'thinking', 'vision', 'tools'];
  if (req.url === '/api/version') return json({ version: '0.12.0' });
  if (req.url === '/api/tags') return json({ models: [{ name: MODEL, size: 6.6e9, capabilities: all }, { name: 'gemma3:12b', size: 8.1e9, capabilities: all }] });
  if (req.url === '/api/ps') return json({ models: [{ name: MODEL, context_length: 16384 }] });
  if (req.url === '/api/show') return json({ capabilities: all, model_info: {} });
  if (req.url.startsWith('/v1/models')) return json(CLAUDE);
  if (req.url !== '/api/chat') return json({});
  const body = JSON.parse(raw), said = body.messages.filter((m) => m.role === 'user').map((m) => m.content).join('\n'), last = body.messages.at(-1).content;
  if (!body.stream && !body.format) return json({ model: body.model, message: { role: 'assistant', content: /volcanoes/i.test(said) ? 'volcanoes erupted' : 'How a request travels' }, done: true });
  const line = (message, more = {}) => res.write(JSON.stringify({ model: body.model, message: { role: 'assistant', content: '', ...message }, done: false, ...more }) + '\n');
  if (body.format?.properties?.tasks) {
    await pause(900); line({ content: JSON.stringify({ goal_points: TEAM.points, tasks: TEAM.tasks.map((t) => ({ ...t, trouble: '' })) }) });
  } else if (body.format?.properties?.cases) {
    await pause(500); line({ content: JSON.stringify({ points: Array.from({ length: body.format.properties.points.minItems }, (_, i) => ({ number: i + 1, state: 'met', place: ['checkout.js:6', 'checkout.js:6', 'voucher.js:5'][i], why: 'The code does it, and a test covers it.', repair: '' })), cases: [] }) });
  } else if (body.format) {
    line({ content: JSON.stringify({ findings: !said.includes(WRONG.trim()) ? [] : [{ line: 3, end_line: 3, severity: 'high', category: 'correctness', title: 'The tax rate is added to the amount', explanation: 'The rate itself, such as 0.2, is added once more after the tax. Every total is too high.', original: WRONG, replacement: RIGHT }] }) });
  } else if (body.tools?.some((t) => t.function.name === 'open_app')) {
    const mail = /mail/i.test(said);
    const steps = mail ? [['open_app', { name: 'Mail' }], ['type_text', { element: 1, text: 'ann@example.org' }], ['press', { element: 4 }]] : [['open_app', { name: 'Notes' }], ['type_text', { element: 3, text: /bread/i.test(said) ? 'Milk and bread' : 'Buy milk' }], ['press', { element: 4 }]];
    const step = steps[body.messages.filter((m) => m.role === 'tool').length];
    await pause(300);
    if (step) line({ tool_calls: [{ function: { name: step[0], arguments: step[1] } }] });
    else line({ content: mail ? 'The mail is not sent, because you said no.' : 'The note is written and saved.' });
  } else if (body.tools) {
    const task = TEAM_WORK.find((a) => a.goal.test(said)) ?? AGENTS.find((a) => a.goal.test(said)) ?? AGENTS[0];
    const checked = task.checked && said.includes('Another agent checked your changes');
    const step = [...task.steps, ...(checked ? task.checked : [])][body.messages.filter((m) => m.role === 'tool').length];
    await pause(TEAM_WORK.includes(task) ? 1100 : task.checked || task.goal.multiline ? 700 : 250);
    if (step) line({ tool_calls: [{ function: { name: step[0], arguments: step[1] } }] }); else line({ content: checked ? task.final : task.answer });
  } else {
    if (body.think) for (const word of THOUGHTS.split(/(?<= )/)) { line({ thinking: word }); await pause(12); }
    const reply = last.includes('source="the conversation"') ? 'volcanoes erupted' : (ANSWERS.find(([asked]) => asked.test(last))?.[1] ?? 'Done.');
    for (const word of reply.split(/(?<= |\n)/)) { line({ content: word }); await pause(12); }
  }
  line({}, { done: true, done_reason: 'stop', eval_count: 96, total_duration: 2.4e9 });
  res.end();
}).listen(MODEL_PORT, '127.0.0.1');

// The app only looks whether the files of the picture engine are there. Nothing is made with it here.
const media = join(work, 'media');
for (const file of ['bin/sd-server', ...readFileSync(join(root, 'crates/eomara-core/src/media.rs'), 'utf8').matchAll(/"([a-z_0-9]+\/[^" ]+\.(?:gguf|safetensors))"/g)].map((f) => (typeof f === 'string' ? f : `models/${f[1]}`))) {
  mkdirSync(dirname(join(media, file)), { recursive: true });
  writeFileSync(join(media, file), '#!/bin/sh\n', { mode: 0o755 });
}

// The real model for speech, when this Mac has it: bash scripts/engines.sh voice
const hears = ['Eomara AI', 'EminentAI'].map((app) => join(homedir(), 'Library/Application Support', app, 'models/whisper/ggml-small-q5_1.bin')).find(existsSync);
if (hears) { mkdirSync(join(media, 'models/whisper'), { recursive: true }); symlinkSync(hears, join(media, 'models/whisper/ggml-small-q5_1.bin')); }

const engine = spawn(join(root, 'target/release/eomarad'), {
  stdio: 'ignore',
  env: { ...process.env, HOME: join(work, 'home'), EOMARA_DATA: join(work, 'data'), EOMARA_PORT: String(PORT), OLLAMA_URL: `http://127.0.0.1:${MODEL_PORT}`, EOMARA_MODEL: MODEL, EOMARA_HOSTS: 'mac.localhost', EOMARA_ENGINE: media, EOMARA_WEB: join(root, 'packages/ui/dist'), ANTHROPIC_API_KEY: 'made-up-for-the-recording', ANTHROPIC_BASE_URL: `http://127.0.0.1:${MODEL_PORT}` },
});

// ---- Helpers ----

const keep = process.env.RECORD_KEEP ? resolve(process.env.RECORD_KEEP) : join(work, 'stills');
/** The stills of a film, also of one that another run recorded. */
const stillsOf = (name) => (existsSync(join(keep, name)) ? readdirSync(join(keep, name)).filter((f) => f.endsWith('.png')).sort().map((f) => join(keep, name, f)) : []);

/** Films a page as Chrome paints it, so that what moves is seen to move. */
async function camera(page, dir, frames, at) {
  const { width, height } = page.viewportSize(), scale = await page.evaluate(() => devicePixelRatio);
  const cdp = await page.context().newCDPSession(page);
  cdp.on('Page.screencastFrame', ({ data, sessionId }) => {
    const file = join(dir, `f${String(frames.length).padStart(5, '0')}.jpg`);
    writeFileSync(file, Buffer.from(data, 'base64'));
    frames.push({ file, at: at() });
    cdp.send('Page.screencastFrameAck', { sessionId }).catch(() => {});
  });
  await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 88, maxWidth: width * scale, maxHeight: height * scale, everyNthFrame: 2 });
  return { page, stop: async () => { await cdp.send('Page.stopScreencast').catch(() => {}); await cdp.detach().catch(() => {}); } };
}

/** The still picture that README.md shows, with a mark that says it is a film. */
async function poster(browser, still, out, seconds) {
  const bytes = readFileSync(still), width = bytes.readUInt32BE(16), height = bytes.readUInt32BE(20);
  const p = await browser.newPage({ viewport: { width, height } }), u = Math.max(width / 1180, .9);
  await p.setContent(`<body style="margin:0"><img style="display:block;width:100vw" src="data:image/png;base64,${bytes.toString('base64')}">
    ${seconds ? `<div style="position:fixed;right:${18 * u}px;bottom:${18 * u}px;padding:${8 * u}px ${15 * u}px;border-radius:99px;background:rgba(15,17,21,.86);color:#fff;font:600 ${15 * u}px -apple-system,sans-serif;box-shadow:0 4px 18px rgba(0,0,0,.3)">▶&nbsp; ${Math.floor(seconds / 60)}:${String(Math.round(seconds % 60)).padStart(2, '0')}</div>` : ''}`);
  await p.locator('img').evaluate((el) => el.decode());
  await p.screenshot({ path: out, type: 'jpeg', quality: 86 });
  await p.close();
}

let studio; // the browser, for the pictures that are put together
/** Films from the first snap() to the last, and stays on each for a moment. cover: which still stands for the film. */
async function film(name, seconds, scenes, cover = -1) {
  if (only.length && !only.includes(name)) return;
  const dir = join(work, 'frames', name), to = join(keep, name), frames = [], stills = [];
  mkdirSync(dir, { recursive: true }); rmSync(to, { recursive: true, force: true }); mkdirSync(to, { recursive: true });
  const since = Date.now(), at = () => (Date.now() - since) / 1000;
  let cam = null, from = 0, page = null;
  try {
    await scenes(async (shown) => {
      page = shown;
      await page.evaluate(() => Promise.all(document.getAnimations().filter((a) => a.effect?.getTiming().iterations !== Infinity).map((a) => a.finished.catch(() => {}))));
      const file = join(to, `${String(stills.length).padStart(3, '0')}.png`);
      await page.screenshot({ path: file });
      stills.push(file); frames.push({ file, at: at() }); // a page that stands still, or lies behind another, sends no picture of its own
      if (cam?.page !== page) { await cam?.stop(); if (!cam) from = at(); cam = await camera(page, dir, frames, at); }
      await pause(seconds * 1000);
    });
  } catch (err) {
    if (page && !page.isClosed()) await page.screenshot({ path: join(tmpdir(), `record-${name}.png`) }).catch(() => {});
    throw err;
  }
  const end = at();
  await cam.stop();
  for (const f of frames) f.at = Math.max(0, f.at - from);
  frames.sort((a, b) => a.at - b.at); frames[0].at = 0;
  const spec = join(dir, 'film.json');
  writeFileSync(spec, JSON.stringify({ seconds: end - from, frames, sounds: [] }));
  execFileSync('swift', ['-suppress-warnings', join(root, 'scripts/frames-to-mp4.swift'), spec, join(outDir, `${name}.mp4`)], { stdio: 'inherit' });
  await poster(studio, stills.at(cover), join(outDir, `${name}.jpg`), end - from);
  console.log(`${name}: ${(end - from).toFixed(1)} s, ${frames.length} pictures, ${stills.length} stills`);
}

const logoDark = readFileSync(join(root, 'packages/ui/public/icons/logo-dark.svg'), 'utf8');

/** Renders a branded intro or outro title card matching the target video dimensions. */
async function renderCard(browser, file, { width, height, deviceScaleFactor = 1, badge, title, subtitle, footer }) {
  const ctx = await browser.newContext({ viewport: { width, height }, deviceScaleFactor });
  const p = await ctx.newPage();
  const compact = width < 500;
  await p.setContent(`<!doctype html><html><head><style>
    *{box-sizing:border-box;margin:0;padding:0}
    body{width:100vw;height:100vh;display:grid;place-items:center;font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,sans-serif;color:#f8fafc;
      background:radial-gradient(circle at 20% 20%,#1e3a8a 0%,#0f172a 48%,#090d16 100%);overflow:hidden}
    .card{display:flex;flex-direction:column;align-items:center;text-align:center;gap:${compact ? 18 : 22}px;padding:${compact ? '36px 24px' : '48px 64px'};max-width:${compact ? '92%' : '82%'}}
    .logo svg{width:${compact ? 220 : 340}px;height:auto;display:block}
    .badge{display:inline-block;padding:7px 16px;border-radius:999px;font-size:${compact ? 12 : 14}px;font-weight:700;letter-spacing:.08em;text-transform:uppercase;
      color:#7dd3fc;background:rgba(56,189,248,.14);border:1px solid rgba(56,189,248,.35)}
    h1{font-size:${compact ? 28 : 44}px;line-height:1.15;font-weight:800;letter-spacing:-.02em;color:#ffffff}
    p{font-size:${compact ? 15 : 20}px;line-height:1.5;color:#cbd5e1;max-width:680px}
    .foot{margin-top:${compact ? 8 : 14}px;font-size:${compact ? 13 : 16}px;font-weight:600;color:#93c5fd;letter-spacing:.01em}
  </style></head><body><div class="card">
    <div class="logo">${logoDark}</div>
    ${badge ? `<div class="badge">${badge}</div>` : ''}
    <h1>${title}</h1>
    <p>${subtitle}</p>
    ${footer ? `<div class="foot">${footer}</div>` : ''}
  </div></body></html>`);
  await pause(150);
  await p.screenshot({ path: file });
  await ctx.close();
}

/** Builds a social-media-ready H.264 MP4 video from captured app frames with branded intro/outro cards. */
async function socialVideo(browser, outName, { width, height, deviceScaleFactor = 1, badge, title, subtitle, sources, secondsPerFrame = 1.6 }) {
  const clipFrames = sources.flatMap(stillsOf);
  if (!clipFrames.length) return;
  const dir = join(work, 'social', outName);
  mkdirSync(dir, { recursive: true });
  const intro = join(dir, 'intro.png');
  const outro = join(dir, 'outro.png');
  await renderCard(browser, intro, { width, height, deviceScaleFactor, badge, title, subtitle, footer: 'Local-first · Single Rust Binary · Ollama + SQLite' });
  await renderCard(browser, outro, { width, height, deviceScaleFactor, badge: 'Open Source · MIT License', title: 'Try Eomara AI Today', subtitle: 'Installers for macOS & Windows · Web App · PWA · VS Code · CLI', footer: 'github.com/ekanatha-urivakili/eomaraai' });
  const timeline = [];
  let t = 0;
  timeline.push({ file: intro, at: t }); t += 2.2;
  for (const file of clipFrames) { timeline.push({ file, at: t }); t += secondsPerFrame; }
  timeline.push({ file: outro, at: t }); t += 2.6;
  const spec = join(dir, 'film.json');
  writeFileSync(spec, JSON.stringify({ seconds: t, frames: timeline, sounds: [] }));
  execFileSync('swift', ['-suppress-warnings', join(root, 'scripts/frames-to-mp4.swift'), spec, join(outDir, `${outName}.mp4`)], { stdio: 'inherit' });
  console.log(`${outName}.mp4: ${t.toFixed(1)}s, ${timeline.length} scenes`);
}
const theme = async (page, name) => { await page.evaluate((t) => { document.documentElement.dataset.theme = t; }, name); await pause(350); }; // a diagram is drawn again
/** Goes there inside the app, as a person does, so that no white page flashes up in between. */
const visit = async (page, at, path) => {
  if (page.url().startsWith(`${at}/app/`) && !page.url().includes('/carousel/')) await page.evaluate((to) => { history.pushState(null, '', to); dispatchEvent(new PopStateEvent('popstate')); }, path);
  else await page.goto(at + path);
};
const go = async (page, path, heading) => { await visit(page, base, path); await page.getByRole('heading', { name: heading }).filter({ visible: true }).first().waitFor(); await pause(400); };
const send = async (page, text) => {
  await page.locator('.composer textarea').fill(text);
  await page.getByRole('button', { name: 'Send' }).click();
};
const answered = async (page, count) => { await page.getByRole('article', { name: 'Eomara AI', exact: true }).nth(count - 1).waitFor(); await pause(700); };
/** The words on the page show the folder of the recording and the name of this computer, which nobody needs to see. */
const tidy = (page) => page.addInitScript((names) => {
  new MutationObserver(() => {
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (walk.nextNode()) for (const [from, to] of names) if (walk.currentNode.data.includes(from)) walk.currentNode.data = walk.currentNode.data.replaceAll(from, to);
  }).observe(document, { childList: true, subtree: true, characterData: true });
}, [[work, '~/code'], [hostname(), 'my-mac.local'], [hostname().split('.')[0], 'my-mac']]);

// ---- Voice: a film with sound ----

const PERSON = 'Daniel', APP = 'Samantha'; // voices of the system
let clips = 0;
/** Speaks into a file, and says how long it takes. */
function speech(voice, text) {
  const file = join(work, `said-${clips++}.wav`);
  execFileSync('say', ['-v', voice, '-o', file, '--data-format=LEI16@24000', text]);
  return { file, seconds: (readFileSync(file).length - 44) / 48_000 };
}
/** A page whose microphone hears what tell() says, and whose own voice goes into the film and not to the speakers. */
async function voiceFilm(context, name, scenes, cover) {
  const page = await context.newPage(), dir = join(work, 'film'), to = join(keep, name), frames = [], sounds = [], stills = [];
  mkdirSync(dir, { recursive: true }); rmSync(to, { recursive: true, force: true }); mkdirSync(to, { recursive: true });
  const since = Date.now(), at = () => (Date.now() - since) / 1000;
  const caption = (who, text) => page.evaluate(([who, text]) => window.demoCaption(who, text), [who, text]);
  await page.exposeFunction('demoSpeaks', async (text) => { const clip = speech(APP, text); sounds.push({ file: clip.file, at: at() }); await caption('Eomara AI', text); await pause(clip.seconds * 1000); await caption('', ''); });
  await page.addInitScript(() => {
    let out = null, mic = null;
    navigator.mediaDevices.getUserMedia = async () => { out ??= new AudioContext(); await out.resume(); mic = out.createMediaStreamDestination(); return mic.stream; };
    window.demoHear = async (base64) => { const s = out.createBufferSource(); s.buffer = await out.decodeAudioData(Uint8Array.from(atob(base64), (c) => c.charCodeAt(0)).buffer); s.connect(mic); s.start(); };
    window.demoCaption = (who, text) => {
      const el = document.getElementById('demo-caption') ?? document.body.appendChild(Object.assign(document.createElement('div'), { id: 'demo-caption' }));
      el.style.cssText = `position:fixed;left:50%;top:72px;transform:translateX(-50%);z-index:9999;max-width:80%;padding:12px 22px;border-radius:14px;font:600 20px/1.35 -apple-system,sans-serif;color:#fff;background:${who === 'You' ? '#1d4ed8' : '#111827'};box-shadow:0 8px 30px rgba(0,0,0,.35);display:${text ? 'block' : 'none'}`;
      el.textContent = who ? `${who}: “${text}”` : '';
    };
    const voice = { name: 'Demo', lang: 'en-US', localService: true, default: true, voiceURI: 'demo' };
    window.SpeechSynthesisUtterance = class { constructor(text) { this.text = text; } };
    let turn = 0, line = Promise.resolve();
    Object.defineProperty(window, 'speechSynthesis', { value: { speaking: false, pending: false, getVoices: () => [voice], addEventListener() {}, removeEventListener() {}, cancel() { turn++; this.speaking = false; },
      speak(u) { const mine = turn; this.speaking = true; line = line.then(async () => { if (mine !== turn) return; await window.demoSpeaks(u.text); if (mine === turn) { this.speaking = false; u.onend?.(); } }); } } });
  });
  const snap = async () => { const file = join(to, `${String(stills.length).padStart(3, '0')}.png`); await page.screenshot({ path: file }); stills.push(file); };
  /** Waits until the app listens, and says something. */
  const tell = async (text, snap) => {
    // It hears an answer to its question too, but not while it talks itself.
    await page.locator('.pilot-live-status').filter({ hasText: /^(Listening…|Waiting for your answer)$/ }).waitFor({ timeout: 20_000 });
    await pause(500); await page.waitForFunction(() => !window.speechSynthesis.speaking); await pause(400);
    const clip = speech(PERSON, text);
    sounds.push({ file: clip.file, at: at() });
    await caption('You', text);
    await page.evaluate((b) => window.demoHear(b), readFileSync(clip.file).toString('base64'));
    if (snap) await snap();
    await pause(clip.seconds * 1000 + 300);
    await caption('', '');
  };
  let from = 0, cam = null;
  try { await scenes(page, tell, async () => { from = at(); cam = await camera(page, dir, frames, at); }, snap); await pause(1200); } catch (err) { await page.screenshot({ path: join(tmpdir(), `record-${name}.png`) }); throw err; } finally { await cam?.stop(); }
  const cut = (l) => l.filter((x) => x.at >= from).map((x) => ({ ...x, at: x.at - from }));
  const film = { seconds: at() - from, frames: cut(frames), sounds: cut(sounds) };
  film.frames[0].at = 0;
  writeFileSync(join(work, 'film.json'), JSON.stringify(film));
  execFileSync('swift', ['-suppress-warnings', join(root, 'scripts/frames-to-mp4.swift'), join(work, 'film.json'), join(outDir, `${name}.mp4`)], { stdio: 'inherit' });
  console.log(`${name}.mp4: ${film.seconds.toFixed(1)} seconds, ${film.frames.length} pictures`);
  await poster(studio, stills[cover], join(outDir, `${name}.jpg`), film.seconds);
  await page.close();
}

// ---- The terminal: the real program in a terminal of its own, and a page that draws its screen ----

const cliEnv = { ...process.env, HOME: join(work, 'home'), EOMARA_DATA: join(work, 'data'), EOMARA_PORT: String(PORT), TERM: 'xterm-256color' };
const COLS = 104, ROWS = 27;
const PTY = `import os,pty,sys,fcntl,termios,struct,select
pid,fd=pty.fork()
if pid==0:
    fcntl.ioctl(1,termios.TIOCSWINSZ,struct.pack('HHHH',${ROWS},${COLS},0,0)); os.execv(sys.argv[1],sys.argv[1:])
while True:
    for f in select.select([fd,0],[],[])[0]:
        try: d=os.read(f,65536)
        except OSError: d=b''
        if not d: sys.exit()
        os.write(1 if f==fd else fd,d)`;
const plain = (text) => text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll(work, '~/code');
/** The screen of a full-screen program. It knows the few codes that ours writes: move, colour, clear. */
function terminal(program, args) {
  const child = spawn('/usr/bin/python3', ['-c', PTY, program, ...args], { cwd: repo, env: cliEnv, stdio: ['pipe', 'pipe', 'inherit'] });
  const blank = () => Array.from({ length: ROWS }, () => Array.from({ length: COLS }, () => [' ', '']));
  let cells = blank(), row = 0, col = 0, look = new Set(), rest = '';
  const colour = { 31: 'bad', 32: 'ok', 33: 'hi', 36: 'c' }, indexed = { 1: 'bad', 2: 'ok', 3: 'hi', 6: 'c' };
  child.stdout.setEncoding('utf8').on('data', (data) => {
    rest += data;
    for (;;) {
      const m = /^(?:\x1b\[([?>]?)([\d;]*)([A-Za-z])|\x1b[^[]|[^\x1b])/su.exec(rest);
      if (!m) break;
      rest = rest.slice(m[0].length);
      const n = (m[2] || '').split(';').map(Number);
      if (m[1]) continue;
      if (m[3] === 'H') [row, col] = [(n[0] || 1) - 1, (n[1] || 1) - 1];
      else if (m[3] === 'J') cells = blank();
      else if (m[3] === 'm') {
        if (n[0] === 38 && n[1] === 5) { look = new Set([...look].filter((c) => c === 'dim' || c === 'b')); if (indexed[n[2]]) look.add(indexed[n[2]]); } else for (const c of n) {
          if (c === 0) look.clear(); else if (c === 1) look.add('b'); else if (c === 2) look.add('dim'); else if (c === 22) { look.delete('b'); look.delete('dim'); }
          else if (c === 39 || colour[c]) { for (const v of Object.values(colour)) look.delete(v); if (colour[c]) look.add(colour[c]); }
        }
      } else if (m[0] === '\r') col = 0; else if (m[0] === '\n') row = Math.min(row + 1, ROWS - 1);
      else if (m[0] >= ' ' && !m[3] && m[0][0] !== '\x1b' && cells[row]?.[col]) cells[row][col++] = [m[0], [...look].join(' ')];
    }
  });
  const text = () => cells.map((r) => r.map(([c]) => c).join('').trimEnd()).join('\n');
  return {
    type: (keys) => child.stdin.write(keys),
    until: async (words) => { for (let i = 0; !text().includes(words); i++) { if (i > 100) throw new Error(`The terminal never showed “${words}”:\n${text()}`); await pause(100); } await pause(200); },
    html: () => cells.map((r) => { let out = ''; for (let i = 0; i < r.length;) { let j = i; while (j < r.length && r[j][1] === r[i][1]) j++; const t = plain(r.slice(i, j).map(([c]) => c).join('')); out += r[i][1] ? `<span class="${r[i][1]}">${t}</span>` : t; i = j; } return out; }).join('\n').replaceAll(work, '~/code'),
    end: () => child.kill(),
  };
}
/** Runs a command, and shows what it printed below it. */
const command = (line, args) => new Promise((done, fail) => {
  const child = spawn(join(root, 'target/release/eomara'), args, { cwd: repo, env: cliEnv, stdio: ['ignore', 'pipe', 'pipe'] });
  let out = '';
  for (const s of [child.stdout, child.stderr]) s.setEncoding('utf8').on('data', (d) => { out += d; });
  child.on('error', fail).on('close', (code) => (code ? fail(new Error(`${line}: ${out}`)) : done(`<span class="c">$ ${plain(line)}</span>\n${plain(out).split('\n').map((l) => (/^(== |·)/.test(l) ? `<span class="${l[0] === '=' ? 'hi' : 'dim'}">${l.length > COLS ? `${l.slice(0, COLS - 2)} …` : l}</span>` : l)).join('\n').trimEnd()}\n`)));
});

// ---- VS Code: a window around the real page of the side bar ----

const COLORS = {
  dark: { foreground: '#cccccc', 'sideBar-background': '#181818', 'panel-border': '#2b2b2b', 'widget-border': '#313131', 'editor-background': '#1f1f1f', 'input-background': '#313131', 'input-border': '#3c3c3c', 'input-foreground': '#cccccc', 'input-placeholderForeground': '#989898', focusBorder: '#0078d4', 'button-background': '#0078d4', 'button-foreground': '#ffffff', 'button-hoverBackground': '#026ec1', 'button-secondaryBackground': '#313131', 'button-secondaryForeground': '#cccccc', descriptionForeground: '#9d9d9d', errorForeground: '#f85149', 'badge-background': '#616161', 'badge-foreground': '#f8f8f8', 'menu-background': '#1f1f1f', 'menu-foreground': '#cccccc', 'menu-border': '#454545', 'menu-selectionBackground': '#0078d4', 'menu-selectionForeground': '#ffffff', 'menu-separatorBackground': '#454545', 'textCodeBlock-background': '#2b2b2b', 'toolbar-hoverBackground': '#5a5d5e50', 'widget-shadow': '#0000005c' },
  light: { foreground: '#3b3b3b', 'sideBar-background': '#f8f8f8', 'panel-border': '#e5e5e5', 'widget-border': '#e5e5e5', 'editor-background': '#ffffff', 'input-background': '#ffffff', 'input-border': '#cecece', 'input-foreground': '#3b3b3b', 'input-placeholderForeground': '#767676', focusBorder: '#005fb8', 'button-background': '#005fb8', 'button-foreground': '#ffffff', 'button-hoverBackground': '#0258a8', 'button-secondaryBackground': '#e5e5e5', 'button-secondaryForeground': '#3b3b3b', descriptionForeground: '#3b3b3bcc', errorForeground: '#f85149', 'badge-background': '#cccccc', 'badge-foreground': '#3b3b3b', 'menu-background': '#ffffff', 'menu-foreground': '#3b3b3b', 'menu-border': '#cecece', 'menu-selectionBackground': '#005fb8', 'menu-selectionForeground': '#ffffff', 'menu-separatorBackground': '#d4d4d4', 'textCodeBlock-background': '#f2f2f2', 'toolbar-hoverBackground': '#b8b8b850', 'widget-shadow': '#00000029' },
};
const varsOf = (name) => `:root{color-scheme:${name};--vscode-font-size:13px;--vscode-font-family:-apple-system,sans-serif;--vscode-editor-font-family:Menlo,monospace;${Object.entries(COLORS[name]).map(([k, v]) => `--vscode-${k}:${v}`).join(';')}}`;
const CODE = (line, state) => [
  '<i>export function</i> <b>total</b>(lines, tax) {',
  '  <i>const</i> sum = lines.<b>reduce</b>((all, line) =&gt; all + line.price, <u>0</u>);',
  ...(state === 'fixed' ? [`<span class="ok">${line}</span>`] : [line]),
  '}',
].map((text, i) => `<div class="l"><s>${i + 1}</s><span>${text}</span></div>`).join('');
const vscodeWindow = (sidebar) => `<!doctype html><html><head><style id="vars">${varsOf('dark')}</style><style>
  *{box-sizing:border-box;margin:0;padding:0} body{height:100vh;display:grid;grid-template:34px 1fr 22px/48px 360px 1fr;overflow:hidden;font:13px -apple-system,sans-serif;color:var(--vscode-foreground);background:var(--vscode-editor-background)}
  .title{grid-column:1/-1;display:flex;align-items:center;gap:8px;padding:0 14px;background:var(--vscode-sideBar-background);border-bottom:1px solid var(--vscode-panel-border);font-size:12px;color:var(--vscode-descriptionForeground)}
  .title em{width:12px;height:12px;border-radius:50%} .title span{flex:1;text-align:center;margin-right:52px}
  .acts{display:flex;flex-direction:column;align-items:center;gap:22px;padding-top:14px;background:var(--vscode-sideBar-background);border-right:1px solid var(--vscode-panel-border);color:var(--vscode-descriptionForeground)}
  .acts svg{width:23px;height:23px;fill:none;stroke:currentColor;stroke-width:1.4;stroke-linecap:round;stroke-linejoin:round} .acts .on{color:var(--vscode-foreground);box-shadow:-13px 0 0 -11px var(--vscode-focusBorder)}
  iframe{width:100%;height:100%;border:0;border-right:1px solid var(--vscode-panel-border)}
  .tabs{display:flex;height:35px;background:var(--vscode-sideBar-background);border-bottom:1px solid var(--vscode-panel-border)} .tab{display:flex;align-items:center;padding:0 16px;background:var(--vscode-editor-background);border-right:1px solid var(--vscode-panel-border);border-top:1px solid var(--vscode-focusBorder)}
  .path{padding:6px 16px;font-size:12px;color:var(--vscode-descriptionForeground)} .code{font:13px/1.65 Menlo,monospace;white-space:pre}
  .l{display:flex} .l s{width:52px;padding-right:20px;text-align:right;text-decoration:none;color:var(--vscode-descriptionForeground);opacity:.7} .l>span{flex:1} .ok{display:block;background:#2ea04333}
  .code i{font-style:normal;color:#569cd6} .code b{font-weight:400;color:#dcdcaa} .code u{text-decoration:none;color:#b5cea8}
  .light .code i{color:#0000ff} .light .code b{color:#795e26} .light .code u{color:#098658}
  .status{grid-column:1/-1;display:flex;align-items:center;gap:16px;padding:0 12px;font-size:11.5px;background:var(--vscode-sideBar-background);border-top:1px solid var(--vscode-panel-border);color:var(--vscode-descriptionForeground)}
</style></head><body><div class="title"><em style="background:#ff5f57"></em><em style="background:#febc2e"></em><em style="background:#28c840"></em><span>invoice.js — shop</span></div>
<div class="acts"><svg viewBox="0 0 24 24"><path d="M8 3h7l5 5v9H8zM15 3v5h5M8 7H4v14h11v-4"/></svg><svg viewBox="0 0 24 24"><path d="M15 15l6 6M10 17a7 7 0 1 1 0-14 7 7 0 0 1 0 14z"/></svg><svg viewBox="0 0 24 24"><path d="M6 8v8M6 8a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM6 20a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM18 9a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM18 9c0 5-12 2-12 7"/></svg><svg class="on" viewBox="0 0 24 24"><path d="M12 3l2.3 6.7L21 12l-6.7 2.3L12 21l-2.3-6.7L3 12l6.7-2.3z"/></svg></div>
<iframe srcdoc="${sidebar.replaceAll('&', '&amp;').replaceAll('"', '&quot;')}"></iframe>
<div><div class="tabs"><div class="tab">invoice.js</div></div><div class="path">shop › invoice.js › total</div><div class="code"></div></div>
<div class="status"><span>main</span><span>Eomara AI: ready</span></div></body></html>`;

async function vscode(browser, snap) {
  execFileSync('npm', ['run', 'build', '--silent'], { cwd: join(root, 'apps/vscode'), stdio: 'inherit' });
  const { page: sidebarPage } = createRequire(join(root, 'apps/vscode/package.json'))('./out/page.js');
  const sidebar = sidebarPage('demo').replace('<style', `<style id="vars" nonce="demo">${varsOf('dark')}</style><style`)
    .replace('<script', '<script nonce="demo">window.acquireVsCodeApi = () => ({ postMessage() {} });</script><script');
  const page = await browser.newPage({ viewport: { width: 1080, height: 700 }, deviceScaleFactor: 1.5 });
  await page.setContent(vscodeWindow(sidebar));
  const side = page.frames()[1];
  await side.waitForSelector('#text');
  const look = async (name) => { for (const f of [page, side]) await f.evaluate(([css, name]) => { document.getElementById('vars').textContent = css; document.body.classList.toggle('light', name === 'light'); }, [varsOf(name), name]); };
  const code = (html) => page.locator('.code').evaluate((el, html) => { el.innerHTML = html; }, html);
  let state = { type: 'all', busy: false, error: '', model: '', models: [MODEL, 'gemma3:12b', 'anthropic/claude-opus-5-6', 'openai/gpt-5'], defaultModel: MODEL, levels: [['low', 'Low', 'Short and quick'], ['medium', 'Medium', 'A balance of speed and care'], ['high', 'High', 'Thinks first, and checks more']], effort: '', stage: '', openFile: 'invoice.js, 4 lines', voiceReady: true, attachments: [], plan: false, steps: [], wait: null, messages: [] };
  const show = async (change) => { state = { ...state, ...change }; await side.evaluate((s) => postMessage(s, '*'), state); await pause(150); };
  const type = (text) => side.locator('#text').fill(text);
  const wrong = '  <i>return</i> sum + sum * tax + tax;', right = '  <i>return</i> sum + sum * tax;';
  const question = { id: '1', role: 'user', content: 'Why is the total too high?', mode: 'chat', files: ['invoice.js'] };
  const answer = { id: '2', role: 'assistant', content: 'Line 3 adds the tax rate once more. This is enough:\n```js\nreturn sum + sum * tax;\n```\nFor 100 at 20 % the result is then 120.' };
  const task = { id: '3', role: 'user', content: 'Fix it and add a test.', mode: 'auto' };
  const done = { id: '4', role: 'assistant', content: 'Fixed line 3 of `invoice.js` and added `invoice.test.js`. The test passes. You can undo both changes.' };
  await code(CODE(wrong)); await show({});
  await type(question.content); await snap(page);
  await type(''); await show({ messages: [question, answer] }); await snap(page);
  await side.locator('#mode').click(); await snap(page);
  await side.getByRole('menuitemradio', { name: /^Auto/ }).click(); await type(task.content);
  await side.locator('#effort').click(); await snap(page);
  await side.locator('#text').press('Escape'); await show({ effort: 'high' });
  await side.locator('#add').click(); await side.getByRole('menuitemcheckbox', { name: /^Plan, work, check/ }).or(side.getByRole('menuitem', { name: /^Plan, work, check/ })).first().click(); await snap(page);
  await type(''); await show({ busy: true, stage: 'working', messages: [question, answer, task], steps: [{ tool: 'read_file', detail: 'invoice.js' }, { tool: 'edit_file', detail: 'invoice.js' }, { tool: 'write_file', detail: 'invoice.test.js' }] });
  await code(CODE(right, 'fixed')); await snap(page);
  await show({ busy: false, stage: '', steps: [], messages: [question, answer, task, done] }); await snap(page);
  await look('light'); await snap(page);
  await side.locator('#model').click(); await snap(page);
  await side.locator('#text').press('Escape'); await side.locator('#text').click();
  await side.locator('#mode').click(); await side.getByRole('menuitemradio', { name: /^Chat/ }).click();
  await side.locator('#add').click(); await snap(page);
  await page.close();
}

// ---- The recordings ----

async function run() {
  for (let i = 0; !await fetch(`${base}/readyz`).then((r) => r.ok, () => false); i++) { if (i > 60) throw new Error('The engine did not start.'); await pause(150); }
  const browser = await chromium.launch({ args: ['--force-device-scale-factor=2'], channel: 'chrome' });
  studio = browser;
  try {
    const web = await browser.newContext({ viewport: { width: 1180, height: 740 }, deviceScaleFactor: 1.5 });
    web.setDefaultTimeout(8000);
    const page = await web.newPage();
    await tidy(page);
    await page.goto(`${base}/app/`);
    await page.evaluate(() => fetch('/api/auth/register', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email: 'demo@example.com', password: 'made-up-for-the-recording' }) }));
    const token = readFileSync(join(work, 'data/cli.token'), 'utf8').trim();
    const added = await fetch(`${base}/api/workspace/folders`, { method: 'POST', headers: { authorization: `Bearer ${token}`, 'content-type': 'application/json' }, body: JSON.stringify({ path: repo, access: 'write', cloud_allowed: false }) });
    if (!added.ok) throw new Error(`The folder was not added: ${await added.text()}`);
    await go(page, '/app/', /^Good/);

    // This chat is also in the pictures of the desktop app and of the phone.
    let recorded = false;
    const chatScenes = async (snap) => {
      recorded = true;
      await theme(page, 'light');
      await page.locator('.composer textarea').fill('How does a request travel through Eomara AI?'); await snap(page);
      await page.getByRole('button', { name: 'Send' }).click(); await pause(450); await snap(page);
      await answered(page, 1); await snap(page);
      await send(page, 'Does anything leave this computer?'); await answered(page, 2); await snap(page);
      await theme(page, 'dark'); await snap(page);
      await theme(page, 'midnight'); await snap(page);
      const second = page.getByRole('article', { name: 'You' }).last();
      await second.getByRole('button', { name: 'Delete message' }).hover(); await snap(page);
      await second.getByRole('button', { name: 'Delete message' }).click(); await page.getByRole('dialog').waitFor(); await snap(page);
      await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click(); await page.getByRole('dialog').waitFor({ state: 'detached' }); await pause(500); await snap(page);
    };
    await film('web-chat', 1.6, chatScenes);
    if (!recorded) await chatScenes(async () => {});
    const chat = new URL(page.url()).pathname;

    const effort = (p) => p.getByRole('button', { name: /^Model / });
    /** Shows the model below the message box. */
    const tools = async (p) => { if (await effort(p).isVisible()) return; await p.getByRole('button', { name: 'Add attachments or tools' }).click(); await p.getByRole('menuitemcheckbox', { name: 'Model and tools' }).click(); await effort(p).waitFor(); };
    const level = async (p, name) => { await tools(p); await effort(p).click(); await p.getByRole('menuitem', { name: /^Effort/ }).click(); if (name) await p.getByRole('menuitemradio', { name }).click(); await pause(350); };
    await film('web-effort', 1.8, async (snap) => {
      await go(page, '/app/new', /./); await theme(page, 'light');
      await page.locator('.composer textarea').fill('Which rate limit suits an API with many tenants?');
      await tools(page); await effort(page).click(); await pause(300); await snap(page);
      await page.getByRole('menuitem', { name: /^Effort/ }).click(); await pause(300); await snap(page);
      await page.getByRole('menuitemradio', { name: /^High/ }).click(); await pause(300); await snap(page);
      await page.getByRole('button', { name: 'Send' }).click(); await answered(page, 1); await page.locator('details.thinking summary, .thinking summary').first().click(); await pause(350); await snap(page);
      await theme(page, 'dark');
      await effort(page).click(); await page.getByRole('menuitemradio', { name: /claude-opus-5-6/ }).click(); await level(page); await theme(page, 'dark'); await snap(page);
      await page.getByRole('menuitemradio', { name: /^Low/ }).press('Escape');
      await effort(page).click(); await page.getByRole('menuitemradio', { name: new RegExp(MODEL) }).click(); await level(page, /^Medium/);
    });

    await film('web-workflow', 1.8, async (snap) => {
      await go(page, '/app/agents', 'Agents'); await theme(page, 'light');
      await page.getByLabel('Agent role').selectOption('engineer');
      await page.getByLabel('Goal').fill('Add a discount in percent to the invoice.');
      await page.getByRole('radio', { name: 'Auto' }).check();
      await page.getByLabel('Effort', { exact: true }).selectOption('high');
      await page.getByRole('checkbox', { name: /Plan, work, check/ }).check(); await page.getByRole('checkbox', { name: /Plan, work, check/ }).evaluate((el) => el.scrollIntoView({ block: 'center' })); await pause(250); await snap(page);
      const active = page.getByRole('region', { name: 'Active agent run' });
      const see = async () => { await active.evaluate((el) => el.scrollIntoView({ block: 'start' })); await pause(250); await snap(page); };
      await page.getByRole('button', { name: 'Run agent' }).click();
      await active.locator('.stages [aria-current]').waitFor(); await see();
      await active.getByText('discount.js').first().waitFor(); await see();
      await theme(page, 'midnight'); await see();
      await theme(page, 'dark');
      await active.getByText('That is corrected').first().waitFor({ timeout: 20_000 }); await see();
    });

    await film('web-team', 2, async (snap) => {
      await go(page, '/app/agents/team', 'Agents'); await theme(page, 'light');
      await page.getByLabel('Is the folder ready').getByText('Ready').first().waitFor();
      await page.getByLabel('What should be done?').fill(TEAM.goal);
      await page.getByRole('radio', { name: /^Feature/ }).check(); await pause(400); await snap(page);
      await page.getByRole('button', { name: 'Make a plan' }).click();
      await page.getByRole('button', { name: 'Start 3 tasks' }).waitFor({ timeout: 20_000 }); await pause(300); await snap(page);
      await page.getByRole('button', { name: 'Start 3 tasks' }).click();
      await page.getByText('0 of 3 done').waitFor(); await page.locator('.column.working li').first().waitFor({ timeout: 20_000 }); await pause(1500); await snap(page);
      await page.getByText('1 of 3 done').waitFor({ timeout: 30_000 }); await theme(page, 'dark'); await page.locator('.column.working li').first().waitFor({ timeout: 20_000 }); await pause(1500); await snap(page);
      const result = page.getByRole('region', { name: 'Result' });
      await result.waitFor({ timeout: 60_000 }); await result.getByRole('region', { name: 'What you asked for' }).waitFor({ timeout: 30_000 }); await pause(500); await snap(page);
      await result.getByRole('button', { name: 'Make a branch…' }).click(); await page.getByLabel('Name of the branch').waitFor(); await pause(300); await snap(page);
      await page.getByRole('dialog').getByRole('button', { name: 'Cancel' }).click();
      await theme(page, 'midnight');
      await result.getByRole('button', { name: 'Take into my folder' }).click(); await result.getByText('The result is in').waitFor(); await pause(400); await snap(page);
    });

    await film('web-settings', 1.6, async (snap) => {
      const views = [['appearance', 'light'], ['models', 'light'], ['usage', 'light'], ['notifications', 'dark'], ['privacy', 'midnight'], ['wellbeing', 'dark'], ['code', 'midnight']];
      await go(page, '/app/', /^Good/); await theme(page, 'light');
      await page.getByRole('button', { name: 'Settings', exact: true }).filter({ visible: true }).first().hover(); await snap(page);
      for (const [part, look] of views) { await go(page, `/app/settings/${part}`, 'Settings'); await theme(page, look); await snap(page); }
    });

    await film('web-knowledge', 1.8, async (snap) => {
      await go(page, '/app/knowledge', 'Knowledge'); await theme(page, 'light');
      await page.getByLabel('Name of a new collection').fill('Handbook');
      await page.getByRole('button', { name: 'Create', exact: true }).click();
      await page.getByRole('button', { name: 'Write a text' }).click();
      await page.getByLabel('Name of the text').fill('Refund policy');
      await page.getByLabel('Text', { exact: true }).fill('# Refunds\n\nRefunds are paid within 14 days after the request.\nStandard shipping is free on orders over 50 euros.');
      await page.getByRole('button', { name: 'Save the text' }).click();
      await page.getByRole('button', { name: 'Take out: Refund policy' }).waitFor(); await pause(300); await snap(page);
      await page.getByRole('button', { name: 'Ask about it' }).click();
      await page.getByText('Answers come only from Handbook').waitFor(); await pause(250);
      await send(page, 'When are refunds paid?'); await answered(page, 1); await snap(page);
      await page.getByRole('button', { name: /^Source 1: Refund policy/ }).first().click();
      await page.getByRole('dialog', { name: 'Source 1' }).waitFor(); await pause(350); await snap(page);
      await page.getByRole('dialog').getByRole('button', { name: 'Close' }).click();
      await theme(page, 'dark'); await pause(250);
      await send(page, 'Which volcanoes erupted yesterday?');
      await page.getByText(/Nothing in “Handbook” fits this question/).waitFor(); await pause(350); await snap(page);
    });

    await film('web-pilot', 1.8, async (snap) => {
      await page.evaluate(() => fetch('/api/pilot', { method: 'DELETE' }));
      await go(page, '/app/pilot', 'Pilot'); await theme(page, 'light'); await snap(page);
      await page.getByRole('button', { name: 'Practise first' }).click();
      await page.getByText('Practice computer: nothing real happens').waitFor(); await pause(300); await snap(page);
      await page.evaluate(() => fetch('/api/pilot', { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ mode: 'auto' }) }));
      await page.getByRole('button', { name: 'Type a request' }).click();
      const goal = page.getByLabel('What to do'), asks = page.getByRole('alert');
      const ask = async (words) => { await goal.pressSequentially(words, { delay: 35 }); await page.getByRole('button', { name: 'Do it' }).click(); };
      /** Says yes until this is there. */
      const until = async (end) => { for (let i = 0; i < 5; i++) { await asks.or(end).first().waitFor(); if (await end.first().isVisible()) return; await snap(page); await page.getByRole('button', { name: 'Yes, do it' }).click(); await pause(400); } };
      await ask('Open Notes, write Buy milk and save it');
      const saved = page.getByText('The note is written and saved.'); await until(saved); await saved.first().waitFor(); await pause(400); await snap(page);
      await theme(page, 'dark'); await page.getByRole('button', { name: 'Start fresh' }).click(); await pause(600);
      await ask('Send a mail to Ann');
      const risky = page.getByText('A spoken yes does not count for this step.'); await until(risky); await pause(1200); await snap(page);
      await asks.getByRole('button', { name: 'No' }).click();
      await page.getByText('The mail is not sent, because you said no.').first().waitFor(); await pause(400); await snap(page);
      await page.getByRole('button', { name: 'Controls' }).click(); await page.getByRole('heading', { name: 'Pilot', level: 1 }).waitFor(); await snap(page);
      await page.evaluate(() => fetch('/api/pilot', { method: 'DELETE' }));
    }, -3);

    // The small window that the desktop app keeps on top. It is the same page, at the same size.
    await film('pilot-small', 1.6, async (snap) => {
      const small = await browser.newContext({ viewport: { width: 400, height: 520 }, deviceScaleFactor: 2 });
      await small.addCookies(await web.cookies());
      const p = await small.newPage();
      const engine = (method, path, body) => page.evaluate(([method, path, body]) => fetch(path, { method, headers: { 'Content-Type': 'application/json' }, body: body && JSON.stringify(body) }).then((r) => r.json()), [method, path, body]);
      await engine('PUT', '/api/pilot', { on: true, practice: true, mode: 'auto', apps: ['Notes', 'Mail'] });
      await p.goto(`${base}/app/pilot/small`); await p.getByRole('button', { name: 'Talk to Pilot' }).waitFor(); await theme(p, 'light'); await pause(900); await snap(p);
      await engine('POST', '/api/pilot/tasks', { goal: 'Send a mail to Ann' });
      await p.getByRole('alert').filter({ hasText: 'Presses “Send” in Mail?' }).waitFor(); await pause(1500); await snap(p);
      await theme(p, 'dark'); await pause(700); await snap(p);
      await p.getByRole('alert').getByRole('button', { name: 'No' }).click(); await p.getByText('The mail is not sent, because you said no.').first().waitFor(); await pause(700); await snap(p);
      await engine('DELETE', '/api/pilot'); await small.close();
    }, 1);

    // Everything is said, and nothing is typed. Only the plan of the model is prepared.
    if (!only.length || only.includes('voice-control')) {
      if (!hears) throw new Error('This recording needs voice input: bash scripts/engines.sh voice');
      await page.evaluate(() => fetch('/api/pilot', { method: 'DELETE' }));
      await voiceFilm(web, 'voice-control', async (p, tell, action, snap) => {
        await go(p, '/app/pilot', 'Pilot'); await theme(p, 'light');
        await p.getByRole('button', { name: 'Practise first' }).click();
        await p.getByText('Practice computer: nothing real happens').waitFor(); await action(); await pause(1500);
        await p.evaluate(() => fetch('/api/pilot', { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ mode: 'auto' }) })); await pause(400);
        await p.getByRole('switch', { name: 'Keep listening' }).click();
        const asks = p.getByRole('alert'), wait = { timeout: 20_000 };
        await tell('Open Notes.', snap);
        await p.getByText(/Notes is open\.|Done\./).first().waitFor(wait);
        await tell('Write milk and bread into my note and save it.');
        const written = p.getByText('The note is written and saved.');
        await asks.or(written).first().waitFor(wait);
        if (await asks.isVisible()) await tell('Yes.', snap);
        await written.first().waitFor(wait);
        await theme(p, 'dark');
        await tell('Send a mail to Ann.');
        await asks.filter({ hasText: 'Opens Mail?' }).or(asks.filter({ hasText: 'in Mail?' })).first().waitFor(wait);
        if (!await asks.filter({ hasText: 'Presses “Send” in Mail?' }).isVisible()) await tell('Yes.');
        await asks.filter({ hasText: 'Presses “Send” in Mail?' }).waitFor(wait); await snap();
        await tell('No.', snap);
        await p.getByText('The mail is not sent, because you said no.').first().waitFor(wait);
        await tell('Stop listening.');
        await p.getByText('Press and say what to do').waitFor(wait);
      }, 0);
    }

    await film('web-agents', 1.7, async (snap) => {
      await go(page, '/app/agents', 'Agents'); await theme(page, 'light');
      await page.getByLabel('Agent role').selectOption('engineer');
      const active = page.getByRole('region', { name: 'Active agent run' });
      const start = async (goal, mode) => { await page.getByLabel('Goal').fill(goal); await page.getByRole('radio', { name: mode }).check(); await snap(page); await page.getByRole('button', { name: 'Run agent' }).click(); };
      const see = async () => { await active.evaluate((el) => el.scrollIntoView({ block: 'start' })); await pause(250); await snap(page); };
      await start('Refuse an empty name in greet.js.', 'Ask first');
      await active.getByRole('button', { name: 'Approve' }).waitFor(); await see();
      await active.getByRole('button', { name: 'Approve' }).click(); await active.getByText('refuses an empty one').first().waitFor(); await see();
      await theme(page, 'midnight'); await page.getByRole('heading', { name: 'Agents', level: 1 }).evaluate((el) => el.scrollIntoView());
      await start('Write a README for this project.', 'Auto');
      await theme(page, 'dark');
      await active.getByText('one line for each module').first().waitFor(); await see();
    });

    await film('web-code-review', 1.8, async (snap) => {
      await go(page, '/app/code-review', 'Code review'); await theme(page, 'light'); await snap(page);
      await page.getByRole('button', { name: 'Review', exact: true }).click();
      const finding = page.locator('.finding');
      await finding.waitFor();
      const see = async () => { await finding.evaluate((el) => el.scrollIntoView({ block: 'center' })); await pause(250); await snap(page); };
      await see(); await theme(page, 'dark'); await see();
      await finding.getByRole('button', { name: 'Apply' }).click(); await finding.getByText('applied', { exact: true }).waitFor(); await see();
    });

    await film('web-create', 1.8, async (snap) => {
      for (const name of ['light', 'dark', 'midnight']) { await go(page, '/app/create', 'Create'); await theme(page, name); await snap(page); }
      await page.goto(`${base}/app/carousel/index.html`); await pause(900); await snap(page);
    });

    await film('web-space-mcp', 1.5, async (snap) => {
      await go(page, '/app/space', 'Space'); await theme(page, 'light'); await snap(page);
      await go(page, '/app/more', 'All tools'); await snap(page);
      await go(page, '/app/plugins', /Tool|Plugins|Connect/); await theme(page, 'dark'); await snap(page);
      await go(page, '/app/models', /Models/); await theme(page, 'midnight'); await snap(page);
    });

    await film('desktop-app', 1.8, async (snap) => {
      const inside = await web.newPage(), outside = await browser.newPage({ viewport: { width: 1120, height: 740 }, deviceScaleFactor: 1.5 });
      await tidy(inside); await inside.setViewportSize({ width: 1072, height: 656 });
      for (const [name, path, heading] of [['light', chat, /./], ['light', '/app/agents', 'Agents'], ['light', '/app/settings/desktop', 'Settings'], ['dark', chat, /./], ['midnight', '/app/code-review', 'Code review']]) {
        await go(inside, path, heading); await theme(inside, name); await pause(500);
        const dark = name === 'dark' || name === 'midnight'; // the app refuses to be shown in a frame of another page, so the window has a picture of it
        const bg = name === 'midnight' ? '#070b14' : name === 'dark' ? '#0f1115' : '#dfe3ea';
        const bar = name === 'midnight' ? '#131b2e' : name === 'dark' ? '#26272b' : '#eceef1';
        await outside.setContent(`<body style="margin:0;height:100vh;display:grid;place-items:center;background:${bg}"><div style="border-radius:12px;overflow:hidden;box-shadow:0 0 0 1px ${dark ? '#3a3d45' : '#c3c8d1'},0 22px 50px rgba(0,0,0,.35)">
          <div style="height:32px;display:flex;align-items:center;gap:8px;padding:0 13px;background:${bar};font:600 13px -apple-system,sans-serif;color:${dark ? '#d5d7db' : '#3c4048'}">${['#ff5f57', '#febc2e', '#28c840'].map((c) => `<span style="width:12px;height:12px;border-radius:50%;background:${c}"></span>`).join('')}<span style="flex:1;text-align:center;margin-right:52px">Eomara AI</span></div>
          <img style="display:block;width:1072px" src="data:image/png;base64,${(await inside.screenshot()).toString('base64')}"></div>`);
        await outside.locator('img').evaluate((el) => el.decode()); await snap(outside);
      }
      await inside.close(); await outside.close();
    });

    // The phone, with the edges of an iPhone: Chrome has none, so they are set here, and the clock and the line at the bottom are drawn.
    await film('pwa-phone', 1.5, async (snap) => {
      const phone = await browser.newContext({ viewport: { width: 393, height: 852 }, isMobile: true, hasTouch: true, deviceScaleFactor: 2 });
      // Another name for this computer, as a real phone has one, so the app knows that it is not at the computer itself.
      const away = base.replace('localhost', 'mac.localhost');
      const p = await phone.newPage();
      await p.goto(`${away}/app/`);
      await p.evaluate(() => fetch('/api/auth/login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email: 'demo@example.com', password: 'made-up-for-the-recording' }) }));
      const go = async (page, path, heading) => { await visit(page, away, path); await page.getByRole('heading', { name: heading }).filter({ visible: true }).first().waitFor(); await pause(400); };
      await tidy(p);
      await p.addInitScript(() => addEventListener('DOMContentLoaded', () => {
        document.documentElement.style.setProperty('--safe-t', '59px'); document.documentElement.style.setProperty('--safe-b', '34px');
        const edges = document.createElement('div');
        edges.style.cssText = 'position:fixed;inset:0;z-index:9999;pointer-events:none;color:var(--text);font:600 16px -apple-system,sans-serif';
        edges.innerHTML = '<span style="position:absolute;top:19px;left:50px">9:41</span><span style="position:absolute;top:11px;left:50%;width:124px;height:36px;margin-left:-62px;border-radius:18px;background:#000"></span><span style="position:absolute;top:22px;right:34px;width:25px;height:12px;border-radius:4px;background:currentColor"></span><span style="position:absolute;bottom:8px;left:50%;width:138px;height:5px;margin-left:-69px;border-radius:3px;background:currentColor"></span>';
        document.body.append(edges);
      }));
      const tab = async (name) => { await p.locator('.tabbar a', { hasText: name }).click(); await pause(450); await snap(p); };
      await p.goto(`${away}/app/`); // signed in now, and with the edges of a phone
      await go(p, '/app/', /^Good/); await theme(p, 'light'); await snap(p);
      await visit(p, away, chat); await answered(p, 1); await theme(p, 'light'); await pause(500); await snap(p);
      await level(p); await snap(p); await p.keyboard.press('Escape'); await p.keyboard.press('Escape');
      await tab('Projects'); await tab('Code'); await theme(p, 'dark'); await tab('Artifacts'); await tab('Chat');
      await p.getByRole('button', { name: 'Open menu' }).filter({ visible: true }).click(); await pause(500); await snap(p);
      await go(p, '/app/more', 'All tools'); await snap(p);
      // Pilot works at the Mac, and the phone answers its question.
      const mac = (method, path, body) => page.evaluate(([method, path, body]) => fetch(path, { method, headers: { 'Content-Type': 'application/json' }, body: body && JSON.stringify(body) }).then((r) => r.json()), [method, path, body]);
      await mac('PUT', '/api/pilot', { on: true, practice: true, mode: 'auto', apps: ['Notes', 'Mail'] });
      await mac('POST', '/api/pilot/tasks', { goal: 'Send a mail to Ann' });
      await visit(p, away, '/app/pilot/live');
      const asks = p.getByRole('alert').filter({ hasText: 'Presses “Send” in Mail?' });
      await asks.waitFor({ timeout: 15_000 }); await theme(p, 'dark'); await pause(1200); await snap(p);
      await asks.getByRole('button', { name: 'No' }).click();
      await p.getByText('The mail is not sent, because you said no.').first().waitFor(); await pause(700); await snap(p);
      await mac('DELETE', '/api/pilot');
      await go(p, '/app/settings', 'Settings'); await theme(p, 'light'); await snap(p);
      await phone.close();
    }, 1);

    await film('vscode-extension', 1.7, (snap) => vscode(browser, snap));

    await film('cli-tui', 1.8, async (snap) => {
      const tp = await browser.newPage({ viewport: { width: 980, height: 660 }, deviceScaleFactor: 1.5 });
      const termHtml = (theme, title, lines) => {
        const dark = theme === 'dark';
        return `<!doctype html><html><head><style>
          *{box-sizing:border-box;margin:0;padding:0}
          body{height:100vh;background:${dark ? '#0b0d12' : '#e2e8f0'};display:grid;place-items:center;padding:24px;font-family:ui-monospace,SFMono-Regular,Menlo,monospace}
          .term{width:100%;height:100%;border-radius:12px;overflow:hidden;display:flex;flex-direction:column;
            background:${dark ? '#14171f' : '#ffffff'};color:${dark ? '#e5e7eb' : '#1e293b'};
            border:1px solid ${dark ? '#2d3340' : '#cbd5e1'};box-shadow:0 20px 50px rgba(0,0,0,${dark ? '.5' : '.18'})}
          .bar{height:34px;background:${dark ? '#1e222d' : '#f1f5f9'};display:flex;align-items:center;padding:0 12px;gap:8px;border-bottom:1px solid ${dark ? '#2d3340' : '#e2e8f0'}}
          .tl{width:11px;height:11px;border-radius:50%}.r{background:#ff5f56}.y{background:#ffbd2e}.g{background:#27c93f}
          .t{flex:1;text-align:center;font-family:-apple-system,sans-serif;font-size:12px;color:${dark ? '#9ca3af' : '#475569'};margin-right:42px}
          pre{flex:1;padding:16px 20px;font-size:13px;line-height:1.5;white-space:pre-wrap;overflow:hidden}
          .c{color:${dark ? '#38bdf8' : '#0284c7'}}.ok{color:${dark ? '#4ade80' : '#15803d'}}.dim{color:${dark ? '#94a3b8' : '#64748b'}}.hi{color:${dark ? '#fbbf24' : '#b45309'};font-weight:700}.bad{color:${dark ? '#f87171' : '#b91c1c'}}.b{font-weight:700}
        </style></head><body><div class="term"><div class="bar"><span class="tl r"></span><span class="tl y"></span><span class="tl g"></span><div class="t">${title}</div></div><pre>${lines}</pre></div></body></html>`;
      };
      const shown = async (theme, title, content) => { await tp.setContent(termHtml(theme, title, content)); await tp.waitForTimeout(150); await snap(tp); };
      const lines = async (...all) => { let text = ''; for (const l of all) text += `${await command(`eomara ${l.map((a) => (/[ ?]/.test(a) ? `"${a}"` : a)).join(' ')}`, l)}\n`; return text; };
      git('checkout', '-q', 'greet.js'); // an agent may have changed it in another recording
      const models = await lines(['models'], ['effort', 'high'], ['effort']);
      const asked = await lines(['ask', '--agent', 'engineer', '--mode', 'auto', '--effort', 'high', '--workflow', 'Add a discount in percent to the invoice.']);
      const usage = await lines(['usage', '--days', '7'], ['effort', '--reset']);
      await shown('dark', 'eomara: models, effort and usage', models + usage);
      await shown('dark', 'eomara ask: plan, work, check', asked);
      const tui = terminal(join(root, 'target/release/eomara'), ['chat']);
      const look = (theme) => shown(theme, 'eomara chat', tui.html());
      try {
        await tui.until('/workflow GOAL'); await look('light');
        tui.type('/effort high\r'); await tui.until('[high]');
        tui.type('Which rate limit suits an API with many tenants?\r'); await tui.until('let requests through'); await pause(500); await look('light');
        tui.type('/auto Refuse an empty name in greet.js.\r'); await tui.until('refuses an empty one'); await pause(500); await look('dark');
        tui.type('/effort extra'); await pause(300); await look('dark');
      } finally { tui.end(); }
      await tp.close();
    });

    // Social-media-ready MP4 videos for each app surface (H.264, fast-start, branded intro/outro).
    if (!only.length || only.includes('social')) {
      await socialVideo(browser, 'social-web-app', {
        width: 1180, height: 740,
        badge: 'Web App · Light, Dark & Midnight',
        title: 'Local-First AI Chat, Agents & Studio',
        subtitle: 'Streaming chat with Mermaid diagrams, Effort controls, autonomous coding agents, Teams, Knowledge RAG, Code Review & Create Studio.',
        sources: ['web-chat', 'web-effort', 'web-agents', 'web-team', 'web-knowledge', 'web-code-review', 'web-create'],
        secondsPerFrame: 1.25,
      });
      await socialVideo(browser, 'social-desktop-app', {
        width: 1120, height: 740,
        badge: 'Desktop App · macOS & Windows',
        title: 'Native Tauri Desktop App',
        subtitle: 'Single Rust daemon with menu bar controls, global shortcut, auto-updates, and Light, Dark & Midnight themes.',
        sources: ['desktop-app'],
        secondsPerFrame: 2.0,
      });
      await socialVideo(browser, 'social-mobile-pwa', {
        width: 393, height: 852, deviceScaleFactor: 1.5,
        badge: 'Mobile PWA · iOS & Android',
        title: 'Floating Liquid Glass Nav & Remote Safety Switch',
        subtitle: 'Installable mobile PWA with effort controls, multi-theme support, and live Pilot approvals from your phone.',
        sources: ['pwa-phone'],
        secondsPerFrame: 1.4,
      });
      await socialVideo(browser, 'social-vscode-extension', {
        width: 1080, height: 700,
        badge: 'VS Code Extension · Dark+ & Light+',
        title: 'Local & Cloud AI Coding Right in VS Code',
        subtitle: 'Chat, Auto & Turbo agent modes, Effort selector, Plan-Work-Check workflows, Knowledge collections, and inline code review.',
        sources: ['vscode-extension'],
        secondsPerFrame: 1.7,
      });
      await socialVideo(browser, 'social-cli-tui', {
        width: 980, height: 660,
        badge: 'CLI & Terminal TUI · Dark & Light',
        title: 'Autonomous Agents & Interactive Chat in Your Terminal',
        subtitle: 'Run eomara chat, eomara ask --workflow, eomara review, eomara team, and MCP server directly from the shell.',
        sources: ['cli-tui'],
        secondsPerFrame: 2.0,
      });
    }

    // The pictures at the top of README.md and of its part about the phone, put together from the stills.
    if (!only.length || only.includes('hero')) {
      const still = (name, n) => { const file = stillsOf(name)[n]; if (!file) throw new Error(`Record ${name} first, with the same RECORD_KEEP`); return `data:image/png;base64,${readFileSync(file).toString('base64')}`; };
      const picture = async (name, width, height, body) => {
        const p = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1.5 });
        await p.setContent(`<style>*{box-sizing:border-box}body{margin:0;height:100vh;position:relative;overflow:hidden;background:radial-gradient(circle at 18% 12%,#dbe7ff,transparent 48%),radial-gradient(circle at 88% 88%,#e6dcff,transparent 50%),#f3f6fc}
          .win,.phone{position:absolute;overflow:hidden;box-shadow:0 0 0 1px rgba(15,17,21,.16),0 26px 60px rgba(20,30,60,.28)}.win{border-radius:14px}.phone{border-radius:40px;border:7px solid #15171c;background:#15171c}.phone img{border-radius:33px}img{display:block;width:100%}</style>${body}`);
        await p.evaluate(() => Promise.all([...document.images].map((i) => i.decode())));
        await p.screenshot({ path: join(outDir, `${name}.jpg`), type: 'jpeg', quality: 86 });
        await p.close(); console.log(`${name}.jpg`);
      };
      await picture('hero', 1280, 720, `<div class="win" style="left:44px;top:44px;width:800px"><img src="${still('web-chat', 2)}"></div>
        <div class="win" style="left:420px;top:236px;width:700px"><img src="${still('web-pilot', 5)}"></div>
        <div class="phone" style="right:44px;top:92px;width:262px"><img src="${still('pwa-phone', 1)}"></div>`);
      await picture('phones', 1280, 640, [1, 4, 5, 9].map((n, i) => `<div class="phone" style="left:${52 + i * 301}px;top:32px;width:273px"><img src="${still('pwa-phone', n)}"></div>`).join(''));
    }

    await web.close();
  } finally {
    await browser.close();
  }
}

try {
  await run();
} finally {
  engine.kill('SIGTERM');
  demo.close(); demo.closeAllConnections();
  rmSync(work, { recursive: true, force: true });
}
