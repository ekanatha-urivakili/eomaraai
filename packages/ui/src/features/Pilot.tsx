import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { ApiError, api, messageOf } from '../api/client';
import type { AgentRun, PilotState } from '../api/types';
import { answerOf, atThisComputer, echo, enough, goesOn, joined } from '../lib/pilot';
import { readStored, store as keep } from '../lib/util';
import { Icon } from '../shell/Icon';
import { app, groupModels, labelOf, navigate, providerOf, routeOf, toast } from '../state/app';
import { loadPilot, pilotOff, pilotStore, savePilot, switchPilot, useReal } from '../state/pilot';
import { useStore } from '../state/store';
import { attend, cancelDictation, dictate, endAttending, isLoud, say, stopSpeaking, voice } from '../state/voice';
import { Failure, OnlyHere, SubPage, Switch, useElsewhere } from './parts';
import { Permission, PilotChoices } from './PilotParts';

const isActive = (r?: AgentRun) => !!r && r.state !== 'done' && r.state !== 'halted';
const PRACTICE = ['Open Notes', 'Write “Buy milk” into my note and save it', 'What does this window say?', 'Scroll down'];
const REAL = ['Open VS Code', 'Open example.org in Chrome', 'Search Google for red kettles', 'Open Notes'];
/** Says what to do, and Pilot does it in the apps of this computer. */
export function PilotPage() {
  const pilot = useStore(pilotStore, (s) => s.pilot);
  const error = useStore(pilotStore, (s) => s.error);
  const [load, save, off] = [loadPilot, savePilot, pilotOff];
  useEffect(() => { void load(); }, [load]);
  const here = atThisComputer();
  const small = useStore(app, (s) => routeOf(s.path).section === 'small');
  useEffect(() => { if (!small) return; const was = document.title; document.title = 'Pilot – Eomara AI'; return () => { document.title = was; }; }, [small]);
  if (small) return ( // the window that the desktop app keeps on top
    <>
      {error && <Failure text={error} retry={() => void load()} />}
      {pilot && !pilot.on && <div className="card stack-sm"><p><b>Pilot is off.</b></p><div><button className="btn primary" type="button" onClick={() => switchPilot(true)}>Switch on</button></div></div>}
      {pilot?.on && <Talk pilot={pilot} here={here} save={save} small />}
    </>
  );
  return (
    <SubPage title="Pilot" note="Control this computer by voice or text. Say what to do, and it operates the apps, one step at a time."
      action={pilot?.on ? <button className="btn sm danger" type="button" onClick={() => void off()}>Switch off</button> : undefined}>
      {error && <Failure text={error} retry={() => void load()} />}
      {pilot && !pilot.on && <Begin here={here} start={(practice) => void save({ on: true, practice })} />}
      {pilot?.on && !pilot.ready && <div className="callout warn" role="status"><Icon name="shield" /><div className="stack-sm"><b>The system does not allow it yet</b><p className="small">{pilot.why}</p><p className="small">Opening apps and websites works without it.</p>
        <div className="row wrap">{here && <Permission what={pilot.needs ?? 'accessibility'} />}<button className="btn sm" type="button" onClick={() => void load()}>Check again</button><button className="btn sm" type="button" onClick={() => void save({ practice: true })}>Practise meanwhile</button></div></div></div>}
      {pilot?.on && <Talk pilot={pilot} here={here} save={save} />}
      {pilot && here && <ByVoice key={String(pilot.on)} open={!pilot.on} />}
      {pilot?.on && <PilotChoices pilot={pilot} />}
    </SubPage>
  );
}

