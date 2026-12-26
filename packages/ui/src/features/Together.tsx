import { useEffect, useState } from 'react';
import { api, messageOf } from '../api/client';
import type { AgentRun, Folder, FolderNote, PendingApproval, PlanStep } from '../api/types';
import { doneOf, STATE_WORDS } from '../lib/plan';
import { Modal } from '../shell/Dialogs';
import { Icon } from '../shell/Icon';
import { toast } from '../state/app';

// How a person and an agent task stay together: its questions, its plan, words to it while it works, and what it wants to keep.

/** A question of the agent. The words come from the model, so the page says who asks. */
export function QuestionCard({ ask, busy, decide }: { ask: PendingApproval; busy: boolean; decide(yes: boolean, text: string): void }) {
  const [text, setText] = useState('');
  return (
    <div className="callout" role="alert">
      <Icon name="bulb" />
      <form className="stack-sm grow" onSubmit={(e) => { e.preventDefault(); if (text.trim()) decide(true, text.trim()); }}>
        <b>The agent asks you</b>
        <p className="as-written">{ask.question}</p>
        {!!ask.options?.length && <div className="row wrap">{ask.options.map((o) => <button key={o} className="btn sm" type="button" disabled={busy} onClick={() => decide(true, o)}>{o}</button>)}</div>}
        <div className="row"><input className="input grow" aria-label="Your answer" placeholder="Your answer…" maxLength={2000} value={text} onChange={(e) => setText(e.target.value)} />
          <button className="btn sm primary" type="submit" disabled={busy || !text.trim()}>Answer</button></div>
        <div className="row wrap"><button className="btn sm" type="button" disabled={busy} onClick={() => decide(false, '')}>Let the agent decide</button><span className="small muted">Never write a password or a key here.</span></div>
      </form>
    </div>
  );
}

export function PlanList({ plan }: { plan: PlanStep[] }) {
  return (
    <section className="stack-sm" aria-label="Plan of the agent">
      <p className="small"><b>Plan</b> <span className="muted">{doneOf(plan)}</span></p>
      <ol className="aim-list">{plan.map((p, i) => <li key={i} className={p.state}><span className="mark" aria-hidden="true">{p.state === 'done' ? <Icon name="check" size="xs" /> : null}</span><span>{p.text}<span className="sr-only"> ({STATE_WORDS[p.state]})</span></span></li>)}</ol>
    </section>
  );
}

/** Words to an agent that works. It reads them before its next step. */
export function SayBox({ run, put }: { run: AgentRun; put(run: AgentRun): void }) {
  const [text, setText] = useState('');
  const [busy, setBusy] = useState(false);
  const send = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!text.trim() || busy) return;
    setBusy(true);
    try { put(await api<AgentRun>(`/api/agent/runs/${run.id}/say`, 'POST', { text: text.trim() })); setText(''); toast('The agent reads it before its next step'); }
    catch (err) { toast(messageOf(err)); }
    finally { setBusy(false); }
  };
  return (
    <form className="row" onSubmit={(e) => void send(e)}>
      <input className="input grow" aria-label="Say something to the agent" placeholder="Correct it or add something while it works…" maxLength={2000} value={text} onChange={(e) => setText(e.target.value)} />
      <button className="btn sm" type="submit" disabled={busy || !text.trim()}>Send</button>
    </form>
  );
}

const keep = (n: FolderNote) => api(`/api/workspace/notes/${n.id}`, 'PATCH', { kept: true });
const drop = (n: FolderNote) => api(`/api/workspace/notes/${n.id}`, 'DELETE');

/** What an agent wants later tasks to know. Nothing of it counts before the person says yes. */
export function SuggestedNotes({ notes, changed }: { notes: FolderNote[]; changed(): Promise<void> }) {
  const [busy, setBusy] = useState(false);
  const act = async (n: FolderNote, how: (n: FolderNote) => Promise<unknown>, said: string) => {
    setBusy(true);
    try { await how(n); await changed(); toast(said); } catch (err) { toast(messageOf(err)); } finally { setBusy(false); }
  };
  return (
    <section className="callout" aria-label="Suggested notes">
      <Icon name="book" />
      <div className="stack-sm grow">
        <b>Keep for later tasks in this folder?</b>
        {notes.map((n) => <div key={n.id} className="row wrap space-between"><span className="small as-written">{n.text}</span>
          <span className="row"><button className="btn sm primary" type="button" disabled={busy} onClick={() => void act(n, keep, 'Kept. Later tasks in this folder read it')}>Keep</button>
            <button className="btn sm" type="button" disabled={busy} onClick={() => void act(n, drop, 'Not kept')}>Discard</button></span></div>)}
      </div>
    </section>
  );
}

/** All notes of a folder, which every agent task in it reads. */
export function FolderNotes({ folder, onClose }: { folder: Folder; onClose(): void }) {
  const [notes, setNotes] = useState<FolderNote[] | null>(null);
  const [text, setText] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const load = async () => { try { setNotes((await api<{ notes: FolderNote[] }>(`/api/workspace/folders/${folder.id}/notes`)).notes); setError(''); } catch (err) { setError(messageOf(err)); } };
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => { void load(); }, [folder.id]);
  const act = async (what: () => Promise<unknown>) => {
    if (busy) return;
    setBusy(true);
    try { await what(); await load(); } catch (err) { setError(messageOf(err)); } finally { setBusy(false); }
  };
  const add = (e: React.FormEvent) => { e.preventDefault(); if (text.trim() && !busy) void act(async () => { await api(`/api/workspace/folders/${folder.id}/notes`, 'POST', { text: text.trim() }); setText(''); }); };
  return (
    <Modal title={'Notes for ' + folder.name} onClose={onClose}>
      <div className="dlg">
        <h2>Notes for “{folder.name}”</h2>
        <p className="muted small">Every agent task in this folder reads these. Agents can suggest one, and only you keep it.</p>
        <div className="group">
          {notes?.map((n) => <div key={n.id} className="cell"><span className="cell-main"><span className="as-written">{n.text}</span>{!n.kept && <small>Suggested by an agent. Not used yet</small>}</span>
            {!n.kept && <button className="btn sm primary" type="button" disabled={busy} onClick={() => void act(() => keep(n))}>Keep</button>}
            <button className="icon-btn" type="button" disabled={busy} aria-label={'Delete the note: ' + n.text} onClick={() => void act(() => drop(n))}><Icon name="trash" size="sm" /></button></div>)}
          {notes && !notes.length && <div className="cell muted">No notes yet.</div>}
        </div>
        <form className="row" onSubmit={add}><input className="input grow" aria-label="New note" placeholder="For example: run the tests with make check" maxLength={300} value={text} onChange={(e) => setText(e.target.value)} />
          <button className="btn sm" type="submit" disabled={busy || !text.trim()}>Add</button></form>
        {error && <p className="error" role="alert">{error}</p>}
        <div className="dlg-foot"><button className="btn" type="button" onClick={onClose}>Close</button></div>
      </div>
    </Modal>
  );
}
