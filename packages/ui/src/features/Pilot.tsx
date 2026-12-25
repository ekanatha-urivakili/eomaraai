import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { ApiError, api, messageOf } from '../api/client';
import type { AgentRun, PilotState } from '../api/types';
import { answerOf, atThisComputer, goesOn } from '../lib/pilot';
import { readStored, store as keep } from '../lib/util';
import { Icon } from '../shell/Icon';
import { app, ask, groupModels, labelOf, navigate, providerOf, toast } from '../state/app';
import { useStore } from '../state/store';
import { cancelDictation, dictate, say, stopSpeaking, voice } from '../state/voice';
import { Failure, OnlyHere, SubPage, Switch, useElsewhere } from './parts';

const isActive = (r?: AgentRun) => !!r && r.state !== 'done' && r.state !== 'halted';
const PRACTICE = ['Open Notes', 'Write “Buy milk” into my note and save it', 'What does this window say?', 'Scroll down'];
const REAL = ['Open VS Code', 'Open example.org in Chrome', 'Search Google for red kettles', 'Open Notes'];
/** Real apps are switched on only with a clear yes, wherever the button stands. */
const useReal = (run: () => Promise<void>) => ask({ title: 'Let Pilot use this computer?', text: 'It can then see the text in the windows of your apps and use them when you ask it to. It asks before new apps and risky steps. You can switch it off at any time, from every device.', ok: 'Switch on', run });

/** Says what to do, and Pilot does it in the apps of this computer. */
export function PilotPage() {
  const [pilot, setPilot] = useState<PilotState | null>(null);
  const [error, setError] = useState('');
  const load = useCallback(async () => { try { setPilot((await api<{ pilot: PilotState }>('/api/pilot')).pilot); setError(''); } catch (err) { setError(messageOf(err)); } }, []);
  useEffect(() => { void load(); }, [load]);
  const save = async (b: Partial<PilotState>): Promise<boolean> => { try { setPilot((await api<{ pilot: PilotState }>('/api/pilot', 'PUT', b)).pilot); return true; } catch (err) { toast(messageOf(err)); return false; } };
  const off = async () => { try { setPilot((await api<{ pilot: PilotState }>('/api/pilot', 'DELETE')).pilot); toast('Pilot is off'); } catch (err) { toast(messageOf(err)); } };
  const here = atThisComputer();
  return (
    <SubPage title="Pilot" note="Control this computer by voice or text. Say what to do, and it operates the apps, one step at a time."
      action={pilot?.on ? <button className="btn sm danger" type="button" onClick={() => void off()}>Switch off</button> : undefined}>
      {error && <Failure text={error} retry={() => void load()} />}
      {pilot && !pilot.on && <Begin here={here} start={(practice) => void save({ on: true, practice })} />}
      {pilot?.on && !pilot.ready && <div className="callout warn" role="status"><Icon name="shield" /><div className="stack-sm"><b>The system does not allow it yet</b><p className="small">{pilot.why}</p><p className="small">Opening apps and websites works without it.</p>
        <div className="row wrap"><button className="btn sm" type="button" onClick={() => void load()}>Check again</button><button className="btn sm" type="button" onClick={() => void save({ practice: true })}>Practise meanwhile</button></div></div></div>}
      {pilot?.on && <Talk pilot={pilot} here={here} save={save} />}
      {pilot && here && <ByVoice key={String(pilot.on)} open={!pilot.on} />}
      {pilot?.on && <Choices pilot={pilot} here={here} save={save} />}
    </SubPage>
  );
}

