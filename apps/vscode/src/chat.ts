// The side bar: chat and agent tasks, with files, a choice of the model and dictation. Nothing of it is stored.
import { randomBytes } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { basename, extname, join } from 'node:path';
import * as vscode from 'vscode';
import { Agent, type Mode } from './agent';
import { api, apiRaw, effort, events, LEVELS, model, pdf } from './engine';
import { page } from './page';
import type { Reviews } from './review';

/** The mark at the top of the panel. As data, because the panel may load no file. */
function logo(): string {
  try { return 'data:image/png;base64,' + readFileSync(join(__dirname, '../media/icon.png')).toString('base64'); } catch { return ''; }
}

export interface Attachment {
  id: string;
  name: string;
  kind: 'file' | 'image';
  text?: string;
  dataUrl?: string;
}

interface Message {
  id: string;
  /** The agent task that it belongs to. */
  run?: string;
  role: 'user' | 'assistant';
  content: string;
  thinking?: string;
  mode?: string;
  files?: { name: string; text: string }[];
  images?: string[];
  imageNames?: string[];
  sources?: Sources;
  /** What the engine did, whatever the model says about it. */
  record?: string;
}

/** Where an answer comes from, and what in it is not in the documents. */
export interface Sources {
  id?: string;
  /** The folders of the passages. */
  folders?: string[];
  origin?: { folders: string[]; collections: string[]; gone: boolean };
  name?: string;
  passages?: { n: number; name: string; place?: string; heading?: string; text: string; used?: boolean }[];
  check?: { open?: { text: string; why: string }[] };
}
interface Collection { id: string; name: string; documents: number }

export interface ModelCatalog {
  default: string;
  models: string[];
  installed: { name: string; capabilities?: string[]; provider?: string; efforts?: string[]; effort_by?: string }[];
  voice: boolean;
}

const newId = () => randomBytes(6).toString('hex');
const MOST = 60_000;
const MAX_IMAGE_BYTES = 8 * 1024 * 1024;
const SECRET_DIRS = new Set(['.ssh', '.aws', '.gnupg', 'secret', 'secrets']);
const SECRET_NAMES = new Set([
  '.netrc',
  '.npmrc',
  '.pypirc',
  '.git-credentials',
  'keys.env',
  'cli.token',
  'secret.key',
  'secrets.json',
  'secrets.yaml',
  'secrets.yml',
]);
const SECRET_EXTS = ['.pem', '.key', '.p12', '.pfx', '.keystore', '.jks', '.kdbx'];
const IMAGE_EXT: Record<string, string> = {
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
  '.gif': 'image/gif',
};

export function isSecretPath(name: string): boolean {
  const parts = name.replace(/\\/g, '/').split('/').filter(Boolean);
  for (let i = 0; i < parts.length; i++) {
    const seg = parts[i]!.toLowerCase();
    const last = i === parts.length - 1;
    if (!last && SECRET_DIRS.has(seg)) return true;
    if (SECRET_NAMES.has(seg)) return true;
    if (seg.startsWith('.env') && seg !== '.env.example' && seg !== '.env.sample' && seg !== '.env.template') return true;
    if (seg.startsWith('id_') && !seg.endsWith('.pub')) return true;
    if (seg.startsWith('credentials')) return true;
    if (SECRET_EXTS.some((ext) => seg.endsWith(ext))) return true;
  }
  return false;
}

