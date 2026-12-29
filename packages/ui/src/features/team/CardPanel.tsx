import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { api, messageOf } from '../../api/client';
import type { AgentRun } from '../../api/types';
import { Markdown } from '../../markdown/Markdown';
import { Modal } from '../../shell/Dialogs';
import { Icon } from '../../shell/Icon';
import { app, groupModels, labelOf, toast } from '../../state/app';
import { useStore } from '../../state/store';
import { clock, plural, solutions, tokens, type Act, type Card, type Pulse, type Team } from '../../state/team';
import { ApprovalArgs, Diff } from '../Agents';
import { Change, Points } from './bits';
import { Now } from './Board';
import { leaveOut } from './Plan';
import { TaskForm } from './TaskForm';
import type { Do } from './TeamPage';

type Tab = 'does' | 'changes' | 'notes';

/** One task at the side: what it does, what it changed, and what it asks. */
export function CardPanel({ c, team, pulse, act, busy, close }: { c: Card; team: Team; pulse?: Pulse; act: Do; busy: boolean; close(): void }) {
  const [tab, setTab] = useState<Tab>(c.state === 'review' || c.column === 'done' ? 'changes' : 'does');
  const [run, setRun] = useState<AgentRun | null>(null);
  const [say, setSay] = useState<'' | 'back' | 'models'>('');
  const [text, setText] = useState('');
  const [note, setNote] = useState('');
  const [edit, setEdit] = useState(false);
  const [seen, setSeen] = useState('');
  useEffect(() => { setSeen(''); }, [c.digest]);
  const models = useStore(app, (s) => s.models);
  const keys = useStore(app, (s) => s.prefs.single_keys);
  const works = c.column === 'working' || (c.column === 'needs' && c.state === 'working');
  const asks = works && c.column === 'needs';
  // The steps are saved anyway. They are read when a new one is there.
  useEffect(() => {
    if (!c.run_id) { setRun(null); return; }
    let live = true;
    api<AgentRun>('/api/agent/runs/' + c.run_id).then((r) => { if (live) setRun(r); }, () => undefined);
    return () => { live = false; };
  }, [c.run_id, c.steps, c.column, c.state]);
  const pending = asks ? run?.pending_approval : undefined;
  const deciding = useRef(false);
  const decide = useCallback(async (approved: boolean) => {
    if (!pending || !c.run_id || deciding.current) return;
    deciding.current = true;
    try { setRun(await api<AgentRun>(`/api/agent/runs/${c.run_id}/approvals/${pending.step_id}`, 'POST', { action_digest: pending.action_digest, approved })); }
    catch (err) { toast(messageOf(err)); }
    finally { deciding.current = false; }
  }, [pending, c.run_id]);
  useEffect(() => {
    if (!keys || !pending) return;
    // Sleep 500 ms after a question appears or changes so quick presses cannot approve unseen actions.
    const readyAt = Date.now() + 500;
    const onKey = (e: KeyboardEvent) => {
      if (Date.now() < readyAt) return;
      if (e.isComposing || e.metaKey || e.ctrlKey || e.altKey || e.repeat || document.querySelectorAll('dialog[open]').length > 1 || (e.target instanceof HTMLElement && e.target.closest('input, textarea, select, [contenteditable], [role="menu"]'))) return;
      const key = e.key.toLowerCase();
      if (key === 'y' || key === 'n') { e.preventDefault(); void decide(key === 'y'); }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [keys, pending?.step_id, pending?.action_digest, decide]);

  const does = async (what: Act) => {
    const at = `/cards/${c.n}`;
    if (what === 'back') { setSay('back'); return; }
    if (what === 'models') { setSay('models'); return; }
    if (what === 'drop') { leaveOut(c, team, act); return; }
    if (what === 'accept' || what === 'allow_tests' || what === 'whole') { if (await act(at + '/accept', { digest: seen || c.digest, whole: what === 'whole' }) && what !== 'allow_tests') close(); return; }
    if (what === 'retry' || what === 'keep') await act(at + '/retry', { keep: what === 'keep' });
    if (what === 'stop') await act(at + '/stop');
  };
  const sendBack = (e: FormEvent) => { e.preventDefault(); void act(`/cards/${c.n}/back`, { text: text.trim() }).then((ok) => { if (ok) { setText(''); setSay(''); } }); };
  const write = (e: FormEvent) => { e.preventDefault(); if (note.trim()) void act(`/cards/${c.n}/tell`, { text: note.trim() }).then((ok) => { if (ok) { setNote(''); setTab('notes'); } }); };
  const points = c.checks.filter((x) => x.kind === 'point');
  const waiting = c.points.filter((p) => !points.some((x) => x.text === p)).map((text) => ({ kind: 'point' as const, text, state: 'unclear' as const, place: '', why: '', repair: '' }));
  const tests = c.checks.find((x) => x.kind === 'tests');
  const cases = c.checks.filter((x) => x.kind === 'case');
  const buttons = solutions(c);
  const changeable = ['proposed', 'todo', 'later', 'stuck'].includes(c.state);
  const others = team.cards.filter((x) => x.n !== c.n && x.paths.length && ['working', 'needs'].includes(x.column));
  return (
    <Modal title={`Task ${c.n}`} onClose={close} className="side">
      <div className="card-panel">
        <header><div><h2>{c.n} {c.title}</h2><p className="small muted">{[c.role_name, labelOf(c.model), c.steps ? plural(c.steps, 'step') : '', c.tokens ? `${tokens(c.tokens)} tokens` : '', c.tries > 1 ? `try ${c.tries}` : ''].filter(Boolean).join(', ')}</p></div>
          <button className="icon-btn" type="button" aria-label="Close" onClick={close}><Icon name="x" /></button></header>
        {c.column !== 'needs' && <p className="now-line"><Now c={c} pulse={pulse} /></p>}
        {pulse?.quiet && <div className="callout warn"><div className="stack-sm"><p className="small">The model has not said a word since {clock(pulse.quiet)}. A large task on this computer can take so long. Look at it, write to it, or stop it.</p></div></div>}

        {asks && <div className="callout warn" role="alert"><Icon name="shield" /><div className="stack-sm">
          {pending ? <>
            <b>{c.says.replace(/^Asks you: /, 'It asks: ')}</b>
            <p className="small">{pending.reason}</p>
            {(!pending.diff || /^git/.test(pending.tool)) && <ApprovalArgs args={pending.args} />}
            {pending.diff && <Diff text={pending.diff} />}
            <div className="row"><button className="btn sm danger" type="button" onClick={() => void decide(false)}>Refuse{keys ? ' (N)' : ''}</button><button className="btn sm primary" type="button" onClick={() => void decide(true)}>Allow once{keys ? ' (Y)' : ''}</button></div>
          </> : <p className="small"><span className="spinner" /> Reading the question…</p>}
        </div></div>}

        {!asks && c.column === 'needs' && <div className="callout warn" role="alert"><Icon name="shield" /><div className="stack-sm"><b className="as-written">{c.why || c.says}</b>
          {tests && !tests.ok && tests.output && <pre className="code-mini tall"><code>{tests.output}</code></pre>}
          {say === 'back' ? <form className="stack-sm" onSubmit={sendBack}><textarea className="input area" rows={3} maxLength={4000} autoFocus aria-label="What should be different" placeholder="What should be different?" value={text} onChange={(e) => setText(e.target.value)} />
            <div className="row"><button className="btn sm" type="button" onClick={() => setSay('')}>Cancel</button><button className="btn sm primary" type="submit" disabled={busy || !text.trim()}>Send it back</button></div></form>
            : say === 'models' ? <label className="field"><span>Try again with</span><select className="input" defaultValue="" disabled={busy} onChange={(e) => { const model = e.target.value; void act(`/cards/${c.n}`, { model }, 'PATCH').then((ok) => { if (ok) { setSay(''); void act(`/cards/${c.n}/retry`, {}); } }); }}><option value="" disabled>Choose a model</option>
              {groupModels(models).map((g) => <optgroup key={g.provider} label={g.provider}>{g.models.filter((m) => m !== c.model).map((m) => <option key={m} value={m}>{labelOf(m)}</option>)}</optgroup>)}</select></label>
            : <div className="row wrap">{buttons.map(([id, name], i) => <button key={id} className={'btn sm' + (i === 0 ? ' primary' : id === 'drop' ? ' danger' : '')} type="button" disabled={busy || (['accept', 'whole', 'allow_tests'].includes(id) && !(seen || c.digest))} onClick={() => void does(id)}>{name}</button>)}</div>}
        </div></div>}

        {c.also.length > 0 && <p className="small muted">Task {c.also.join(' and ')} changes some of the same files. They are put together one after the other.</p>}
        {c.tainted && <p className="small muted">It read text from outside, so it asks before each change and each command.</p>}
        <Points title="It is done when" list={[...points, ...waiting]} />
        {tests && <p className="small"><Icon name={tests.ok ? 'check' : 'x'} size="xs" /> <code>{tests.text}</code> {tests.ok ? (tests.known === false && !tests.output ? 'says no error' : 'passes') : tests.together ? 'fails together with the other tasks' : 'fails'}</p>}
        {cases.length > 0 && <details className="options"><summary>{plural(cases.length, 'thing')} that the second agent would look at</summary><ul className="small plain">{cases.map((x, i) => x.kind === 'case' && <li key={i}>{x.place && <code>{x.place}</code>} {x.why}</li>)}</ul></details>}
        {others.length > 0 && c.column !== 'done' && <p className="small muted">It leaves alone: {others.map((o) => `${o.paths.join(', ')} (task ${o.n})`).join('; ')}</p>}

        <div className="segments flat" role="tablist" aria-label="About this task">{([['does', 'What it does', c.steps], ['changes', 'Changes', c.files.length], ['notes', 'Notes', c.notes.length]] as const).map(([id, name, n]) => <button key={id} type="button" role="tab" aria-selected={tab === id} className={tab === id ? 'on' : ''} onClick={() => setTab(id)}>{name} {n || ''}</button>)}</div>
        {tab === 'does' && <div className="stack-sm">
          {c.detail && <details className="options"><summary>The task</summary><p className="small as-written">{c.detail}</p>{c.remark && <p className="small"><b>You said:</b> {c.remark}</p>}</details>}
          <ol className="history">{(run?.steps ?? []).map((s) => <li key={s.id}><time className="small muted">{s.seq}</time><span className="small">{s.says || s.tool}{s.decision === 'rejected' ? <b className="danger"> refused</b> : ''}</span></li>)}</ol>
          {pulse?.text && <pre className="code-mini tall live" aria-label="What it writes"><code>{pulse.text}</code></pre>}
          {!works && c.note && <div className="agent-answer"><Markdown text={c.note} /></div>}
          {!run && !c.detail && <p className="small muted">It has not begun yet.</p>}</div>}
        {tab === 'changes' && (c.run_id ? <Change team={team.id} card={c.n} mark={`${c.digest} ${works ? c.steps : ''}`} seen={setSeen} /> : <p className="small muted">It has not begun yet.</p>)}
        {tab === 'notes' && (c.notes.length ? <ul className="notes">{c.notes.map((n) => <li key={n.id}><p className="small as-written">{n.text}</p><small className="muted">{n.from ? `From task ${n.from}` : 'From you'}, {clock(n.time)}{n.read ? ', read' : ', not read yet'}</small></li>)}</ul> : <p className="small muted">Nobody wrote to it.</p>)}
      </div>
      <footer className="panel-foot">
        {!['done', 'dropped'].includes(c.state) && <form className="row" onSubmit={write}><input className="input grow" aria-label="Write to it" placeholder="Write to it…" maxLength={2000} value={note} onChange={(e) => setNote(e.target.value)} /><button className="btn" type="submit" disabled={busy || !note.trim()}>Send</button></form>}
        <div className="row wrap">
          {works && <button className="btn sm danger" type="button" disabled={busy} onClick={() => void does('stop')}><Icon name="stop" size="sm" />Stop this task</button>}
          {changeable && <button className="btn sm" type="button" onClick={() => setEdit(true)}><Icon name="pencil" size="sm" />Change it</button>}
        </div>
      </footer>
      {edit && <TaskForm team={team} card={c} close={() => setEdit(false)} save={(d) => act.raw(`/cards/${c.n}`, d, 'PATCH')} />}
    </Modal>
  );
}