/** What to say, and what happens then. The same words are in docs/KNOWLEDGE_AND_PILOT_GUIDE.md. */
const SAY = [
  ['“Open Notes”', 'Done at once, after it asked whether it may use Notes'],
  ['“Open VS Code”', 'Opens it for you. Pilot never works in editors, terminals, password managers and settings'],
  ['“Open example.org in Chrome”', 'Opens the website at once. Without a browser it takes your usual one'],
  ['“Search Google for red kettles”', 'Opens the results in your browser'],
  ['“Yes” or “No”', 'Answers its question. Sending, deleting and paying need a press of the button'],
  ['“Type buy milk”', 'Writes where the cursor is'],
  ['“Press Save”, “Scroll down”', 'Done at once, without a model'],
  ['“Open Notes, write a shopping list and save it”', 'A model works it out step by step. Choose a larger one for this'],
  ['“What does this window say?”', 'A model reads the window and answers aloud'],
  ['“Stop”', 'Ends the task, when it listens. The Stop button always works'],
] as const;
function ByVoice({ open }: { open: boolean }) {
  const ready = useStore(app, (s) => !!s.models?.voice);
  return (
    <details className="card by-voice" open={open}>
      <summary><b>How to control this computer by voice</b></summary>
      <ol className="faq-steps">
        <li>{ready ? 'Voice input is ready on this computer.' : <>Get voice input once, about 0.2 GB: run <code>bash scripts/engines.sh voice</code> in the folder of Eomara AI, and start it again.</>}</li>
        <li>Press <b>Practise first</b> and try it on pretend apps. Then press <b>Use my real apps</b>. Opening apps and websites works at once. For pressing and writing in them, a Mac needs the permission under Privacy &amp; Security → Accessibility.</li>
        <li>Press the round microphone button, speak, and pause. It stops by itself when you are done. The browser asks for the microphone the first time.</li>
        <li>Switch on <b>Keep listening</b> to go on without pressing again. It ends when you say “stop” or nothing for a while.</li>
      </ol>
      <table className="say"><thead><tr><th>You say</th><th>What happens</th></tr></thead><tbody>{SAY.map(([words, then]) => <tr key={words}><td>{words}</td><td>{then}</td></tr>)}</tbody></table>
    </details>
  );
}

function Begin({ here, start }: { here: boolean; start(practice: boolean): void }) {
  const elsewhere = useElsewhere();
  return (
    <div className="card stack">
      <p>Pilot reads the names of the buttons, fields and texts in a window, as a screen reader does. It takes no pictures of your screen. A model on your Mac chooses the next step, and the engine decides whether it is allowed.</p>
      <ul className="plain ticks">
        <li><Icon name="check" size="sm" /><span>It asks before it uses an app for the first time, and before everything that sends, deletes, buys, accepts or confirms.</span></li>
        <li><Icon name="check" size="sm" /><span>A spoken yes is not enough for those steps, because anybody in the room can say it. You press a button.</span></li>
        <li><Icon name="check" size="sm" /><span>Terminals, code editors, password managers and system settings are only opened when you say so, and never used. This app itself and password fields stay closed.</span></li>
        <li><Icon name="check" size="sm" /><span>“Stop” ends it at once, by voice or with the button.</span></li>
      </ul>
      {here ? <div className="row wrap"><button className="btn primary" type="button" onClick={() => start(true)}>Practise first</button>
        <button className="btn" type="button" onClick={() => useReal(async () => start(false))}>Switch on for this computer</button></div>
        : elsewhere ? <OnlyHere what="Pilot can be switched on only at the computer itself, because it uses the apps there." path="/app/pilot" />
          : <p className="muted small">It can be switched on only at the computer where Eomara AI runs, at its address with localhost.</p>}
      <p className="muted small">The practice computer has only pretend apps: Notes, Mail, News and a browser. Nothing real happens there, so it cannot open VS Code, Chrome or a real website. Switch it on for this computer for that.</p>
    </div>
  );
}

