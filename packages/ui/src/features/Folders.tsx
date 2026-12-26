import { useEffect, useState } from 'react';
import { api, messageOf } from '../api/client';
import type { Folder, FolderAccess, FolderList } from '../api/types';
import { NO_END, TIMES, timeLeft, USUAL } from '../lib/access';
import { Modal } from '../shell/Dialogs';
import { Icon } from '../shell/Icon';
import { navigate, toast } from '../state/app';
import { useStore } from '../state/store';
import { allowFolder, refreshWorkspace, removeFolder, setAccess, setCloud, setEnd, workspace } from '../state/workspace';
import { HowLong } from './parts';
import { FolderNotes } from './Together';

/** Says why agents cannot reach files, and what to do about it. Shows nothing while all is well. */
export function WorkspaceNotice() {
  const { info, error } = useStore(workspace, (s) => s);
  if (error) return <Notice title="The project folders could not be loaded" text={error} />;
  if (!info) return null;
  if (info.status === 'off') {
    return <Notice title="No project folders on this server" text="Agents need the folder service, which runs on your Mac. Here, paste or attach code in a chat and use /code-review." />;
  }
  if (info.status === 'offline') {
    return (
      <Notice title="Agents cannot reach your project folders" text={info.detail + '.'}>
        {info.can_manage && <>
          <p className="small muted">Did you move or rename the folder with your projects? Then choose it again first:</p>
          <pre className="code-mini"><code>./start.sh</code></pre>
        </>}
        <div><button className="btn sm" type="button" onClick={() => void refreshWorkspace()}><Icon name="refresh" size="sm" />Check again</button></div>
      </Notice>
    );
  }
  if (!info.folders.length && !info.can_manage) {
    return <Notice title="Agents have no folder here" text="The files belong to the owner of this Mac, so only the admin account can let agents use them." />;
  }
  return null;
}

function Notice({ title, text, children }: { title: string; text: string; children?: React.ReactNode }) {
  return <div className="callout warn" role="status"><Icon name="shield" /><div className="stack-sm"><b>{title}</b><p className="small muted">{text}</p>{children}</div></div>;
}

export function ProjectFolders() {
  const info = useStore(workspace, (s) => s.info);
  const [adding, setAdding] = useState(false);
  const [notes, setNotes] = useState<Folder | null>(null);
  useEffect(() => { void refreshWorkspace(); }, []);
  const change = async (folder: Folder, access: FolderAccess) => {
    try { await setAccess(folder, access); toast(access === 'write' ? 'Agents may propose changes. You approve each one.' : 'Agents can only read this folder.'); }
    catch (err) { toast('Could not change the folder: ' + messageOf(err)); }
  };
  const cloud = async (folder: Folder, on: boolean) => {
    try { await setCloud(folder, on); toast(on ? 'Cloud models (Claude, OpenAI, Gemini) may now read this folder. What they read leaves this Mac.' : 'Only local models can read this folder.'); }
    catch (err) { toast('Could not change the folder: ' + messageOf(err)); }
  };
  const end = async (folder: Folder, hours: string) => {
    try { await setEnd(folder, Number(hours)); toast(hours === '0' ? `Agents may use ${folder.name} until you remove it.` : `Agents may use ${folder.name}, ${TIMES.find((t) => t[0] === hours)?.[1].toLowerCase()} from now.`); }
    catch (err) { toast('Could not change the time: ' + messageOf(err)); }
  };
  return (
    <section aria-label="Project folders">
      <div className="page-head-row">
        <div><h2>Project folders</h2><p className="muted small">Agents can open only the folders in this list. They never see passwords and keys, such as .env files. When the time of a folder is over, they cannot open it any more.</p></div>
        {info?.can_manage && info.status === 'ready' && <button className="btn sm primary" type="button" onClick={() => setAdding(true)}><Icon name="plus" size="sm" />Add folder</button>}
      </div>
      <WorkspaceNotice />
      {adding && <AddFolder onClose={() => setAdding(false)} />}
      {notes && <FolderNotes folder={notes} onClose={() => setNotes(null)} />}
      {info?.status !== 'off' && !!info?.folders.length && (
        <div className="group">
          {info.folders.map((f) => (
            <div key={f.id} className="cell folder-cell">
              <Icon name="folder" />
              <span className="cell-main"><b>{f.name}</b>{f.path !== f.name && <small>{f.path === '.' ? info.root : f.path}</small>}</span>
              {f.expires_at && <span className={'chip' + (f.ended ? ' danger' : '')}>{timeLeft(f.expires_at)}</span>}
              <select className="input access" aria-label={'How long agents may use ' + f.name} value="" disabled={!info.can_manage} onChange={(e) => void end(f, e.target.value)}>
                <option value="" disabled>{f.ended ? 'Allow again…' : f.expires_at ? 'Change the time…' : 'No end'}</option>
                {[...TIMES, ...(f.repo || !f.expires_at ? [] : [NO_END])].map(([id, label]) => <option key={id} value={id}>{label}{id === '0' ? '' : ' from now'}</option>)}
              </select>
              <select className="input access" aria-label={'What agents may do in ' + f.name} value={f.access} disabled={!info.can_manage} onChange={(e) => void change(f, e.target.value as FolderAccess)}>
                <option value="read">Read only</option><option value="write">Read and change</option>
              </select>
              <select className="input access" aria-label={'Which models may read ' + f.name} value={f.cloud_allowed ? 'cloud' : 'local'} disabled={!info.can_manage} onChange={(e) => void cloud(f, e.target.value === 'cloud')}>
                <option value="local">Local models only</option><option value="cloud">Cloud models too</option>
              </select>
              <button className="icon-btn" type="button" aria-label={'Notes for ' + f.name} title="Notes for agents" onClick={() => setNotes(f)}><Icon name="book" size="sm" /></button>
              <button className="icon-btn" type="button" aria-label={'Remove ' + f.name} onClick={() => removeFolder(f)}><Icon name="trash" size="sm" /></button>
            </div>
          ))}
          <button className="cell" type="button" onClick={() => navigate('/app/agents')}><Icon name="cpu" /><span className="cell-main"><b>Work with agents</b><small>Review code, find bugs, write changes and tests</small></span><Icon name="chevron-r" size="sm" /></button>
        </div>
      )}
      {info?.status === 'ready' && info.can_manage && !info.folders.length && <div className="card"><p className="muted">No folder yet. Add one to let agents review or change its code.</p></div>}
    </section>
  );
}

