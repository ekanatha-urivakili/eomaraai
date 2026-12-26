import { useEffect, useState, type FormEvent } from 'react';
import { ApiError, api, asMe, messageOf, readReply } from '../api/client';
import { Icon } from '../shell/Icon';
import { ask, toast } from '../state/app';
import { useStore } from '../state/store';
import { refreshWorkspace, workspace } from '../state/workspace';
import { Changes } from './Changes';
import { WorkspaceNotice } from './Folders';
import { Failure, OnlyHere, SubPage, useElsewhere } from './parts';

const VIEWS = [['changes', 'Changes'], ['files', 'Files'], ['terminal', 'Terminal']] as const;

/** One project folder: its changes, its files, and a terminal. */
export function Work() {
  const folders = useStore(workspace, (s) => s.info?.folders);
  const [chosen, setChosen] = useState('');
  const [view, setView] = useState<(typeof VIEWS)[number][0]>('changes');
  useEffect(() => { void refreshWorkspace(); }, []);
  const folder = folders?.find((f) => f.id === chosen) ?? folders?.[0];
  return (
    <SubPage title="Project" note="The changes, files and terminal of a folder that you allowed." back="/app/agents" backTo="Agents">
      <WorkspaceNotice />
      {!folder ? <p className="muted">{folders ? 'Add a project folder first, on the Code review page.' : 'Loading…'}</p> : <>
        <label className="field">Folder<select className="input" value={folder.id} onChange={(e) => setChosen(e.target.value)}>{folders!.map((f) => <option key={f.id} value={f.id}>{f.name}{f.access === 'write' ? '' : ' (read only)'}</option>)}</select></label>
        <div className="group"><div className="segments" role="radiogroup" aria-label="View">{VIEWS.map(([id, label]) => <label key={id}><input type="radio" name="view" checked={view === id} onChange={() => setView(id)} /><span>{label}</span></label>)}</div></div>
        {view === 'changes' && <Changes key={folder.id} folder={folder.id} />}
        {view === 'files' && <Files key={folder.id} folder={folder.id} />}
        {view === 'terminal' && <Terminal key={folder.id} folder={folder.id} writable={folder.access === 'write'} />}
      </>}
    </SubPage>
  );
}

interface Opened { path: string; text: string; hash: string; writable: boolean }
function Files({ folder }: { folder: string }) {
  const elsewhere = useElsewhere();
  const [q, setQ] = useState('');
  const [list, setList] = useState<string[]>([]);
  const [open, setOpen] = useState<Opened | null>(null);
  const [text, setText] = useState('');
  const [error, setError] = useState('');
  const changed = !!open && text !== open.text;
  useEffect(() => {
    if (elsewhere) return;
    let live = true;
    const t = setTimeout(() => {
      api<{ files: string[] }>(`/api/workspace/files?folder=${encodeURIComponent(folder)}&q=${encodeURIComponent(q.trim())}`).then((r) => { if (live) { setList(r.files); setError(''); } }, (err) => { if (live) setError(messageOf(err)); });
    }, 150);
    return () => { live = false; clearTimeout(t); };
  }, [folder, q, elsewhere]);
  if (elsewhere) return <OnlyHere what="The file editor works only at the computer itself." path="/app/work" />;
  const show = async (path: string) => {
    try { const f = await api<Opened>(`/api/workspace/file?folder=${encodeURIComponent(folder)}&path=${encodeURIComponent(path)}`); setOpen(f); setText(f.text); }
    catch (err) { toast(messageOf(err)); }
  };
  const pick = (path: string) => (changed ? ask({ title: 'Leave without saving?', text: `Your changes in ${open!.path} are lost.`, ok: 'Leave', danger: true, run: () => show(path) }) : void show(path));
  const save = async () => {
    try { const r = await api<{ hash: string }>('/api/workspace/file', 'PUT', { folder, path: open!.path, text, hash: open!.hash }); setOpen({ ...open!, text, hash: r.hash }); toast('Saved. You can undo it on the Code review page.'); }
    catch (err) { toast(messageOf(err)); }
  };
  return (
    <div className="stack">
      <input className="input" type="search" aria-label="Find a file" placeholder="Find a file by its name" value={q} onChange={(e) => setQ(e.target.value)} />
      {error && <Failure text={error} />}
      <div className="group folder-list">{list.map((p) => <button key={p} className="cell" type="button" aria-current={open?.path === p} onClick={() => pick(p)}><Icon name="file" size="sm" /><span className="cell-main"><b>{p}</b></span></button>)}
        {!list.length && !error && <div className="cell muted">No file fits.</div>}</div>
      {open && <section className="card stack" aria-label={open.path}>
        <div className="row wrap space-between"><b>{open.path}</b>{open.writable ? <button className="btn sm primary" type="button" disabled={!changed} onClick={() => void save()}>Save</button> : <span className="chip">Read only</span>}</div>
        <textarea className="input area mono" rows={22} spellCheck={false} autoCapitalize="none" aria-label="Content" wrap="off" readOnly={!open.writable} value={text} onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => { if ((e.metaKey || e.ctrlKey) && e.key === 's') { e.preventDefault(); if (changed && open.writable) void save(); } }} />
      </section>}
    </div>
  );
}

