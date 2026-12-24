import * as vscode from 'vscode';
import { Chat } from './chat';
import { port } from './engine';
import { Reviews, type Thread } from './review';

export function activate(context: vscode.ExtensionContext) {
  const reviews = new Reviews();
  const chat = new Chat();
  const on = (name: string, run: (...args: never[]) => unknown) => context.subscriptions.push(vscode.commands.registerCommand(`eminent.${name}`, async (...args: never[]) => {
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
  on('app', async () => {
    const url = `http://localhost:${port()}/app/`;
    if ((await vscode.commands.getCommands(true)).includes('workbench.action.browser.open')) await vscode.commands.executeCommand('workbench.action.browser.open', { url, reuseUrlFilter: url + '**' });
    else { await vscode.env.openExternal(vscode.Uri.parse(url)); void vscode.window.showInformationMessage('This VS Code has no browser of its own, so the app opened in your browser.'); }
  });
  on('open', () => vscode.env.openExternal(vscode.Uri.parse(`http://localhost:${port()}/app/`)));
  context.subscriptions.push(reviews, vscode.window.registerWebviewViewProvider('eminent.chat', chat, { webviewOptions: { retainContextWhenHidden: true } }));
  return { reviews, chat }; // for the tests
}