function Talk({ pilot, here, save }: { pilot: PilotState; here: boolean; save(b: Partial<PilotState>): Promise<boolean> }) {
  const [runs, setRuns] = useState<AgentRun[]>([]);
  const [goal, setGoal] = useState('');
  const [hands, setHands] = useState(false);
  const [fresh, setFresh] = useState(false); // the next request starts from nothing
  const [busy, setBusy] = useState(false);
  const [model, setModel] = useState(() => readStored<string>('eai.pilot.model', ''));
  const models = useStore(app, (s) => s.models);
  const preset = useStore(app, (s) => s.pilotGoal);
  const elsewhere = useElsewhere();
  const { mic, speaking } = useStore(voice, (s) => s);
  const run = runs[0];
  const active = isActive(run);
  const now = useRef({ run, hands, fresh, model, models, spoken: false, gone: false });
  now.current.run = run; now.current.hands = hands; now.current.fresh = fresh; now.current.model = model; now.current.models = models;
  useEffect(() => { now.current.gone = false; return () => { now.current.gone = true; cancelDictation(); stopSpeaking(); }; }, []);
  useEffect(() => { if (preset) { setGoal(preset); app.set({ pilotGoal: '' }); } }, [preset]);

  const put = (next: AgentRun) => setRuns((l) => [next, ...l.filter((r) => r.id !== next.id)]);
  const all = useCallback(() => api<{ runs: AgentRun[] }>('/api/agent/runs?agent=pilot').then((d) => setRuns(d.runs), () => undefined), []);
  useEffect(() => { void all(); }, [all]);
  useEffect(() => { // a request can come from another window or the command line too
    const id = active ? run!.id : '';
    const t = setInterval(() => { if (id) api<AgentRun>('/api/agent/runs/' + id).then(put, () => undefined); else if (!document.hidden) void all(); }, id ? 350 : 4000);
    return () => clearInterval(t);
  }, [active, run?.id, all]);

  const start = async (text: string, by?: 'voice') => {
    const words = text.trim();
    if (!words) return;
    now.current.spoken = by === 'voice';
    setBusy(true);
    try {
      const { run: last, fresh: startFresh, model: picked, models: allModels } = now.current;
      const r = await api<AgentRun & { stopped?: boolean }>('/api/pilot/tasks', 'POST', { goal: words, by, model: picked && allModels?.models.includes(picked) ? picked : undefined, parent: !startFresh && goesOn(last) ? last!.id : undefined });
      if (r.stopped) setHands(false); else { put(r); setFresh(false); }
      setGoal('');
    } catch (err) { toast(messageOf(err)); setHands(false); if (by) void say(messageOf(err)); }
    setBusy(false);
  };
  const stop = async () => { setHands(false); cancelDictation(); stopSpeaking(); const r = now.current.run; if (isActive(r)) try { put(await api<AgentRun>(`/api/agent/runs/${r!.id}/cancel`, 'POST')); } catch (err) { toast(messageOf(err)); } };
  const decide = async (approved: boolean, by?: 'voice') => {
    const r = now.current.run;
    const p = r?.pending_approval;
    if (!r || !p) return;
    if (!by) { cancelDictation(); stopSpeaking(); }
    setBusy(true);
    try { put(await api<AgentRun>(`/api/agent/runs/${r.id}/approvals/${p.step_id}`, 'POST', { approved, action_digest: p.action_digest, by })); }
    catch (err) { if (err instanceof ApiError && err.code === 'needs_press') void say('This step needs a press of the button.'); toast(messageOf(err)); }
    setBusy(false);
  };
  const hear = (words: string) => {
    const r = now.current.run;
    const what = answerOf(words);
    if (what === 'stop') { void stop(); return; }
    if (!isActive(r)) { void start(words, 'voice'); return; }
    if (!r!.pending_approval) { toast('Pilot is still working. Say stop to end it.'); return; }
    if (what) void decide(what === 'yes', 'voice');
    else void say('Please say yes or no.').then((ok) => { if (ok) listen(); });
  };
  const listen = () => {
    if (now.current.gone) return;
    void dictate(hear, { pause: true, none: () => { setHands(false); toast('Nothing was heard, so it stopped listening.'); } });
  };
  // What was asked by voice is answered by voice.
  const question = run?.pending_approval?.step_id ?? '';
  useEffect(() => {
    const p = now.current.run?.pending_approval;
    if (!question || !p || !now.current.spoken) return;
    void say(`${p.says}? ${p.by_voice ? 'Yes or no?' : 'This needs a press of the button. You can say no.'}`).then((ok) => { if (ok && now.current.run?.pending_approval?.step_id === question) listen(); });
  }, [question]);
  const ended = run && !active ? run.id : '';
  useEffect(() => {
    if (!ended || !now.current.spoken) return;
    now.current.spoken = false;
    cancelDictation();
    void say(now.current.run!.final_answer || now.current.run!.halt_reason || 'Done.').then((ok) => { if (ok && now.current.hands) listen(); });
  }, [ended]);

  const p = run?.pending_approval;
  const face = mic === 'recording' ? 'Listening…' : mic === 'busy' ? 'Turning speech into text…' : mic === 'waiting' ? 'Allow the microphone if you are asked' : speaking.startsWith('say') ? 'Speaking…' : p ? 'Waiting for your answer' : active ? 'Working…' : 'Press and say what to do';
  const chosen = model && models?.models.includes(model) ? model : '';
  return (
    <section className="card stack pilot" aria-label="Pilot">
      {pilot.practice && <div className="row wrap"><span className="chip warn">Practice computer: nothing real happens</span>{here && <button className="text-btn" type="button" onClick={() => useReal(async () => { await save({ practice: false }); })}>Use my real apps</button>}</div>}
      {here ? <>
        <div className="talk">
          <button className={'talk-btn ' + mic} type="button" aria-label={mic === 'recording' ? 'I am done' : 'Talk to Pilot'} aria-pressed={mic === 'recording'} disabled={mic === 'waiting' || mic === 'busy' || (active && !p)} onClick={() => { stopSpeaking(); if (!active) now.current.spoken = true; if (mic === 'recording') void dictate(hear); else listen(); }}>
            {mic === 'busy' ? <span className="spinner" /> : <Icon name={mic === 'recording' ? 'check' : 'mic'} />}</button>
          <span role="status">{face}</span>
          {(active || hands || mic === 'recording') && <button className="btn sm danger" type="button" onClick={() => void stop()}><Icon name="stop" size="sm" />Stop</button>}
        </div>
        <form className="row" onSubmit={(e: FormEvent) => { e.preventDefault(); void start(goal); }}>
          <input className="input grow" aria-label="What to do" placeholder={`For example: ${pilot.practice ? 'Open Notes and write “Buy milk”' : 'Open VS Code'}`} maxLength={2000} value={goal} onChange={(e) => setGoal(e.target.value)} />
          <button className="btn primary" type="submit" disabled={busy || active || !goal.trim()}>Do it</button>
        </form>
        {!run && <div className="chips">{(pilot.practice ? PRACTICE : REAL).map((x) => <button key={x} className="chip" type="button" onClick={() => setGoal(x)}>{x}</button>)}</div>}
      </> : <div className="row wrap space-between"><p className="muted small">Requests are given at the computer itself{elsewhere && <>, at <a href={elsewhere + '/app/pilot'} target="_blank" rel="noopener noreferrer">{elsewhere.replace('http://', '')}/app/pilot</a></>}. Here you can answer its questions and stop it.</p>
        {active && <button className="btn sm danger" type="button" onClick={() => void stop()}><Icon name="stop" size="sm" />Stop</button>}</div>}

      {run && <div className="stack" aria-label="Request" role="group">
        <div className="row wrap space-between"><b>{run.goal}</b><span className={'pill ' + run.state}>{{ thinking: 'Thinking', executing: 'Working', awaiting_approval: 'Needs you', done: 'Done', halted: 'Stopped' }[run.state]}</span></div>
        {p && <div className="callout warn" role="alert"><Icon name="shield" /><div className="stack-sm">
          <b>{p.says}?</b><p className="small">{p.reason}</p>
          {p.risky && <p className="small muted">A spoken yes does not count for this step.</p>}
          <div className="row wrap"><button className="btn sm primary" type="button" disabled={busy} onClick={() => void decide(true)}>Yes, do it</button>
            {p.new_app && here && !p.risky && <button className="btn sm" type="button" disabled={busy} onClick={() => void save({ apps: [...pilot.apps, p.new_app!] }).then((ok) => { if (ok) void decide(true); })}>Yes, and always allow {p.new_app}</button>}
            <button className="btn sm danger" type="button" disabled={busy} onClick={() => void decide(false)}>No</button></div></div></div>}
        {run.state === 'done' && <p className="answer" role="status">{run.final_answer}</p>}
        {run.state === 'halted' && <p className="callout danger small" role="alert">{run.halt_reason}</p>}
        {!active && here && pilot.practice && /practice computer/i.test(run.final_answer || run.halt_reason || '') && <div><button className="btn sm" type="button" onClick={() => useReal(async () => { if (await save({ practice: false })) void start(run.goal); })}>Try it on my real apps</button></div>}
        {run.steps.length > 0 && <details className="steps-box" open={active}><summary>Steps ({run.steps.length})</summary><ol className="step-list">{run.steps.map((s) => (
          <li key={s.id}><span className="step-says"><b>{s.seq}. {s.says}</b></span> <span className={'chip' + (['denied', 'rejected', 'expired'].includes(s.decision) ? ' danger' : '')}>{{ auto: 'allowed', approved: 'you agreed', denied: 'refused by a rule', rejected: 'you said no', expired: 'no answer', pending: 'waiting' }[s.decision] ?? s.decision}</span>
            {s.result && <p className="small muted step-out">{s.result}</p>}</li>))}</ol></details>}
        {!active && here && goesOn(run) && (fresh ? <p className="small muted">The next request starts from nothing.</p>
          : <p className="small muted">The next request goes on from this one{run.tainted ? ', and stays careful because a window held text that reads like orders' : ''}. <button className="text-btn" type="button" onClick={() => setFresh(true)}>Start fresh</button></p>)}
      </div>}

      {here && <div className="group">
        <Switch label="Keep listening" hint="After each answer it listens again, until you say stop or say nothing for a while" on={hands} change={(on) => { setHands(on); if (on && !active) { now.current.spoken = true; listen(); } if (!on) cancelDictation(); }} />
        <label className="cell"><span className="cell-main"><b>Model</b><small>{providerOf(chosen) ? `What is in the window goes to ${providerOf(chosen)}` : 'Simple requests, such as “open Notes”, need none'}</small></span>
          <select className="access" aria-label="Model for Pilot" value={chosen} onChange={(e) => { setModel(e.target.value); keep('eai.pilot.model', e.target.value); }}><option value="">Automatic</option>
            {groupModels(models).filter((g) => pilot.cloud || !providerOf(g.models[0]!)).flatMap((g) => g.models).map((m) => <option key={m} value={m}>{labelOf(m)}</option>)}</select></label>
        {!models?.voice && <button className="cell" type="button" onClick={() => navigate('/app/guide')}><Icon name="mic" /><span className="cell-main"><b>Set up voice input</b><small>Writing works without it. The guide says what it needs</small></span><Icon name="chevron-r" size="sm" /></button>}
      </div>}

      {runs.length > 1 && <details><summary>Earlier requests</summary><ul className="plain">{runs.slice(1, 12).map((r) => <li key={r.id} className="small"><b>{r.goal}</b> <span className="muted">{r.final_answer || r.halt_reason}</span></li>)}</ul></details>}
    </section>
  );
}

