import { useEffect, useState } from 'react';
import { api, messageOf } from '../api/client';
import type { Desktop, UpdateState } from '../api/types';
import { announces, doing } from '../lib/updates';
import { readStored, shortDate, store as keep } from '../lib/util';
import { app, navigate, routeOf, toast } from '../state/app';
import { createStore, useStore } from '../state/store';
import { Failure, OnlyHere, Switch, useElsewhere } from './parts';

const updates = createStore<{ now: UpdateState | null; later: string }>({ now: null, later: readStored<string>('eai.update.later', '') });

const glance = () => api<UpdateState>('/api/updates').then((now) => updates.set({ now }), () => undefined);
async function act(what: 'check' | 'install') {
  try { updates.set({ now: await api<UpdateState>('/api/updates/' + what, 'POST', {}) }); return true; } catch (err) { toast(messageOf(err)); void glance(); return false; }
}
function useUpdates(on: boolean) {
  const moving = useStore(updates, (s) => !!s.now && s.now.step !== 'idle');
  useEffect(() => {
    if (!on) return;
    void glance();
    const t = setInterval(() => { if (moving || !document.hidden) void glance(); }, moving ? 1000 : 60_000);
    return () => clearInterval(t);
  }, [on, moving]);
}

function Install({ u }: { u: UpdateState }) {
  if (u.step !== 'idle') return null;
  if (u.install === 'yes') return <button className="btn sm primary" type="button" onClick={() => void act('install')}>Install and restart</button>;
  return u.page ? <a className="btn sm primary" href={u.page} target="_blank" rel="noopener noreferrer">Download</a> : null;
}

/** Says on every page that there is a newer version, to the owner and at the computer itself. */
export function NewVersion() {
  const owner = useStore(app, (s) => !!s.user?.is_admin && !s.user.local_url);
  const path = useStore(app, (s) => s.path);
  const { now, later } = useStore(updates, (s) => s);
  useUpdates(owner);
  if (!owner || !announces(now, later) || routeOf(path).section === 'updates') return null;
  const wait = () => { keep('eai.update.later', now!.latest); updates.set({ later: now!.latest ?? '' }); };
  return (
    <div className="banner" role="status"><span>{doing(now!) || (now!.error ? `The update was not installed: ${now!.error}` : `Eomara AI ${now!.latest} is available.`)}</span>
      <Install u={now!} />
      {now!.step === 'idle' && <><button className="btn sm" type="button" onClick={() => navigate('/app/settings/updates')}>Details</button>{!now!.error && <button className="btn sm" type="button" onClick={wait}>Later</button>}</>}</div>
  );
}

export function UpdateSettings() {
  return useElsewhere() ? <OnlyHere what="Updates can be installed only at the computer itself." path="/app/settings/updates" /> : <Here />;
}
function Here() {
  const u = useStore(updates, (s) => s.now);
  const [busy, setBusy] = useState(false);
  useUpdates(true);
  if (!u) return <p className="muted" aria-busy="true">Loading…</p>;
  const check = async () => { setBusy(true); if (await act('check')) toast(updates.get().now?.newer ? 'There is a newer version' : 'This is the newest version'); setBusy(false); };
  const auto = async (on: boolean) => { try { await api<{ desktop: Desktop }>('/api/host/desktop', 'PUT', { updates: on }); await glance(); } catch (err) { toast('Could not save: ' + messageOf(err)); } };
  return <>
    {u.error && <Failure text={u.error} />}
    <section aria-label="Version"><div className="group">
      <div className="cell"><span className="cell-main"><b>{u.newer ? `Version ${u.latest} is available` : `Version ${u.current}`}</b>
        <small role="status">{doing(u) || (u.newer ? `You have ${u.current}${u.size ? `. The download has ${Math.ceil(u.size / 1e6)} MB` : ''}` : u.checked_at ? `This is the newest version. Looked ${shortDate(u.checked_at)}` : 'Nobody has looked for a newer one yet')}</small></span>
        {u.newer ? <Install u={u} /> : <button className="btn sm" type="button" disabled={busy || !u.possible} onClick={() => void check()}>{busy ? 'Looking…' : 'Look now'}</button>}</div>
      {u.newer && u.page && <a className="cell" href={u.page} target="_blank" rel="noopener noreferrer"><span className="cell-main"><b>What is new</b><small>The page of this version on GitHub</small></span></a>}
      <Switch label="Look for updates by itself" hint="Asks GitHub for the newest version every six hours, and tells it nothing about you. Nothing is installed before you press the button" on={u.auto} disabled={!u.possible} change={(on) => void auto(on)} />
    </div></section>
    {u.newer && u.install === 'fixed' && <p className="muted">The app cannot replace itself where it is. Move Eomara AI to the Applications folder and start it from there, or download the new version.</p>}
    {u.newer && u.install === 'no' && <p className="muted">This engine was not started by the desktop app, or there is no installer for this computer. From source, run <code>git pull</code> and <code>./start.sh</code>.</p>}
    <p className="muted small">The download is compared with the checksum that GitHub publishes for it. Your chats and settings stay. On a Mac, Pilot needs its permission again after an update: under Privacy &amp; Security → Accessibility, take Eomara AI out of the list and add it again.</p>
  </>;
}
