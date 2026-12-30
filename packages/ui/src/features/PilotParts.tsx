import { useEffect, useState, type FormEvent, type MouseEvent } from 'react';
import { api, messageOf } from '../api/client';
import type { PilotState } from '../api/types';
import { atThisComputer, looksAgain } from '../lib/pilot';
import { Icon } from '../shell/Icon';
import { app, navigate, routeOf, toast } from '../state/app';
import { glancePilot, loadPilot, pilotStore, savePilot, stopPilot, switchPilot, useReal } from '../state/pilot';
import { useStore } from '../state/store';
import { voice } from '../state/voice';
import { Failure, OnlyHere, Pick, Switch, useElsewhere } from './parts';

const useOwner = () => useStore(app, (s) => !!s.user?.is_admin);
const onItsPage = (path: string) => routeOf(path).page === 'pilot';

/** In the sidebar: the way to Pilot, and its switch. */
export function PilotRow() {
  const owner = useOwner();
  const on = useStore(pilotStore, (s) => s.pilot?.on);
  const current = useStore(app, (s) => onItsPage(s.path));
  if (!owner) return null;
  const go = (e: MouseEvent) => { if (e.metaKey || e.ctrlKey || e.shiftKey || e.button) return; e.preventDefault(); navigate('/app/pilot'); };
  return (
    <div className="pilot-row">
      <a href="/app/pilot" onClick={go} aria-current={current ? 'page' : undefined}><Icon name="mic" /><span>Pilot</span></a>
      <input className="toggle small" type="checkbox" role="switch" aria-label="Pilot on or off" checked={!!on} disabled={on === undefined} onChange={(e) => switchPilot(e.target.checked)} />
    </div>
  );
}

/** On every page while Pilot does something, so that it can be stopped from everywhere. Its own page has a button for that. */
export function PilotBar() {
  const owner = useOwner();
  const path = useStore(app, (s) => s.path);
  const task = useStore(pilotStore, (s) => s.task);
  useEffect(() => {
    if (!owner) return;
    void glancePilot();
    let n = 0;
    const t = setInterval(() => { // seldom while it is off
      const { open, mic } = voice.get();
      if (looksAgain({ hidden: document.hidden, on: !!pilotStore.get().pilot?.on, hears: open || mic !== 'idle', round: ++n })) void glancePilot();
    }, 3000);
    return () => clearInterval(t);
  }, [owner, path]);
  if (!owner || !task || onItsPage(path)) return null;
  const asks = task.state === 'awaiting_approval';
  return (
    <div className="banner pilot-bar" role="status"><Icon name="mic" size="sm" /><span className="what">{asks ? 'Pilot needs your answer: ' : task.paused ? 'Pilot waits while you use the mouse or the keyboard: ' : 'Pilot is working: '}{task.goal}</span>
      <button className="btn sm" type="button" onClick={() => navigate('/app/pilot/live')}>{asks ? 'Answer' : 'Show'}</button>
      <button className="btn sm danger" type="button" onClick={() => void stopPilot()}><Icon name="stop" size="sm" />Stop Pilot</button></div>
  );
}

/** Opens the page of the system settings where a Mac gives a permission. The person switches it on there. */
export function Permission({ what }: { what: 'accessibility' | 'pictures' }) {
  if (!/Mac/.test(navigator.platform)) return null;
  return <button className="btn sm primary" type="button" onClick={() => void api('/api/host/permission', 'POST', { what }).catch((err) => toast(messageOf(err)))}>Open the settings of the Mac</button>;
}

/** What Pilot may do. It stands on the page of Pilot and in the settings. */
export function PilotChoices({ pilot }: { pilot: PilotState }) {
  const [name, setName] = useState('');
  if (!atThisComputer()) return null;
  const add = (e: FormEvent) => { e.preventDefault(); if (name.trim()) void savePilot({ apps: [...pilot.apps, name.trim()] }).then((ok) => { if (ok) setName(''); }); };
  const practise = (practice: boolean) => { if (practice || !pilot.on) void savePilot({ practice }); else useReal(async () => { await savePilot({ practice }); }); };
  return (
    <section aria-label="What Pilot may do"><h2>What it may do</h2>
      <div className="group">
        <Pick label="Opening apps and websites" hint="Those that you name yourself, such as “open VS Code”" value={pilot.opening} options={[['free', 'Without asking'], ['ask', 'Ask first']]} change={(opening) => void savePilot({ opening: opening as PilotState['opening'] })} />
        <Pick label="Steps inside apps" hint="Pressing and writing. Sending, deleting and buying ask always" value={pilot.mode} options={[['ask', 'Ask each step'], ['auto', 'Ask for risky steps']]} change={(mode) => void savePilot({ mode: mode as PilotState['mode'] })} />
        <Switch label="Wait while I use the computer" hint="Before a step, it waits until you have let go of the mouse and the keyboard. On a Mac, Esc twice stops it" on={pilot.pause} change={(pause) => void savePilot({ pause })} />
        <Pick label="Pace" hint="Slow leaves time to follow, and to stop it" value={pilot.pace} options={[['slow', 'Slow'], ['normal', 'Normal'], ['fast', 'Fast']]} change={(pace) => void savePilot({ pace: pace as PilotState['pace'] })} />
        <Switch label="Show on the screen what it uses" hint="The desktop app draws a live action banner and highlight frame on screen" on={pilot.show} change={(show) => void savePilot({ show })} />
        <Switch label="Full Control mode" hint="Unlock terminals, code editors (VS Code, Cursor, Xcode), System Settings, and expanded shortcuts. Eomara AI, password managers, password fields, and click-to-approve on risky steps stay protected" on={pilot.full_control} change={(full_control) => void savePilot({ full_control })} />
        <Switch label="Practice computer" hint="Pretend apps to try it on. Off: the apps of this computer" on={pilot.practice} change={practise} />
        <Switch label="Cloud models may see the window" hint="Off: only models on this Mac. On: the text of the window goes to the provider of the model that you choose" on={pilot.cloud} change={(cloud) => void savePilot({ cloud })} />
        <Pick label="Pictures of windows" hint="Only for apps that say nothing about their buttons. The model must be able to read pictures, and each press that it guesses asks you" value={pilot.pictures} options={[['off', 'Never'], ['local', 'For models on this computer'], ['cloud', 'Also for cloud models']]} change={(pictures) => void savePilot({ pictures: pictures as PilotState['pictures'] })} />
      </div>
      {pilot.pictures !== 'off' && !pilot.practice && <div className="row wrap"><p className="muted small">A Mac asks for a permission of its own for this: Screen &amp; System Audio Recording.</p><Permission what="pictures" /></div>}
      <Wishes pilot={pilot} />
      <h2>Apps it may use without asking first</h2>
      <div className="card stack-sm">
        {pilot.apps.length ? <div className="chips">{pilot.apps.map((a) => <span key={a} className="chip app-chip">{a}<button type="button" aria-label={'Ask again for ' + a} onClick={() => void savePilot({ apps: pilot.apps.filter((x) => x !== a) })}><Icon name="x" size="xs" /></button></span>)}</div> : <p className="small muted">None yet. It asks when it has something to do in one.</p>}
        <form className="row" onSubmit={add}><input className="input grow" aria-label="Name of an app" placeholder="Name of an app" maxLength={80} value={name} onChange={(e) => setName(e.target.value)} /><button className="btn" type="submit" disabled={!name.trim()}>Add</button></form>
        <p className="small muted">{pilot.full_control ? 'Risky steps in these apps still ask. In terminals, editors and settings, every step that changes something asks. Eomara AI and password managers can never be added.' : 'Risky steps in these apps still ask. Enable Full Control above to add terminals, editors, or settings. Password managers can never be added.'}</p>
      </div>
    </section>
  );
}

