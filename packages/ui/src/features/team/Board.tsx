import { useEffect, useRef, useState } from 'react';
import { MenuButton } from '../../shell/Dialogs';
import { Icon } from '../../shell/Icon';
import { app, labelOf, navigate } from '../../state/app';
import { useStore } from '../../state/store';
import { clock, plural, type Card, type Column, type Pulse, type Team } from '../../state/team';
import { moves } from './Plan';
import { TaskForm, type Draft } from './TaskForm';
import type { Do } from './TeamPage';

const COLUMNS: [Column, string][] = [['needs', 'Needs you'], ['working', 'Working'], ['todo', 'To do'], ['done', 'Done']];

/** "Needs you" is on the left, because reading starts there. On a phone, one column at a time. */
export function Board({ team, live, act }: { team: Team; live: Record<string, Pulse>; act: Do }) {
  const of = (c: Column) => team.cards.filter((x) => x.column === c);
  const later = of('later');
  const [shown, setShown] = useState<Column>(() => (of('needs').length ? 'needs' : 'working'));
  const [adding, setAdding] = useState<Partial<Draft> | null>(null);
  const [over, setOver] = useState('');
  // A task that begins to need the person comes to the front of a phone, and nothing else moves by itself.
  const many = of('needs').length;
  const had = useRef(many);
  useEffect(() => { if (many > had.current) setShown('needs'); had.current = many; }, [many]);
  const drop = (at: Card | 'later') => (e: React.DragEvent) => {
    e.preventDefault();
    setOver('');
    const c = team.cards.find((x) => x.id === e.dataTransfer.getData('text/plain'));
    if (!c || !['todo', 'later'].includes(c.column) || c === at) return;
    if (at === 'later') { if (c.column !== 'later') void act(`/cards/${c.n}`, { later: true }, 'PATCH'); return; }
    void act(`/cards/${c.n}`, { position: team.cards.indexOf(at) + 1, ...(c.column !== at.column ? { later: at.column === 'later' } : {}) }, 'PATCH');
  };
  const hold = (id: string) => ({ onDragOver: (e: React.DragEvent) => { e.preventDefault(); setOver(id); }, onDragLeave: () => setOver('') });
  const draw = (c: Card, list: Card[]) => {
    const free = ['todo', 'later'].includes(c.column);
    return (
      <li key={c.id} className={'task' + (over === c.id ? ' over' : '')} draggable={free} onDragStart={(e) => { e.dataTransfer.setData('text/plain', c.id); e.dataTransfer.effectAllowed = 'move'; }} {...(free ? { ...hold(c.id), onDrop: drop(c) } : {})}>
        <button type="button" className="task-open" onClick={() => navigate(`/app/agents/team/${team.id}/${c.n}`)}><b>{c.n} {c.title}</b>
          <small className="muted">{c.role_name}{c.cloud ? `, ${labelOf(c.model)}` : ''}</small>
          <Now c={c} pulse={live[c.n]} />
          {c.column === 'done' && <Passed c={c} />}
          {c.column === 'needs' && <span className="btn sm look">Look at it</span>}
        </button>
        {free && <MenuButton label={`Task ${c.n}`} items={moves(c, list.indexOf(c), list, team, act)} />}
      </li>
    );
  };
  return (
    <section aria-label="Board">
      <div className="segments flat only-narrow" role="tablist" aria-label="Columns">{COLUMNS.map(([id, name]) => <button key={id} type="button" role="tab" aria-selected={shown === id} className={shown === id ? 'on' : ''} onClick={() => setShown(id)}>{name} {of(id).length || ''}</button>)}</div>
      <div className={'board' + (of('needs').length ? '' : ' calm')}>
        {COLUMNS.map(([id, name]) => {
          const list = of(id);
          return (
            <section key={id} className={`column ${id}` + (shown === id ? ' shown' : '')} aria-label={name}>
              <h2>{name} <span>{list.length || ''}</span></h2>
              {list.length > 0 && <ul>{list.map((c) => draw(c, list))}</ul>}
              {!list.length && <p className="small muted">{{ needs: 'Nothing needs you.', working: team.state === 'running' ? 'The next task begins soon.' : 'Nobody works right now.', todo: 'Nothing is left to do.', done: 'Nothing is done yet.' }[id as 'needs']}</p>}
              {id === 'todo' && <>
                <details className={'later' + (over === 'later' ? ' over' : '')} {...hold('later')} onDrop={drop('later')}><summary className="small">Later, {plural(later.length, 'task')}</summary><ul>{later.map((c) => draw(c, later))}</ul></details>
                {['running', 'paused', 'stopped'].includes(team.state) && <button className="link-btn" type="button" onClick={() => setAdding({})}><Icon name="plus" size="sm" />Add a task</button>}</>}
            </section>
          );
        })}
      </div>
      {adding && <TaskForm team={team} start={adding} close={() => setAdding(null)} save={(d) => act.raw('/cards', d)} />}
    </section>
  );
}

/** What happens in a task this second. */
export function Now({ c, pulse }: { c: Card; pulse?: Pulse }) {
  const motion = useStore(app, (s) => s.prefs.motion);
  const still = motion === 'reduced' || (motion === 'system' && matchMedia('(prefers-reduced-motion: reduce)').matches);
  if (c.column !== 'working') return <span className="small task-says">{c.says}</span>;
  const now = !pulse ? c.says : pulse.what === 'Writes' || pulse.what === 'Thinks' ? `${pulse.what}, ${pulse.chars.toLocaleString('en')} characters` : pulse.what;
  return (
    <span className="small task-says">{!still && !pulse?.quiet && <span className="beat" aria-hidden="true" />}{pulse?.quiet ? `Quiet since ${clock(pulse.quiet)}` : now}{c.steps > 0 && <span className="muted"> Step {c.steps}</span>}</span>
  );
}
function Passed({ c }: { c: Card }) {
  const tests = c.checks.find((x) => x.kind === 'tests');
  const points = c.checks.filter((x) => x.kind === 'point');
  if (!tests && !points.length) return null;
  return <span className="chips">{tests && <span className={'chip ' + (tests.ok ? 'good' : 'warn')}>{tests.ok ? 'Tests pass' : 'Tests fail'}</span>}{points.length > 0 && <span className={'chip ' + (points.every((p) => p.state === 'met') ? 'good' : 'warn')}>{points.filter((p) => p.state === 'met').length} of {points.length} points</span>}</span>;
}