/** What to say, and what happens then. The same words are in docs/KNOWLEDGE_AND_PILOT_GUIDE.md. */
const SAY = [
  ['“Open Notes”', 'Opens it at once. It asks when it has something to do in Notes for the first time'],
  ['“Open VS Code”', 'Opens it for you. Pilot never works in editors, terminals, password managers and settings'],
  ['“Open example.org in Chrome”', 'Opens the website at once. Without a browser it takes your usual one'],
  ['“Search Google for red kettles”', 'Opens the results in your browser'],
  ['“Yes” or “No”', 'Answers its question. Sending, deleting and paying need a press of the button'],
  ['“Type buy milk”', 'Writes where the cursor is'],
  ['“Press Save”, “Scroll down”', 'Done at once, without a model'],
  ['“Open Notes, write a shopping list and save it”', 'A model works it out step by step. Choose a larger one for this'],
  ['“What does this window say?”', 'A model reads the window and answers aloud'],
  ['“In blue, please”', 'Said while it works: it takes that up before the next step'],
  ['“Show me where Save is”', 'Says where it is and presses nothing. The desktop app draws a frame around it'],
  ['“Remember that I like short notes”', 'Keeps it for later requests. “What it remembers” below lists it'],
  ['“Stop”', 'Ends the task, when it listens. The Stop button always works, and on a Mac so does Esc twice'],
] as const;
function ByVoice({ open }: { open: boolean }) {
  const ready = useStore(app, (s) => !!s.models?.voice);
  const hostOs = useStore(app, (s) => s.models?.host_os);
  return (
    <details className="card by-voice" open={open}>
      <summary><b>How to control this computer by voice</b></summary>
      <ol className="faq-steps">
        <li>{ready ? 'Voice input is ready on this computer.' : hostOs === 'windows' ? <>Get voice input once, about 0.2 GB: install <code>whisper-cli.exe</code> (or set <code>EOMARA_WHISPER</code>) and put <code>ggml-small-q5_1.bin</code> in <code>models\whisper</code> of your <code>EOMARA_ENGINE</code> folder, then start Eomara AI again.</> : <>Get voice input once, about 0.2 GB: run <code>bash scripts/engines.sh voice</code> in the folder of Eomara AI, and start it again.</>}</li>
        <li>Press <b>Practise first</b> and try it on pretend apps. Then press <b>Use my real apps</b>. Opening apps and websites works at once. For pressing and writing in them, a Mac needs your permission under Privacy &amp; Security. From macOS 26 on these are two: Accessibility, and Screen &amp; System Audio Recording.</li>
        <li>Press the round microphone button, speak, and pause. It stops by itself when you are done. The browser asks for the microphone the first time.</li>
        <li>Switch on <b>Keep listening</b> to speak at any time, also while it works or talks. “Stop” ends the task. “Stop listening”, or five minutes without a word, ends the listening.</li>
      </ol>
      <table className="say"><thead><tr><th>You say</th><th>What happens</th></tr></thead><tbody>{SAY.map(([words, then]) => <tr key={words}><td>{words}</td><td>{then}</td></tr>)}</tbody></table>
    </details>
  );
}

