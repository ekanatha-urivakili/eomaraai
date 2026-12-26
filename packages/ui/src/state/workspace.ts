import { api, messageOf } from '../api/client';
import type { Folder, FolderAccess, Workspace } from '../api/types';
import { app, ask, beforeLeaving, toast } from './app';
import { createStore } from './store';

/** The project folders of the Mac that this person lets agents use. The gateway enforces it on every call. */
export const workspace = createStore<{ info: Workspace | null; error: string }>({ info: null, error: '' });
beforeLeaving(() => workspace.set({ info: null, error: '' }));

export async function refreshWorkspace(): Promise<void> {
  const who = app.get().user?.id;
  try {
    const info = await api<Workspace>('/api/workspace');
    if (app.get().user?.id === who) workspace.set({ info, error: '' });
  } catch (err) {
    if (app.get().user?.id === who) workspace.set({ error: messageOf(err) });
  }
}

export async function allowFolder(path: string, access: FolderAccess, hours: number): Promise<Folder> {
  const { folder } = await api<{ folder: Folder }>('/api/workspace/folders', 'POST', { path, access, hours });
  await refreshWorkspace();
  return folder;
}
export async function setAccess(folder: Folder, access: FolderAccess): Promise<void> {
  await api(`/api/workspace/folders/${folder.id}`, 'PATCH', { access });
  await refreshWorkspace();
}
/** Starts the time again. 0 is without an end. */
export async function setEnd(folder: Folder, hours: number): Promise<void> {
  await api(`/api/workspace/folders/${folder.id}`, 'PATCH', { hours });
  await refreshWorkspace();
}
export async function setCloud(folder: Folder, cloud_allowed: boolean): Promise<void> {
  await api(`/api/workspace/folders/${folder.id}`, 'PATCH', { cloud_allowed });
  await refreshWorkspace();
}
export function removeFolder(folder: Folder): void {
  ask({
    title: 'Remove folder?', ok: 'Remove', danger: true,
    text: `Agents can no longer open “${folder.name}”, and a run in it stops reading at once. The files stay on your Mac.`,
    run: async () => { const { copies_kept: kept } = await api<{ copies_kept?: number }>(`/api/workspace/folders/${folder.id}`, 'DELETE'); await refreshWorkspace(); toast(kept ? `Folder removed. ${kept === 1 ? 'One copy with work that you did not take stays' : `${kept} copies with work that you did not take stay`}, under Agents` : 'Folder removed'); },
  });
}