export class Chat implements vscode.WebviewViewProvider {
  messages: Message[] = [];
  attachments: Attachment[] = [];
  catalog: ModelCatalog = { default: '', models: [], installed: [], voice: false };
  error = '';
  collections: Collection[] = [];
  /** The collection of documents that answers come from. */
  knowledge = '';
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
    view.webview.html = page(randomBytes(16).toString('base64url'), logo());
    const opened = () => this.post({ type: 'open', name: this.openFile() });
    const watching = [
      vscode.window.onDidChangeActiveTextEditor(opened),
      vscode.window.onDidChangeTextEditorSelection(opened),
      vscode.workspace.onDidChangeConfiguration((e) => { if (e.affectsConfiguration('eomara')) this.show(); }),
    ];
    view.onDidDispose(() => { this.view = undefined; watching.forEach((w) => w.dispose()); });
    view.webview.onDidReceiveMessage((m: {
      type: string;
      text?: string;
      context?: boolean;
      mode?: string;
      workflow?: boolean;
      effort?: string;
      model?: string;
      knowledge?: string;
      id?: string;
      step?: string;
      files?: { name: string; kind: 'file' | 'image'; text?: string; dataUrl?: string }[];
      wavBase64?: string;
    }) => {
      if (m.type === 'ready') {
        void this.refreshModels();
        void this.refreshKnowledge();
        this.show();
        if (this.waiting) { this.post({ type: 'fill', text: this.waiting }); this.waiting = ''; }
      }
      if (m.type === 'send' && (m.text?.trim() || this.attachments.length)) {
        const text = (m.text ?? '').trim();
        if (m.mode && m.mode !== 'chat') void this.task(text || 'Inspect the attached files.', m.mode as Mode, !!m.workflow);
        else void this.ask(text, m.context !== false);
      }
      if (m.type === 'stop') { this.stop?.abort(); void this.guard(() => this.agent.stop()); }
      if (m.type === 'new') this.newChat();
      if (m.type === 'approve' || m.type === 'reject') void this.guard(async () => {
        this.error = ''; // of words that were not sent
        await this.agent.decide(m.type === 'approve', (m.text ?? '').trim(), m.step);
      });
      if (m.type === 'diff') void this.guard(() => this.agent.diff());
      if (m.type === 'effort') void this.guard(() => this.setEffort(m.effort ?? ''));
      if (m.type === 'model') {
        if (typeof m.model === 'string') void this.guard(() => this.setModel(m.model!));
        else void vscode.commands.executeCommand('eomara.model');
      }
      if (m.type === 'refreshModels') void this.refreshModels();
      if (m.type === 'refreshKnowledge') void this.refreshKnowledge();
      if (m.type === 'knowledge') { this.knowledge = m.knowledge ?? ''; this.show(); }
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
          try {
            const bytes = Buffer.from(m.wavBase64!, 'base64');
            const text = await this.transcribe(bytes);
            this.post({ type: 'voiceResult', text });
          } catch (err) {
            this.post({ type: 'voiceResult', text: '' });
            throw err;
          }
        });
      }
      if (m.type === 'review') void vscode.commands.executeCommand('eomara.review');
      if (m.type === 'openApp') void vscode.commands.executeCommand('eomara.app');
      if (m.type === 'delete' && m.id) void this.guard(async () => {
        const yes = await vscode.window.showWarningMessage('Delete this message for good?', { modal: true, detail: 'The rest of the chat stays.' }, 'Delete');
        if (yes) await this.remove(m.id!);
      });
      if (m.type === 'document' && m.id) void this.guard(() => this.openDocument(m.id!));
      if (m.type === 'pdf' && m.id) void this.guard(() => this.savePdf(m.id!));
      if (m.type === 'copy' && m.text) void vscode.env.clipboard.writeText(m.text);
    });
  }

  /** Opens an answer as a Markdown file that is not saved yet, with its preview beside it. */
  async openDocument(id: string): Promise<void> {
    const content = this.messages.find((m) => m.id === id)?.content;
    if (!content) return;
    await vscode.window.showTextDocument(await vscode.workspace.openTextDocument({ language: 'markdown', content }), { preview: false });
    await vscode.commands.executeCommand('markdown.showPreviewToSide');
  }

  async savePdf(id: string): Promise<void> {
    const content = this.messages.find((m) => m.id === id)?.content;
    if (!content) return;
    let title = 'Document';
    let inCode = false;
    for (const line of content.replace(/\r\n?/g, '\n').split('\n')) {
      if (/^ {0,3}(?:```|~~~)/.test(line)) inCode = !inCode;
      else if (!inCode) {
        const h = /^#{1,3}\s+(.+?)\s*#*$/.exec(line);
        if (h?.[1]) { title = h[1].replace(/[*_`]/g, '').trim() || 'Document'; break; }
      }
    }
    const name = (title.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-+|-+$/g, '').slice(0, 60) || 'document') + '.pdf';
    const folder = vscode.workspace.workspaceFolders?.[0]?.uri;
    const to = await vscode.window.showSaveDialog({ filters: { PDF: ['pdf'] }, ...(folder ? { defaultUri: vscode.Uri.joinPath(folder, name) } : {}) });
    if (!to) return;
    await vscode.workspace.fs.writeFile(to, await pdf(title, content));
    void vscode.window.showInformationMessage(`Saved ${basename(to.fsPath)}.${/^```(mermaid|drawio)/m.test(content) ? ' Its diagrams are text. The app can save them as pictures.' : ''}`);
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

  /** The collections of documents. One that was deleted in the app is let go. */
  async refreshKnowledge(): Promise<Collection[]> {
    try {
      this.collections = (await api<{ knowledge: Collection[] }>('/api/knowledge')).knowledge.map(({ id, name, documents }) => ({ id, name, documents }));
      if (!this.collections.some((k) => k.id === this.knowledge)) this.knowledge = '';
    } catch {
      // An older engine has none, and one that is not running yet is asked again later.
    }
    this.post({ type: 'knowledge', collections: this.collections, knowledge: this.knowledge });
    return this.collections;
  }

  async setModel(value: string): Promise<void> {
    await vscode.workspace.getConfiguration('eomara').update('model', value || undefined, vscode.ConfigurationTarget.Global);
    this.show();
  }

  async setEffort(value: string): Promise<void> {
    await vscode.workspace.getConfiguration('eomara').update('effort', value || undefined, vscode.ConfigurationTarget.Global);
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
    if (isSecretPath(uri.fsPath) || isSecretPath(name)) {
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
        id: newId(),
        name,
        kind: 'image',
        dataUrl: `data:${mime};base64,${Buffer.from(raw).toString('base64')}`,
      };
      this.attachments.push(att);
      return att;
    }
    const text = new TextDecoder().decode(raw).slice(0, MOST);
    const att: Attachment = { id: newId(), name, kind: 'file', text };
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
        const m = /^data:image\/(png|jpeg|webp|gif);base64,([A-Za-z0-9+/=]+)$/.exec(item.dataUrl);
        if (!m?.[2]) {
          this.error = `Skipped ${item.name}: only PNG, JPEG, WebP and GIF images are supported.`;
          continue;
        }
        const bytes = Math.floor((m[2].length * 3) / 4);
        if (bytes > MAX_IMAGE_BYTES) {
          this.error = `Skipped ${item.name}: images must be under 8 MB.`;
          continue;
        }
        const att: Attachment = { id: newId(), name: item.name, kind: 'image', dataUrl: item.dataUrl };
        this.attachments.push(att);
        added.push(att);
      } else if (item.kind === 'file' && typeof item.text === 'string') {
        const att: Attachment = { id: newId(), name: item.name, kind: 'file', text: item.text.slice(0, MOST) };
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

  newChat() {
    this.stop?.abort();
    void this.guard(() => this.agent.stop());
    this.agent.forget();
    this.messages = [];
    this.attachments = [];
    this.error = '';
    this.show();
  }

  /** Deletes one message. A reply or task that is still going on for it stops. */
  async remove(id: string): Promise<void> {
    const at = this.messages.findIndex((m) => m.id === id);
    const gone = this.messages[at];
    if (!gone) return;
    const going = at >= this.messages.findLastIndex((m) => m.role === 'user');
    this.messages = this.messages.filter((m) => m !== gone);
    if (going) this.stop?.abort();
    if (going && this.agent.busy) {
      const stopped = this.agent.stop();
      this.agent.forget();
      await stopped;
    }
    else if (gone.run && gone.run === this.agent.run?.id) this.agent.forget(); // or the next task would go on from it
    this.show();
  }

  /** A task for the agent. The next one goes on from it until the person presses New. */
  async task(goal: string, mode: Mode, workflow = false) {
    if (this.stop || this.agent.busy) return;
    this.error = '';
    const attachedFiles = this.attachments.filter((a) => a.kind === 'file' && a.text).map((a) => ({ name: a.name, text: a.text! }));
    this.attachments = [];
    const asked: Message = { id: newId(), role: 'user', content: goal, mode, files: attachedFiles };
    this.messages.push(asked);
    this.show();
    await this.guard(async () => {
      const run = await this.agent.start(goal, mode, attachedFiles, workflow, this.knowledge).catch((err: unknown) => {
        if (this.messages.includes(asked)) throw err;
      });
      if (!this.messages.includes(asked)) return;
      if (!run) { this.messages = this.messages.filter((m) => m !== asked); return; }
      asked.run = run.id;
      this.messages.push({ id: newId(), run: run.id, role: 'assistant', content: run.final_answer ?? `Stopped: ${run.halt_reason ?? 'no answer'}`, mode, ...(run.record?.length ? { record: run.record.join('. ') + '.' } : {}) });
    });
    this.show();
    return asked.run ? this.agent.run : undefined;
  }

  private state() {
    const r = this.agent.run, p = r?.pending_approval;
    const currentModel = model() ?? '';
    const activeName = currentModel || this.catalog.default || '';
    const installedEntry = this.catalog.installed.find((x) => x.name === activeName);
    const has = installedEntry?.efforts ?? [];
    return {
      model: currentModel,
      models: this.catalog.models,
      defaultModel: this.catalog.default,
      levels: LEVELS.filter(([id]) => has.includes(id)),
      effort: effort() ?? '',
      stage: this.agent.busy && r?.workflow ? r.stage ?? '' : '',
      openFile: this.openFile(),
      collections: this.collections,
      knowledge: this.knowledge,
      voiceReady: this.catalog.voice,
      attachments: this.attachments.map((a) => ({ id: a.id, name: a.name, kind: a.kind, dataUrl: a.dataUrl })),
      plan: !this.agent.busy && r?.mode === 'plan' && r.state === 'done',
      steps: this.agent.busy ? r?.steps.map((s) => ({
        tool: s.tool,
        detail: String(s.args.path ?? s.args.program ?? s.args.query ?? s.args.pattern ?? s.args.question ?? ''),
        decision: s.decision,
      })) ?? [] : [],
      wait: p && this.agent.busy ? {
        step: p.step_id,
        question: p.question ?? '',
        options: p.options ?? [],
        what: p.tool === 'run_command'
          ? `Run: ${[p.args.program, ...(Array.isArray(p.args.args) ? p.args.args : [])].join(' ')}${p.args.network ? ' (with network)' : ''}`
          : p.args.path ? `Change ${String(p.args.path)}` : `${p.tool} ${JSON.stringify(p.args)}`,
        reason: p.reason,
        file: !!p.args.path,
      } : null,
    };
  }

  show() {
    const waits = this.agent.busy && this.agent.run?.pending_approval;
    if (this.view) this.view.badge = waits ? { value: 1, tooltip: waits.question ? 'The agent asks you something' : 'The agent waits for your OK' } : undefined;
    this.post({
      type: 'all',
      busy: !!this.stop || this.agent.busy,
      error: this.error,
      ...this.state(),
      messages: this.messages.map((m) => ({
        id: m.id,
        role: m.role,
        content: m.content,
        thinking: m.thinking,
        mode: m.mode,
        files: m.files?.map((f) => f.name),
        imageNames: m.imageNames,
        sources: m.sources,
        record: m.record,
      })),
    });
  }

  private editor(): vscode.TextEditor | undefined {
    const editor = vscode.window.activeTextEditor ?? vscode.window.visibleTextEditors.find((e) => e.document.uri.scheme === 'file');
    if (!editor || editor.document.uri.scheme !== 'file' || isSecretPath(vscode.workspace.asRelativePath(editor.document.uri))) return undefined;
    return editor;
  }
  /** What the page says about it. */
  private openFile(): string {
    const editor = this.editor();
    if (!editor) return '';
    const lines = editor.selection.isEmpty ? 0 : editor.selection.end.line - editor.selection.start.line + 1;
    return basename(editor.document.uri.fsPath) + (lines ? `, ${lines} line${lines === 1 ? '' : 's'}` : '');
  }

  /** What the editor shows now: the selection or the whole file, and its problems. Files with secrets stay out. */
  private context(): { name: string; text: string }[] {
    const editor = this.editor();
    if (!editor) return [];
    const name = vscode.workspace.asRelativePath(editor.document.uri);
    const some = !editor.selection.isEmpty;
    const text = editor.document.getText(some ? editor.selection : undefined).slice(0, MOST);
    const problems = vscode.languages.getDiagnostics(editor.document.uri).slice(0, 20).map((d) => `line ${d.range.start.line + 1}: ${d.message}`);
    return [{ name: some ? `${name}, lines ${editor.selection.start.line + 1} to ${editor.selection.end.line + 1}` : name, text: text + (problems.length ? `\n\nProblems that the editor shows:\n${problems.join('\n')}` : '') }];
  }

  async ask(text: string, withContext: boolean): Promise<string> {
    if (this.stop || this.agent.busy) return '';
    const fact = /^\/remember\s+([^]+)/.exec(text)?.[1]?.trim();
    if (fact) { // nothing to ask a model
      this.error = '';
      try {
        await api('/api/memories', 'POST', { text: fact });
        this.messages.push({ id: newId(), role: 'user', content: text, mode: 'chat' }, { id: newId(), role: 'assistant', content: 'I will remember that. The app lists it under All tools, Memory.' });
      } catch (err) { this.error = err instanceof Error ? err.message : String(err); }
      this.show();
      return this.error ? '' : this.messages.at(-1)!.content;
    }
    const stop = this.stop = new AbortController();
    const attachedFiles = this.attachments.filter((a) => a.kind === 'file' && a.text).map((a) => ({ name: a.name, text: a.text! }));
    const attachedImages = this.attachments.filter((a) => a.kind === 'image' && a.dataUrl);
    this.attachments = [];
    const files = [...(withContext ? this.context() : []), ...attachedFiles];
    const images = attachedImages.map((a) => a.dataUrl!);
    const imageNames = attachedImages.map((a) => a.name);
    this.messages.push({
      id: newId(),
      role: 'user',
      content: text,
      mode: 'chat',
      files,
      ...(images.length ? { images, imageNames } : {}),
    });
    const answer: Message = { id: newId(), role: 'assistant', content: '', thinking: '' };
    this.show();
    this.error = '';
    let id = '';
    try {
      const payload = this.messages.map((m) => ({
        role: m.role,
        content: m.content,
        ...(m.files?.length ? { files: m.files } : {}),
        ...(m.images?.length ? { images: m.images } : {}),
        // Where an answer came from, so that the engine can keep locked documents from a cloud model.
        ...(m.sources ? { sources: { id: m.sources.id, folders: m.sources.folders, origin: m.sources.origin } } : {}),
        ...(m.run ? { run: m.run } : {}),
      }));
      ({ id } = await api<{ id: string }>('/api/chat/generations', 'POST', {
        messages: payload,
        model: model(),
        memory: true,
        effort: effort(),
        ...(this.knowledge ? { knowledge_id: this.knowledge } : {}),
      }));
      if (stop.signal.aborted) throw new Error('stopped'); // while the engine was asked
      this.messages.push(answer);
      let step = '';
      for await (const e of events(`/api/generations/${id}/events`, stop.signal)) {
        if (e.name === 'snapshot') {
          answer.content = String(e.data.content ?? '');
          if (e.data.thinking) answer.thinking = String(e.data.thinking);
          if (e.data.sources) answer.sources = e.data.sources as Sources;
        }
        if (e.name === 'thinking') answer.thinking = (answer.thinking ?? '') + String(e.data.delta ?? '');
        if (e.name === 'token') answer.content += String(e.data.delta ?? '');
        if (e.name === 'sources') answer.sources = e.data as unknown as Sources; // shown below the answer when it ends
        if (e.name === 'progress' && e.data.stage === 'writing') step = `Writing part ${e.data.at} of ${e.data.of}: ${e.data.label}`;
        if (e.name === 'progress' && e.data.stage === 'reading') step = `Reading page ${e.data.at} of ${e.data.of}: ${e.data.name}`;
        if (e.name === 'context') {
          const list = (v: unknown) => (Array.isArray(v) ? v.map(String) : []);
          const out = list(e.data.unread_files), links = list(e.data.unread_links);
          if (Number(e.data.dropped_messages ?? 0) > 0 || out.length) step = `Did not fit the model: ${out.join(', ') || 'earlier messages'}.`;
          if (links.length) step = `Links that were not read: ${links.join('; ')}.`;
        }
        if (e.name === 'error') throw new Error(String(e.data.error ?? 'The model gave no answer.'));
        this.post({ type: 'part', content: answer.content, thinking: answer.thinking, step });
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
