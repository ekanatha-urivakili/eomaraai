// Antigravity-style AI sidebar for VS Code: model selection, file/image uploads, Auto & Turbo agent modes, thinking traces, and local Whisper voice input.
import { randomBytes } from 'node:crypto';
import { basename, extname } from 'node:path';
import * as vscode from 'vscode';
import { Agent, type Mode } from './agent';
import { api, apiRaw, events, model } from './engine';
import type { Reviews } from './review';

export interface Attachment {
  id: string;
  name: string;
  kind: 'file' | 'image';
  text?: string;
  dataUrl?: string;
}

interface Message {
  role: 'user' | 'assistant';
  content: string;
  thinking?: string;
  mode?: string;
  files?: { name: string; text: string }[];
  images?: string[];
  imageNames?: string[];
}

export interface ModelCatalog {
  default: string;
  models: string[];
  installed: { name: string; capabilities?: string[]; provider?: string }[];
  voice: boolean;
}

const MOST = 60_000;
const MAX_IMAGE_BYTES = 8 * 1024 * 1024;
const SECRET_RE = /(^|\/)(\.env(?!\.example$)[^/]*|id_[a-z0-9]+|[^/]*\.(pem|key|p12|pfx)|credentials[^/]*|secrets?\/.*)$/i;
const IMAGE_EXT: Record<string, string> = {
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
  '.gif': 'image/gif',
};

export function isSecretPath(name: string): boolean {
  return SECRET_RE.test(name.replace(/\\/g, '/'));
}

export class Chat implements vscode.WebviewViewProvider {
  messages: Message[] = [];
  attachments: Attachment[] = [];
  catalog: ModelCatalog = { default: '', models: [], installed: [], voice: false };
  error = '';
  private view?: vscode.WebviewView;
  private stop?: AbortController;
  private waiting = '';
  readonly agent: Agent;

  constructor(reviews: Reviews) {
    this.agent = new Agent(reviews, () => this.show());
  }

  resolveWebviewView(view: vscode.WebviewView) {
    this.view = view;
    view.webview.options = { enableScripts: true, localResourceRoots: [] };
    view.webview.html = page(randomBytes(16).toString('base64url'));
    view.onDidDispose(() => { this.view = undefined; });
    view.webview.onDidReceiveMessage((m: {
      type: string;
      text?: string;
      context?: boolean;
      mode?: string;
      think?: boolean;
      model?: string;
      id?: string;
      files?: { name: string; kind: 'file' | 'image'; text?: string; dataUrl?: string }[];
      wavBase64?: string;
    }) => {
      if (m.type === 'ready') {
        void this.refreshModels();
        this.show();
        if (this.waiting) { this.post({ type: 'fill', text: this.waiting }); this.waiting = ''; }
      }
      if (m.type === 'send' && (m.text?.trim() || this.attachments.length)) {
        const text = (m.text ?? '').trim();
        if (m.mode && m.mode !== 'chat') void this.task(text || 'Inspect the attached files.', m.mode as Mode);
        else void this.ask(text, m.context !== false, !!m.think);
      }
      if (m.type === 'stop') { this.stop?.abort(); void this.guard(() => this.agent.stop()); }
      if (m.type === 'new') {
        this.stop?.abort();
        void this.guard(() => this.agent.stop());
        this.agent.forget();
        this.messages = [];
        this.attachments = [];
        this.error = '';
        this.show();
      }
      if (m.type === 'approve' || m.type === 'reject') void this.guard(() => this.agent.decide(m.type === 'approve'));
      if (m.type === 'diff') void this.guard(() => this.agent.diff());
      if (m.type === 'model') {
        if (typeof m.model === 'string') void this.guard(() => this.setModel(m.model!));
        else void vscode.commands.executeCommand('eomara.model');
      }
      if (m.type === 'refreshModels') void this.refreshModels();
      if (m.type === 'mention') void this.guard(async () => {
        const f = await this.agent.pickFile();
        if (f) this.post({ type: 'insert', text: `@${f} ` });
      });
      if (m.type === 'pickFiles') void this.guard(() => this.pickFiles());
      if (m.type === 'dropFiles' && Array.isArray(m.files)) {
        this.addAttachments(m.files);
        this.show();
      }
      if (m.type === 'removeAttachment' && m.id) {
        this.attachments = this.attachments.filter((a) => a.id !== m.id);
        this.show();
      }
      if (m.type === 'transcribe' && m.wavBase64) {
        void this.guard(async () => {
          const bytes = Buffer.from(m.wavBase64!, 'base64');
          const text = await this.transcribe(bytes);
          this.post({ type: 'voiceResult', text });
        }).catch(() => {
          this.post({ type: 'voiceResult', text: '' });
        });
      }
      if (m.type === 'review') void vscode.commands.executeCommand('eomara.review');
      if (m.type === 'openApp') void vscode.commands.executeCommand('eomara.app');
      if (m.type === 'copy' && m.text) void vscode.env.clipboard.writeText(m.text);
    });
  }

  /** Loads installed & cloud models and voice capability from the local engine. */
  async refreshModels(): Promise<ModelCatalog> {
    try {
      const data = await api<Partial<ModelCatalog>>('/api/models');
      this.catalog = {
        default: data.default ?? '',
        models: data.models ?? [],
        installed: data.installed ?? [],
        voice: !!data.voice,
      };
    } catch {
      // Engine may not be running yet; keep last known catalog.
    }
    this.show();
    return this.catalog;
  }

