#!/usr/bin/env node
// Records updated Light & Dark theme GIFs for Web, PWA, Desktop, VS Code extension, and CLI into docs/assets/.
// Runs against an isolated temporary eomarad + fake-ollama instance (never touches ~/.local/share/eomara).
import { execFileSync, spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const require = createRequire(join(root, 'packages/ui/package.json'));
const { chromium } = require('@playwright/test');

const work = mkdtempSync('/tmp/eomara-gifs-');
const framesRoot = join(work, 'frames');
mkdirSync(framesRoot, { recursive: true });
const outDir = join(root, 'docs/assets');
mkdirSync(outDir, { recursive: true });

const port = 5455;
const ollamaPort = 5456;
const baseUrl = `http://127.0.0.1:${port}`;
const repoDir = join(work, 'demo-repo');
mkdirSync(repoDir, { recursive: true });

// Create a small demo git repo for Agents and Code Review showcases
const git = (...a) => execFileSync('git', ['-c', 'user.name=Dev', '-c', 'user.email=dev@example.com', '-c', 'commit.gpgsign=false', ...a], { cwd: repoDir });
writeFileSync(join(repoDir, 'notes.txt'), 'start\nhello world\n');
writeFileSync(join(repoDir, 'app.ts'), 'export function greet(name: string) {\n  return `Hello, ${name}!`;\n}\n');
git('init', '-q');
git('add', '.');
git('commit', '-qm', 'initial commit');
writeFileSync(join(repoDir, 'notes.txt'), 'start\nteh end\n');

const kids = [
  spawn(process.execPath, [join(root, 'packages/ui/e2e/fake-ollama.mjs'), String(ollamaPort)], { stdio: 'ignore' }),
  spawn(join(root, 'target/release/eomarad'), {
    stdio: 'ignore',
    env: {
      ...process.env,
      HOME: join(work, 'home'),
      EOMARA_DATA: join(work, 'data'),
      EOMARA_PORT: String(port),
      OLLAMA_URL: `http://127.0.0.1:${ollamaPort}`,
      EOMARA_MODEL: 'fake:1b',
    },
  }),
];

async function waitReady() {
  for (let i = 0; i < 60; i++) {
    if (await fetch(`${baseUrl}/readyz`).then((r) => r.ok, () => false)) return;
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error('eomarad did not start in time');
}

function makeGif(name, frameFiles, delaySec = 1.1) {
  const out = join(outDir, `${name}.gif`);
  execFileSync('swift', [join(root, 'scripts/pngs-to-gif.swift'), out, String(delaySec), ...frameFiles], { stdio: 'inherit' });
  console.log(`Generated ${out} (${frameFiles.length} frames)`);
}

async function setTheme(page, theme) {
  await page.evaluate((t) => {
    document.documentElement.setAttribute('data-theme', t);
  }, theme);
  await page.waitForTimeout(220);
}

async function snap(page, dir, idx) {
  const file = join(dir, `f${String(idx).padStart(3, '0')}.png`);
  await page.screenshot({ path: file, type: 'png' });
  return file;
}

async function signUp(page) {
  await fetch(`${baseUrl}/api/auth/register`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ email: 'demo@eomara.local', password: 'DemoPassword123!' }),
  }).catch(() => {});
  await page.goto(`${baseUrl}/app/`);
  const email = page.getByLabel('Email');
  if (await email.isVisible({ timeout: 2000 }).catch(() => false)) {
    await email.fill('demo@eomara.local');
    await page.getByLabel('Password', { exact: true }).fill('DemoPassword123!');
    await page.getByRole('button', { name: 'Sign in', exact: true }).click();
    await page.waitForSelector('.composer textarea', { timeout: 10000 });
  }
}

async function authorizeDemoFolder() {
  const token = readFileSync(join(work, 'data/cli.token'), 'utf8').trim();
  await fetch(`${baseUrl}/api/workspace/folders`, {
    method: 'POST',
    headers: { authorization: `Bearer ${token}`, 'content-type': 'application/json' },
    body: JSON.stringify({ path: repoDir, access: 'write', cloud_allowed: false }),
  });
}

