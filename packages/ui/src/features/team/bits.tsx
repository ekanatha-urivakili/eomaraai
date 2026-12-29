import { useEffect, useState } from 'react';
import { app, navigate } from '../../state/app';
import { useStore } from '../../state/store';
import { needs, refreshNeeds, type FileChange, type Point } from '../../state/team';
import { Icon } from '../../shell/Icon';
import { api, messageOf } from '../../api/client';
import { byFile } from '../Changes';
import { Diff } from '../Agents';
import { Failure } from '../parts';

/** One agent or a team, at the top of both pages. */
export function Who({ team }: { team: boolean }) {
  return (
    <div className="segments who" role="radiogroup" aria-label="Who works">
      {([[false, 'One agent', '/app/agents'], [true, 'Team', '/app/agents/team']] as const).map(([is, name, to]) => <label key={name}><input type="radio" name="who-works" checked={team === is} onChange={() => navigate(to)} /><span>{name}</span></label>)}
    </div>
  );
}

/** Everything that waits for the person, over all teams and single tasks. Nothing opens by itself. */
export function NeedsYou({ except = '' }: { except?: string }) {
  const { items, teams } = useStore(needs, (s) => s);
  useEffect(() => { void refreshNeeds(); }, []);
  const mine = items.filter((x) => !except || x.team !== except);
  const stuck = teams.filter((x) => x.team !== except);
  if (!mine.length && !stuck.length) return null;
  const open = (x: (typeof items)[number]) => {
    if (x.team) navigate(`/app/agents/team/${x.team}/${x.card}`);
    else { app.set({ agentRun: x.run ?? '' }); navigate('/app/agents'); }
  };
  return (
    <section className="needs-you" aria-label="Needs you">
      <h2>Needs you <b className="badge">{mine.length + stuck.length}</b></h2>
      <div className="group">
        {mine.map((x) => <button key={(x.team ?? '') + x.card + x.run} className="cell" type="button" onClick={() => open(x)}><Icon name="shield" size="sm" />
          <span className="cell-main"><b>{x.card ? `${x.card} ` : ''}{x.title}</b><small>{x.team_name ?? 'One agent'}{x.says ? `: ${x.says}` : ''}</small></span><span className="small">Look at it</span></button>)}
        {stuck.map((x) => <button key={x.team} className="cell" type="button" onClick={() => navigate('/app/agents/team/' + x.team)}><Icon name="shield" size="sm" />
          <span className="cell-main"><b>{x.team_name} is paused</b><small>{x.says}</small></span><span className="small">Look at it</span></button>)}
      </div>
    </section>
  );
}

const MARK = { met: ['check', 'Done'], 'not met': ['x', 'Not done'], unclear: ['more', 'Unclear'] } as const;
/** What has to be true at the end, and whether it is. */
export function Points({ list, title, repair }: { list: Point[]; title: string; repair?(p: Point): void }) {
  if (!list.length) return null;
  return (
    <section className="stack-sm" aria-label={title}>
      <h3 className="mini-title">{title}</h3>
      <ul className="points">{list.map((p) => (
        <li key={p.text} className={p.state === 'met' ? 'good' : p.state === 'not met' ? 'bad' : 'open'}>
          <Icon name={MARK[p.state][0]} size="sm" /><span><span className="sr-only">{MARK[p.state][1]}: </span>{p.text}
            {p.state !== 'met' && p.why && <small className="muted"> {p.why}</small>}</span>
          {repair && p.state !== 'met' && <button className="btn sm" type="button" onClick={() => repair(p)}>Make a task of it</button>}
          {p.place && <code className="small muted">{p.place}</code>}</li>
      ))}</ul>
    </section>
  );
}

const DID: Record<string, string> = { added: 'new', new: 'new', deleted: 'gone', changed: 'changed', modified: 'changed', renamed: 'moved' };
export function Files({ files }: { files: FileChange[] }) {
  return (
    <ul className="file-list">{files.map((f) => <li key={f.path}><code>{f.path}</code><span className="small muted">{DID[f.state] ?? f.state}</span>
      <span className="small diff"><span className="add">+{f.added}</span> {f.removed > 0 && <span className="del">−{f.removed}</span>}</span></li>)}</ul>
  );
}

/** The changes of the whole result, or of one task. mark: asks again when it changes. */
export function Change({ team, card, mark, seen, folderSeen }: { team: string; card?: number; mark: string; seen?(digest: string): void; folderSeen?(digest: string): void }) {
  const [got, setGot] = useState<{ files: FileChange[]; diff: string; cut: boolean; digest: string | null; folder_digest?: string } | null>(null);
  const [error, setError] = useState('');
  const [again, setAgain] = useState(0);
  useEffect(() => {
    let live = true;
    api<NonNullable<typeof got>>(`/api/teams/${team}/changes${card ? `?card=${card}` : ''}`)
      .then((r) => { if (live) { setGot(r); setError(''); if (r.digest) seen?.(r.digest); if (r.folder_digest) folderSeen?.(r.folder_digest); } }, (err) => { if (live) setError(messageOf(err)); });
    return () => { live = false; };
    // seen is only told, and never a reason to ask again
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [team, card, mark, again]);
  if (error) return <Failure text={error} retry={() => setAgain((n) => n + 1)} />;
  if (!got) return <p className="muted" aria-busy="true"><span className="spinner" /> Reading the changes…</p>;
  if (!got.files.length) return <p className="muted small">No file was changed.</p>;
  const parts = byFile(got.diff);
  return (
    <div className="stack-sm">
      <Files files={got.files} />
      {parts.map((p) => <details key={p.path} open={parts.length <= 3}><summary className="small"><code>{p.path}</code></summary><Diff text={p.text.replace(/^(?:diff|index|---|\+\+\+) .*\n/gm, '')} /></details>)}
      {got.cut && <p className="muted small">The changes are too long to show all of them here.</p>}
    </div>
  );
}