/** Choose a folder, then say what agents may do there. Nothing is open to them before that. */
export function AddFolder({ onClose, onAdded }: { onClose(): void; onAdded?(folder: Folder): void }) {
  const root = useStore(workspace, (s) => s.info?.root ?? '');
  const whole = (p: string) => /^(\/|[A-Za-z]:|\\\\)/.test(p); // chosen in the window of the system
  const [list, setList] = useState<FolderList | null>(null);
  const [at, setAt] = useState('.');
  const [filter, setFilter] = useState('');
  const [access, setLevel] = useState<FolderAccess>('read');
  const [hours, setHours] = useState<string>(USUAL);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    let live = true;
    setError('');
    if (whole(at)) { setList({ path: at, folders: [], truncated: false }); return; }
    api<FolderList>('/api/workspace/browse?path=' + encodeURIComponent(at))
      .then((l) => { if (live) { setList(l); setFilter(''); } }, (err) => { if (live) setError(messageOf(err)); });
    return () => { live = false; };
  }, [at]);
  const system = async () => {
    try { const { path } = await api<{ path: string }>('/api/host/pick-folder', 'POST', {}); if (path) setAt(path.replace(/(.)[\\/]$/, '$1')); }
    catch (err) { toast(messageOf(err)); }
  };
  const open = (name: string) => setAt(at === '.' ? name : `${at}/${name}`);
  const allow = async () => {
    setBusy(true);
    try { const folder = await allowFolder(at, access, Number(hours)); onAdded?.(folder); toast(`Agents can now ${access === 'write' ? 'work in' : 'read'} ${folder.name}`); onClose(); }
    catch (err) { setError(messageOf(err)); setBusy(false); }
  };
  const shown = list?.folders.filter((n) => n.toLowerCase().includes(filter.trim().toLowerCase())) ?? [];
  const here = at === '.' ? root.split(/[\\/]/).pop() || 'Workspace' : at.split(/[\\/]/).filter(Boolean).pop()!;
  return (
    <Modal title="Add a project folder" onClose={onClose}>
      <div className="dlg">
        <h2>Add a project folder</h2>
        <p className="path muted">{at === '.' ? root : whole(at) ? at : `${root}/${at}`}</p>
        {['localhost', '127.0.0.1'].includes(location.hostname) && <div><button className="btn sm" type="button" onClick={() => void system()}><Icon name="folder" size="sm" />Choose in a window</button></div>}
        {(list?.folders.length ?? 0) > 8 && <input className="input" type="search" placeholder="Find a folder" aria-label="Find a folder" value={filter} onChange={(e) => setFilter(e.target.value)} />}
        <div className="group folder-list">
          {at !== '.' && <button className="cell" type="button" onClick={() => setAt(at.includes('/') && !whole(at) ? at.slice(0, at.lastIndexOf('/')) : '.')}><Icon name="arrow-left" size="sm" /><span className="cell-main"><b>Up</b></span></button>}
          {shown.map((name) => <button key={name} className="cell" type="button" onClick={() => open(name)}><Icon name="folder" size="sm" /><span className="cell-main"><b>{name}</b></span><Icon name="chevron-r" size="sm" /></button>)}
          {list && !shown.length && <div className="cell muted">No folders in here.</div>}
        </div>
        {list?.truncated && <p className="muted small">Only the first {list.folders.length} folders are shown.</p>}
        {at === '.' && <p className="muted small">Is your project outside your home folder? Choose it in a window, or run <code>eomara folder add</code> in it.</p>}
        <fieldset className="choices" aria-label="What agents may do there">
          <label><input type="radio" name="access" checked={access === 'read'} onChange={() => setLevel('read')} /><span>Read only, for reviews and questions</span></label>
          <label><input type="radio" name="access" checked={access === 'write'} onChange={() => setLevel('write')} /><span>Read and change; you approve every change</span></label>
        </fieldset>
        <HowLong label="How long" value={hours} change={setHours} endless />
        {hours !== '0' && <p className="muted small">After that, agents cannot open the folder until you allow it again. Planned tasks in it stop too.</p>}
        {error && <p className="error" role="alert">{error}</p>}
        <div className="dlg-foot">
          <button className="btn" type="button" onClick={onClose}>Cancel</button>
          <button className="btn primary" type="button" disabled={busy || !list || !!error} onClick={() => void allow()}>{at === '.' ? 'Allow all of' : 'Allow'} “{here}”</button>
        </div>
      </div>
    </Modal>
  );
}