/** How the person likes things done, and what Pilot should remember. It cannot loosen a rule. */
function Wishes({ pilot }: { pilot: PilotState }) {
  const [text, setText] = useState(pilot.instructions);
  const [note, setNote] = useState('');
  useEffect(() => setText(pilot.instructions), [pilot.instructions]);
  const add = (e: FormEvent) => { e.preventDefault(); if (note.trim()) void savePilot({ memory: [...pilot.memory, note.trim()] }).then((ok) => { if (ok) setNote(''); }); };
  return (
    <>
      <h2>How you like it</h2>
      <form className="card stack-sm" onSubmit={(e) => { e.preventDefault(); void savePilot({ instructions: text }).then((ok) => { if (ok) toast('Saved'); }); }}>
        <label className="stack-sm"><span>Instructions for every request</span><textarea className="input" rows={3} maxLength={2000} placeholder="For example: Write in British English. Keep notes short." value={text} onChange={(e) => setText(e.target.value)} /></label>
        <div className="row wrap space-between"><p className="small muted">They cannot switch off a question or a rule.</p><button className="btn sm" type="submit" disabled={text.trim() === pilot.instructions}>Save</button></div>
      </form>
      <h2>What it remembers</h2>
      <div className="card stack-sm">
        {pilot.memory.length ? <ul className="plain stack-sm" aria-label="Notes of Pilot">{pilot.memory.map((n, i) => <li key={n} className="row space-between"><span className="grow">{n}</span><button className="icon-btn" type="button" aria-label={'Forget: ' + n} onClick={() => void savePilot({ memory: pilot.memory.filter((_, j) => j !== i) })}><Icon name="x" size="xs" /></button></li>)}</ul> : <p className="small muted">Nothing yet. Say “remember that I like short notes”, or write it here.</p>}
        <form className="row" onSubmit={add}><input className="input grow" aria-label="Something to remember" placeholder="Something to remember" maxLength={200} value={note} onChange={(e) => setNote(e.target.value)} /><button className="btn" type="submit" disabled={!note.trim()}>Add</button></form>
        {pilot.memory.length > 1 && <div><button className="text-btn" type="button" onClick={() => void savePilot({ memory: [] })}>Forget everything</button></div>}
      </div>
    </>
  );
}

/** Settings, Voice & Pilot. */
export function PilotSettings() {
  const pilot = useStore(pilotStore, (s) => s.pilot);
  const error = useStore(pilotStore, (s) => s.error);
  const elsewhere = useElsewhere();
  const here = atThisComputer();
  useEffect(() => { void loadPilot(); }, []);
  if (!pilot) return error ? <Failure text={error} retry={() => void loadPilot()} /> : <p className="muted" aria-busy="true">Loading…</p>;
  return (
    <>
      <div className="group">
        <Switch label="Pilot" hint="Control this computer by voice or text" on={pilot.on} disabled={!here && !pilot.on} change={switchPilot} />
        <button className="cell" type="button" onClick={() => navigate('/app/pilot')}><Icon name="mic" /><span className="cell-main"><b>Open Pilot</b><small>Say what to do, and see how to use it by voice</small></span><Icon name="chevron-r" size="sm" /></button>
      </div>
      {!here && (elsewhere ? <OnlyHere what="Pilot can be switched off from here. It can be switched on and set only at the computer itself, because it uses the apps there." path="/app/settings/pilot" /> : <p className="muted small">It can be switched on and set only at the computer where Eomara AI runs.</p>)}
      <PilotChoices pilot={pilot} />
    </>
  );
}