function Begin({ here, start }: { here: boolean; start(practice: boolean): void }) {
  const elsewhere = useElsewhere();
  return (
    <div className="card stack">
      <p>Pilot reads the names of the buttons, fields and texts in a window, as a screen reader does. It takes no pictures of your screen, unless you switch that on. A model on your Mac chooses the next step, and the engine decides whether it is allowed.</p>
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

function Talk({ pilot, here, save, small }: { pilot: PilotState; here: boolean; small?: boolean; save(b: Partial<PilotState>): Promise<boolean> }) {
  const [runs, setRuns] = useState<AgentRun[]>([]);
  const [goal, setGoal] = useState('');
  const [hands, setHands] = useState(false);
  const [fresh, setFresh] = useState(false); // the next request starts from nothing
  const [busy, setBusy] = useState(false);
  const [model, setModel] = useState(() => readStored<string>('eai.pilot.model', ''));
  const models = useStore(app, (s) => s.models);
  const preset = useStore(app, (s) => s.pilotGoal);
  const elsewhere = useElsewhere();
  const { mic, speaking, open } = useStore(voice, (s) => s);
  const run = runs[0];
  const active = isActive(run);
  const now = useRef({ run, hands, fresh, model, models, spoken: false, gone: false });
  now.current.run = run; now.current.hands = hands; now.current.fresh = fresh; now.current.model = model; now.current.models = models;
  useEffect(() => { now.current.gone = false; return () => { now.current.gone = true; clearTimeout(more.current); endAttending(); cancelDictation(); stopSpeaking(); }; }, []);
  useEffect(() => { if (preset) { setGoal(preset); app.set({ pilotGoal: '' }); } }, [preset]);

  const put = (next: AgentRun) => setRuns((l) => [next, ...l.filter((r) => r.id !== next.id)]);
  const all = useCallback(() => api<{ runs: AgentRun[] }>('/api/agent/runs?agent=pilot').then((d) => setRuns(d.runs), () => undefined), []);
  useEffect(() => { void all(); }, [all]);
  useEffect(() => { // a request can come from another window or the command line too
    const id = active ? run!.id : '';
    let live = true;
    let timer = 0;
    const step = async () => {
      try {
        if (id) {
          const next = await api<AgentRun>('/api/agent/runs/' + id);
          if (live) put(next);
        } else if (!document.hidden) {
          await all();
        }
      } catch { /* ignore transient poll errors */ }
      if (live) timer = window.setTimeout(step, id ? 350 : 4000);
    };
    timer = window.setTimeout(step, id ? 350 : 4000);
    return () => { live = false; clearTimeout(timer); };
  }, [active, run?.id, all]);

  const start = async (text: string, by?: 'voice') => {
    const words = text.trim();
    if (!words) return;
    now.current.spoken = by === 'voice';
    setBusy(true);
    try {
      const { run: last, fresh: startFresh, model: picked, models: allModels } = now.current;
      const r = await api<AgentRun & { stopped?: boolean; said?: string }>('/api/pilot/tasks', 'POST', { goal: words, by, model: picked && allModels?.models.includes(picked) ? picked : undefined, parent: !startFresh && goesOn(last) ? last!.id : undefined });
      if (r.said) { toast(r.said); if (by) void say(r.said); void loadPilot(); } else if (!r.stopped) { put(r); setFresh(false); }
      setGoal((g) => (g === text ? '' : g)); // what was typed meanwhile stays
    } catch (err) { toast(messageOf(err)); if (by) void say(messageOf(err)); }
    setBusy(false);
  };
  /** More words for what it does now. When that has just ended, they begin the next request. */
  const add = async (text: string, by?: 'voice') => {
    const r = now.current.run;
    if (!isActive(r)) { await start(text, by); return; }
    if (by) now.current.spoken = true;
    try {
      const got = await api<{ said?: string }>(`/api/pilot/tasks/${r!.id}/words`, 'POST', { text: text.trim() });
      if (got.said) { toast(got.said); void loadPilot(); }
      setGoal((g) => (g === text ? '' : g)); // what was typed meanwhile stays
    } catch (err) {
      if (!(err instanceof ApiError) || err.code !== 'ended') { toast(messageOf(err)); return; }
      const over = await api<AgentRun>('/api/agent/runs/' + r!.id).catch(() => null);
      if (over) { put(over); now.current.run = over; }
      await start(text, by);
    }
  };
  const stop = async (all = true) => { if (all) { setHands(false); endAttending(); } cancelDictation(); stopSpeaking(); const r = now.current.run; if (isActive(r)) try { put(await api<AgentRun>(`/api/agent/runs/${r!.id}/cancel`, 'POST')); } catch (err) { toast(messageOf(err)); } };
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
    if (!r?.pending_approval || !isActive(r)) { void add(words, 'voice'); return; }
    if (what) void decide(what === 'yes', 'voice');
    else void say('Please say yes or no.').then((ok) => { if (ok) listen(); });
  };
  // With “Keep listening” it hears everything, so it has to tell its own voice, half sentences and answers apart.
  const waiting = useRef('');
  const more = useRef<ReturnType<typeof setTimeout>>(undefined);
  const flush = () => {
    if (isLoud()) { more.current = setTimeout(flush, 300); return; } // the sentence goes on
    const words = waiting.current;
    waiting.current = '';
    if (words && !now.current.gone) void add(words, 'voice');
  };
  const overhear = (words: string, clear: boolean, over: string) => {
    if (now.current.gone || echo(words, over)) return;
    stopSpeaking(); // somebody interrupts it
    clearTimeout(more.current);
    const before = waiting.current;
    waiting.current = joined(before, words);
    const all = waiting.current;
    const r = now.current.run;
    const what = answerOf(all);
    const done = () => { waiting.current = ''; };
    if (enough(all)) { done(); setHands(false); endAttending(); if (before) void add(before, 'voice'); return; } // what came before it was still a request
    if (what === 'stop' && (isActive(r) || clear)) { done(); if (isActive(r)) void stop(false); else { setHands(false); endAttending(); } return; }
    if (r?.pending_approval && isActive(r) && what) { done(); void decide(what === 'yes', 'voice'); return; }
    if (clear) flush(); else more.current = setTimeout(flush, 900);
  };
  const keepOn = (on: boolean) => {
    setHands(on);
    if (!on) { endAttending(); return; }
    now.current.spoken = true;
    void attend((...got) => heard.current(...got), (why) => { setHands(false); if (why) toast(why); });
  };
  const heard = useRef(overhear);
  heard.current = overhear;
  const listen = () => {
    if (now.current.gone || now.current.hands) return;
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
    cancelDictation();
    now.current.spoken = now.current.hands;
    void say(now.current.run!.final_answer || now.current.run!.halt_reason || 'Done.').then((ok) => { if (ok && now.current.hands) now.current.spoken = true; });
  }, [ended]);

  const p = run?.pending_approval;
  const face = mic === 'recording' ? 'Listening…' : mic === 'busy' ? 'Turning speech into text…' : mic === 'waiting' ? 'Allow the microphone if you are asked' : speaking.startsWith('say') ? 'Speaking…' : p ? 'Waiting for your answer' : run?.paused ? 'Waiting while you use the mouse or the keyboard' : active ? 'Working…' : open ? 'Listening…' : 'Press and say what to do';
  const chosen = model && models?.models.includes(model) ? model : '';
  return (
    <section className="card stack pilot" aria-label="Pilot">
      {pilot.practice && <div className="row wrap"><span className="chip warn">Practice computer: nothing real happens</span>{here && <button className="text-btn" type="button" onClick={() => useReal(async () => { await save({ practice: false }); })}>Use my real apps</button>}</div>}
      {here ? <>
        <div className="talk">
          <button className={'talk-btn ' + (open ? 'recording' : mic)} type="button" aria-label={open ? 'Stop listening' : mic === 'recording' ? 'I am done' : 'Talk to Pilot'} aria-pressed={open || mic === 'recording'} disabled={mic === 'waiting' || mic === 'busy'} onClick={() => { if (open) { keepOn(false); return; } stopSpeaking(); if (!active) now.current.spoken = true; if (mic === 'recording') void dictate(hear); else listen(); }}>
            {mic === 'busy' ? <span className="spinner" /> : <Icon name={mic === 'recording' && !open ? 'check' : 'mic'} />}</button>
          <span role="status">{face}</span>
          {(active || hands || mic === 'recording') && <button className="btn sm danger" type="button" onClick={() => void stop()}><Icon name="stop" size="sm" />Stop</button>}
        </div>
        <form className="row" onSubmit={(e: FormEvent) => { e.preventDefault(); void (active ? add(goal) : start(goal)); }}>
          <input className="input grow" aria-label="What to do" placeholder={active ? 'Say more, such as “in blue, please”' : `For example: ${pilot.practice ? 'Open Notes and write “Buy milk”' : 'Open VS Code'}`} maxLength={2000} value={goal} onChange={(e) => setGoal(e.target.value)} />
          <button className="btn primary" type="submit" disabled={busy || !goal.trim()}>{active ? 'Say it' : 'Do it'}</button>
        </form>
        {!run && !small && <div className="chips">{(pilot.practice ? PRACTICE : REAL).map((x) => <button key={x} className="chip" type="button" onClick={() => setGoal(x)}>{x}</button>)}</div>}
      </> : <div className="row wrap space-between"><p className="muted small">Requests are given at the computer itself{elsewhere && <>, at <a href={elsewhere + '/app/pilot'} target="_blank" rel="noopener noreferrer">{elsewhere.replace('http://', '')}/app/pilot</a></>}. Here you can answer its questions and stop it.</p>
        {active && <button className="btn sm danger" type="button" onClick={() => void stop()}><Icon name="stop" size="sm" />Stop</button>}</div>}

      {run && <div className="stack" aria-label="Request" role="group">
        <div className="row wrap space-between"><b>{run.goal}</b><span className={'pill ' + run.state}>{{ waiting: 'Waiting', thinking: 'Thinking', executing: 'Working', awaiting_approval: 'Needs you', done: 'Done', halted: 'Stopped' }[run.state]}</span></div>
        {p && <div className="callout warn" role="alert"><Icon name="shield" /><div className="stack-sm">
          <b>{p.says}?</b><p className="small">{p.reason}</p>
          {p.picture && here && <img className="pilot-picture" src={'/api/pilot/picture?step=' + p.step_id} alt="The window, with a cross at the place that would be pressed" />}
          {p.picture && !here && <p className="small">The picture of the place is shown only at the computer itself. Look there before you say yes.</p>}
          {p.risky && <p className="small muted">A spoken yes does not count for this step.</p>}
          <div className="row wrap"><button className="btn sm primary" type="button" disabled={busy} onClick={() => void decide(true)}>Yes, do it</button>
            {p.new_app && here && !p.risky && <button className="btn sm" type="button" disabled={busy} onClick={() => void save({ apps: [...pilot.apps, p.new_app!] }).then((ok) => { if (ok) void decide(true); })}>Yes, and always allow {p.new_app}</button>}
            <button className="btn sm danger" type="button" disabled={busy} onClick={() => void decide(false)}>No</button></div></div></div>}
        {run.state === 'done' && <p className="answer" role="status">{run.final_answer}</p>}
        {run.state === 'halted' && <p className="callout danger small" role="alert">{run.halt_reason}</p>}
        {!active && here && pilot.practice && /practice computer/i.test(run.final_answer || run.halt_reason || '') && <div><button className="btn sm" type="button" onClick={() => useReal(async () => { if (await save({ practice: false })) void start(run.goal); })}>Try it on my real apps</button></div>}
        {run.steps.length > 0 && <details className="steps-box" open={active && !small}><summary>Steps ({run.steps.length})</summary><ol className="step-list">{run.steps.map((s) => (
          <li key={s.id}><span className="step-says"><b>{s.seq}. {s.says}</b></span> <span className={'chip' + (['denied', 'rejected', 'expired'].includes(s.decision) ? ' danger' : '')}>{{ auto: 'allowed', approved: 'you agreed', denied: 'refused by a rule', rejected: 'you said no', expired: 'no answer', pending: 'waiting' }[s.decision] ?? s.decision}</span>
            {s.result && <p className="small muted step-out">{s.result}</p>}</li>))}</ol></details>}
        {!small && !active && here && goesOn(run) && (fresh ? <p className="small muted">The next request starts from nothing.</p>
          : <p className="small muted">The next request goes on from this one{run.tainted ? ', and stays careful because a window held text that reads like orders' : ''}. <button className="text-btn" type="button" onClick={() => setFresh(true)}>Start fresh</button></p>)}
      </div>}

      {here && <div className="group">
        <Switch label="Keep listening" hint="It hears you at any time, also while it works. “Stop” ends the task, “stop listening” ends this" on={hands} change={keepOn} />
        {!small && <label className="cell"><span className="cell-main"><b>Model</b><small>{providerOf(chosen) ? `What is in the window goes to ${providerOf(chosen)}` : 'Simple requests, such as “open Notes”, need none'}</small></span>
          <select className="access" aria-label="Model for Pilot" value={chosen} onChange={(e) => { setModel(e.target.value); keep('eai.pilot.model', e.target.value); }}><option value="">Automatic</option>
            {groupModels(models).filter((g) => pilot.cloud || !providerOf(g.models[0]!)).flatMap((g) => g.models).map((m) => <option key={m} value={m}>{labelOf(m)}</option>)}</select></label>}
        {!models?.voice && <button className="cell" type="button" onClick={() => navigate('/app/guide')}><Icon name="mic" /><span className="cell-main"><b>Set up voice input</b><small>Writing works without it. The guide says what it needs</small></span><Icon name="chevron-r" size="sm" /></button>}
      </div>}

      {!small && runs.length > 1 && <details><summary>Earlier requests</summary><ul className="plain">{runs.slice(1, 12).map((r) => <li key={r.id} className="small"><b>{r.goal}</b> <span className="muted">{r.final_answer || r.halt_reason}</span></li>)}</ul></details>}
    </section>
  );
}
