import * as vscode from 'vscode';
import { Chat } from './chat';
import { effort, LEVELS, model, port } from './engine';
import { Reviews, type Thread } from './review';
import { Teams } from './team';
import { offer } from './update';

export function activate(context: vscode.ExtensionContext) {
  const reviews = new Reviews();
  const chat = new Chat(reviews);
  const teams = new Teams(reviews);
  const on = (name: string, run: (...args: never[]) => unknown) => context.subscriptions.push(vscode.commands.registerCommand(`eomara.${name}`, async (...args: never[]) => {
    try { return await run(...args); } catch (err) { void vscode.window.showErrorMessage(err instanceof Error ? err.message : String(err)); }
  }));
  const review = async (mode: 'working' | 'staged' | 'branch', base?: string) => {
    const r = await reviews.run(mode, base);
    if (r) void vscode.window.showInformationMessage(reviews.threads.length ? `${reviews.threads.length} finding${reviews.threads.length === 1 ? '' : 's'}. They are beside the code and in the Problems list.` : 'The review found nothing to change.');
    return r;
  };
  on('review', () => review('working'));
  on('reviewStaged', () => review('staged'));
  on('reviewBranch', async () => {
    const base = await vscode.window.showInputBox({ prompt: 'Compare with which branch?', value: 'main' });
    if (base) await review('branch', base);
  });
  on('clear', () => reviews.clear());
  on('apply', (t: Thread) => reviews.apply(t));
  on('dismiss', (t: Thread) => reviews.dismiss(t));
  on('followUp', (t: Thread) => chat.fill(`About ${t.finding.path}, line ${t.finding.line}: “${t.finding.title}”. ${t.finding.body}\n\nMy question: `));
  on('ask', () => chat.fill('Explain the selected code.'));
  // The browser of VS Code itself: a real page with its own session, not a frame, so the app needs no weaker rules for it.
  const page = async (path = '') => {
    const base = `http://localhost:${port()}/app/`, url = base + path;
    if ((await vscode.commands.getCommands(true)).includes('workbench.action.browser.open')) await vscode.commands.executeCommand('workbench.action.browser.open', { url, reuseUrlFilter: base + '**' });
    else { await vscode.env.openExternal(vscode.Uri.parse(url)); void vscode.window.showInformationMessage('This VS Code has no browser of its own, so the app opened in your browser.'); }
  };
  on('app', () => page());
  on('team', () => teams.begin());
  on('teamTake', () => teams.take());
  on('teamBoard', () => page(teams.team ? `agents/team/${teams.team.id}` : 'agents/team'));
  on('teamNeeds', () => teams.needs());
  on('teamPause', () => teams.pause());
  on('teamCard', (n: number) => teams.look(n));
  on('task', () => chat.fill(''));
  on('model', async () => {
    const { models } = await chat.refreshModels();
    const isCloud = (m: string) => (m.includes('/') && !m.startsWith('ollama/')) || /[-:]cloud$/i.test(m);
    const items = [{ label: 'Default model', description: 'as set in the app', value: '' }, ...models.map((m) => ({ label: m, description: isCloud(m) ? 'cloud: your code is sent there' : 'on this computer', value: m }))];
    const picked = await vscode.window.showQuickPick(items, { placeHolder: `Now: ${model() ?? 'Default model'}` });
    if (picked) await chat.setModel(picked.value);
  });
  on('effort', async () => {
    const { installed, default: usual } = await chat.refreshModels();
    const has = installed.find((m) => m.name === (model() ?? usual))?.efforts ?? [];
    const items = [{ label: 'Automatic', description: 'as set in the app', value: '' }, ...LEVELS.filter(([id]) => has.includes(id)).map(([value, label, description]) => ({ label, description, value: value as string }))];
    const picked = await vscode.window.showQuickPick(items, { placeHolder: `How much work the model puts into an answer. Now: ${LEVELS.find(([id]) => id === effort())?.[1] ?? 'Automatic'}` });
    if (picked) await chat.setEffort(picked.value);
  });
  on('open', () => vscode.env.openExternal(vscode.Uri.parse(`http://localhost:${port()}/app/`)));
  context.subscriptions.push(reviews, teams, chat.agent, vscode.window.registerWebviewViewProvider('eomara.chat', chat, { webviewOptions: { retainContextWhenHidden: true } }));
  void offer(String(context.extension.packageJSON.version));
  return { reviews, chat, teams }; // for the tests
}
