import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { api, messageOf } from '../api/client';
import type { LocalModels as Info } from '../api/types';
import { Icon } from '../shell/Icon';
import { app, ask, refreshModels, setPrefs, toast } from '../state/app';
import { useStore } from '../state/store';
import { LEVELS } from '../lib/effort';
import { Failure } from './parts';

export const WORK: Record<string, [string, string]> = {
  coding: ['Coding', 'Engineer, tests, refactoring'], review: ['Code review', 'Reviews and security'],
  thinking: ['Thinking', 'Debugging and questions'], design: ['Architecture', 'Designs and decisions'],
};
const gb = (bytes: number) => (bytes / 1e9).toFixed(1) + ' GB';

/** The models on this computer: get, remove, and choose one for each kind of work. */
export function LocalModels() {
  const models = useStore(app, (s) => s.models);
  const chosen = useStore(app, (s) => s.prefs.work_models) as Record<string, string> | undefined;
  const efforts = useStore(app, (s) => s.prefs.work_efforts);
  const [info, setInfo] = useState<Info | null>(null);
  const [error, setError] = useState('');
  const [name, setName] = useState('');
  const load = useCallback(async () => { try { setInfo(await api<Info>('/api/models/local')); setError(''); } catch (err) { setError(messageOf(err)); } }, []);
  const running = info?.pulls.some((p) => !p.ended) ?? false;
  useEffect(() => { void load(); }, [load]);
  useEffect(() => {
    if (!running) { void refreshModels(); return; }
    const t = setInterval(() => void load(), 1000);
    return () => clearInterval(t);
  }, [running, load]);
  const pull = async (model: string) => { try { await api('/api/models/pulls', 'POST', { model }); setName(''); await load(); } catch (err) { toast(messageOf(err)); } };
  const submit = (e: FormEvent) => { e.preventDefault(); if (name.trim()) void pull(name.trim()); };
  const remove = (model: string) => ask({ title: 'Remove model?', text: `${model} is deleted from this computer. You can download it again.`, ok: 'Remove', danger: true,
    run: async () => { await api('/api/models/local/' + model, 'DELETE'); await load(); await refreshModels(); toast('Removed'); } });
  const [pending, setPending] = useState<string[]>([]);
  const [freeing, setFreeing] = useState(false);
  const turn = async (model: string, on: boolean) => {
    setPending((p) => (p.includes(model) ? p : [...p, model]));
    try { await api('/api/models/switch', 'PUT', { model, on }); await load(); await refreshModels(); }
    catch (err) { toast(messageOf(err)); }
    finally { setPending((p) => p.filter((x) => x !== model)); }
  };
  const free = async () => {
    if (freeing) return;
    setFreeing(true);
    try { await api('/api/models/free', 'POST', {}); await load(); toast('The memory is free again'); }
    catch (err) { toast(messageOf(err)); }
    finally { setFreeing(false); }
  };
  const toggle = (m: Info['installed'][number]) => {
    if (m.on || m.fits) { void turn(m.name, !m.on); return; }
    ask({ title: `Switch on ${m.name}?`, ok: 'Switch on', run: () => turn(m.name, true),
      text: `It has ${gb(m.size)}, and this computer has ${info?.memory_gb} GB of memory. It may answer very slowly, and everything else can become slow while it works. You can switch it off again at any time.` });
  };
  const busy = info?.installed.filter((m) => m.loaded) ?? [];
  if (error) return <Failure text={error} retry={() => void load()} />;
  if (!info) return null;
  return <>
    <div className="group">
      {info.installed.map((m) => <div key={m.name} className="cell"><span className="cell-main"><b>{m.name}</b><small>{gb(m.size)}{m.name === models?.default ? ', the default' : ''}{m.loaded ? ', in memory now' : ''}.{m.about && ` ${m.about}`}{!m.fits && ' Larger than what this computer can hold well.'}</small></span>
        {info.can_manage && <input className="toggle" type="checkbox" role="switch" aria-label={'Use ' + m.name} checked={m.on} disabled={pending.includes(m.name)} onChange={() => toggle(m)} />}
        {info.can_manage && <button className="icon-btn" type="button" aria-label={'Remove ' + m.name} disabled={pending.includes(m.name)} onClick={() => remove(m.name)}><Icon name="trash" size="sm" /></button>}</div>)}
      {!info.installed.length && <div className="cell muted">{info.up ? 'No model yet. Get one below.' : 'Ollama does not run. Get it from ollama.com, start it, and refresh.'}</div>}
    </div>
    {info.can_manage && <div className="row wrap"><p className="muted small grow">A model that is off stays on the disk, and nothing uses it. {busy.length ? `${busy.map((m) => m.name).join(', ')} ${busy.length > 1 ? 'take' : 'takes'} memory now, until some minutes after the last answer.` : 'No model takes memory now.'}</p>
      {busy.length > 0 && <button className="btn sm" type="button" disabled={freeing} onClick={() => void free()}>{freeing ? 'Freeing…' : 'Free memory'}</button>}</div>}
    {info.pulls.map((p) => <div key={p.name} className="card stack-sm" role="group" aria-label={'Download of ' + p.name}>
      <div className="row space-between"><b>{p.name}</b>{p.ended ? <span className={'pill ' + (p.error ? 'halted' : 'done')}>{p.error ? 'Not downloaded' : 'Ready'}</span> : <button className="btn sm danger" type="button" onClick={() => void api('/api/models/pulls/stop', 'POST', { model: p.name }).then(load, (err) => toast(messageOf(err)))}>Stop</button>}</div>
      {!p.ended && <progress max={p.total || undefined} value={p.total ? p.done : undefined} aria-label="Progress" />}
      <p className="muted small">{p.error ?? (p.ended ? '' : p.total ? `${gb(p.done)} of ${gb(p.total)}` : p.status)}</p></div>)}
    {info.can_manage && <>
      <h3>Get a model</h3>
      <p className="muted small">{info.memory_gb ? `This computer has ${info.memory_gb} GB of memory. ` : ''}Downloads come from Ollama. Each model has a licence of its own, which you accept by using it.</p>
      <div className="group">{info.suggested.filter((k) => !k.installed).map((k) => <div key={k.name} className="cell"><span className="cell-main"><b>{k.name}</b><small>{k.about} {k.gb} GB, for {k.good_for.join(', ')}.{!k.fits && ` Needs about ${k.needs_gb} GB of memory.`}</small></span>
        <button className={'btn sm' + (k.fits ? ' primary' : '')} type="button" aria-label={'Download ' + k.name} disabled={!info.up || info.pulls.some((p) => p.name === k.name && !p.ended)} onClick={() => void pull(k.name)}>Download</button></div>)}</div>
      <form className="row" onSubmit={submit}><input className="input grow" aria-label="Another model" placeholder="Another name from ollama.com/library" autoCapitalize="none" spellCheck={false} value={name} onChange={(e) => setName(e.target.value)} /><button className="btn sm" type="submit" disabled={!name.trim() || !info.up}>Download</button></form>
    </>}
    <h3>A model for each kind of work</h3>
    <p className="muted small">Used when a task or review is set to Automatic. A cloud model can be chosen here once its key is saved.</p>
    <div className="group">{info.work.map((w) => {
      const sel = chosen?.[w] ?? '';
      const off = !!sel && !models?.models.includes(sel);
      return <div key={w} className="cell folder-cell"><span className="cell-main"><b>{WORK[w]?.[0] ?? w}</b><small>{WORK[w]?.[1]}</small></span>
        <select className="access" aria-label={'Model for ' + w} value={sel} onChange={(e) => setPrefs({ work_models: { ...chosen, [w]: e.target.value } })}><option value="">Default</option>{off && <option value={sel} disabled>{sel} (off)</option>}{models?.models.map((m) => <option key={m} value={m}>{m}</option>)}</select>
        <select className="access" aria-label={'Effort for ' + w} value={efforts[w] ?? ''} onChange={(e) => setPrefs({ work_efforts: { ...efforts, [w]: e.target.value } })}><option value="">Default effort</option>{LEVELS.map(([id, name]) => <option key={id} value={id}>{name}</option>)}</select></div>;
    })}</div>
  </>;
}
