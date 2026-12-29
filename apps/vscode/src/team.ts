// The team of agents in the side bar: what each task does, what needs the person, and the differences in the editor.
// Plans are changed on the page of the app, so there is no second place for them.
import { isAbsolute, relative } from 'node:path';
import * as vscode from 'vscode';
import { api, effort, model } from './engine';
import type { Reviews } from './review';

type Column = 'needs' | 'working' | 'todo' | 'later' | 'done' | 'left out';
interface Changed { path: string; state: 'new' | 'changed' | 'deleted' }
export interface Card { id: string; n: number; title: string; state: string; column: Column; says: string; why: string | null; why_code: string | null; role_name: string; steps: number; run_id: string | null; digest: string | null }
export interface Team { id: string; rev: number; mark: string; name: string; state: string; says: string; why: string | null; why_code: string | null; done: number; all: number; changed: boolean; digest: string | null; folder: { path: string }; cards: Card[] }
interface Pending { step_id: string; tool: string; args: Record<string, unknown>; action_digest: string; reason: string; diff?: string }

const TITLES: [Column, string][] = [['needs', 'Needs you'], ['working', 'Working'], ['todo', 'To do'], ['done', 'Done'], ['later', 'Later']];
const ICONS: Record<Column, string> = { needs: 'warning', working: 'sync~spin', todo: 'circle-outline', done: 'check', later: 'clock', 'left out': 'circle-slash' };
type Node = { column: Column; title: string } | { card: Card };

/** Texts of a change. They are held here, are read only, and are never written to the disk. */
class Shown implements vscode.TextDocumentContentProvider {
  private texts = new Map<string, string>();
  provideTextDocumentContent(uri: vscode.Uri) { return this.texts.get(uri.toString()) ?? ''; }
  hold(path: string, side: string, text: string): vscode.Uri {
    const uri = vscode.Uri.from({ scheme: 'eomara-team', path: '/' + path, query: side });
    this.texts.set(uri.toString(), text);
    if (this.texts.size > 200) this.texts.delete(this.texts.keys().next().value!);
    return uri;
  }
}

export class Teams implements vscode.Disposable, vscode.TreeDataProvider<Node> {
  team?: Team;
  private changed = new vscode.EventEmitter<Node | undefined>();
  onDidChangeTreeData = this.changed.event;
  private shown = new Shown();
  private view = vscode.window.createTreeView<Node>('eomara.team', { treeDataProvider: this });
  private bar = vscode.window.createStatusBarItem('eomara.team', vscode.StatusBarAlignment.Left, 0);
  private timer?: ReturnType<typeof setTimeout>;
  private gone = false;
  private round = 0;
  private things: vscode.Disposable[];

  constructor(private reviews: Reviews) {
    this.bar.name = 'Eomara AI Team';
    this.bar.command = 'eomara.teamNeeds';
    this.things = [this.view, this.bar, this.changed, vscode.workspace.registerTextDocumentContentProvider('eomara-team', this.shown),
      this.view.onDidChangeVisibility((e) => { if (e.visible) void this.refresh(); })];
    void this.refresh();
  }
  dispose() { this.gone = true; clearTimeout(this.timer); this.things.forEach((x) => x.dispose()); }

  // ---- the list ----
  getTreeItem(n: Node): vscode.TreeItem {
    if ('column' in n) {
      const l = this.of(n.column);
      const item = new vscode.TreeItem(`${n.title} (${l.length})`, n.column === 'done' || n.column === 'later' ? vscode.TreeItemCollapsibleState.Collapsed : vscode.TreeItemCollapsibleState.Expanded);
      item.id = n.column;
      return item;
    }
    const c = n.card, item = new vscode.TreeItem(`${c.n} ${c.title}`);
    item.id = c.id;
    item.description = c.says;
    item.tooltip = [c.role_name, c.why].filter(Boolean).join('\n');
    item.iconPath = new vscode.ThemeIcon(ICONS[c.column], c.column === 'needs' ? new vscode.ThemeColor('list.warningForeground') : undefined);
    item.command = { command: 'eomara.teamCard', title: 'Look at the Task', arguments: [c.n] };
    item.accessibilityInformation = { label: `Task ${c.n}, ${c.title}, ${c.says}` };
    return item;
  }
  getChildren(n?: Node): Node[] {
    if (!this.team) return [];
    if (!n) return TITLES.filter(([id]) => this.of(id).length).map(([column, title]) => ({ column, title }));
    return 'column' in n ? this.of(n.column).map((card) => ({ card })) : [];
  }
  /** There is something to take only when nobody works on it any more. */
  get result() { return !!this.team?.changed && ['finished', 'stopped'].includes(this.team.state); }
  private of(column: Column) { return this.team?.cards.filter((c) => c.column === column) ?? []; }

