import { useEffect, useRef, useState } from 'react';
import { ask, navigate, toast } from '../../state/app';
import { plural, type Point, type Team } from '../../state/team';
import { Change, Files, Points } from './bits';
import { Branch } from './Branch';
import type { Do } from './TeamPage';

/** At the end: what was asked for, all changes, and one button that puts them into the folder. */
export function Result({ team, act, busy }: { team: Team; act: Do; busy: boolean }) {
  const [by, setBy] = useState<'all' | 'task'>('all');
  const [seen, setSeen] = useState('');
  const [folderDigest, setFolderDigest] = useState('');
  useEffect(() => { setSeen(''); setFolderDigest(''); }, [team.digest]);
  const [branch, setBranch] = useState(false);
  const top = useRef<HTMLElement>(null), was = useRef(team.state);
  // The changes go away when they are taken, and the page would stay far below the words that say it worked.
  useEffect(() => { if (was.current !== team.state && team.state === 'taken') top.current?.scrollIntoView({ block: 'center' }); was.current = team.state; }, [team.state]);
  const done = team.cards.filter((c) => c.state === 'done');
  const wrote = done.filter((c) => c.files.length);
  const goal = team.reviews.find((r) => r.passes.some((p) => p.pass === 'product'));
  const points = goal?.passes.find((p) => p.pass === 'product')?.points ?? [];
  const tests = done.flatMap((c) => c.checks).filter((x) => x.kind === 'tests').at(-1);
  const open = points.filter((p) => p.state !== 'met').length;
  const repair = (p: Point) => void act('/cards', { title: p.text, detail: `This part of the goal is not reached yet: ${p.text}\n\nAnother agent says about it: ${p.why || 'nothing'} ${p.place}\n\nCheck first whether that is true, then repair it with the smallest change.`, points: [p.text], role: 'engineer' })
    .then((ok) => { if (ok) toast('It waits under Later for the next round'); });
  const take = () => {
    const go = async () => { await act('/take', { digest: seen || team.digest, rev: team.rev, ...(folderDigest ? { folder_digest: folderDigest } : {}) }); };
    if (!open) { void go(); return; }
    ask({ title: 'Take the result anyway?', text: `${plural(open, 'point')} of the goal ${open === 1 ? 'is' : 'are'} not met or not clear. Nothing is committed, so you can still change it in your folder.`, ok: 'Take it', run: go });
  };
  return (
    <section className="card stack" aria-label="Result" ref={top}>
      <p><b>{plural(done.length, 'task is', 'tasks are')} done.</b> {tests && (tests.ok ? <><code>{tests.text}</code> passes with all of them.</> : <><code>{tests.text}</code> does not pass.</>)}</p>
      {goal?.state === 'running' && <p className="small muted" role="status"><span className="spinner" /> Another agent looks at whether the whole goal is reached. You do not have to wait for it.</p>}
      <Points title="What you asked for" list={points} repair={repair} />
      {team.changed ? <>
        <div className="segments flat" role="tablist" aria-label="How the changes are shown"><button type="button" role="tab" aria-selected={by === 'all'} className={by === 'all' ? 'on' : ''} onClick={() => setBy('all')}>All changes</button><button type="button" role="tab" aria-selected={by === 'task'} className={by === 'task' ? 'on' : ''} onClick={() => setBy('task')}>By task</button></div>
        {by === 'all' ? <Change team={team.id} mark={team.digest ?? ''} seen={setSeen} folderSeen={setFolderDigest} /> : <div className="stack-sm">{wrote.map((c) => <div key={c.id}><button className="link-btn" type="button" onClick={() => navigate(`/app/agents/team/${team.id}/${c.n}`)}>{c.n} {c.title}</button><Files files={c.files} /></div>)}</div>}
        <div className="row wrap space-between"><p className="small muted grow">Nothing is committed. You can still look at everything in your folder.</p>
          <button className="btn" type="button" onClick={() => setBranch(true)}>Make a branch…</button>
          <button className="btn primary" type="button" disabled={busy || !(seen || team.digest)} onClick={take}>Take into my folder</button></div>
      </> : team.state === 'taken' ? <div className="row wrap space-between"><p className="grow">The result is in <b>{team.folder.name}</b>. Nothing is committed.</p><button className="btn" type="button" onClick={() => setBranch(true)}>Make a branch…</button><button className="btn" type="button" onClick={() => navigate('/app/work')}>Look at it and commit</button></div>
        : <p className="muted">The team changed no file.</p>}
      {done.some((c) => c.note) && !wrote.length && <p className="small muted">What the agents found is in their tasks below.</p>}
      {(team.held ?? []).length > 0 && <div className="small muted"><b>What held us up</b><ul className="held">{team.held.map((h) => <li key={h}>{h}</li>)}</ul></div>}
      {branch && <Branch team={team} act={act} close={() => setBranch(false)} />}
    </section>
  );
}