function Terminal({ folder, writable }: { folder: string; writable: boolean }) {
  const [line, setLine] = useState('');
  const [network, setNetwork] = useState(false);
  const elsewhere = useElsewhere();
  const [past, setPast] = useState<{ line: string; output: string }[]>([]);
  const [stop, setStop] = useState<AbortController | null>(null);
  const run = async (e: FormEvent) => {
    e.preventDefault();
    if (stop || !line.trim()) return;
    const c = new AbortController(), said = line;
    setStop(c); setLine('');
    let output: string;
    try { output = (await readReply<{ output: string }>(fetch('/api/host/command', { method: 'POST', credentials: 'same-origin', signal: c.signal, headers: { ...asMe(), 'Content-Type': 'application/json' }, body: JSON.stringify({ folder, command: said, network }) }))).output; }
    catch (err) { output = c.signal.aborted ? 'Stopped.' : messageOf(err); if (err instanceof ApiError && err.code === 'read_only') void refreshWorkspace(); }
    setPast((p) => [...p.slice(-19), { line: said, output }]);
    setStop(null);
  };
  return (
    <div className="stack">
      <p className="muted small">Each line runs by itself in this folder, for up to 10 minutes, and its output comes when it ends. On a Mac it can write only in this folder. It works only on the computer of the app.</p>
      {past.map((p, i) => <div key={i} className="stack-sm"><code className="small">$ {p.line}</code><pre className="code-mini tall" tabIndex={0}><code>{p.output}</code></pre></div>)}
      {elsewhere ? <OnlyHere what="The terminal works only at the computer itself, because it runs commands there." path="/app/work" /> : !writable ? <p className="muted">This folder is read only. Allow changes on the Code review page to run commands.</p> : <form className="stack-sm" onSubmit={run}>
        <div className="row"><input className="input grow mono" aria-label="Command" placeholder="cargo test" autoCapitalize="none" autoComplete="off" spellCheck={false} value={line} onChange={(e) => setLine(e.target.value)} />
          {stop ? <button className="btn sm danger" type="button" onClick={() => stop.abort()}><Icon name="stop" size="sm" />Stop</button> : <button className="btn sm primary" type="submit" disabled={!line.trim()}>Run</button>}</div>
        <label className="small"><input type="checkbox" checked={network} onChange={(e) => setNetwork(e.target.checked)} /> Allow the network</label>
        {stop && <p className="muted small" aria-busy="true"><span className="spinner" /> Running…</p>}
      </form>}
    </div>
  );
}
