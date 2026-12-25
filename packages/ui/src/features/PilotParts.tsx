import { useEffect, useState, type FormEvent, type MouseEvent } from 'react';
import type { PilotState } from '../api/types';
import { atThisComputer } from '../lib/pilot';
import { Icon } from '../shell/Icon';
import { app, navigate, routeOf } from '../state/app';
import { glancePilot, loadPilot, pilotStore, savePilot, stopPilot, switchPilot, useReal } from '../state/pilot';
import { useStore } from '../state/store';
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
      if (!document.hidden && (pilotStore.get().pilot?.on || ++n % 5 === 0)) void glancePilot();
    }, 3000);
    return () => clearInterval(t);
  }, [owner, path]);
  if (!owner || !task || onItsPage(path)) return null;
  const asks = task.state === 'awaiting_approval';
  return (
    <div className="banner pilot-bar" role="status"><Icon name="mic" size="sm" /><span className="what">{asks ? 'Pilot needs your answer: ' : 'Pilot is working: '}{task.goal}</span>
      <button className="btn sm" type="button" onClick={() => navigate('/app/pilot')}>{asks ? 'Answer' : 'Show'}</button>
      <button className="btn sm danger" type="button" onClick={() => void stopPilot()}><Icon name="stop" size="sm" />Stop Pilot</button></div>
  );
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
        <Switch label="Practice computer" hint="Pretend apps to try it on. Off: the apps of this computer" on={pilot.practice} change={practise} />
        <Switch label="Cloud models may see the window" hint="Off: only models on this Mac. On: the text of the window goes to the provider of the model that you choose" on={pilot.cloud} change={(cloud) => void savePilot({ cloud })} />
      </div>
      <h2>Apps it may use without asking first</h2>
      <div className="card stack-sm">
        {pilot.apps.length ? <div className="chips">{pilot.apps.map((a) => <span key={a} className="chip app-chip">{a}<button type="button" aria-label={'Ask again for ' + a} onClick={() => void savePilot({ apps: pilot.apps.filter((x) => x !== a) })}><Icon name="x" size="xs" /></button></span>)}</div> : <p className="small muted">None yet. It asks when it has something to do in one.</p>}
        <form className="row" onSubmit={add}><input className="input grow" aria-label="Name of an app" placeholder="Name of an app" maxLength={80} value={name} onChange={(e) => setName(e.target.value)} /><button className="btn" type="submit" disabled={!name.trim()}>Add</button></form>
        <p className="small muted">Risky steps in these apps still ask. Terminals, editors, password managers and settings cannot be added.</p>
      </div>
    </section>
  );
}

/** Settings, Pilot. */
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
