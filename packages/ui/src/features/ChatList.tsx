import { api, messageOf } from '../api/client';
import type { Conversation, Thread } from '../api/types';
import { saveFile } from '../lib/util';
import { app, ask, changeConv, deleteConv, navigate, routeOf, toast } from '../state/app';

async function exportConv(c: Conversation): Promise<void> {
  try {
    const { messages } = await api<Thread>(`/api/branches/${c.active_branch_id ?? c.id}/messages`);
    const text = `# ${c.title || 'New chat'}\n\n` + (messages ?? []).map((m) => `### ${m.role === 'user' ? 'You' : 'Eomara AI'}\n\n${m.content}`).join('\n\n') + '\n';
    const name = (c.title || 'chat').replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-+|-+$/g, '').slice(0, 60) || 'chat';
    await saveFile(new Blob([text], { type: 'text/markdown' }), name + '.md');
  } catch (err) { toast('Could not export: ' + messageOf(err)); }
}

/** What can be done with a chat, for its own page and for the lists that name it. */
export const convMenu = (c: Conversation) => [
  { label: c.pinned_at ? 'Unpin' : 'Pin', icon: 'pin' as const, run: () => void changeConv(c, { pinned: !c.pinned_at }) },
  { label: 'Rename', icon: 'pencil' as const, run: () => ask({ title: 'Rename chat', text: '', ok: 'Rename', input: c.title, run: async (title) => { await changeConv(c, { title }); } }) },
  { label: 'Share', icon: 'share' as const, run: () => app.set({ shareId: c.id }) },
  { label: 'Export', icon: 'download' as const, run: () => void exportConv(c) },
  { label: 'Move to project', icon: 'folder' as const, run: () => app.set({ moving: c }) },
  c.archived ? { label: 'Restore', icon: 'archive' as const, run: () => void changeConv(c, { archived: false }) }
    : { label: 'Archive', icon: 'archive' as const, run: () => { void changeConv(c, { archived: true }); if (routeOf(app.get().path).chat === c.id) navigate('/app/', true); } },
  { label: 'Delete', icon: 'trash' as const, danger: true, run: () => deleteConv(c) },
];
