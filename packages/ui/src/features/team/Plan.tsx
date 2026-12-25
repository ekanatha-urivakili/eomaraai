import { useState } from 'react';
import { MenuButton, type MenuItem } from '../../shell/Dialogs';
import { Icon } from '../../shell/Icon';
import { app, ask, labelOf, navigate } from '../../state/app';
import { MODES, plural, type Card, type Team } from '../../state/team';
import type { Do } from './TeamPage';
import { TaskForm, USUAL_TASKS, type Draft } from './TaskForm';

/** The tasks before the start: change what you like, then start. */
export function Plan({ team, act, busy }: { team: Team; act: Do; busy: boolean }) {
  const [open, setOpen] = useState<{ card?: Card; start?: Partial<Draft> } | null>(null);
  const [other, setOther] = useState('');
  const now = team.cards.filter((c) => !['later', 'left out', 'done'].includes(c.column));
  const later = team.cards.filter((c) => c.column === 'later');
  const [tests, setTests] = useState(team.options.tests.join(' '));
  const mode = MODES.find((m) => m[0] === team.options.mode);
  const cloud = now.filter((c) => c.cloud);
  const start = async () => {
    if (tests.trim() !== team.options.tests.join(' ')) { if (!await act('', { options: { tests: tests.trim() } }, 'PATCH')) return; }
    await act('/start', {});
  };
  const alone = () => {
    app.set({ agentPreset: { agent: 'engineer', goal: team.goal } });
    navigate('/app/agents');
  };
  return (
    <div className="stack">
      <p>{now.length ? 'These are the tasks. Change what you like, then start.' : 'There is no task yet. Add one.'}</p>
      <ol className="plan-list">{now.map((c, i) => <Task key={c.id} c={c} at={i} of={now} team={team} act={act} edit={() => setOpen({ card: c })} />)}</ol>
      {later.length > 0 && <details className="options"><summary>Later, {plural(later.length, 'task')}</summary><ol className="plan-list">{later.map((c, i) => <Task key={c.id} c={c} at={i} of={later} team={team} act={act} edit={() => setOpen({ card: c })} />)}</ol></details>}
      <AddTask team={team} open={(start) => setOpen({ start })} />
      {team.options.points.length > 0 && <section className="stack-sm"><h3 className="mini-title">The goal is reached when</h3><ul className="points">{team.options.points.map((p) => <li key={p} className="open"><Icon name="check" size="sm" /><span>{p}</span></li>)}</ul></section>}
      <label className="field"><span>A task is done when this command passes</span><input className="input mono-input" value={tests} maxLength={300} placeholder="No tests" onChange={(e) => setTests(e.target.value)} /></label>
      {team.kind === 'feature' && <form className="row" onSubmit={(e) => { e.preventDefault(); if (other.trim()) void act('/plan', { text: other.trim() }).then((ok) => { if (ok) setOther(''); }); }}>
        <input className="input grow" value={other} maxLength={2000} aria-label="What the plan should do differently" placeholder="Or say what the plan should do differently" onChange={(e) => setOther(e.target.value)} />
        <button className="btn" type="submit" disabled={busy || !other.trim()}>Plan again</button></form>}
      <p className="small muted">{mode?.[1]}: {mode?.[2]} {cloud.length ? `${plural(cloud.length, 'task')} with ${[...new Set(cloud.map((c) => labelOf(c.model)))].join(', ')} send parts of the files in this folder to a cloud, ${team.options.at_once} at once at most.` : 'On this computer the tasks run one after the other.'}{team.tokens.most ? ` It stops at ${team.tokens.most.toLocaleString('en')} tokens.` : ''}</p>
      <div className="row wrap end">
        <button className="btn" type="button" onClick={alone}>Run as one task</button>
        <button className="btn primary" type="button" disabled={busy || !now.length} onClick={() => void start()}>Start {plural(now.length, 'task')}</button>
      </div>
      {open && <TaskForm team={team} card={open.card} start={open.start} close={() => setOpen(null)} save={async (d) => { await act.raw(open.card ? `/cards/${open.card.n}` : '/cards', { ...d, rev: team.rev }, open.card ? 'PATCH' : 'POST'); }} />}
    </div>
  );
}

/** The usual tasks, and an empty one. They come after those that write. */
export function AddTask({ team, open }: { team: Team; open(start: Partial<Draft>): void }) {
  const writes = team.cards.filter((c) => ['engineer', 'refactorer', 'debugger'].includes(c.role) && !['dropped', 'done', 'later'].includes(c.state)).map((c) => c.n);
  return (
    <div className="chips" role="group" aria-label="Add a task">
      <button className="chip" type="button" onClick={() => open({})}>+ Add a task</button>
      {USUAL_TASKS.map((u) => <button key={u.name} className="chip" type="button" onClick={() => open({ role: u.role, title: u.title, detail: u.detail, needs: writes })}>{u.name}</button>)}
    </div>
  );
}

export function moves(c: Card, at: number, of: Card[], team: Team, act: Do): MenuItem[] {
  const all = team.cards;
  const place = (x: Card | undefined) => (x ? all.indexOf(x) + 1 : 0);
  const out: MenuItem[] = [];
  if (at > 0) out.push({ label: 'Move up', icon: 'arrow-up', run: () => void act(`/cards/${c.n}`, { position: place(of[at - 1]) }, 'PATCH') });
  if (at < of.length - 1) out.push({ label: 'Move down', icon: 'chevron', run: () => void act(`/cards/${c.n}`, { position: place(of[at + 1]) }, 'PATCH') });
  out.push(c.column === 'later' ? { label: 'Do it in this round', icon: 'refresh', run: () => void act(`/cards/${c.n}`, { later: false }, 'PATCH') } : { label: 'Put under Later', icon: 'archive', run: () => void act(`/cards/${c.n}`, { later: true }, 'PATCH') });
  out.push({ label: 'Leave it out', icon: 'trash', danger: true, run: () => leaveOut(c, team, act) });
  return out;
}
export function leaveOut(c: Card, team: Team, act: Do): void {
  const after = team.cards.filter((x) => x.needs.includes(c.n) && !['done', 'left out'].includes(x.column));
  ask({ title: `Leave out “${c.title}”?`, text: after.length ? `${after.map((x) => `Task ${x.n}`).join(' and ')} ${after.length === 1 ? 'begins' : 'begin'} after it, and you are asked what to do then.` : 'Its copy and what it changed there are not used.', ok: 'Leave it out', danger: true, run: async () => { await act(`/cards/${c.n}/drop`, {}); } });
}
function Task({ c, at, of, team, act, edit }: { c: Card; at: number; of: Card[]; team: Team; act: Do; edit(): void }) {
  return (
    <li><button className="plan-task" type="button" onClick={edit}><span className="n">{c.n}</span><span className="cell-main"><b>{c.title}</b><small>{c.role_name}{c.needs.length ? `, after ${c.needs.join(', ')}` : ''}{c.own_model ? `, ${labelOf(c.own_model)}` : ''}</small></span></button>
      <MenuButton label={`Task ${c.n}`} items={[{ label: 'Change it', icon: 'pencil', run: edit }, ...moves(c, at, of, team, act)]} /></li>
  );
}
