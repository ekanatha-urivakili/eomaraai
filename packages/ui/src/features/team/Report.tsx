import { useEffect, useState } from 'react';
import { api, messageOf } from '../../api/client';
import { Icon } from '../../shell/Icon';
import { toast } from '../../state/app';
import { clock, plural, type Kind, type Pass, type Review, type Team } from '../../state/team';
import { Failure } from '../parts';
import { Points } from './bits';
import { PassPicker } from './Start';
import type { Do } from './TeamPage';

const STATE: Record<Pass['state'], [string, string]> = {
  queued: ['Waits', ''], running: ['Reads', ''], clear: ['Nothing found', 'done'], findings: ['Look at it', 'medium'], partial: ['Not all was read', 'warn'], failed: ['Did not work', 'halted'], skipped: ['Not needed', ''], canceled: ['Stopped', 'warn'],
};

/** The reviews of a team. The newest one is open. */
export function Reports({ team, act, set }: { team: Team; act: Do; set(t: Team): void }) {
  const [passes, setPasses] = useState<Kind[]>([]);
  const [preset, setPreset] = useState('recommended');
  const [chosen, setChosen] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [at, setAt] = useState(0);
  useEffect(() => { void api<{ passes: Kind[] }>('/api/teams/passes').then((r) => setPasses(r.passes), () => undefined); }, []);
  const works = team.reviews.some((r) => r.state === 'running');
  const start = async () => {
    setBusy(true);
    try { await api(`/api/teams/${team.id}/reviews`, 'POST', { preset, passes: preset === 'custom' ? chosen : [], rev: team.rev, ...(team.digest ? { target_snapshot: team.digest } : {}) }); set(await api<Team>(`/api/teams/${team.id}`)); setAt(0); }
    catch (err) { toast(messageOf(err)); }
    finally { setBusy(false); }
  };
  const now = team.reviews[at] ?? team.reviews[0];
  return (
    <section aria-label="Reports">
      {team.reviews.length > 1 && <label className="field"><span>Report</span><select className="input" value={at} onChange={(e) => setAt(Number(e.target.value))}>{team.reviews.map((r, i) => <option key={r.id} value={i}>{clock(r.created_at)}, {plural(r.findings, 'finding')}{r.preset === 'goal' ? ', only the goal' : ''}</option>)}</select></label>}
      {now && <Report key={now.id} team={team} r={now} act={act} set={set} />}
      {!works && team.digest && <details className="card options"><summary>{team.reviews.length ? 'Review it again' : 'Let other agents review the result'}</summary><div className="stack-sm">
        <PassPicker passes={passes} preset={preset} setPreset={setPreset} chosen={chosen} setChosen={setChosen} />
        <div><button className="btn sm primary" type="button" disabled={busy || (preset === 'custom' && !chosen.length)} onClick={() => void start()}>Start the review</button></div></div></details>}
    </section>
  );
}

