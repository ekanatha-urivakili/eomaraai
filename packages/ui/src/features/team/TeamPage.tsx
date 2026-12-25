import { useEffect, useMemo, useState, type FormEvent } from 'react';
import { api, messageOf } from '../../api/client';
import { USUAL } from '../../lib/access';
import { MenuButton, type MenuItem } from '../../shell/Dialogs';
import { Icon } from '../../shell/Icon';
import { ask, navigate, toast } from '../../state/app';
import { clock, plural, STATES, tokens, useTeam, wayOut, type Team } from '../../state/team';
import { useStore } from '../../state/store';
import { refreshWorkspace, setAccess, setCloud, setEnd, workspace } from '../../state/workspace';
import { Failure } from '../parts';
import { NeedsYou } from './bits';
import { Board } from './Board';
import { CardPanel } from './CardPanel';
import { AddTask, Plan } from './Plan';
import { Reports } from './Report';
import { Result } from './Result';
import { TaskForm, type Draft } from './TaskForm';

/** Changes the team. The answer is the new board. It says false when that failed, and has told the person why. */
export interface Do { (path: string, body?: unknown, method?: string): Promise<boolean>; raw(path: string, body?: unknown, method?: string): Promise<void> }

const LOOK: Partial<Record<Team['state'], string>> = { finished: 'done', taken: 'done', paused: 'warn', stopped: 'warn', failed: 'halted' };

