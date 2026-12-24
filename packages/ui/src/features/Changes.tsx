import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { api, messageOf } from '../api/client';
import type { Changes as Info } from '../api/types';
import { Icon } from '../shell/Icon';
import { toast } from '../state/app';
import { Failure } from './parts';
import { Diff } from './Agents';

/** Parts of a diff, one for each file. */
export function byFile(diff: string): { path: string; text: string }[] {
  return diff.split(/^(?=diff --git )/m).filter(Boolean).map((text) => ({ path: / b\/(.*)$/m.exec(text.split('\n')[0]!)?.[1] ?? '', text }));
}

/** All changes of a folder, or of a task in its own copy: look, stage, commit. */
export function Changes({ folder = '', run = '' }: { folder?: string; run?: string }) {
  const [info, setInfo] = useState<Info | null>(null);
  const [error, setError] = useState('');
  const [message, setMessage] = useState('');
  const [busy, setBusy] = useState(false);
  const load = useCallback(async () => {
    try { setInfo(await api<Info>(`/api/changes?folder=${encodeURIComponent(folder)}&run=${encodeURIComponent(run)}`)); setError(''); }
    catch (err) { setError(messageOf(err)); }
  }, [folder, run]);
  useEffect(() => { setInfo(null); void load(); }, [load]);
  const stage = async (paths: string[], staged: boolean) => {
    setBusy(true);
    try { await api('/api/changes/stage', 'POST', { folder, run, paths, staged }); await load(); }
    catch (err) { toast(messageOf(err)); }
    finally { setBusy(false); }
  };
  const commit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy || !message.trim()) return;
    setBusy(true);
    try { const r = await api<{ commit: string }>('/api/changes/commit', 'POST', { folder, run, message }); setMessage(''); toast('Committed as ' + r.commit); await load(); }
    catch (err) { toast(messageOf(err)); }
    finally { setBusy(false); }
  };
  if (error) return <Failure text={error} retry={() => void load()} />;
  if (!info) return <p className="muted" aria-busy="true"><span className="spinner" /> Reading the changes…</p>;
  const parts = byFile(info.diff);
  const staged = info.files.filter((f) => f.staged).length;
  return (
    <div className="stack" role="region" aria-label="Changes">
      <div className="row wrap space-between">
        <p className="small muted">{info.branch ? <>Branch <code>{info.branch}</code>, </> : ''}{info.files.length ? `${info.files.length} changed ${info.files.length === 1 ? 'file' : 'files'}` : 'nothing to commit'}</p>
        <div className="row">
          {info.writable && info.files.length > 0 && <button className="btn sm" type="button" disabled={busy} onClick={() => void stage(info.files.map((f) => f.path), staged < info.files.length)}>{staged < info.files.length ? 'Stage all' : 'Unstage all'}</button>}
          <button className="btn sm" type="button" onClick={() => void load()}><Icon name="refresh" size="sm" />Refresh</button>
        </div>
      </div>
      {info.files.length > 0 && <div className="group">{info.files.map((f) => (
        <label key={f.path} className="cell"><input type="checkbox" aria-label={'Stage ' + f.path} checked={f.staged} disabled={busy || !info.writable} onChange={(e) => void stage([f.path], e.target.checked)} />
          <span className="cell-main"><b>{f.path}</b></span><span className="chip">{f.state}</span></label>
      ))}</div>}
      {info.writable && info.files.length > 0 && <form className="row wrap" onSubmit={commit}>
        <input className="input grow" aria-label="Commit message" placeholder="Commit message" maxLength={5000} value={message} onChange={(e) => setMessage(e.target.value)} />
        <button className="btn sm primary" type="submit" disabled={busy || !staged || !message.trim()}>Commit {staged || ''}</button>
      </form>}
      {parts.map((p) => <details key={p.path} open={parts.length <= 5}><summary className="small"><code>{p.path}</code></summary><Diff text={p.text.replace(/^(?:diff|index|---|\+\+\+) .*\n/gm, '')} /></details>)}
      {info.truncated && <p className="muted small">The changes are too long to show all of them here.</p>}
    </div>
  );
}