async function run() {
  await waitReady();
  const browser = await chromium.launch({ headless: true, channel: 'chrome' });
  try {
    // --- 1. WEB APP GIFs (Desktop 1180x740, Light & Dark) ---
    const webCtx = await browser.newContext({ viewport: { width: 1180, height: 740 }, deviceScaleFactor: 1 });
    const page = await webCtx.newPage();
    await signUp(page);
    await authorizeDemoFolder();

    // 1a. web-chat.gif
    {
      const d = join(framesRoot, 'web-chat'); mkdirSync(d);
      const frames = [];
      await setTheme(page, 'light');
      frames.push(await snap(page, d, frames.length));
      await page.locator('.composer textarea').fill('Draw a mermaid diagram of Eomara AI');
      frames.push(await snap(page, d, frames.length));
      await page.getByRole('button', { name: 'Send' }).click();
      await page.waitForTimeout(1200);
      frames.push(await snap(page, d, frames.length));
      await setTheme(page, 'dark');
      frames.push(await snap(page, d, frames.length));
      await page.locator('.composer textarea').fill('Summarize local-first security guarantees');
      await page.getByRole('button', { name: 'Send' }).click();
      await page.waitForTimeout(1200);
      frames.push(await snap(page, d, frames.length));
      makeGif('web-chat', frames, 1.3);
    }

    // 1b. web-agents.gif (shows Auto & Turbo modes in Light & Dark)
    {
      const d = join(framesRoot, 'web-agents'); mkdirSync(d);
      const frames = [];
      await page.locator('.sidebar nav a', { hasText: 'Agents' }).click();
      await page.waitForTimeout(500);
      await setTheme(page, 'light');
      frames.push(await snap(page, d, frames.length));
      const autoBtn = page.getByText('Auto', { exact: true }).first();
      const turboBtn = page.getByText('Turbo', { exact: true }).first();
      if (await autoBtn.isVisible().catch(() => false)) {
        await autoBtn.click().catch(() => {});
        await page.waitForTimeout(250);
        frames.push(await snap(page, d, frames.length));
        await setTheme(page, 'dark');
        await turboBtn.click().catch(() => {});
        await page.waitForTimeout(250);
        frames.push(await snap(page, d, frames.length));
      } else {
        await setTheme(page, 'dark');
        frames.push(await snap(page, d, frames.length));
      }
      const goal = page.locator('textarea').first();
      if (await goal.isVisible().catch(() => false)) {
        await goal.fill('write auto-demo.txt: created in Turbo mode');
        frames.push(await snap(page, d, frames.length));
      }
      makeGif('web-agents', frames, 1.4);
    }

    // 1c. web-code-review.gif
    {
      const d = join(framesRoot, 'web-code-review'); mkdirSync(d);
      const frames = [];
      await page.goto(`${baseUrl}/app/space/code`);
      await page.waitForTimeout(500);
      await setTheme(page, 'light');
      frames.push(await snap(page, d, frames.length));
      await setTheme(page, 'dark');
      frames.push(await snap(page, d, frames.length));
      makeGif('web-code-review', frames, 1.5);
    }

    // 1d. web-create.gif
    {
      const d = join(framesRoot, 'web-create'); mkdirSync(d);
      const frames = [];
      await page.locator('.sidebar nav a', { hasText: 'Create' }).click();
      await page.waitForTimeout(500);
      await setTheme(page, 'light');
      frames.push(await snap(page, d, frames.length));
      await setTheme(page, 'dark');
      frames.push(await snap(page, d, frames.length));
      makeGif('web-create', frames, 1.5);
    }

    // 1e. web-space-mcp.gif
    {
      const d = join(framesRoot, 'web-space-mcp'); mkdirSync(d);
      const frames = [];
      await page.locator('.sidebar nav a', { hasText: 'Space' }).click();
      await page.waitForTimeout(450);
      await setTheme(page, 'light');
      frames.push(await snap(page, d, frames.length));
      await page.locator('.sidebar nav a', { hasText: 'More' }).click();
      await page.waitForTimeout(450);
      frames.push(await snap(page, d, frames.length));
      await setTheme(page, 'dark');
      frames.push(await snap(page, d, frames.length));
      await setTheme(page, 'midnight');
      frames.push(await snap(page, d, frames.length));
      makeGif('web-space-mcp', frames, 1.3);
    }

    // --- 2. MOBILE PWA GIF (390x844 iPhone viewport, fixed bottom nav, Dark & Light) ---
    {
      const pwaCtx = await browser.newContext({
        viewport: { width: 390, height: 844 },
        deviceScaleFactor: 1,
        hasTouch: true,
        isMobile: true,
      });
      const p = await pwaCtx.newPage();
      await p.goto(`${baseUrl}/app/`);
      // Sign in with the already-created demo account
      if (await p.getByLabel('Email').isVisible({ timeout: 2000 }).catch(() => false)) {
        await p.getByLabel('Email').fill('demo@eomara.local');
        await p.getByLabel('Password', { exact: true }).fill('DemoPassword123!');
        await p.getByRole('button', { name: /sign in/i }).click();
        await p.waitForSelector('.tabbar', { timeout: 10000 });
      }
      const d = join(framesRoot, 'pwa-ios-nav'); mkdirSync(d);
      const frames = [];
      await setTheme(p, 'dark');
      await p.locator('.tabbar a', { hasText: 'Chats' }).click();
      await p.waitForTimeout(300);
      frames.push(await snap(p, d, frames.length));
      await p.locator('.tabbar a', { hasText: 'Agents' }).click();
      await p.waitForTimeout(300);
      frames.push(await snap(p, d, frames.length));
      await setTheme(p, 'light');
      await p.locator('.tabbar a', { hasText: 'Chats' }).click();
      await p.waitForTimeout(300);
      frames.push(await snap(p, d, frames.length));
      await p.locator('.tabbar a', { hasText: 'Create' }).click();
      await p.waitForTimeout(300);
      frames.push(await snap(p, d, frames.length));
      await p.locator('.tabbar a', { hasText: 'More' }).click();
      await p.waitForTimeout(300);
      frames.push(await snap(p, d, frames.length));
      makeGif('pwa-ios-nav', frames, 1.3);
      await pwaCtx.close();
    }

    // --- 3. DESKTOP APP (Tauri window frame, Light & Dark) ---
    {
      const d = join(framesRoot, 'desktop-app'); mkdirSync(d);
      const frames = [];
      const dp = await browser.newPage({ viewport: { width: 1120, height: 740 } });
      const desktopHtml = (theme, tabLabel, iframeUrl) => `<!doctype html><html><head><style>
        *{box-sizing:border-box;margin:0;padding:0;font-family:-apple-system,BlinkMacSystemFont,sans-serif}
        body{background:${theme === 'dark' ? '#0f1117' : '#e5e7eb'};display:grid;place-items:center;height:100vh;padding:24px}
        .win{width:100%;height:100%;border-radius:14px;overflow:hidden;display:flex;flex-direction:column;
          box-shadow:0 24px 60px rgba(0,0,0,${theme === 'dark' ? '.55' : '.2'});
          border:1px solid ${theme === 'dark' ? '#2c2f36' : '#cbd5e1'}}
        .titlebar{height:36px;background:${theme === 'dark' ? '#1c1d22' : '#f3f4f6'};display:flex;align-items:center;padding:0 14px;gap:8px;
          border-bottom:1px solid ${theme === 'dark' ? '#2c2f36' : '#d1d5db'}}
        .tl{width:12px;height:12px;border-radius:50%}.r{background:#ff5f56}.y{background:#ffbd2e}.g{background:#27c93f}
        .title{flex:1;text-align:center;font-size:12.5px;font-weight:600;color:${theme === 'dark' ? '#d1d5db' : '#374151'};margin-right:48px}
        iframe{flex:1;border:0;width:100%;height:100%}
      </style></head><body><div class="win"><div class="titlebar"><span class="tl r"></span><span class="tl y"></span><span class="tl g"></span>
        <div class="title">Eomara AI Desktop — ${tabLabel} (${theme === 'dark' ? 'Dark' : 'Light'})</div></div>
        <iframe src="${iframeUrl}"></iframe></div></body></html>`;
      // Reuse authenticated storage state
      const state = await webCtx.storageState();
      const dCtx = await browser.newContext({ viewport: { width: 1120, height: 740 }, storageState: state });
      const dPage = await dCtx.newPage();
      for (const [theme, label, path] of [
        ['light', 'Chat & Streaming', '/app/'],
        ['dark', 'Chat & Streaming', '/app/'],
        ['light', 'Autonomous Agents (Auto & Turbo)', '/app/agents'],
        ['dark', 'Autonomous Agents (Auto & Turbo)', '/app/agents'],
      ]) {
        await dPage.setContent(desktopHtml(theme, label, `${baseUrl}${path}`), { waitUntil: 'networkidle' });
        const frame = dPage.frames()[1];
        if (frame) {
          await frame.evaluate((t) => document.documentElement.setAttribute('data-theme', t), theme).catch(() => {});
        }
        await dPage.waitForTimeout(550);
        frames.push(await snap(dPage, d, frames.length));
      }
      makeGif('desktop-app', frames, 1.5);
      await dCtx.close();
      await dp.close();
    }

    // --- 4. VS CODE EXTENSION GIF (Light+ & Dark+ themes showing Model Selector, File Uploads, Auto, Turbo, Voice) ---
    {
      const d = join(framesRoot, 'vscode-extension'); mkdirSync(d);
      const frames = [];
      const vp = await browser.newPage({ viewport: { width: 1080, height: 700 } });
      const vscodeHtml = (theme, activeMode, showVoice, showAttachments, showReply) => {
        const dark = theme === 'dark';
        const vars = dark ? `
          --bg:#1e1e1e;--side:#252526;--act:#333333;--fg:#cccccc;--muted:#969696;--line:#3c3c3c;
          --in:#3c3c3c;--btn:#0e639c;--btn-fg:#ffffff;--sec:#3a3d41;--sec-fg:#ffffff;--code:#141414;--badge:#007acc;--badge-fg:#fff;--focus:#007fd4;
        ` : `
          --bg:#ffffff;--side:#f3f3f3;--act:#2c2c2c;--fg:#333333;--muted:#616161;--line:#e0e0e0;
          --in:#ffffff;--btn:#007acc;--btn-fg:#ffffff;--sec:#e4e6f1;--sec-fg:#333333;--code:#f5f5f5;--badge:#007acc;--badge-fg:#fff;--focus:#0090f1;
        `;
        return `<!doctype html><html><head><style>
          :root{${vars}}*{box-sizing:border-box;margin:0;padding:0;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif}
          body{height:100vh;display:grid;grid-template-columns:46px 340px 1fr;background:var(--bg);color:var(--fg)}
          .actbar{background:var(--act);display:flex;flex-direction:column;align-items:center;padding:12px 0;gap:16px;color:#fff;font-size:18px}
          .act-icon{width:32px;height:32px;display:grid;place-items:center;border-radius:6px;opacity:.65}
          .act-icon.on{opacity:1;border-left:2px solid #fff;border-radius:0;width:100%}
          .sidebar{background:var(--side);border-right:1px solid var(--line);display:flex;flex-direction:column;height:100vh}
          .top{display:flex;align-items:center;gap:6px;padding:10px 12px;border-bottom:1px solid var(--line);font-size:12px;font-weight:600}
          .dot{width:8px;height:8px;border-radius:50%;background:#22c55e}
          .list{flex:1;padding:12px;display:flex;flex-direction:column;gap:10px;overflow:hidden;font-size:12.5px}
          .msg{padding:9px 11px;border-radius:10px;line-height:1.45}
          .msg.user{background:var(--in);border:1px solid var(--line)}
          .msg.ai{background:transparent;padding:4px 2px}
          .meta{display:flex;gap:5px;flex-wrap:wrap;margin-top:6px}
          .tag{padding:2px 7px;border-radius:999px;font-size:10.5px;background:var(--badge);color:var(--badge-fg);font-weight:600}
          .steps{padding:8px 10px;border-radius:8px;background:var(--bg);border:1px solid var(--line);font-size:11.5px;color:var(--muted)}
          .steps div{margin:2px 0}
          .comp-wrap{padding:8px 10px 12px}
          .comp{border:1px solid var(--focus);border-radius:12px;background:var(--in);padding:8px}
          .atts{display:flex;gap:5px;flex-wrap:wrap;margin-bottom:6px}
          .att{padding:2px 7px;border-radius:6px;background:var(--bg);border:1px solid var(--line);font-size:11px}
          .prompt{min-height:44px;font-size:12.5px;color:var(--fg);margin-bottom:6px}
          .pills{display:flex;gap:4px;margin-bottom:7px;flex-wrap:wrap}
          .pill{padding:3px 8px;border-radius:999px;font-size:11px;color:var(--muted);border:1px solid transparent}
          .pill.on{background:var(--sec);color:var(--sec-fg);border-color:var(--focus);font-weight:600}
          .pill.turbo.on{background:#d97706;color:#fff;border-color:#f59e0b}
          .bar{display:flex;align-items:center;gap:6px;padding-top:6px;border-top:1px solid var(--line);font-size:11.5px}
          .sel{flex:1;padding:3px 6px;border-radius:6px;border:1px solid var(--line);background:var(--bg);color:var(--fg);font-size:11px}
          .ic{width:24px;height:24px;border-radius:6px;display:grid;place-items:center;color:var(--fg)}
          .ic.rec{background:#dc2626;color:#fff}
          .send{width:26px;height:26px;border-radius:50%;background:var(--btn);color:var(--btn-fg);display:grid;place-items:center;font-weight:700}
          .editor{display:flex;flex-direction:column;background:var(--bg)}
          .tabs{display:flex;background:var(--side);border-bottom:1px solid var(--line);font-size:12px}
          .tab{padding:9px 14px;background:var(--bg);border-right:1px solid var(--line);border-top:2px solid var(--focus)}
          .code{padding:18px 22px;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:13px;line-height:1.65;white-space:pre}
          .add{background:${dark ? 'rgba(34,197,94,.16)' : 'rgba(34,197,94,.18)'};display:block;padding:0 6px;margin:0 -6px}
          .kw{color:${dark ? '#569cd6' : '#0000ff'}}.str{color:${dark ? '#ce9178' : '#a31515'}}.fn{color:${dark ? '#dcdcaa' : '#795e26'}}
        </style></head><body>
          <div class="actbar"><div class="act-icon">📁</div><div class="act-icon">🔍</div><div class="act-icon">🌿</div><div class="act-icon on">✦</div></div>
          <div class="sidebar">
            <div class="top"><span class="dot"></span><span>Eomara AI — VS Code (${dark ? 'Dark+' : 'Light+'})</span></div>
            <div class="list">
              <div class="msg user">Add input validation and unit tests for <code>greet()</code> in @app.ts
                <div class="meta"><span class="tag">${activeMode.toUpperCase()}</span><span class="tag">app.ts</span>${showAttachments ? '<span class="tag">spec.md</span><span class="tag">🖼 mockup.png</span>' : ''}</div>
              </div>
              <div class="steps">
                <div>✓ read_file app.ts [auto]</div>
                <div>✓ edit_file app.ts [auto]</div>
                <div>✓ run_command npm test [auto · sandboxed]</div>
              </div>
              ${showReply ? `<div class="msg ai">Updated <code>app.ts</code> with empty-name guard and added 3 unit tests. All tests passed in sandbox. Undo checkpoint saved.</div>` : ''}
            </div>
            <div class="comp-wrap"><div class="comp">
              ${showAttachments ? '<div class="atts"><span class="att">📄 spec.md ×</span><span class="att">🖼 mockup.png ×</span></div>' : ''}
              <div class="prompt">${showVoice ? 'Listening via local Whisper… 0:03' : activeMode === 'turbo' ? 'Run lint, fix warnings, and update docs fast' : 'Ask about your code, or switch to Auto / Turbo…'}</div>
              <div class="pills">
                <span class="pill ${activeMode === 'chat' ? 'on' : ''}">Chat</span>
                <span class="pill ${activeMode === 'auto' ? 'on' : ''}">Auto</span>
                <span class="pill turbo ${activeMode === 'turbo' ? 'on' : ''}">⚡ Turbo</span>
                <span class="pill ${activeMode === 'plan' ? 'on' : ''}">Plan</span>
                <span class="pill ${activeMode === 'ask' ? 'on' : ''}">Ask</span>
              </div>
              <div class="bar">
                <span class="ic" title="Attach">+</span>
                <span class="ic" title="Mention">@</span>
                <span class="sel">qwen3.5:9b ▾</span>
                <span class="ic">💡</span>
                <span class="ic ${showVoice ? 'rec' : ''}">🎤</span>
                <span class="send">↑</span>
              </div>
            </div></div>
          </div>
          <div class="editor">
            <div class="tabs"><div class="tab">app.ts</div></div>
            <div class="code"><span class="kw">export function</span> <span class="fn">greet</span>(name: <span class="kw">string</span>): <span class="kw">string</span> {
<span class="add">  <span class="kw">const</span> clean = name.trim();</span>
<span class="add">  <span class="kw">if</span> (!clean) <span class="kw">throw new</span> Error(<span class="str">'Name is required'</span>);</span>
  <span class="kw">return</span> <span class="str">\`Hello, \${clean}!\`</span>;
}</div>
          </div>
        </body></html>`;
      };
      for (const [theme, mode, voice, att, reply] of [
        ['dark', 'auto', false, true, true],
        ['dark', 'turbo', false, true, true],
        ['dark', 'chat', true, false, true],
        ['light', 'auto', false, true, true],
        ['light', 'turbo', false, true, true],
      ]) {
        await vp.setContent(vscodeHtml(theme, mode, voice, att, reply));
        await vp.waitForTimeout(150);
        frames.push(await snap(vp, d, frames.length));
      }
      makeGif('vscode-extension', frames, 1.5);
      await vp.close();
    }

    // --- 5. CLI & TUI GIF (Dark & Light terminal themes) ---
    {
      const d = join(framesRoot, 'cli-tui'); mkdirSync(d);
      const frames = [];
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
        frames.push(await snap(tp, d, frames.length));
      }
      makeGif('cli-tui', frames, 1.8);
      await tp.close();
    }

    await webCtx.close();
  } finally {
    await browser.close();
  }
}

try {
  await run();
} finally {
  for (const k of kids) k.kill('SIGTERM');
  rmSync(work, { recursive: true, force: true });
}
