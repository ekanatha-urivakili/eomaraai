import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { api, messageOf } from '../api/client';
import type { Checkpoint, Finding, Review } from '../api/types';
import { Icon } from '../shell/Icon';
import { app, ask, continueWithAgent, currentModel, providerOf, toast } from '../state/app';
import { useStore } from '../state/store';
import { workspace } from '../state/workspace';
import { effortName } from '../lib/effort';
import { Diff } from './Agents';
import { EffortField } from './ModelMenu';
import { ProjectFolders } from './Folders';
import { Failure, SubPage } from './parts';

const MODES = [['working', 'All changes since the last commit'], ['staged', 'Only staged changes'], ['branch', 'This branch against another'], ['pr', 'A pull request on GitHub']] as const;

/** Reviews of git changes, and the way back from every change that was applied. */
export function Code() {
  const folders = useStore(workspace, (s) => s.info?.folders);
  const models = useStore(app, (s) => s.models);
  const [form, setForm] = useState({ folder_id: '', mode: 'working', base: 'main', model: '', effort: '', number: '' });
  const preset = useStore(app, (s) => s.reviewPreset);
  useEffect(() => {
    if (!preset) return;
    setForm((f) => ({ ...f, folder_id: preset.folder, mode: 'pr', number: String(preset.number) }));
    app.set({ reviewPreset: null });
  }, [preset]);
  const [reviews, setReviews] = useState<Review[] | null>(null);
  const [active, setActive] = useState<Review | null>(null);
  const [points, setPoints] = useState<Checkpoint[]>([]);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const folder = form.folder_id || folders?.[0]?.id || '';
  const chosen = folders?.find((f) => f.id === folder);
  const load = useCallback(async () => {
    try {
      const [r, c] = await Promise.all([api<{ reviews: Review[] }>('/api/reviews'), api<{ checkpoints: Checkpoint[] }>('/api/checkpoints')]);
      setReviews(r.reviews); setPoints(c.checkpoints); setError('');
    } catch (err) { setError(messageOf(err)); }
  }, []);
  useEffect(() => { void load(); }, [load]);
  const open = async (id: string) => { try { setActive(await api<Review>('/api/reviews/' + id)); } catch (err) { toast(messageOf(err)); } };
  useEffect(() => {
    if (active?.status !== 'running') return;
    let cancelled = false;
    const id = active.id;
    const timer = setTimeout(async () => {
      try {
        const next = await api<Review>('/api/reviews/' + id);
        if (cancelled) return;
        setActive(next);
        if (next.status !== 'running') await load();
      } catch (err) {
        if (!cancelled) toast('Could not refresh review: ' + messageOf(err));
      }
    }, 1500);
    return () => { cancelled = true; clearTimeout(timer); };
  }, [active, load]);
  const start = async (e: FormEvent) => {
    e.preventDefault();
    if (busy || !folder) return;
    setBusy(true);
    try { setActive(await api<Review>('/api/reviews', 'POST', { folder_id: folder, mode: form.mode, base: form.mode === 'branch' ? form.base.trim() : undefined, number: form.mode === 'pr' ? Number(form.number) : undefined, model: form.model || undefined, effort: providerOf(reviewer) ? (form.effort || undefined) : undefined })); await load(); }
    catch (err) { toast(messageOf(err)); }
    finally { setBusy(false); }
  };
  const act = async (f: Finding, what: 'apply' | 'dismiss') => {
    try { setActive(await api<Review>(`/api/reviews/${active!.id}/findings/${f.id}/${what}`, 'POST', {})); if (what === 'apply') toast('Applied. You can undo it below.'); await load(); }
    catch (err) { toast(messageOf(err)); }
  };
  const unsent = active?.findings?.filter((f) => f.state === 'open').length ?? 0;
  const post = () => ask({
    title: `Send to pull request #${active!.pr}?`, ok: 'Send to GitHub',
    text: `${unsent === 1 ? 'One finding is' : `${unsent} findings are`} written as comments to ${active!.repo ?? 'the repository'}, under your name. Everyone who can see the pull request can read them. Dismiss first what you do not want to send.`,
    run: async () => { setActive(await api<Review>(`/api/reviews/${active!.id}/post`, 'POST', {})); toast('The comments are on GitHub'); await load(); },
  });
  const undo = (c: Checkpoint) => ask({
    title: 'Undo this change?', ok: 'Undo', text: `${c.folder}/${c.path} gets the content it had before.`,
    run: async () => { await api(`/api/checkpoints/${c.id}/undo`, 'POST', {}); toast('Restored'); await load(); },
  });
  const sarif = async () => {
    try {
      const url = URL.createObjectURL(new Blob([JSON.stringify(await api(`/api/reviews/${active!.id}/sarif`), null, 2)], { type: 'application/json' }));
      const a = Object.assign(document.createElement('a'), { href: url, download: 'review.sarif' });
      a.click(); setTimeout(() => URL.revokeObjectURL(url), 10_000);
    } catch (err) { toast(messageOf(err)); }
  };
  const efforts = useStore(app, (s) => s.prefs.work_efforts);
  const usual = useStore(app, (s) => s.prefs.effort);
  const perWork = useStore(app, (s) => s.prefs.work_models) as Record<string, string> | undefined;
  const reviewer = form.model || perWork?.review || currentModel(); // a local model gets no level here, because its answer has a fixed form
  const set = (patch: Partial<typeof form>) => setForm({ ...form, ...patch });
  return (
    <SubPage title="Code review" note="Finds problems in your git changes. A finding is shown only when its lines really exist.">
      {error && <Failure text={error} retry={() => void load()} />}
      <ProjectFolders />
      {!!folders?.length && <form className="card stack" onSubmit={start}>
        <label className="field">Folder<select className="input" value={folder} onChange={(e) => { const next = folders.find((f) => f.id === e.target.value); set({ folder_id: e.target.value, ...(form.mode === 'pr' && !next?.repo ? { mode: 'working' } : {}) }); }}>{folders.map((f) => <option key={f.id} value={f.id}>{f.name}{f.ended ? ' (ended)' : ''}</option>)}</select></label>
        <label className="field">What to review<select className="input" value={form.mode} onChange={(e) => set({ mode: e.target.value })}>{MODES.filter(([id]) => id !== 'pr' || chosen?.repo).map(([id, label]) => <option key={id} value={id}>{label}</option>)}</select></label>
        {form.mode === 'pr' && <label className="field">Number of the pull request<input className="input" type="number" min="1" step="1" inputMode="numeric" required value={form.number} onChange={(e) => set({ number: e.target.value })} /></label>}
        {form.mode === 'branch' && <label className="field">Compare with<input className="input" value={form.base} required autoCapitalize="none" spellCheck={false} onChange={(e) => set({ base: e.target.value })} /></label>}
        <label className="field">Model<select className="input" value={form.model} onChange={(e) => set({ model: e.target.value })}><option value="">Automatic</option>{models?.models.map((m) => <option key={m} value={m}>{m}</option>)}</select></label>
        {!!providerOf(reviewer) && <EffortField model={reviewer} value={form.effort} automatic={efforts.review || usual} change={(effort) => set({ effort })} />}
        <div><button className="btn sm primary" type="submit" disabled={busy || active?.status === 'running' || chosen?.ended}>Review</button></div>
      </form>}

      {active && <section aria-label="Review" aria-live="polite">
        <div className="page-head-row review-head"><div><h2>{active.pr ? `${active.repo ?? active.folder} #${active.pr}` : active.folder}</h2><p className="muted small">{active.files} files, {active.model}{active.effort ? `, effort ${effortName(active.effort)}` : ''}</p></div>
          {active.status === 'running' ? <button className="btn sm danger" type="button" onClick={() => void api(`/api/reviews/${active.id}/cancel`, 'POST', {}).catch((err) => toast(messageOf(err)))}><Icon name="stop" size="sm" />Stop</button>
            : active.status === 'done' && <div className="row wrap"><button className="btn sm" type="button" onClick={() => continueWithAgent({ kind: 'review', id: active.id, title: active.folder }, active.folder_id)}><Icon name="cpu" size="sm" />Continue with an agent</button>
              <button className="btn sm" type="button" onClick={() => void sarif()}><Icon name="download" size="sm" />SARIF</button></div>}</div>
        {!!active.pr && active.status === 'done' && (active.posted_url ? <p className="small">Sent to GitHub.{active.posted_url.startsWith('https://') && <> <a href={active.posted_url} target="_blank" rel="noopener noreferrer">See the comments</a></>}</p>
          : unsent > 0 && <div><button className="btn sm primary" type="button" onClick={post}><Icon name="branch" size="sm" />Send {unsent === 1 ? 'the finding' : `${unsent} findings`} to GitHub</button></div>)}
        {active.status === 'running' && <p className="muted" aria-busy="true"><span className="spinner" /> Reading the changes…</p>}
        {active.error && <Failure text={active.error} />}
        {active.summary && <p>{active.summary}</p>}
        {active.findings?.map((f) => (
          <article key={f.id} className="card finding">
            <div className="chips"><span className={'pill ' + f.severity}>{f.severity}</span><span className="chip">{f.category}</span>{f.state !== 'open' && <span className="chip">{f.state}</span>}</div>
            <h3 className="card-title">{f.title}</h3>
            <span className="where muted">{f.path}:{f.line}{f.end_line > f.line ? '-' + f.end_line : ''}</span>
            <p className="lines">{f.body}</p>
            {f.original != null && f.replacement != null && <Diff text={[...f.original.split('\n').map((l) => '-' + l), ...f.replacement.split('\n').map((l) => '+' + l)].join('\n')} />}
            {f.state === 'open' && <div className="row">
              {!active.pr && f.original != null && f.replacement != null && <button className="btn sm primary" type="button" onClick={() => void act(f, 'apply')}>Apply</button>}
              <button className="btn sm" type="button" onClick={() => void act(f, 'dismiss')}>Dismiss</button></div>}
          </article>
        ))}
      </section>}

      {!!reviews?.length && <section aria-label="Earlier reviews"><h2>Earlier reviews</h2><div className="group">{reviews.map((r) => (
        <button key={r.id} className="cell" type="button" onClick={() => void open(r.id)}><Icon name="check" size="sm" /><span className="cell-main"><b>{r.folder}</b><small>{new Date(r.created_at).toLocaleString()}, {r.status === 'done' ? r.summary : r.status}</small></span><Icon name="chevron-r" size="sm" /></button>
      ))}</div></section>}

      <section aria-label="Changes you can undo"><h2>Changes you can undo</h2>
        {points.length ? <div className="group">{points.map((c) => (
          <div key={c.id} className="cell"><Icon name="file" size="sm" /><span className="cell-main"><b>{c.path}</b><small>{c.folder}, {new Date(c.created_at).toLocaleString()}</small></span>
            {c.undone_at ? <span className="chip">Undone</span> : <button className="btn sm" type="button" onClick={() => undo(c)}>Undo</button>}</div>
        ))}</div> : <p className="muted small">Each change that you approve or apply is listed here, with the file as it was before.</p>}
      </section>
    </SubPage>
  );
}