  async setModel(value: string): Promise<void> {
    await vscode.workspace.getConfiguration('eomara').update('model', value || undefined, vscode.ConfigurationTarget.Global);
    this.show();
  }

  /** Opens a native file picker for code, documents, and images. */
  async pickFiles(): Promise<Attachment[]> {
    const picked = await vscode.window.showOpenDialog({
      canSelectMany: true,
      openLabel: 'Attach to Eomara AI',
      filters: {
        'Code, Docs & Images': ['ts', 'tsx', 'js', 'jsx', 'rs', 'py', 'go', 'java', 'c', 'cpp', 'h', 'css', 'html', 'json', 'yaml', 'yml', 'toml', 'md', 'txt', 'csv', 'xml', 'sql', 'sh', 'png', 'jpg', 'jpeg', 'webp', 'gif'],
        'All Files': ['*'],
      },
    });
    if (!picked?.length) return [];
    const added: Attachment[] = [];
    for (const uri of picked) {
      const att = await this.readAttachmentUri(uri);
      if (att) added.push(att);
    }
    this.show();
    return added;
  }

  async readAttachmentUri(uri: vscode.Uri): Promise<Attachment | undefined> {
    const rel = vscode.workspace.asRelativePath(uri, false);
    const name = rel && !rel.startsWith('..') ? rel : basename(uri.fsPath);
    if (isSecretPath(name)) {
      this.error = `Skipped ${name}: secret files stay off prompts.`;
      return undefined;
    }
    const raw = await vscode.workspace.fs.readFile(uri);
    const ext = extname(name).toLowerCase();
    const mime = IMAGE_EXT[ext];
    if (mime) {
      if (raw.byteLength > MAX_IMAGE_BYTES) {
        this.error = `Skipped ${name}: images must be under 8 MB.`;
        return undefined;
      }
      const att: Attachment = {
        id: randomBytes(6).toString('hex'),
        name,
        kind: 'image',
        dataUrl: `data:${mime};base64,${Buffer.from(raw).toString('base64')}`,
      };
      this.attachments.push(att);
      return att;
    }
    const text = new TextDecoder().decode(raw).slice(0, MOST);
    const att: Attachment = { id: randomBytes(6).toString('hex'), name, kind: 'file', text };
    this.attachments.push(att);
    return att;
  }

  addAttachments(items: { name: string; kind: 'file' | 'image'; text?: string; dataUrl?: string }[]): Attachment[] {
    const added: Attachment[] = [];
    for (const item of items) {
      if (!item.name || isSecretPath(item.name)) {
        this.error = `Skipped ${item.name || 'file'}: secret files stay off prompts.`;
        continue;
      }
      if (item.kind === 'image' && item.dataUrl) {
        const att: Attachment = { id: randomBytes(6).toString('hex'), name: item.name, kind: 'image', dataUrl: item.dataUrl };
        this.attachments.push(att);
        added.push(att);
      } else if (item.kind === 'file' && typeof item.text === 'string') {
        const att: Attachment = { id: randomBytes(6).toString('hex'), name: item.name, kind: 'file', text: item.text.slice(0, MOST) };
        this.attachments.push(att);
        added.push(att);
      }
    }
    return added;
  }

  /** Sends 16kHz mono PCM WAV bytes to the engine's local whisper.cpp transcription endpoint. */
  async transcribe(wavBytes: Uint8Array): Promise<string> {
    const res = await apiRaw<{ text: string }>('/api/voice/transcriptions', 'POST', wavBytes, 'audio/wav');
    return (res.text ?? '').trim();
  }

  /** Opens the view with a question that the person can still change. */
  async fill(text: string) {
    this.waiting = text;
    await vscode.commands.executeCommand('eomara.chat.focus');
    if (this.view?.visible) this.post({ type: 'fill', text });
  }

  private post(m: unknown) { void this.view?.webview.postMessage(m); }