  /** Asks for the newest team of the open folder, or for news of the one that is shown. Often only while someone can see it. */
  async refresh(): Promise<void> {
    clearTimeout(this.timer);
    const mine = ++this.round;
    try {
      const id = this.team?.id ?? await this.newest();
      if (id) {
        const t = await api<Team | { same: true }>(`/api/teams/${id}?live=0${this.team ? `&since=${this.team.mark}` : ''}`);
        if (mine === this.round && !('same' in t)) this.set(t);
      }
    } catch (err) {
      // The engine may be off, or the team was deleted. A list that is out of date helps nobody.
      if (mine === this.round && /team not found/i.test(String(err))) this.set(undefined);
    }
    if (this.gone || mine !== this.round) return;
    const works = this.team && ['planning', 'running'].includes(this.team.state);
    this.timer = setTimeout(() => void this.refresh(), works ? (this.view.visible ? 1500 : 5000) : this.view.visible ? 10_000 : 30_000);
  }
  private async newest(): Promise<string | undefined> {
    const open = vscode.workspace.workspaceFolders?.filter((f) => f.uri.scheme === 'file') ?? [];
    if (!open.length) return;
    const { realpath } = await import('node:fs/promises');
    const norm = (p: string) => (process.platform === 'win32' ? p.toLowerCase() : p).replace(/[\\/]+$/, '');
    const sep = process.platform === 'win32' ? '\\' : '/';
    const here = (await Promise.all(open.map((f) => realpath(f.uri.fsPath).catch(() => f.uri.fsPath)))).map(norm);
    return (await api<{ teams: { id: string; folder: string }[] }>('/api/teams')).teams.find((t) => {
      const folder = norm(t.folder);
      return here.some((h) => h === folder || h.startsWith(folder + sep));
    })?.id;
  }
  private needsCount(t?: Team): number {
    if (!t) return 0;
    return t.cards.filter((c) => c.column === 'needs').length + (t.state === 'paused' && t.why_code ? 1 : 0);
  }
  private set(t?: Team) {
    const before = this.team?.id === t?.id ? this.needsCount(this.team) : 0;
    this.team = t;
    this.changed.fire(undefined);
    const needs = this.needsCount(t), works = this.of('working').length;
    this.view.description = t ? `${t.name}, ${t.done} of ${t.all} done` : undefined;
    this.view.message = t && t.state !== 'running' ? t.says : undefined;
    this.view.badge = needs ? { value: needs, tooltip: `${needs} ${needs === 1 ? 'thing needs' : 'things need'} you` } : undefined;
    const says = [works && `${works} working`, needs && `${needs} ${needs === 1 ? 'needs' : 'need'} you`].filter(Boolean).join(', ');
    this.bar.text = `$(organization) Team: ${says || t?.says.split('.')[0]}`;
    this.bar.backgroundColor = needs ? new vscode.ThemeColor('statusBarItem.warningBackground') : undefined;
    if (t && (says || this.result)) this.bar.show(); else this.bar.hide();
    void vscode.commands.executeCommand('setContext', 'eomara.hasTeam', !!t);
    void vscode.commands.executeCommand('setContext', 'eomara.teamResult', this.result);
    // The number says it too. A message comes only once for each new question.
    if (needs > before && !this.view.visible) void vscode.window.showInformationMessage(`${t!.name}: ${t!.says}`, 'Look at it').then((yes) => { if (yes) void vscode.commands.executeCommand('eomara.teamNeeds'); });
  }
  private async send(path: string, body: unknown = {}, method = 'POST') {
    const t = await api<Team>(`/api/teams/${this.team!.id}${path}`, method, body);
    this.round++; // an older answer that is still on its way does not count any more
    this.set(t);
    void this.refresh();
  }

