// Agent tasks in the side bar: the engine runs them, and the person decides here about each change and command.
import { join } from 'node:path';
import * as vscode from 'vscode';
import { api, effort, model } from './engine';
import type { Folder, Reviews } from './review';

export type Mode = 'ask' | 'edits' | 'plan' | 'auto' | 'turbo';
interface Pending { step_id: string; tool: string; args: Record<string, unknown>; action_digest: string; reason: string }
export interface Run { id: string; state: string; mode: Mode; goal: string; final_answer?: string; halt_reason?: string; pending_approval?: Pending; effort?: string; workflow?: boolean; stage?: string; steps: { seq: number; tool: string; args: Record<string, unknown>; decision: string }[] }

/** Shows what a file would look like. The text is held here and never written to the disk. */
class Proposed implements vscode.TextDocumentContentProvider {
  private texts = new Map<string, string>();
  provideTextDocumentContent(uri: vscode.Uri) { return this.texts.get(uri.toString()) ?? ''; }
  hold(path: string, side: string, text: string): vscode.Uri {
    const uri = vscode.Uri.from({ scheme: 'eomara', path: '/' + path, query: `${side}-${this.texts.size}` });
    this.texts.set(uri.toString(), text);
    return uri;
  }
  clear() { this.texts.clear(); }
}

export class Agent implements vscode.Disposable {
  run?: Run;
  private folder?: Folder;
  private proposed = new Proposed();
  private registered = vscode.workspace.registerTextDocumentContentProvider('eomara', this.proposed);
  private going = false;
  private gen = 0;
  constructor(private reviews: Reviews, private show: () => void) {}
  dispose() { this.registered.dispose(); }
  get busy() { return this.going; }

  async start(goal: string, mode: Mode, files?: { name: string; text: string }[], workflow = false, knowledge = ''): Promise<Run | undefined> {
    if (this.going) return;
    this.going = true;
    const mine = ++this.gen;
    this.show();
    try {
      const folder = await this.reviews.folder();
      if (mine !== this.gen || !folder || (mode !== 'plan' && !(await this.reviews.allowChanges(folder)))) return;
      await vscode.workspace.saveAll(false);
      if (mine !== this.gen) return;
      this.folder = folder;
      const started = await api<Run>('/api/agent/runs', 'POST', {
        agent: 'engineer',
        goal,
        mode,
        model: model(),
        effort: effort(),
        ...(workflow && mode !== 'plan' ? { workflow } : {}),
        folder: this.folder.id,
        parent: this.run?.id,
        ...(knowledge ? { knowledge_id: knowledge } : {}),
        ...(files?.length ? { files } : {}),
      });
      if (mine !== this.gen) {
        await this.cancel(started.id);
        return;
      }
      this.run = started;
      const runId = started.id;
      let shown = '';
      const pollMs = mode === 'turbo' ? 250 : mode === 'auto' ? 450 : 700;
      let current = started;
      while (!['done', 'halted'].includes(current.state)) {
        this.show();
        const p = current.pending_approval;
        if (p && p.step_id !== shown) { shown = p.step_id; await this.diff().catch(() => {}); }
        await new Promise((next) => setTimeout(next, pollMs));
        if (mine !== this.gen || !this.run) return;
        current = await api<Run>(`/api/agent/runs/${runId}`);
        if (mine !== this.gen || !this.run) return;
        this.run = current;
      }
      return current;
    } finally {
      if (mine === this.gen) {
        this.going = false;
        this.proposed.clear();
        this.show();
      }
    }
  }
  /** Opens the change that waits, as a diff in the editor. */
  async diff() {
    const p = this.run?.pending_approval;
    const folder = this.folder;
    if (!p || !folder || !['write_file', 'edit_file'].includes(p.tool)) return;
    const mine = this.gen;
    const path = String(p.args.path ?? '');
    const read = async () => new TextDecoder().decode(await vscode.workspace.fs.readFile(vscode.Uri.file(join(folder.path, path))));
    const before = await read().catch(() => '');
    if (mine !== this.gen) return;
    const after = p.tool === 'write_file' ? String(p.args.content ?? '') : before.split(String(p.args.old_text)).join(String(p.args.new_text)); // it occurs once, the engine checked
    await vscode.commands.executeCommand('vscode.diff', this.proposed.hold(path, 'before', before), this.proposed.hold(path, 'after', after), `${path} (proposed)`, { preview: true, preserveFocus: true });
  }
  async decide(approved: boolean) {
    const run = this.run;
    const p = run?.pending_approval;
    if (!run || !p) return;
    const mine = this.gen;
    const updated = await api<Run>(`/api/agent/runs/${run.id}/approvals/${p.step_id}`, 'POST', { approved, action_digest: p.action_digest });
    if (mine !== this.gen) return;
    this.run = updated;
    this.show();
  }
  private cancel(id: string) { return api(`/api/agent/runs/${id}/cancel`, 'POST', {}); }
  async stop() { if (this.run && this.going) await this.cancel(this.run.id); }
  forget() { this.gen++; this.going = false; this.run = undefined; this.proposed.clear(); }
  async pickFile(): Promise<string | undefined> {
    const folder = await this.reviews.folder();
    if (!folder) return;
    const pick = vscode.window.createQuickPick();
    pick.placeholder = 'Name a file for the task';
    let asked = 0;
    const find = async (q: string) => {
      const mine = ++asked;
      const { files } = await api<{ files: string[] }>(`/api/workspace/files?folder=${encodeURIComponent(folder.id)}&q=${encodeURIComponent(q)}`);
      if (mine === asked) pick.items = files.map((label) => ({ label }));
    };
    pick.onDidChangeValue((q) => void find(q).catch(() => {}));
    void find('').catch(() => {});
    pick.show();
    return new Promise((done) => {
      pick.onDidAccept(() => { done(pick.selectedItems[0]?.label); pick.hide(); });
      pick.onDidHide(() => { done(undefined); pick.dispose(); });
    });
  }
}