  private async guard(run: () => Promise<unknown>) {
    try { await run(); } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
      this.post({ type: 'error', text: this.error });
    }
  }

  /** A task for the agent. The next one goes on from it until the person presses New. */
  async task(goal: string, mode: Mode) {
    if (this.stop || this.agent.busy) return;
    this.error = '';
    const attachedFiles = this.attachments.filter((a) => a.kind === 'file' && a.text).map((a) => ({ name: a.name, text: a.text! }));
    this.attachments = [];
    this.messages.push({ role: 'user', content: goal, mode, files: attachedFiles });
    this.show();
    await this.guard(async () => {
      const run = await this.agent.start(goal, mode, attachedFiles);
      if (run) this.messages.push({ role: 'assistant', content: run.final_answer ?? `Stopped: ${run.halt_reason ?? 'no answer'}`, mode });
      else this.messages.pop();
    });
    this.show();
    return this.agent.run;
  }

  private state() {
    const r = this.agent.run, p = r?.pending_approval;
    const currentModel = model() ?? '';
    const activeName = currentModel || this.catalog.default || '';
    const installedEntry = this.catalog.installed.find((x) => x.name === activeName);
    const canThink = !!installedEntry?.capabilities?.includes('thinking');
    return {
      model: currentModel,
      modelLabel: currentModel || (this.catalog.default ? `Default (${this.catalog.default})` : 'Default model'),
      models: this.catalog.models,
      defaultModel: this.catalog.default,
      canThink,
      voiceReady: this.catalog.voice,
      attachments: this.attachments.map((a) => ({ id: a.id, name: a.name, kind: a.kind, dataUrl: a.dataUrl })),
      plan: !this.agent.busy && r?.mode === 'plan' && r.state === 'done',
      steps: this.agent.busy ? r?.steps.map((s) => ({
        tool: s.tool,
        detail: String(s.args.path ?? s.args.program ?? s.args.query ?? s.args.pattern ?? ''),
        decision: s.decision,
      })) ?? [] : [],
      wait: p && this.agent.busy ? {
        what: p.tool === 'run_command'
          ? `Run: ${[p.args.program, ...(Array.isArray(p.args.args) ? p.args.args : [])].join(' ')}${p.args.network ? ' (with network)' : ''}`
          : p.args.path ? `Change ${String(p.args.path)}` : `${p.tool} ${JSON.stringify(p.args)}`,
        reason: p.reason,
        file: !!p.args.path,
      } : null,
    };
  }

  show() {
    this.post({
      type: 'all',
      busy: !!this.stop || this.agent.busy,
      error: this.error,
      ...this.state(),
      messages: this.messages.map((m) => ({
        role: m.role,
        content: m.content,
        thinking: m.thinking,
        mode: m.mode,
        files: m.files?.map((f) => f.name),
        imageNames: m.imageNames,
      })),
    });
  }

  /** What the editor shows now: the selection or the whole file, and its problems. Files with secrets stay out. */
  private context(): { name: string; text: string }[] {
    const editor = vscode.window.activeTextEditor ?? vscode.window.visibleTextEditors.find((e) => e.document.uri.scheme === 'file');
    if (!editor || editor.document.uri.scheme !== 'file') return [];
    const name = vscode.workspace.asRelativePath(editor.document.uri);
    if (isSecretPath(name)) return [];
    const some = !editor.selection.isEmpty;
    const text = editor.document.getText(some ? editor.selection : undefined).slice(0, MOST);
    const problems = vscode.languages.getDiagnostics(editor.document.uri).slice(0, 20).map((d) => `line ${d.range.start.line + 1}: ${d.message}`);
    return [{ name: some ? `${name}, lines ${editor.selection.start.line + 1} to ${editor.selection.end.line + 1}` : name, text: text + (problems.length ? `\n\nProblems that the editor shows:\n${problems.join('\n')}` : '') }];
  }

  async ask(text: string, withContext: boolean, think = false): Promise<string> {
    if (this.stop || this.agent.busy) return '';
    const stop = this.stop = new AbortController();
    const attachedFiles = this.attachments.filter((a) => a.kind === 'file' && a.text).map((a) => ({ name: a.name, text: a.text! }));
    const attachedImages = this.attachments.filter((a) => a.kind === 'image' && a.dataUrl);
    this.attachments = [];
    const files = [...(withContext ? this.context() : []), ...attachedFiles];
    const images = attachedImages.map((a) => a.dataUrl!);
    const imageNames = attachedImages.map((a) => a.name);
    this.messages.push({
      role: 'user',
      content: text,
      mode: 'chat',
      files,
      ...(images.length ? { images, imageNames } : {}),
    });
    const answer: Message = { role: 'assistant', content: '', thinking: '' };
    this.show();
    this.error = '';
    let id = '';
    try {
      const payload = this.messages.map((m) => ({
        role: m.role,
        content: m.content,
        ...(m.files?.length ? { files: m.files } : {}),
        ...(m.images?.length ? { images: m.images } : {}),
      }));
      ({ id } = await api<{ id: string }>('/api/chat/generations', 'POST', {
        messages: payload,
        model: model(),
        ...(think ? { think: true } : {}),
      }));
      this.messages.push(answer);
      for await (const e of events(`/api/generations/${id}/events`, stop.signal)) {
        if (e.name === 'snapshot') {
          answer.content = String(e.data.content ?? '');
          if (e.data.thinking) answer.thinking = String(e.data.thinking);
        }
        if (e.name === 'thinking') answer.thinking = (answer.thinking ?? '') + String(e.data.delta ?? '');
        if (e.name === 'token') answer.content += String(e.data.delta ?? '');
        if (e.name === 'error') throw new Error(String(e.data.error ?? 'The model gave no answer.'));
        this.post({ type: 'part', content: answer.content, thinking: answer.thinking });
        if (['done', 'cancelled'].includes(e.name)) break;
      }
    } catch (err) {
      if (stop.signal.aborted) { if (id) void api(`/api/generations/${id}/cancel`, 'POST', {}).catch(() => {}); }
      else {
        this.error = err instanceof Error ? err.message : String(err);
        this.post({ type: 'error', text: this.error });
      }
      if (!answer.content && !answer.thinking) this.messages = this.messages.filter((m) => m !== answer);
    } finally {
      this.stop = undefined;
      this.show();
    }
    return answer.content;
  }
}

