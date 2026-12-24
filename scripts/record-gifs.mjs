#!/usr/bin/env node
// Records the GIFs of README.md into docs/assets, in light and dark: node scripts/record-gifs.mjs [name...]
// It uses the real app, the real page of the VS Code extension, and a stand-in for Ollama with prepared answers.
// The engine is a separate one with its own data and ports. Build first: cargo build --release, and npm run build in packages/ui.
import { execFileSync, spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const { chromium } = createRequire(join(root, 'packages/ui/package.json'))('@playwright/test');
const only = process.argv.slice(2);
const work = realpathSync(mkdtempSync('/tmp/eomara-gifs-'));
const outDir = join(root, 'docs/assets');
const PORT = 5455, MODEL_PORT = 5456, MODEL = 'qwen3.5:9b';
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
git('init', '-q', '-b', 'main'); git('add', '.'); git('commit', '-qm', 'First version');
writeFileSync(join(repo, 'invoice.js'), invoice(WRONG));

// ---- The stand-in for Ollama ----

const ANSWERS = [
  [/travel/i, 'Everything stays on this computer:\n\n```mermaid\nflowchart LR\n  you["You"] --> app["Web app"]\n  app --> engine["Engine (Rust)"]\n  engine --> model["Ollama"]\n  engine --> db[("SQLite")]\n```\n\nThe **engine** checks your sign-in, adds the context, and streams the answer of the model back word by word. The chat is saved in one local database file.'],
  [/leave/i, 'By default, **nothing**. A message goes to a cloud only when:\n\n1. you stored a key for that company, and\n2. you chose one of its models, such as `anthropic/…`.\n\nA key alone never moves a local chat.'],
];
const AGENTS = [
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
const demo = createServer(async (req, res) => {
  let raw = '';
  for await (const part of req) raw += part;
  const json = (v) => { res.setHeader('Content-Type', 'application/json'); res.end(JSON.stringify(v)); };
  const all = ['completion', 'thinking', 'vision', 'tools'];
  if (req.url === '/api/version') return json({ version: '0.12.0' });
  if (req.url === '/api/tags') return json({ models: [{ name: MODEL, size: 6.6e9, capabilities: all }, { name: 'gemma3:12b', size: 8.1e9, capabilities: all }] });
  if (req.url === '/api/ps') return json({ models: [{ name: MODEL, context_length: 16384 }] });
  if (req.url === '/api/show') return json({ capabilities: all, model_info: {} });
  if (req.url !== '/api/chat') return json({});
  const body = JSON.parse(raw), said = body.messages.filter((m) => m.role === 'user').map((m) => m.content).join('\n'), last = body.messages.at(-1).content;
  if (!body.stream && !body.format) return json({ model: body.model, message: { role: 'assistant', content: 'How a request travels' }, done: true });
  const line = (message, more = {}) => res.write(JSON.stringify({ model: body.model, message: { role: 'assistant', content: '', ...message }, done: false, ...more }) + '\n');
  if (body.format) {
    line({ content: JSON.stringify({ findings: !said.includes(WRONG.trim()) ? [] : [{ line: 3, end_line: 3, severity: 'high', category: 'correctness', title: 'The tax rate is added to the amount', explanation: 'The rate itself, such as 0.2, is added once more after the tax. Every total is too high.', original: WRONG, replacement: RIGHT }] }) });
  } else if (body.tools) {
    const task = AGENTS.find((a) => a.goal.test(said)) ?? AGENTS[0];
    const step = task.steps[body.messages.filter((m) => m.role === 'tool').length];
    await pause(250);
    if (step) line({ tool_calls: [{ function: { name: step[0], arguments: step[1] } }] }); else line({ content: task.answer });
  } else for (const word of (ANSWERS.find(([asked]) => asked.test(last))?.[1] ?? 'Done.').split(/(?<= |\n)/)) { line({ content: word }); await pause(12); }
  line({}, { done: true, done_reason: 'stop', eval_count: 96, total_duration: 2.4e9 });
  res.end();
}).listen(MODEL_PORT, '127.0.0.1');

// The app only looks whether the files of the picture engine are there. Nothing is made with it here.
const media = join(work, 'media');
for (const file of ['bin/sd-server', ...readFileSync(join(root, 'crates/eomara-core/src/media.rs'), 'utf8').matchAll(/"([a-z_0-9]+\/[^" ]+\.(?:gguf|safetensors))"/g)].map((f) => (typeof f === 'string' ? f : `models/${f[1]}`))) {
  mkdirSync(dirname(join(media, file)), { recursive: true });
  writeFileSync(join(media, file), '#!/bin/sh\n', { mode: 0o755 });
}

const engine = spawn(join(root, 'target/release/eomarad'), {
  stdio: 'ignore',
  env: { ...process.env, HOME: join(work, 'home'), EOMARA_DATA: join(work, 'data'), EOMARA_PORT: String(PORT), OLLAMA_URL: `http://127.0.0.1:${MODEL_PORT}`, EOMARA_MODEL: MODEL, EOMARA_ENGINE: media, EOMARA_WEB: join(root, 'packages/ui/dist') },
});

// ---- Helpers ----

/** Takes pictures with snap() while it runs, and makes the GIF of them. */
async function gif(name, seconds, scenes) {
  if (only.length && !only.includes(name)) return;
  const dir = join(work, 'frames', name), frames = [];
  mkdirSync(dir, { recursive: true });
  await scenes(async (page) => {
    await page.evaluate(() => Promise.all(document.getAnimations().filter((a) => a.effect?.getTiming().iterations !== Infinity).map((a) => a.finished.catch(() => {}))));
    const file = join(dir, `f${String(frames.length).padStart(3, '0')}.png`);
    await page.screenshot({ path: file });
    frames.push(file);
  });
  execFileSync('swift', [join(root, 'scripts/pngs-to-gif.swift'), join(outDir, `${name}.gif`), String(seconds), ...frames], { stdio: 'inherit' });
  console.log(`${name}.gif: ${frames.length} pictures`);
}
const theme = async (page, name) => { await page.evaluate((t) => { document.documentElement.dataset.theme = t; }, name); await pause(350); }; // a diagram is drawn again
const go = async (page, path, heading) => { await page.goto(base + path); await page.getByRole('heading', { name: heading }).filter({ visible: true }).first().waitFor(); await pause(400); };
const send = async (page, text) => {
  await page.locator('.composer textarea').fill(text);
  await page.getByRole('button', { name: 'Send' }).click();
};
const answered = async (page, count) => { await page.getByRole('article', { name: 'Eomara AI', exact: true }).nth(count - 1).waitFor(); await pause(700); };
/** The words on the page show the folder of the recording, which nobody needs to see. */
const tidy = (page) => page.addInitScript((from) => {
  new MutationObserver(() => {
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (walk.nextNode()) if (walk.currentNode.data.includes(from)) walk.currentNode.data = walk.currentNode.data.replaceAll(from, '~/code');
  }).observe(document, { childList: true, subtree: true, characterData: true });
}, work);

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
  const page = await browser.newPage({ viewport: { width: 1080, height: 700 } });
  await page.setContent(vscodeWindow(sidebar));
  const side = page.frames()[1];
  await side.waitForSelector('#text');
  const look = async (name) => { for (const f of [page, side]) await f.evaluate(([css, name]) => { document.getElementById('vars').textContent = css; document.body.classList.toggle('light', name === 'light'); }, [varsOf(name), name]); };
  const code = (html) => page.locator('.code').evaluate((el, html) => { el.innerHTML = html; }, html);
  let state = { type: 'all', busy: false, error: '', model: '', models: [MODEL, 'gemma3:12b', 'anthropic/claude-opus-5-6', 'openai/gpt-5'], defaultModel: MODEL, canThink: true, openFile: 'invoice.js, 4 lines', voiceReady: true, attachments: [], plan: false, steps: [], wait: null, messages: [] };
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
  await side.getByRole('menuitemradio', { name: /^Auto/ }).click(); await type(task.content); await snap(page);
  await type(''); await show({ busy: true, messages: [question, answer, task], steps: [{ tool: 'read_file', detail: 'invoice.js' }, { tool: 'edit_file', detail: 'invoice.js' }, { tool: 'write_file', detail: 'invoice.test.js' }] });
  await code(CODE(right, 'fixed')); await snap(page);
  await show({ busy: false, steps: [], messages: [question, answer, task, done] }); await snap(page);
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
  const browser = await chromium.launch({ channel: 'chrome' });
  try {
    const web = await browser.newContext({ viewport: { width: 1180, height: 740 } });
    web.setDefaultTimeout(8000);
    const page = await web.newPage();
    await tidy(page);
    await page.goto(`${base}/app/`);
    await page.evaluate(() => fetch('/api/auth/register', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email: 'demo@example.com', password: 'made-up-for-the-recording' }) }));
    const token = readFileSync(join(work, 'data/cli.token'), 'utf8').trim();
    const added = await fetch(`${base}/api/workspace/folders`, { method: 'POST', headers: { authorization: `Bearer ${token}`, 'content-type': 'application/json' }, body: JSON.stringify({ path: repo, access: 'write', cloud_allowed: false }) });
    if (!added.ok) throw new Error(`The folder was not added: ${await added.text()}`);
    await go(page, '/app/', 'Chats');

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
      const second = page.getByRole('article', { name: 'You' }).last();
      await second.getByRole('button', { name: 'Delete message' }).hover(); await snap(page);
      await second.getByRole('button', { name: 'Delete message' }).click(); await page.getByRole('dialog').waitFor(); await snap(page);
      await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click(); await page.getByRole('dialog').waitFor({ state: 'detached' }); await pause(500); await snap(page);
    };
    await gif('web-chat', 1.6, chatScenes);
    if (!recorded) await chatScenes(async () => {});
    const chat = new URL(page.url()).pathname;

    await gif('web-agents', 1.7, async (snap) => {
      await go(page, '/app/agents', 'Agents'); await theme(page, 'light');
      await page.getByLabel('Agent role').selectOption('engineer');
      const active = page.getByRole('region', { name: 'Active agent run' });
      const start = async (goal, mode) => { await page.getByLabel('Goal').fill(goal); await page.getByRole('radio', { name: mode }).check(); await snap(page); await page.getByRole('button', { name: 'Run agent' }).click(); };
      const see = async () => { await active.evaluate((el) => el.scrollIntoView({ block: 'start' })); await pause(250); await snap(page); };
      await start('Refuse an empty name in greet.js.', 'Ask first');
      await active.getByRole('button', { name: 'Approve' }).waitFor(); await see();
      await active.getByRole('button', { name: 'Approve' }).click(); await active.getByText('refuses an empty one').first().waitFor(); await see();
      await theme(page, 'dark'); await page.getByRole('heading', { name: 'Agents', level: 1 }).evaluate((el) => el.scrollIntoView());
      await start('Write a README for this project.', 'Auto');
      await active.getByText('one line for each module').first().waitFor(); await see();
    });

    await gif('web-code-review', 1.8, async (snap) => {
      await go(page, '/app/code', 'Code review'); await theme(page, 'light'); await snap(page);
      await page.getByRole('button', { name: 'Review', exact: true }).click();
      const finding = page.locator('.finding');
      await finding.waitFor();
      const see = async () => { await finding.evaluate((el) => el.scrollIntoView({ block: 'center' })); await pause(250); await snap(page); };
      await see(); await theme(page, 'dark'); await see();
      await finding.getByRole('button', { name: 'Apply' }).click(); await finding.getByText('applied', { exact: true }).waitFor(); await see();
    });

    await gif('web-create', 1.8, async (snap) => {
      for (const name of ['light', 'dark']) { await go(page, '/app/create', 'Create'); await theme(page, name); await snap(page); }
      await page.goto(`${base}/app/carousel/index.html`); await pause(900); await snap(page);
    });

    await gif('web-space-mcp', 1.5, async (snap) => {
      await go(page, '/app/space', 'Space'); await theme(page, 'light'); await snap(page);
      await page.locator('.sidebar nav a', { hasText: 'More' }).click(); await pause(450); await snap(page);
      await go(page, '/app/plugins', /Tool|Plugins|Connect/); await theme(page, 'dark'); await snap(page);
      await go(page, '/app/models', /Models/); await theme(page, 'midnight'); await snap(page);
    });

    await gif('desktop-app', 1.8, async (snap) => {
      const inside = await web.newPage(), outside = await browser.newPage({ viewport: { width: 1120, height: 740 } });
      await tidy(inside); await inside.setViewportSize({ width: 1072, height: 656 });
      for (const [name, path, heading] of [['light', chat, /./], ['light', '/app/agents', 'Agents'], ['dark', chat, /./], ['dark', '/app/code', 'Code review']]) {
        await go(inside, path, heading); await theme(inside, name); await pause(500);
        const dark = name === 'dark'; // the app refuses to be shown in a frame of another page, so the window has a picture of it
        await outside.setContent(`<body style="margin:0;height:100vh;display:grid;place-items:center;background:${dark ? '#0f1117' : '#dfe3ea'}"><div style="border-radius:12px;overflow:hidden;box-shadow:0 0 0 1px ${dark ? '#3a3d45' : '#c3c8d1'},0 22px 50px rgba(0,0,0,.35)">
          <div style="height:32px;display:flex;align-items:center;gap:8px;padding:0 13px;background:${dark ? '#26272b' : '#eceef1'};font:600 13px -apple-system,sans-serif;color:${dark ? '#d5d7db' : '#3c4048'}">${['#ff5f57', '#febc2e', '#28c840'].map((c) => `<span style="width:12px;height:12px;border-radius:50%;background:${c}"></span>`).join('')}<span style="flex:1;text-align:center;margin-right:52px">Eomara AI</span></div>
          <img style="display:block" src="data:image/png;base64,${(await inside.screenshot()).toString('base64')}"></div>`);
        await outside.locator('img').evaluate((el) => el.decode()); await snap(outside);
      }
      await inside.close(); await outside.close();
    });

    // The phone, with the edges of an iPhone: Chrome has none, so they are set here, and the clock and the line at the bottom are drawn.
    await gif('pwa-ios-nav', 1.5, async (snap) => {
      const phone = await browser.newContext({ viewport: { width: 393, height: 852 }, isMobile: true, hasTouch: true, deviceScaleFactor: 1.5, storageState: await web.storageState() });
      const p = await phone.newPage();
      await tidy(p);
      await p.addInitScript(() => addEventListener('DOMContentLoaded', () => {
        document.documentElement.style.setProperty('--safe-t', '59px'); document.documentElement.style.setProperty('--safe-b', '34px');
        const edges = document.createElement('div');
        edges.style.cssText = 'position:fixed;inset:0;z-index:9999;pointer-events:none;color:var(--text);font:600 16px -apple-system,sans-serif';
        edges.innerHTML = '<span style="position:absolute;top:19px;left:50px">9:41</span><span style="position:absolute;top:11px;left:50%;width:124px;height:36px;margin-left:-62px;border-radius:18px;background:#000"></span><span style="position:absolute;top:22px;right:34px;width:25px;height:12px;border-radius:4px;background:currentColor"></span><span style="position:absolute;bottom:8px;left:50%;width:138px;height:5px;margin-left:-69px;border-radius:3px;background:currentColor"></span>';
        document.body.append(edges);
      }));
      const tab = async (name) => { await p.locator('.tabbar a', { hasText: name }).click(); await pause(450); await snap(p); };
      await go(p, '/app/', 'Chats'); await theme(p, 'light'); await snap(p);
      await go(p, chat, /./); await theme(p, 'light'); await pause(500); await snap(p);
      await tab('Create'); await theme(p, 'dark'); await tab('Agents'); await tab('Space'); await tab('More');
      await phone.close();
    });

    await gif('vscode-extension', 1.7, (snap) => vscode(browser, snap));

    await gif('cli-tui', 1.8, async (snap) => {
      const tp = await browser.newPage({ viewport: { width: 980, height: 600 } });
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
          pre{flex:1;padding:18px 20px;font-size:13.5px;line-height:1.58;white-space:pre-wrap}
          .c{color:${dark ? '#38bdf8' : '#0284c7'}}.ok{color:${dark ? '#4ade80' : '#15803d'}}.dim{color:${dark ? '#94a3b8' : '#64748b'}}.hi{color:${dark ? '#fbbf24' : '#b45309'};font-weight:700}
        </style></head><body><div class="term"><div class="bar"><span class="tl r"></span><span class="tl y"></span><span class="tl g"></span><div class="t">${title}</div></div><pre>${lines}</pre></div></body></html>`;
      };
      const setupLines = `<span class="c">$ bash scripts/setup-cli.sh --folder . --write</span>
Building eomara CLI...
<span class="ok">Installed CLI at: ~/.local/bin/eomara</span>
Engine: ok (default model: qwen3.5:9b)
<span class="ok">Authorized folder (read/write): /Users/dev/eomaraai</span>

<span class="c">$ eomara ask --agent engineer --mode auto "Add unit tests for viewport.ts"</span>
<span class="dim">· read_file packages/ui/src/shell/viewport.ts [auto]</span>
<span class="dim">· write_file packages/ui/src/shell/viewport.test.ts [auto]</span>
<span class="dim">· run_command npm test [auto · sandboxed]</span>
<span class="ok">Added viewport.test.ts and verified all 73 tests pass.</span>`;

      const tuiLines = `<span class="hi">Eomara AI</span>  qwen3.5:9b  /Users/dev/eomaraai  <span class="ok">[turbo]</span> <span class="c">[think]</span> [1 file(s)]
───────────────────────────────────────────────────────────────────────────────
<span class="c">&gt; /attach packages/ui/src/styles.css</span>
<span class="dim">Attached packages/ui/src/styles.css.</span>

<span class="c">&gt; /turbo Fix the iOS PWA bottom nav safe-area offset and run tests</span>
<span class="dim">· edit_file packages/ui/src/styles.css [auto]</span>
<span class="dim">· edit_file packages/ui/src/shell/viewport.ts [auto]</span>
<span class="dim">· run_command npm test [auto · sandboxed]</span>
Updated .tabbar bottom offset and trackKeyboard(). All tests passed.

┌─────────────────────────────────────────────────────────────────────────────┐
│ /review                                                                     │
└─────────────────────────────────────────────────────────────────────────────┘
<span class="dim">/auto · /turbo · /attach · /think · /review · /model · /mode · /help</span>`;

      for (const [theme, title, content] of [
        ['dark', 'eomara CLI — Setup & Auto Mode (Dark)', setupLines],
        ['dark', 'eomara chat — Interactive TUI (Dark)', tuiLines],
        ['light', 'eomara CLI — Setup & Auto Mode (Light)', setupLines],
        ['light', 'eomara chat — Interactive TUI (Light)', tuiLines],
      ]) {
        await tp.setContent(termHtml(theme, title, content));
        await tp.waitForTimeout(150);
        await snap(tp);
      }
      await tp.close();
    });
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