  // ---- what the person does ----
  async begin(): Promise<void> {
    const folder = await this.reviews.folder();
    if (!folder) return;
    const goal = await vscode.window.showInputBox({ title: 'Give a team a goal', prompt: 'What should be done?', placeHolder: 'Add a login page with tests and a section in the README', ignoreFocusOut: true });
    if (!goal?.trim()) return;
    const { kinds } = await api<{ kinds: { id: string; name: string; about: string }[] }>('/api/teams/kinds');
    const kind = await vscode.window.showQuickPick(kinds.filter((k) => k.id !== 'own' && k.id !== 'review').map((k) => ({ label: k.name, detail: k.about, id: k.id })), { placeHolder: 'Which team?' });
    if (!kind || !(await this.reviews.allowChanges(folder)) || !(await this.ready(folder.id))) return;
    await vscode.workspace.saveAll(false);
    this.round++;
    this.set(await api<Team>('/api/teams', 'POST', { folder: folder.id, goal: goal.trim(), kind: kind.id, options: { model: model(), effort: effort() } }));
    void vscode.commands.executeCommand('eomara.team.focus');
    while (this.team?.state === 'planning' && !this.gone) { await new Promise((next) => setTimeout(next, 700)); await this.refresh(); }
    await this.offer();
  }
  /** The tasks wait for a yes. Changing them happens on the page. */
  private async offer(): Promise<void> {
    const t = this.team;
    if (t?.state === 'failed') throw new Error(`There is no plan. ${t.why ?? ''} Open the board to write the tasks yourself.`);
    if (t?.state !== 'ready') return;
    const detail = t.cards.filter((c) => c.column !== 'later').map((c) => `${c.n}. ${c.title}, ${c.role_name}`).join('\n');
    const pick = await vscode.window.showInformationMessage(`Start ${t.all} ${t.all === 1 ? 'task' : 'tasks'}?`, { modal: true, detail: `${detail}\n\nEach one works in a copy. Your folder stays as it is until you take the result.` }, 'Start', 'Change the Plan');
    if (pick === 'Start') await this.send('/start', { rev: t.rev });
    if (pick === 'Change the Plan') await vscode.commands.executeCommand('eomara.teamBoard');
  }
  /** What is missing in the folder, with the buttons that the engine names. */
  private async ready(folder: string): Promise<boolean> {
    const r = await api<{ ready: boolean; findings: { text: string; stops: boolean }[] }>(`/api/teams/ready?folder=${encodeURIComponent(folder)}`);
    if (r.ready) return true;
    const says = r.findings.filter((f) => f.stops).map((f) => f.text).join('\n');
    if (await vscode.window.showWarningMessage('A team cannot start in this folder yet.', { modal: true, detail: says }, 'Solve It in the App') === 'Solve It in the App') { this.team = undefined; await vscode.commands.executeCommand('eomara.teamBoard'); }
    return false;
  }
  async pause(): Promise<void> {
    if (!this.team) return;
    if (this.team.state === 'ready') await this.offer();
    else if (this.team.state === 'running') await this.send('/pause');
    else if (['paused', 'stopped'].includes(this.team.state)) await this.send('/start');
  }
  /** Everything that waits, as a list. With one thing, that one. */
  async needs(): Promise<void> {
    const l = this.of('needs'), t = this.team;
    if (!t) return;
    if (!l.length) {
      if (t.state === 'paused') {
        if (await vscode.window.showWarningMessage(`${t.name} is paused.`, { detail: t.why ?? '', modal: true }, 'Go On') === 'Go On') await this.send('/start');
      } else if (t.state === 'ready') await this.offer();
      else await vscode.commands.executeCommand('eomara.team.focus');
      return;
    }
    const one = l.length === 1 ? l[0] : (await vscode.window.showQuickPick(l.map((c) => ({ label: `${c.n} ${c.title}`, detail: c.says, card: c })), { placeHolder: 'What needs you' }))?.card;
    if (one) await this.look(one.n);
  }
  async look(n: number): Promise<void> {
    const c = this.team?.cards.find((x) => x.n === n);
    if (!c) return;
    if (c.column === 'needs' && c.state === 'working') { await this.question(c); return; }
    const digest = c.run_id ? await this.differences(`Task ${n}`, n) : undefined;
    if (c.column !== 'needs') { if (!digest) void vscode.window.showInformationMessage(`${c.title}: ${c.why ?? c.says}`); return; }
    const review = c.state === 'review';
    const yes = !review ? 'Try Again' : c.why_code === 'tests_ask' ? 'Run the tests' : c.why_code ? 'Take It As It Is' : 'It Is Good', back = 'Say What to Do', drop = 'Leave It Out';
    const pick = await vscode.window.showWarningMessage(`${c.n} ${c.title}: ${c.why ?? c.says}`, ...(review && !digest ? [] : [yes]), back, drop);
    const at = `/cards/${n}`;
    if (pick === yes) await this.send(review ? `${at}/accept` : `${at}/retry`, review ? { digest } : {});
    if (pick === drop) await this.send(`${at}/drop`);
    if (pick === back) {
      const text = await vscode.window.showInputBox({ prompt: 'What should be different?', ignoreFocusOut: true });
      if (text?.trim()) await this.send(`${at}/back`, { text: text.trim() });
    }
  }
  /** A question of an agent, with the change that it wants to make. */
  private async question(c: Card): Promise<void> {
    const run = `/api/agent/runs/${c.run_id}`;
    const p = (await api<{ pending_approval?: Pending }>(run)).pending_approval;
    if (!p) { await this.refresh(); return; }
    if (p.diff) await vscode.window.showTextDocument(await vscode.languages.setTextDocumentLanguage(await vscode.workspace.openTextDocument(this.shown.hold(`Task ${c.n} asks.diff`, p.step_id, p.diff)), 'diff'), { preview: true });
    const detail = p.diff ? '' : ' ' + JSON.stringify(p.args).slice(0, 600);
    const pick = await vscode.window.showWarningMessage(`${c.n} ${c.title}. ${c.says}. ${p.reason}${detail}`, 'Allow Once', 'Refuse');
    if (!pick) return;
    await api(`${run}/approvals/${p.step_id}`, 'POST', { action_digest: p.action_digest, approved: pick === 'Allow Once' });
    await this.refresh();
  }
  /** Opens the change of a task or of the whole team, each file before and after. Returns the digest of what was shown. */
  private async differences(title: string, card?: number, tries = 0): Promise<string | undefined> {
    const base = `/api/teams/${this.team!.id}/changes?${card ? `card=${card}&` : ''}`;
    const { files, digest } = await api<{ files: Changed[]; digest: string }>(base);
    if (!files.length) return;
    const folder = vscode.Uri.file(this.team!.folder.path);
    const sides: [vscode.Uri, vscode.Uri | undefined, vscode.Uri | undefined][] = [];
    for (const f of files.slice(0, 60)) {
      const s = await api<{ before: string; after: string; digest: string }>(`${base}sides=1&path=${encodeURIComponent(f.path)}`).catch(() => null); // a file that may hold secrets is not shown
      if (!s) continue;
      if (s.digest !== digest) {
        if (tries >= 3) {
          void vscode.window.showInformationMessage('The task is still changing files. Try again in a moment.');
          return undefined;
        }
        return this.differences(title, card, tries + 1); // the task went on in between
      }
      const side = (name: 'before' | 'after') => this.shown.hold(f.path, `${name}-${card ?? 'all'}-${digest}`, s[name]);
      sides.push([vscode.Uri.joinPath(folder, f.path), f.state === 'new' ? undefined : side('before'), f.state === 'deleted' ? undefined : side('after')]);
    }
    if (sides.length) await vscode.commands.executeCommand('vscode.changes', title, sides);
    return digest;
  }
  /** Puts the result into the folder. A file that is open with unsaved words would be changed under the hands of the person. */
  async take(): Promise<void> {
    if (!this.team) await this.refresh();
    if (!this.team || !this.result) { void vscode.window.showInformationMessage('There is no result to take yet.'); return; }
    const t = this.team;
    const digest = await this.differences(t.name);
    if (!digest) return;
    const pick = await vscode.window.showInformationMessage(`Take the result of ${t.done} ${t.done === 1 ? 'task' : 'tasks'} into your folder? Nothing is committed.`, 'Take It');
    if (pick !== 'Take It') return;
    const inside = (file: string) => {
      const rel = relative(t.folder.path, file);
      return rel !== '' && !rel.startsWith('..') && !isAbsolute(rel);
    };
    // Asked last, because the person can go on writing while the change is open. The result does not depend on these files.
    const dirty = vscode.workspace.textDocuments.filter((d) => d.isDirty && d.uri.scheme === 'file' && inside(d.uri.fsPath));
    if (dirty.length) {
      const choice = await vscode.window.showWarningMessage(
        'Some files are not saved.',
        { modal: true, detail: dirty.map((d) => vscode.workspace.asRelativePath(d.uri)).join('\n') },
        'Save and Take',
        'Use On-Disk Files',
      );
      if (choice === 'Save and Take') {
        for (const d of dirty) if (!(await d.save())) throw new Error('A file could not be saved, so nothing was taken.');
      } else if (choice !== 'Use On-Disk Files') {
        return;
      }
    }
    await this.send('/take', { digest });
    void vscode.window.showInformationMessage('The result is in your folder. You find it in Source Control.');
  }
}