function page(nonce: string): string {
  return `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'nonce-${nonce}'; script-src 'nonce-${nonce}'; img-src data:;"><title>Eomara AI</title>
<style nonce="${nonce}">
*{box-sizing:border-box}
body{display:flex;flex-direction:column;height:100vh;margin:0;padding:0;color:var(--vscode-foreground);background:var(--vscode-sideBar-background);font:var(--vscode-font-size)/1.5 var(--vscode-font-family)}
.topbar{display:flex;align-items:center;gap:6px;padding:8px 10px;border-bottom:1px solid var(--vscode-panel-border,var(--vscode-widget-border,rgba(128,128,128,.2)));flex:none}
.topbar-title{font-weight:600;font-size:12px;letter-spacing:.02em;display:flex;align-items:center;gap:6px;flex:1;min-width:0}
.dot{width:7px;height:7px;border-radius:50%;background:var(--vscode-testing-iconPassed,#22c55e);flex:none}
.icon-btn{display:inline-flex;align-items:center;justify-content:center;width:26px;height:26px;padding:0;border:0;border-radius:6px;background:transparent;color:var(--vscode-foreground);cursor:pointer;opacity:.82}
.icon-btn:hover{background:var(--vscode-toolbar-hoverBackground,rgba(128,128,128,.16));opacity:1}
.icon-btn[aria-pressed="true"]{background:var(--vscode-button-background);color:var(--vscode-button-foreground);opacity:1}
.icon-btn.recording{background:var(--vscode-inputValidation-errorBackground,#b91c1c);color:#fff;opacity:1;animation:pulse 1.1s infinite}
@keyframes pulse{0%,100%{opacity:1}50%{opacity:.55}}
.icon-btn svg{width:15px;height:15px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
#list{flex:1;overflow:auto;padding:10px;display:flex;flex-direction:column;gap:10px}
.empty{margin:auto 0;padding:18px 12px;text-align:center;color:var(--vscode-descriptionForeground)}
.empty h3{margin:0 0 6px;font-size:14px;color:var(--vscode-foreground)}
.empty p{margin:0 0 12px;font-size:12px;line-height:1.45}
.quick{display:flex;flex-wrap:wrap;gap:6px;justify-content:center}
.chip-btn{padding:5px 10px;border:1px solid var(--vscode-widget-border,rgba(128,128,128,.25));border-radius:999px;background:var(--vscode-editor-background);color:var(--vscode-foreground);font-size:11px;cursor:pointer}
.chip-btn:hover{border-color:var(--vscode-focusBorder)}
.m{white-space:pre-wrap;overflow-wrap:anywhere;font-size:12.5px}
.m.user{padding:8px 10px;border-radius:10px;background:var(--vscode-input-background);border:1px solid var(--vscode-input-border,rgba(128,128,128,.2))}
.m.assistant{padding:4px 2px}
.m-meta{display:flex;flex-wrap:wrap;gap:4px;margin-top:6px}
.tag{display:inline-flex;align-items:center;gap:4px;padding:1px 7px;border-radius:999px;font-size:10.5px;background:var(--vscode-badge-background);color:var(--vscode-badge-foreground)}
.tag.mode{text-transform:uppercase;letter-spacing:.03em;font-weight:600}
details.think{margin:0 0 6px;padding:6px 8px;border-radius:6px;background:var(--vscode-textBlockQuote-background,rgba(128,128,128,.1));font-size:11.5px;color:var(--vscode-descriptionForeground)}
details.think summary{cursor:pointer;font-weight:600;user-select:none}
.code-wrap{position:relative;margin:6px 0}
pre{margin:0;padding:8px 10px;overflow:auto;border-radius:6px;background:var(--vscode-textCodeBlock-background);font-family:var(--vscode-editor-font-family);font-size:11.5px;white-space:pre}
.copy-btn{position:absolute;top:4px;right:4px;padding:2px 6px;border:1px solid var(--vscode-widget-border,rgba(128,128,128,.25));border-radius:4px;background:var(--vscode-editor-background);color:var(--vscode-foreground);font-size:10px;cursor:pointer;opacity:.8}
.copy-btn:hover{opacity:1}
code.inline{padding:1px 4px;border-radius:4px;background:var(--vscode-textCodeBlock-background);font-family:var(--vscode-editor-font-family);font-size:11.5px}
#steps{margin:0 10px 6px;padding:6px 10px 6px 24px;border-radius:8px;background:var(--vscode-editor-background);border:1px solid var(--vscode-widget-border,rgba(128,128,128,.2));font-size:11.5px;color:var(--vscode-descriptionForeground);max-height:110px;overflow:auto}
#wait{margin:0 10px 8px;padding:10px;border:1px solid var(--vscode-inputValidation-warningBorder);border-radius:8px;background:var(--vscode-editor-background);font-size:12px}
#wait .row,#plan{display:flex;gap:6px;align-items:center;margin-top:8px}
#plan{margin:0 10px 8px;padding:8px 10px;border-radius:8px;background:var(--vscode-editor-background);border:1px solid var(--vscode-widget-border,rgba(128,128,128,.2))}
#error{margin:0 10px 6px;color:var(--vscode-errorForeground);font-size:11.5px}
#error:empty{display:none}
.composer-wrap{padding:6px 10px 10px;flex:none}
.composer{border:1px solid var(--vscode-input-border,rgba(128,128,128,.3));border-radius:12px;background:var(--vscode-input-background);padding:6px 8px;transition:border-color .15s}
.composer:focus-within{border-color:var(--vscode-focusBorder)}
.composer.drag{border-color:var(--vscode-focusBorder);outline:2px dashed var(--vscode-focusBorder);outline-offset:-3px}
.att-bar{display:flex;flex-wrap:wrap;gap:5px;margin-bottom:6px;align-items:center}
.att-bar:empty{display:none}
.att-chip{display:inline-flex;align-items:center;gap:5px;padding:2px 6px;border-radius:6px;background:var(--vscode-editor-background);border:1px solid var(--vscode-widget-border,rgba(128,128,128,.25));font-size:11px;max-width:160px}
.att-chip img{width:18px;height:18px;object-fit:cover;border-radius:3px}
.att-chip span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.att-chip button{border:0;background:none;color:var(--vscode-descriptionForeground);cursor:pointer;padding:0 2px;font-size:12px;line-height:1}
.att-chip button:hover{color:var(--vscode-foreground)}
.ctx-toggle{display:inline-flex;align-items:center;gap:4px;font-size:11px;color:var(--vscode-descriptionForeground);cursor:pointer;user-select:none;margin-bottom:4px}
textarea{width:100%;resize:none;min-height:48px;max-height:160px;padding:2px;border:0;outline:0;background:transparent;color:var(--vscode-input-foreground);font:inherit;font-size:12.5px}
.mode-pills{display:flex;gap:3px;padding:4px 0 6px;flex-wrap:wrap}
.mode-pill{padding:2px 8px;border:1px solid transparent;border-radius:999px;background:transparent;color:var(--vscode-descriptionForeground);font-size:11px;font-weight:500;cursor:pointer}
.mode-pill:hover{background:var(--vscode-toolbar-hoverBackground,rgba(128,128,128,.16));color:var(--vscode-foreground)}
.mode-pill.active{background:var(--vscode-button-secondaryBackground);color:var(--vscode-button-secondaryForeground);border-color:var(--vscode-focusBorder)}
.mode-pill.turbo.active{background:color-mix(in srgb,var(--vscode-button-background) 85%,#f59e0b);color:var(--vscode-button-foreground)}
.bar{display:flex;align-items:center;gap:4px;padding-top:4px;border-top:1px solid var(--vscode-widget-border,rgba(128,128,128,.15))}
.model-sel{flex:1;min-width:0;max-width:170px;height:24px;padding:0 6px;border:1px solid var(--vscode-dropdown-border,transparent);border-radius:6px;background:var(--vscode-dropdown-background);color:var(--vscode-dropdown-foreground);font-size:11px;cursor:pointer;text-overflow:ellipsis}
.grow{flex:1}
.btn-primary{padding:4px 10px;border:0;border-radius:6px;background:var(--vscode-button-background);color:var(--vscode-button-foreground);font-size:11.5px;cursor:pointer}
.btn-sec{padding:4px 10px;border:0;border-radius:6px;background:var(--vscode-button-secondaryBackground);color:var(--vscode-button-secondaryForeground);font-size:11.5px;cursor:pointer}
.send-btn{display:inline-flex;align-items:center;justify-content:center;width:28px;height:28px;border:0;border-radius:50%;background:var(--vscode-button-background);color:var(--vscode-button-foreground);cursor:pointer;flex:none}
.send-btn:hover{background:var(--vscode-button-hoverBackground)}
.send-btn.stop{background:var(--vscode-inputValidation-errorBackground,#b91c1c);color:#fff}
.send-btn svg{width:14px;height:14px;fill:none;stroke:currentColor;stroke-width:2.2;stroke-linecap:round;stroke-linejoin:round}
.mic-time{font-size:10.5px;font-variant-numeric:tabular-nums;color:var(--vscode-errorForeground)}
[hidden]{display:none!important}
:focus-visible{outline:1px solid var(--vscode-focusBorder);outline-offset:1px}
</style></head><body>
<div class="topbar">
  <div class="topbar-title"><span class="dot" aria-hidden="true"></span><span>Eomara AI</span></div>
  <button id="reviewBtn" class="icon-btn" title="Review My Changes" aria-label="Review My Changes"><svg viewBox="0 0 24 24"><path d="M9 11l3 3L22 4"/><path d="M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"/></svg></button>
  <button id="appBtn" class="icon-btn" title="Open Full App" aria-label="Open Full App"><svg viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 3v18"/></svg></button>
  <button id="new" class="icon-btn" title="New Chat" aria-label="New Chat"><svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14"/></svg></button>
</div>
<div id="list" role="log" aria-label="Chat"></div>
<div id="empty" class="empty">
  <h3>Eomara AI Agent</h3>
  <p>Select <b>Auto</b> or <b>Turbo</b> for autonomous coding, attach files or images, switch local/cloud models, or dictate with local Whisper.</p>
  <div class="quick">
    <button class="chip-btn" data-prompt="Explain the open file and highlight any bugs." data-mode="chat">Explain open file</button>
    <button class="chip-btn" data-prompt="Add unit tests for the open file and run them." data-mode="auto">Auto: add tests</button>
    <button class="chip-btn" data-prompt="Create a step-by-step plan to refactor this module." data-mode="plan">Plan refactor</button>
  </div>
</div>
<ol id="steps" aria-label="Agent steps" hidden></ol>
<div id="wait" role="alert" hidden>
  <b id="what"></b><br><small id="why"></small>
  <div class="row"><button id="yes" class="btn-primary">Approve</button><button id="no" class="btn-sec">Reject</button><button id="diff" class="btn-sec">Show diff</button></div>
</div>
<div id="plan" hidden><button id="carry" class="btn-primary">Carry out plan (Auto)</button><button id="carryAsk" class="btn-sec">Ask each step</button></div>
<p id="error" role="alert"></p>
<div class="composer-wrap">
  <div id="composer" class="composer">
    <div id="attBar" class="att-bar"></div>
    <label id="with" class="ctx-toggle"><input id="context" type="checkbox" checked> Include active editor &amp; diagnostics</label>
    <textarea id="text" rows="2" aria-label="Ask Eomara AI" placeholder="Ask about your code, or switch to Auto / Turbo…"></textarea>
    <div class="mode-pills" role="radiogroup" aria-label="Execution mode">
      <button type="button" class="mode-pill active" data-mode="chat" title="Direct chat with active file context">Chat</button>
      <button type="button" class="mode-pill" data-mode="auto" title="Autonomous agent: auto-applies edits &amp; safe sandboxed commands">Auto</button>
      <button type="button" class="mode-pill turbo" data-mode="turbo" title="Turbo autonomous agent: fastest direct execution">⚡ Turbo</button>
      <button type="button" class="mode-pill" data-mode="plan" title="Read-only planning mode">Plan</button>
      <button type="button" class="mode-pill" data-mode="ask" title="Agent asks approval before every edit or command">Ask</button>
    </div>
    <div class="bar">
      <button id="upload" type="button" class="icon-btn" title="Attach files or images" aria-label="Attach files or images"><svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14"/></svg></button>
      <button id="at" type="button" class="icon-btn" title="Mention workspace file (@)" aria-label="Mention workspace file">@</button>
      <select id="model" class="model-sel" aria-label="Select model" title="Choose local or cloud model"><option value="">Default model</option></select>
      <button id="thinkBtn" type="button" class="icon-btn" title="Toggle extended thinking" aria-label="Toggle extended thinking" aria-pressed="false" hidden><svg viewBox="0 0 24 24"><path d="M9 18h6M10 22h4M12 2a7 7 0 0 0-4 12.7V17h8v-2.3A7 7 0 0 0 12 2z"/></svg></button>
      <span class="grow"></span>
      <span id="micTime" class="mic-time" hidden>0:00</span>
      <button id="mic" type="button" class="icon-btn" title="Voice input (local Whisper)" aria-label="Voice input"><svg viewBox="0 0 24 24"><rect x="9" y="2" width="6" height="11" rx="3"/><path d="M5 10a7 7 0 0 0 14 0M12 19v3M8 22h8"/></svg></button>
      <button id="send" type="button" class="send-btn" title="Send" aria-label="Send"><svg id="icSend" viewBox="0 0 24 24"><path d="M12 19V5M5 12l7-7 7 7"/></svg><svg id="icStop" viewBox="0 0 24 24" hidden><rect x="6" y="6" width="12" height="12" rx="2" fill="currentColor" stroke="none"/></svg></button>
    </div>
  </div>
</div>
<script nonce="${nonce}">
const vscode=acquireVsCodeApi(),$=(id)=>document.getElementById(id);
let busy=false,currentMode='chat',think=false,voiceReady=false;
let recording=null,recTimer=0,recSec=0;

const setMode=(m)=>{
  currentMode=m;
  document.querySelectorAll('.mode-pill').forEach((b)=>b.classList.toggle('active',b.dataset.mode===m));
  $('with').hidden=m!=='chat';
  $('text').placeholder=m==='chat'?'Ask about your code…':m==='turbo'?'Turbo task: execute edits & checks fast…':m==='auto'?'Auto task: plan, edit & verify autonomously…':m==='plan'?'Describe what to plan…':'Describe the agent task…';
};
document.querySelectorAll('.mode-pill').forEach((b)=>b.onclick=()=>setMode(b.dataset.mode));
document.querySelectorAll('.chip-btn').forEach((b)=>b.onclick=()=>{setMode(b.dataset.mode);$('text').value=b.dataset.prompt;$('text').focus();});

const renderInline=(el,text)=>{
  const parts=text.split(/(\`[^\`\\n]+\`)/g);
  parts.forEach((p)=>{
    if(p.startsWith('\`')&&p.endsWith('\`')&&p.length>2){const c=document.createElement('code');c.className='inline';c.textContent=p.slice(1,-1);el.append(c);}
    else el.append(document.createTextNode(p));
  });
};
const fill=(at,content,thinking)=>{
  at.replaceChildren();
  if(thinking){
    const d=document.createElement('details');d.className='think';
    const s=document.createElement('summary');s.textContent='Thinking';
    const p=document.createElement('div');p.textContent=thinking;
    d.append(s,p);at.append(d);
  }
  content.split(/^\`\`\`.*$/m).forEach((part,i)=>{
    if(i%2){
      const wrap=document.createElement('div');wrap.className='code-wrap';
      const pre=document.createElement('pre');const code=part.replace(/^\\n/,'');pre.textContent=code;
      const cp=document.createElement('button');cp.type='button';cp.className='copy-btn';cp.textContent='Copy';
      cp.onclick=()=>{vscode.postMessage({type:'copy',text:code});cp.textContent='Copied';setTimeout(()=>cp.textContent='Copy',1200);};
      wrap.append(pre,cp);at.append(wrap);
    }else if(part){
      const span=document.createElement('span');renderInline(span,part);at.append(span);
    }
  });
};
const add=(m)=>{
  const e=document.createElement('div');e.className='m '+m.role;
  fill(e,m.content,m.thinking);
  const tags=[...(m.mode&&m.mode!=='chat'?[{label:m.mode,cls:'mode'}]:[]),...(m.files||[]).map((f)=>({label:f,cls:''})),...(m.imageNames||[]).map((f)=>({label:'🖼 '+f,cls:''}))];
  if(tags.length){
    const meta=document.createElement('div');meta.className='m-meta';
    tags.forEach((t)=>{const s=document.createElement('span');s.className='tag '+(t.cls||'');s.textContent=t.label;meta.append(s);});
    e.append(meta);
  }
  $('list').append(e);return e;
};
const down=()=>{$('list').scrollTop=1e9};

const renderModels=(models,selected,def)=>{
  const sel=$('model');sel.replaceChildren();
  const defOpt=document.createElement('option');defOpt.value='';defOpt.textContent=def?'Default ('+def+')':'Default model';sel.append(defOpt);
  const cloudRe=/^(anthropic|openai|gemini)\\//;
  const local=models.filter((m)=>!cloudRe.test(m));
  const cloud=models.filter((m)=>cloudRe.test(m));
  const addGroup=(label,items)=>{
    if(!items.length)return;
    const g=document.createElement('optgroup');g.label=label;
    items.forEach((name)=>{const o=document.createElement('option');o.value=name;o.textContent=name;g.append(o);});
    sel.append(g);
  };
  if(local.length&&cloud.length){addGroup('Local (Ollama)',local);addGroup('Cloud',cloud);}
  else models.forEach((name)=>{const o=document.createElement('option');o.value=name;o.textContent=name;sel.append(o);});
  sel.value=selected||'';
};

const renderAttachments=(list)=>{
  const bar=$('attBar');bar.replaceChildren();
  (list||[]).forEach((a)=>{
    const chip=document.createElement('span');chip.className='att-chip';
    if(a.kind==='image'&&a.dataUrl){const img=document.createElement('img');img.src=a.dataUrl;img.alt=a.name;chip.append(img);}
    const sp=document.createElement('span');sp.textContent=a.name;chip.append(sp);
    const x=document.createElement('button');x.type='button';x.textContent='×';x.setAttribute('aria-label','Remove '+a.name);
    x.onclick=()=>vscode.postMessage({type:'removeAttachment',id:a.id});
    chip.append(x);bar.append(chip);
  });
};

const setSendIcon=(isBusy)=>{
  const btn=$('send');
  btn.classList.toggle('stop',isBusy);
  btn.title=isBusy?'Stop':'Send';
  btn.setAttribute('aria-label',isBusy?'Stop':'Send');
  $('icSend').hidden=isBusy;
  $('icStop').hidden=!isBusy;
};

addEventListener('message',({data:m})=>{
  if(m.type==='all'){
    busy=m.busy;voiceReady=!!m.voiceReady;
    $('list').replaceChildren();m.messages.forEach(add);
    $('empty').hidden=m.messages.length>0;
    setSendIcon(busy);
    renderModels(m.models||[],m.model,m.defaultModel);
    renderAttachments(m.attachments||[]);
    $('thinkBtn').hidden=!m.canThink||currentMode!=='chat';
    $('mic').title=voiceReady?'Voice input (local Whisper)':'Voice input (requires Whisper — run bash scripts/engines.sh)';
    $('plan').hidden=!m.plan;
    $('steps').hidden=!m.steps.length;
    $('steps').replaceChildren(...m.steps.map((s)=>{const e=document.createElement('li');e.textContent=s.tool+(s.detail?' '+s.detail:'')+(['denied','rejected'].includes(s.decision)?' (refused)':'');return e;}));
    $('wait').hidden=!m.wait;
    if(m.wait){$('what').textContent=m.wait.what;$('why').textContent=m.wait.reason;$('diff').hidden=!m.wait.file;}
    if(m.error)$('error').textContent=m.error;
    down();
  }
  if(m.type==='part'){
    const l=$('list');let e=l.lastElementChild;
    if(!e||!e.classList.contains('assistant'))e=add({role:'assistant',content:''});
    fill(e,m.content,m.thinking);down();
  }
  if(m.type==='error')$('error').textContent=m.text;
  if(m.type==='insert'){const t=$('text');t.setRangeText(m.text,t.selectionStart,t.selectionEnd,'end');t.focus();}
  if(m.type==='fill'){$('text').value=m.text;$('text').focus();}
  if(m.type==='voiceResult'){
    $('mic').classList.remove('recording');$('mic').disabled=false;$('micTime').hidden=true;
    if(m.text){const t=$('text');const sep=t.value&&!/\\s$/.test(t.value)?' ':'';t.value+=sep+m.text;t.focus();}
  }
});

// Encode 16 kHz mono PCM WAV for local whisper.cpp transcription
const encodeWav=(pcm)=>{
  const v=new DataView(new ArrayBuffer(44+pcm.length*2));
  const w=(at,s)=>{for(let i=0;i<s.length;i++)v.setUint8(at+i,s.charCodeAt(i));};
  w(0,'RIFF');v.setUint32(4,36+pcm.length*2,true);w(8,'WAVEfmt ');v.setUint32(16,16,true);
  v.setUint16(20,1,true);v.setUint16(22,1,true);v.setUint32(24,16000,true);v.setUint32(28,32000,true);
  v.setUint16(32,2,true);v.setUint16(34,16,true);w(36,'data');v.setUint32(40,pcm.length*2,true);
  let peak=0;
  for(let i=0;i<pcm.length;i++){peak=Math.max(peak,Math.abs(pcm[i]));v.setInt16(44+i*2,Math.max(-1,Math.min(1,pcm[i]))*0x7fff,true);}
  return {buf:new Uint8Array(v.buffer),silent:peak<0.01};
};
const toBase64=(bytes)=>{let bin='';for(let i=0;i<bytes.length;i+=0x8000)bin+=String.fromCharCode(...bytes.subarray(i,i+0x8000));return btoa(bin);};

const toggleMic=async()=>{
  if(recording){recording.stop();return;}
  $('error').textContent='';
  if(!voiceReady){$('error').textContent='Local Whisper is not set up yet. Run: bash scripts/engines.sh';return;}
  if(!navigator.mediaDevices?.getUserMedia){$('error').textContent='Microphone capture is unavailable in this VS Code webview. Use the Eomara web app or run bash scripts/engines.sh.';return;}
  try{
    const stream=await navigator.mediaDevices.getUserMedia({audio:{channelCount:1,echoCancellation:true,noiseSuppression:true}});
    const chunks=[];
    const mr=new MediaRecorder(stream);
    mr.ondataavailable=(e)=>{if(e.data.size)chunks.push(e.data);};
    mr.onstop=async()=>{
      clearInterval(recTimer);stream.getTracks().forEach((t)=>t.stop());recording=null;
      $('mic').classList.remove('recording');$('micTime').hidden=true;
      try{
        $('mic').disabled=true;
        const blob=new Blob(chunks,{type:mr.mimeType});
        const ctx=new AudioContext();
        const decoded=await ctx.decodeAudioData(await blob.arrayBuffer());
        await ctx.close();
        const off=new OfflineAudioContext(1,Math.max(1,Math.ceil(decoded.duration*16000)),16000);
        const src=off.createBufferSource();src.buffer=decoded;src.connect(off.destination);src.start();
        const rendered=await off.startRendering();
        const {buf,silent}=encodeWav(rendered.getChannelData(0));
        if(silent){$('mic').disabled=false;$('error').textContent='No speech detected.';return;}
        vscode.postMessage({type:'transcribe',wavBase64:toBase64(buf)});
      }catch(err){$('mic').disabled=false;$('error').textContent='Could not process recording: '+(err.message||err);}
    };
    recording=mr;recSec=0;$('micTime').textContent='0:00';$('micTime').hidden=false;$('mic').classList.add('recording');
    recTimer=setInterval(()=>{recSec++;$('micTime').textContent=Math.floor(recSec/60)+':'+String(recSec%60).padStart(2,'0');},1000);
    mr.start();
  }catch(err){$('error').textContent='Microphone permission denied or unavailable: '+(err.message||err);}
};

// Drag & drop or paste files/images into the composer
const readDropped=async(fileList)=>{
  const out=[];
  for(const f of [...fileList]){
    if(f.type.startsWith('image/')){
      const dataUrl=await new Promise((res)=>{const r=new FileReader();r.onload=()=>res(String(r.result||''));r.readAsDataURL(f);});
      out.push({name:f.name||'pasted-image.png',kind:'image',dataUrl});
    }else{
      const text=await f.text();
      out.push({name:f.name,kind:'file',text});
    }
  }
  if(out.length)vscode.postMessage({type:'dropFiles',files:out});
};
const comp=$('composer');
comp.addEventListener('dragover',(e)=>{e.preventDefault();comp.classList.add('drag');});
comp.addEventListener('dragleave',()=>comp.classList.remove('drag'));
comp.addEventListener('drop',(e)=>{e.preventDefault();comp.classList.remove('drag');if(e.dataTransfer?.files?.length)void readDropped(e.dataTransfer.files);});
$('text').addEventListener('paste',(e)=>{if(e.clipboardData?.files?.length){e.preventDefault();void readDropped(e.clipboardData.files);}});

const go=()=>{
  if(busy)return vscode.postMessage({type:'stop'});
  const text=$('text').value;
  if(!text.trim()&&!$('attBar').children.length)return;
  $('error').textContent='';$('text').value='';
  vscode.postMessage({type:'send',text,mode:currentMode,context:$('context').checked,think});
};
$('model').onchange=(e)=>vscode.postMessage({type:'model',model:e.target.value});
$('thinkBtn').onclick=()=>{think=!think;$('thinkBtn').setAttribute('aria-pressed',String(think));};
$('mic').onclick=()=>void toggleMic();
$('upload').onclick=()=>vscode.postMessage({type:'pickFiles'});
$('at').onclick=()=>vscode.postMessage({type:'mention'});
$('reviewBtn').onclick=()=>vscode.postMessage({type:'review'});
$('appBtn').onclick=()=>vscode.postMessage({type:'openApp'});
$('yes').onclick=()=>vscode.postMessage({type:'approve'});
$('no').onclick=()=>vscode.postMessage({type:'reject'});
$('diff').onclick=()=>vscode.postMessage({type:'diff'});
$('carry').onclick=()=>{setMode('auto');vscode.postMessage({type:'send',text:'Carry out the plan.',mode:'auto'});};
$('carryAsk').onclick=()=>{setMode('ask');vscode.postMessage({type:'send',text:'Carry out the plan.',mode:'ask'});};
$('send').onclick=go;
$('new').onclick=()=>vscode.postMessage({type:'new'});
$('text').onkeydown=(e)=>{if(e.key==='Enter'&&!e.shiftKey&&!e.isComposing){e.preventDefault();if(!busy)go();}};
vscode.postMessage({type:'ready'});
</script></body></html>`;
}