export function TeamPage({ id, card }: { id: string; card: number }) {
  const { team, live, error, gone, set, reload } = useTeam(id, card);
  const [busy, setBusy] = useState(false);
  const [adding, setAdding] = useState<Partial<Draft> | null>(null);
  const act = useMemo(() => {
    const raw = async (path: string, body: unknown = {}, method = 'POST') => { set(await api<Team>(`/api/teams/${id}${path}`, method, method === 'DELETE' ? undefined : body)); };
    const run = async (path: string, body?: unknown, method?: string) => {
      setBusy(true);
      try { await raw(path, body, method); return true; }
      catch (err) { toast(messageOf(err)); reload(); return false; }
      finally { setBusy(false); }
    };
    return Object.assign(run, { raw });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id]);
  const back = <button className="link-btn back-link" type="button" onClick={() => navigate('/app/agents/team')}><Icon name="arrow-left" size="sm" />Teams</button>;
  if (gone) return <div className="page page-wide" data-scroller="1">{back}<h1>This team is not there</h1><p className="muted">It may have been deleted, or it belongs to another profile.</p></div>;
  if (!team) return <div className="page page-wide" data-scroller="1">{back}{error ? <Failure text={error} retry={reload} /> : <p className="muted" aria-busy="true"><span className="spinner" /> Loading…</p>}</div>;

  const review = team.kind === 'review';
  const before = ['ready', 'planning', 'failed'].includes(team.state);
  const ended = ['finished', 'taken'].includes(team.state);
  const open = team.cards.find((c) => c.n === card);
  const later = team.cards.filter((c) => c.column === 'later');
  const items: MenuItem[] = [];
  if (!before && !review) items.push({ label: 'Add a task', icon: 'plus', run: () => setAdding({}) });
  if (['running', 'paused', 'planning'].includes(team.state)) items.push({ label: 'Stop the team', icon: 'stop', danger: true, run: () => ask({ title: 'Stop the team?', text: 'Agents stop at once. Their copies stay, so that you can go on later.', ok: 'Stop', danger: true, run: async () => { await act('/stop'); } }) });
  if (['finished', 'taken', 'stopped'].includes(team.state) && !review) items.push({ label: 'Remove the copies', icon: 'archive', run: () => ask({ title: 'Remove the copies?', text: 'This frees space. The result stays, and you can still take it.', ok: 'Remove', run: async () => { if (await act('/copies', undefined, 'DELETE')) toast('The copies are gone'); } }) });
  if (!['running', 'paused', 'planning'].includes(team.state)) items.push({
    label: 'Delete the team', icon: 'trash', danger: true, run: () => ask({
      title: 'Delete this team?', ok: 'Delete', danger: true, text: team.changed ? 'It has a result that is not in your folder. That is deleted too.' : 'Its tasks, copies and history are deleted. Your folder stays as it is.',
      run: async () => { try { await api(`/api/teams/${id}`, 'DELETE'); navigate('/app/agents/team', true); } catch (err) { toast(messageOf(err)); } },
    }),
  });
  return (
    <div className="page page-wide team-page" data-scroller="1">
      {back}
      <div className="page-head-row"><div><h1>{team.name}</h1>
        <p className="team-says"><span className={'pill ' + (LOOK[team.state] ?? '')}>{team.state === 'running' && !review ? `${team.done} of ${team.all} done` : STATES[team.state]}</span> <span role="status">{team.says}</span></p></div>
        <div className="row">
          {team.state === 'running' && !review && <button className="btn sm" type="button" disabled={busy} onClick={() => void act('/pause')}>Pause</button>}
          {['running', 'planning'].includes(team.state) && (review || team.state === 'planning') && <button className="btn sm danger" type="button" disabled={busy} onClick={() => void act('/stop')}><Icon name="stop" size="sm" />Stop</button>}
          <MenuButton label="The team" items={items} /></div></div>
      {error && <p className="small muted" role="status">{error} It goes on by itself when the connection is back.</p>}
      <NeedsYou except={id} />
      {['paused', 'stopped'].includes(team.state) && <Paused team={team} act={act} busy={busy} />}
      {team.state === 'planning' && <div className="card"><p className="now"><span className="spinner" /><span>A model looks at the project and splits the goal into tasks. You see them before anything starts.</span></p></div>}
      {team.state === 'failed' && <div className="callout warn" role="alert"><Icon name="shield" /><div className="stack-sm"><b>There is no plan</b><p className="small">{team.why}</p>
        <div className="row wrap"><button className="btn sm primary" type="button" disabled={busy} onClick={() => void act('/plan', {})}>Try again</button><button className="btn sm" type="button" onClick={() => setAdding({ title: team.goal.slice(0, 80), detail: team.goal })}>Write the tasks myself</button></div></div></div>}
      {team.state === 'ready' && <Plan key={team.round} team={team} act={act} busy={busy} />}
      {ended && !review && <Result team={team} act={act} busy={busy} />}
      {!before && !review && (ended ? <details className="options board-box"><summary>The tasks</summary><Board team={team} live={live} act={act} /></details> : <Board team={team} live={live} act={act} />)}
      {ended && !review && <NextRound team={team} act={act} busy={busy} add={(d) => setAdding({ ...d })} />}
      {review && later.length > 0 && <section className="card stack" aria-label="Tasks from this review"><h2 className="card-title">{plural(later.length, 'task')} from this review</h2>
        <ul className="points">{later.map((c) => <li key={c.id} className="open"><Icon name="check" size="sm" /><span>{c.title}</span></li>)}</ul>
        <div><button className="btn sm primary" type="button" disabled={busy || team.state === 'running'} onClick={() => void act('/next', {})}>Give them to a team</button></div></section>}
      {(review || team.reviews.length > 0 || ended) && <Reports team={team} act={act} set={set} />}
      {!review && !before && <History team={team} />}
      {open && <CardPanel key={open.id} c={open} team={team} pulse={live[open.n]} act={act} busy={busy} close={() => navigate('/app/agents/team/' + id)} />}
      {adding && <TaskForm team={team} start={adding} close={() => setAdding(null)} save={(d) => act.raw('/cards', d)} />}
    </div>
  );
}