function Choices({ pilot, here, save }: { pilot: PilotState; here: boolean; save(b: Partial<PilotState>): Promise<boolean> }) {
  const [name, setName] = useState('');
  if (!here) return null;
  const add = (e: FormEvent) => { e.preventDefault(); if (name.trim()) void save({ apps: [...pilot.apps, name.trim()] }).then((ok) => { if (ok) setName(''); }); };
  return (
    <section aria-label="What Pilot may do"><h2>What it may do</h2>
      <div className="group">
        <div className="segments" role="radiogroup" aria-label="How much it asks">{([['ask', 'Ask each step'], ['auto', 'Ask for risky steps']] as const).map(([id, label]) => <label key={id}><input type="radio" name="pilot-mode" checked={pilot.mode === id} onChange={() => void save({ mode: id })} /><span>{label}</span></label>)}</div>
        <Switch label="Practice computer" hint="Pretend apps to try it on. Off: the apps of this computer" on={pilot.practice} change={(practice) => void save({ practice })} />
        <Switch label="Cloud models may see the window" hint="Off: only models on this Mac. On: the text of the window goes to the provider of the model that you choose" on={pilot.cloud} change={(cloud) => void save({ cloud })} />
      </div>
      <h2>Apps it may use without asking first</h2>
      <div className="card stack-sm">
        {pilot.apps.length ? <div className="chips">{pilot.apps.map((a) => <span key={a} className="chip app-chip">{a}<button type="button" aria-label={'Ask again for ' + a} onClick={() => void save({ apps: pilot.apps.filter((x) => x !== a) })}><Icon name="x" size="xs" /></button></span>)}</div> : <p className="small muted">None yet. It asks when it needs one.</p>}
        <form className="row" onSubmit={add}><input className="input grow" aria-label="Name of an app" placeholder="Name of an app" maxLength={80} value={name} onChange={(e) => setName(e.target.value)} /><button className="btn" type="submit" disabled={!name.trim()}>Add</button></form>
        <p className="small muted">Risky steps in these apps still ask. Terminals, editors, password managers and settings cannot be added.</p>
      </div>
    </section>
  );
}
