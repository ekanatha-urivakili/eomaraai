// Keeps this extension as new as the app on this computer, without a marketplace. The app has the extension inside, and puts it into
// the editors when it was updated. When this window still runs an older one, it offers to take the new one and to reload.
import * as vscode from 'vscode';
import { api } from './engine';

/** The id that the engine gives each editor (`EDITORS` in host.rs), by the name of the program. */
export function editorOf(appName: string): string | undefined {
  if (/insiders/i.test(appName)) return 'insiders';
  if (/cursor/i.test(appName)) return 'cursor';
  if (/vscodium/i.test(appName)) return 'vscodium';
  if (/visual studio code/i.test(appName)) return 'vscode';
  return undefined;
}

const parts = (v: string) => /^v?(\d+)\.(\d+)\.(\d+)$/.exec(v.trim())?.slice(1).map(Number);
/** Whether `mine` is an older version than `theirs`. A version that cannot be read is never older. */
export function older(mine: string, theirs: string): boolean {
  const a = parts(mine), b = parts(theirs);
  if (!a || !b) return false;
  for (let i = 0; i < 3; i++) {
    const x = a[i] ?? 0, y = b[i] ?? 0;
    if (x !== y) return x < y;
  }
  return false;
}

const UPDATE = 'Update the extension', RELOAD = 'Reload Window';
/** Compares this extension with the engine, and offers the newer one. Returns the version of the engine when it was newer. */
export async function offer(mine: string, editor = editorOf(vscode.env.appName)): Promise<string | undefined> {
  let engine = '';
  try { engine = (await api<{ version?: string }>('/api/health')).version ?? ''; } catch { return undefined; } // no engine yet
  if (!older(mine, engine) || !editor) return undefined;
  const pick = await vscode.window.showInformationMessage(`Eomara AI ${engine} is on this computer, and this extension is version ${mine}.`, UPDATE);
  if (pick !== UPDATE) return engine;
  try { await api('/api/host/extension', 'POST', { editor }); } catch (err) {
    void vscode.window.showErrorMessage(`The extension was not updated: ${err instanceof Error ? err.message : String(err)}`);
    return engine;
  }
  if (await vscode.window.showInformationMessage(`The extension is now version ${engine}. Reload the window to use it.`, RELOAD) === RELOAD) {
    await vscode.commands.executeCommand('workbench.action.reloadWindow');
  }
  return engine;
}