/** Why the team stands still, and the button that solves it. */
function Paused({ team, act, busy }: { team: Team; act: Do; busy: boolean }) {
  const folders = useStore(workspace, (s) => s.info?.folders);
  useEffect(() => { void refreshWorkspace(); }, []);
  const way = wayOut(team.why_code);
  const folder = folders?.find((f) => f.path === team.folder.path);
  const solve = async () => {
    if (!way) return;
    if (way.to) { navigate(way.to); return; }
    try {
      if (team.why_code === 'tokens') { if (!await act('', { options: { tokens: team.tokens.used + 1_000_000 } }, 'PATCH')) return; }
      else if (team.why_code === 'tests_before') { if (!await act('', { options: { tests: '' } }, 'PATCH')) return; }
      else if (!folder) { toast('This folder is no longer allowed. Add it again first.'); return; }
      else if (team.why_code === 'expired') await setEnd(folder, Number(USUAL));
      else if (team.why_code === 'read_only') await setAccess(folder, 'write');
      else if (team.why_code === 'cloud_locked') await setCloud(folder, true);
      await act('/start', {});
    } catch (err) { toast(messageOf(err)); }
  };
  const repair = () => void act('/cards', { title: 'Repair the tests', detail: `The tests failed before the team began. Find out why, and repair the cause with the smallest change.\n\n${team.why ?? ''}`, role: 'debugger' }).then((ok) => { if (ok) void act('/start', {}); });
  return (
    <div className="callout warn" role="alert"><Icon name="shield" /><div className="stack-sm"><b>{team.state === 'stopped' ? 'The team is stopped' : 'The team is paused'}</b>
      <p className="small as-written">{team.why || (team.state === 'stopped' ? 'What was done so far is kept.' : 'Tasks at work finish what they do. No new one begins.')}</p>
      <div className="row wrap">
        {way && <button className="btn sm primary" type="button" disabled={busy} onClick={() => void solve()}>{way.text}</button>}
        {team.why_code === 'tests_before' && <button className="btn sm" type="button" disabled={busy} onClick={repair}>Repair them first</button>}
        {!['expired', 'read_only', 'cloud_locked', 'tokens'].includes(team.why_code ?? '') && <button className={'btn sm' + (way ? '' : ' primary')} type="button" disabled={busy} onClick={() => void act('/start', {})}>{team.why_code === 'tests_before' ? 'Go on with failing tests' : 'Go on'}</button>}
      </div></div></div>
  );
}

function NextRound({ team, act, busy, add }: { team: Team; act: Do; busy: boolean; add(d: Partial<Draft>): void }) {
  const [text, setText] = useState('');
  const later = team.cards.filter((c) => c.column === 'later');
  const go = (e: FormEvent) => { e.preventDefault(); void act('/next', { tasks: text.trim() ? [text.trim()] : [] }).then((ok) => { if (ok) setText(''); }); };
  return (
    <form className="card stack" onSubmit={go} aria-label="Next round"><h2 className="card-title">Next round</h2>
      <p className="small muted">{later.length ? `${plural(later.length, 'task')} under Later: ${later.map((c) => c.title).join(', ')}.` : 'Tell the team what comes next. It knows what was done so far.'}</p>
      <input className="input" value={text} maxLength={200} aria-label="A task for the next round" placeholder="A task for the next round" onChange={(e) => setText(e.target.value)} />
      <AddTask team={{ ...team, cards: [] }} open={add} />
      <div><button className="btn sm" type="submit" disabled={busy || (!text.trim() && !later.length)}>Next round{later.length || text.trim() ? `, ${plural(later.length + (text.trim() ? 1 : 0), 'task')}` : ''}</button></div></form>
  );
}

function History({ team }: { team: Team }) {
  return (
    <details className="options"><summary>What happened <span className="small muted">{tokens(team.tokens.used)}{team.tokens.most ? ` of ${tokens(team.tokens.most)}` : ''} tokens</span></summary>
      <ol className="history">{team.events.map((e) => <li key={e.id}><time className="small muted" dateTime={e.time}>{clock(e.time)}</time><span className="small">{e.n ? <b>{e.n} </b> : ''}{e.text}</span></li>)}</ol>
      {team.rounds.length > 1 && <ul className="small muted">{team.rounds.map((r) => <li key={r.round}>Round {r.round}: {plural(r.outcomes.length, 'task')}, {tokens(r.tokens_used)} tokens</li>)}</ul>}
    </details>
  );
}