function Report({ team, r, act, set }: { team: Team; r: Review; act: Do; set(t: Team): void }) {
  const [full, setFull] = useState<Review | null>(null);
  const [error, setError] = useState('');
  const [only, setOnly] = useState('');
  const [busy, setBusy] = useState(false);
  const base = `/reviews/${r.id}`;
  const mark = `${r.state} ${r.findings} ${r.passes.map((p) => p.state + p.n).join()} ${team.rev}`;
  useEffect(() => {
    let live = true;
    api<Review>(`/api/teams/${team.id}/reviews/${r.id}`).then((x) => { if (live) { setFull(x); setError(''); } }, (err) => { if (live) setError(messageOf(err)); });
    return () => { live = false; };
  }, [team.id, r.id, mark]);
  const run = async (path: string, body: Record<string, unknown> = {}) => {
    setBusy(true);
    try { await api(`/api/teams/${team.id}${base}${path}`, 'POST', body); set(await api<Team>(`/api/teams/${team.id}`)); }
    catch (err) { toast(messageOf(err)); }
    finally { setBusy(false); }
  };
  const found = (full?.found ?? []).filter((f) => (only ? f.pass === only : !f.same_as));
  const points = r.passes.flatMap((p) => p.points);
  const facts = r.passes.flatMap((p) => p.facts);
  const missing = r.passes.filter((p) => ['failed', 'partial', 'canceled'].includes(p.state)).length;
  const done = r.passes.filter((p) => !['queued', 'running'].includes(p.state)).length;
  return (
    <section className="card stack" aria-label="Report">
      <div className="row wrap space-between"><h2 className="card-title">Report</h2>
        {r.state === 'running' ? <button className="btn sm danger" type="button" disabled={busy} onClick={() => void run('/stop')}><Icon name="stop" size="sm" />Stop</button> : null}</div>
      <p className="small muted" role="status">{r.state === 'running' ? `${done} of ${r.passes.length} done. ` : ''}{plural(r.findings, 'finding')}{missing ? `, ${plural(missing, 'part')} not complete` : ''}. Compared with {r.source === 'team' ? 'the state before the team' : r.source}{r.target_tree ? ` · ${r.target_tree.slice(0, 8)}` : ''}.</p>
      {r.stale && <p className="callout warn small">The result has changed since this report.</p>}
      <Points title={team.kind === 'review' ? 'What it was for' : 'The goal'} list={points} />
      <div className="chips" role="group" aria-label="Parts of the report">{r.passes.map((p) => (
        <button key={p.id} type="button" className="chip" aria-pressed={only === p.pass} title={p.chosen ?? ''} onClick={() => setOnly(only === p.pass ? '' : p.pass)}>{p.state === 'running' && <span className="beat" aria-hidden="true" />}{p.name} {p.findings || (p.state === 'clear' ? '✓' : '')}</button>
      ))}</div>
      {only && r.passes.filter((p) => p.pass === only).map((p) => (
        <div key={p.id} className="stack-sm"><p className="small"><span className={'pill ' + STATE[p.state][1]}>{STATE[p.state][0]}</span> {p.chosen && `${p.chosen}. `}{p.coverage.read ? `${plural(p.coverage.read.length, 'file')} read. ` : ''}{p.coverage.deleted?.length ? `${plural(p.coverage.deleted.length, 'deleted file')}. ` : ''}{p.coverage.binary?.length ? `${plural(p.coverage.binary.length, 'binary file')} skipped. ` : ''}{p.coverage.left?.length ? `Not looked at: ${p.coverage.left.join(', ')}. ` : ''}{p.coverage.dropped ? `${plural(p.coverage.dropped, 'finding')} without a real place left out. ` : ''}{p.why}</p>
          {p.coverage.raw && <details className="options"><summary>An answer that could not be read</summary><p className="small muted">The model did not answer in the right form, so no findings were made of this. It is the beginning of what it wrote.</p><pre className="code-mini"><code>{p.coverage.raw}</code></pre></details>}
          {!['queued', 'running'].includes(p.state) && r.state !== 'running' && <div><button className="btn sm" type="button" disabled={busy} onClick={() => void run(`/passes/${p.pass}/retry`, { rev: team.rev })}><Icon name="refresh" size="sm" />Look again</button></div>}</div>
      ))}
      {error && <Failure text={error} />}
      <ul className="findings">{found.map((f) => (
        <li key={f.id}><div className="row wrap"><span className={'pill ' + f.severity}>{f.severity}</span><b>{f.title}</b></div>
          <p className="small">{f.claim}</p>
          <p className="small"><code>{f.path}:{f.line}</code>{f.side === 'old' ? <span className="muted"> (removed line)</span> : null}</p><pre className="code-mini"><code>{f.quote}</code></pre>
          {f.remedy && <p className="small"><b>Repair:</b> {f.remedy}</p>}
          <div>{f.card_n ? <span className="small muted">This is task {f.card_n}.</span> : <button className="btn sm" type="button" disabled={busy || r.state === 'running'} onClick={() => void act(`${base}/findings/${f.id}/task`, { rev: team.rev }).then((ok) => { if (ok) toast('It waits under Later for the next round'); })}>Make a task of it</button>}</div></li>
      ))}</ul>
      {full && r.state !== 'running' && !found.length && !points.some((p) => p.state !== 'met') && <p className="muted">Nothing was found{missing ? ' in what was read' : ''}.</p>}
      {facts.length > 0 && <details className="options"><summary>How it went</summary><ul className="small plain">{facts.map((f) => <li key={f}>{f}</li>)}</ul></details>}
    </section>
  );
}
