// Shows the findings of a code review as comments beside the code, and as marks in the Problems list.
import { isAbsolute, relative } from 'node:path';
import * as vscode from 'vscode';
import { api, model, effort } from './engine';

export interface Folder { id: string; path: string; access: 'read' | 'write' }
interface Finding { id: string; path: string; line: number; end_line: number; severity: string; category: string; title: string; body: string; original: string | null; replacement: string | null; state: string }
interface Review { id: string; status: string; summary: string; error: string | null; findings: Finding[] }
interface Thread extends vscode.CommentThread { review: string; finding: Finding; folder: Folder }

export class Reviews implements vscode.Disposable {
  private controller = vscode.comments.createCommentController('eomara', 'Eomara AI review');
  private marks = vscode.languages.createDiagnosticCollection('eomara');
  threads: Thread[] = [];
  private running = false;

  dispose() { this.controller.dispose(); this.marks.dispose(); }
  clear() { this.threads.forEach((t) => t.dispose()); this.threads = []; this.marks.clear(); }

  /** The folder as the engine knows it. A new one is added only when the person agrees. */
  async folder(): Promise<Folder | undefined> {
    const open = vscode.workspace.workspaceFolders?.filter((f) => f.uri.scheme === 'file') ?? [];
    const at = open.length > 1 ? (await vscode.window.showWorkspaceFolderPick())?.uri : open[0]?.uri;
    if (!at) { if (!open.length) throw new Error('Open a folder first.'); return; }
    const find = async () => {
      const { folders } = await api<{ folders: Folder[] }>('/api/workspace');
      const real = vscode.Uri.file(await import('node:fs/promises').then((fs) => fs.realpath(at.fsPath))).fsPath;
      const same = (a: string, b: string) => (process.platform === 'win32' ? a.toLowerCase() === b.toLowerCase() : a === b);
      return folders.find((f) => same(f.path, real));
    };
    const known = await find();
    if (known) return known;
    const yes = 'Allow Reading';
    if (await vscode.window.showInformationMessage(`May Eomara AI read the folder ${at.fsPath}?`, { modal: true, detail: 'You can take this back in the app, under Folders.' }, yes) !== yes) return;
    await api('/api/workspace/folders', 'POST', { path: at.fsPath, access: 'read' });
    return find();
  }

  async run(mode: 'working' | 'staged' | 'branch', base?: string): Promise<Review | undefined> {
    if (this.running) throw new Error('A review is running already.');
    this.running = true;
    try {
      const folder = await this.folder();
      if (!folder) return;
      await vscode.workspace.saveAll(false);
      const { id } = await api<Review>('/api/reviews', 'POST', { folder_id: folder.id, mode, base, model: model(), effort: effort() });
      const done = await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: 'Eomara AI reads your changes', cancellable: true }, async (_, stop) => {
        stop.onCancellationRequested(() => void api(`/api/reviews/${id}/cancel`, 'POST', {}).catch(() => {}));
        for (;;) {
          const r = await api<Review>(`/api/reviews/${id}`);
          if (r.status !== 'running') return stop.isCancellationRequested ? undefined : r;
          await new Promise((next) => setTimeout(next, 700));
        }
      });
      if (!done) return;
      if (done.status === 'failed') throw new Error(done.error ?? 'The review failed.');
      this.show(done, folder);
      return done;
    } finally { this.running = false; }
  }

  private show(review: Review, folder: Folder) {
    this.clear();
    for (const finding of review.findings.filter((f) => f.state === 'open')) {
      const uri = vscode.Uri.joinPath(vscode.Uri.file(folder.path), finding.path);
      const inside = relative(folder.path, uri.fsPath);
      if (inside.startsWith('..') || isAbsolute(inside)) continue;
      const range = new vscode.Range(Math.max(0, finding.line - 1), 0, Math.max(0, finding.end_line - 1), 999);
      const text = new vscode.MarkdownString(); // not trusted: a finding cannot run commands or load pictures
      text.appendText(finding.body);
      if (finding.replacement !== null) text.appendMarkdown('\n\nSuggested change:\n').appendCodeblock(finding.replacement);
      const thread = this.controller.createCommentThread(uri, range, [{ author: { name: 'Eomara AI' }, label: `${finding.severity} · ${finding.category}`, body: text, mode: vscode.CommentMode.Preview }]) as Thread;
      Object.assign(thread, { review: review.id, finding, folder });
      thread.label = finding.title;
      thread.canReply = false;
      thread.contextValue = finding.original === null ? 'note' : 'fix';
      thread.collapsibleState = vscode.CommentThreadCollapsibleState.Expanded;
      this.threads.push(thread);
    }
    this.mark();
  }
  private mark() {
    this.marks.clear();
    const kind = (s: string) => s === 'critical' || s === 'high' ? vscode.DiagnosticSeverity.Error : s === 'medium' ? vscode.DiagnosticSeverity.Warning : vscode.DiagnosticSeverity.Information;
    for (const t of this.threads) {
      const d = new vscode.Diagnostic(t.range!, t.finding.title, kind(t.finding.severity));
      d.source = 'Eomara AI';
      this.marks.set(t.uri, [...(this.marks.get(t.uri) ?? []), d]);
    }
  }
  private drop(t: Thread) { t.dispose(); this.threads = this.threads.filter((x) => x !== t); this.mark(); }

  async allowChanges(folder: Folder): Promise<boolean> {
    if (folder.access === 'write') return true;
    const yes = 'Allow Changes';
    if (await vscode.window.showInformationMessage('Eomara AI may only read this folder. Allow it to change files here too?', { modal: true }, yes) !== yes) return false;
    await api('/api/workspace/folders', 'POST', { path: folder.path, access: 'write' });
    folder.access = 'write';
    return true;
  }
  /** The engine makes the change, so that it checks the text once more and keeps the old one for an undo. */
  async apply(t: Thread) {
    const open = vscode.workspace.textDocuments.find((d) => d.uri.fsPath === t.uri.fsPath);
    if (open?.isDirty) throw new Error('Save the file first.');
    if (!(await this.allowChanges(t.folder))) return;
    await api(`/api/reviews/${t.review}/findings/${t.finding.id}/apply`, 'POST', {});
    this.drop(t);
    vscode.window.setStatusBarMessage('The change is applied. `eomara undo` takes it back.', 6000);
  }
  async dismiss(t: Thread) {
    await api(`/api/reviews/${t.review}/findings/${t.finding.id}/dismiss`, 'POST', {});
    this.drop(t);
  }
}
export type { Thread };
