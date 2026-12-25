import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { api, messageOf } from '../api/client';
import type { AgentDef, PlannedTask } from '../api/types';
import { Icon } from '../shell/Icon';
import { app, ask, currentModel, navigate, toast } from '../state/app';
import { useStore } from '../state/store';
import { refreshWorkspace, workspace } from '../state/workspace';
import { effortName } from '../lib/effort';
import { GoalBox } from './Mention';
import { EffortField } from './ModelMenu';
import { Failure, SubPage } from './parts';

const DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
export const daysText = (days: string) => {
  const l = days.split(',').map(Number);
  if (l.length === 7) return 'Every day';
  if (days === '1,2,3,4,5') return 'Monday to Friday';
  return l.map((d) => DAYS[d - 1]).join(', ');
};
const EMPTY = { name: '', agent: 'code-reviewer', model: '', effort: '', folder_id: '', goal: '', days: [1, 2, 3, 4, 5], at: '09:00' };

/** Agent tasks that start by themselves. */
export function Planned() {
  const folders = useStore(workspace, (s) => s.info?.folders);
  const models = useStore(app, (s) => s.models);
  const usual = useStore(app, (s) => s.prefs.effort);
  const workEfforts = useStore(app, (s) => s.prefs.work_efforts);
  const perWork = useStore(app, (s) => s.prefs.work_models) as Record<string, string> | undefined;
  const [list, setList] = useState<PlannedTask[] | null>(null);
  const [agents, setAgents] = useState<AgentDef[]>([]);
  const [form, setForm] = useState(EMPTY);
  const [error, setError] = useState('');
  const load = useCallback(async () => {
    try { setList((await api<{ schedules: PlannedTask[] }>('/api/schedules')).schedules); setError(''); } catch (err) { setError(messageOf(err)); }
  }, []);
  useEffect(() => { void load(); void refreshWorkspace(); void api<{ agents: AgentDef[] }>('/api/agents').then((r) => setAgents(r.agents), () => undefined); }, [load]);
  const work = agents.find((a) => a.id === form.agent)?.work ?? '';
  const effectiveModel = form.model || (work ? perWork?.[work] : '') || currentModel();
  const folder = form.folder_id || folders?.[0]?.id || '';
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const set = (patch: Partial<typeof EMPTY>) => setForm({ ...form, ...patch });
  const act = async (what: () => Promise<unknown>, said?: string) => { try { await what(); if (said) toast(said); await load(); } catch (err) { toast(messageOf(err)); } };
  const save = (e: FormEvent) => { e.preventDefault(); void act(async () => { await api('/api/schedules', 'POST', { ...form, effort: form.effort || undefined, folder_id: folder, zone }); setForm(EMPTY); }, 'Planned'); };
  return (
    <SubPage title="Planned tasks" note="Agents that start at a time you choose, while the app runs. Changes still wait for you." back="/app/agents" backTo="Agents">
      {error && <Failure text={error} retry={() => void load()} />}
      {!!list?.length && <div className="group">{list.map((t) => (
        <div key={t.id} className="cell folder-cell"><span className="cell-main"><b>{t.name}</b><small>{daysText(t.days)} at {t.at} ({t.zone}), {t.agent} in {t.folder}{t.effort ? `, effort ${effortName(t.effort)}` : ''}</small>{t.last_error && <small className="error">{t.last_error}</small>}</span>
          <button className="btn sm" type="button" onClick={() => void act(async () => { await api(`/api/schedules/${t.id}/run`, 'POST', {}); navigate('/app/agents'); }, 'Started')}>Run now</button>
          <input className="toggle" type="checkbox" role="switch" aria-label={'Use ' + t.name} checked={t.enabled} onChange={(e) => void act(() => api('/api/schedules/' + t.id, 'PATCH', { enabled: e.target.checked }))} />
          <button className="icon-btn" type="button" aria-label={'Delete ' + t.name} onClick={() => ask({ title: 'Delete planned task?', text: `“${t.name}” no longer starts. Its earlier runs stay.`, ok: 'Delete', danger: true, run: async () => { await api('/api/schedules/' + t.id, 'DELETE'); await load(); } })}><Icon name="trash" size="sm" /></button></div>
      ))}</div>}
      {folders && !folders.length ? <p className="muted">Add a project folder first, on the Code review page.</p> : <form className="card stack" aria-label="New planned task" onSubmit={save}>
        <h2 className="card-title">New planned task</h2>
        <label className="field">Name<input className="input" required maxLength={100} placeholder="Morning review" value={form.name} onChange={(e) => set({ name: e.target.value })} /></label>
        <div className="agent-grid">
          <label className="field">Agent<select className="input" value={form.agent} onChange={(e) => set({ agent: e.target.value })}>{agents.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}</select></label>
          <label className="field">Folder<select className="input" value={folder} onChange={(e) => set({ folder_id: e.target.value })}>{folders?.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}</select></label>
          <label className="field">Model<select className="input" value={form.model} onChange={(e) => set({ model: e.target.value })}><option value="">Automatic</option>{models?.models.map((m) => <option key={m} value={m}>{m}</option>)}</select></label>
          <EffortField model={effectiveModel} value={form.effort} automatic={(work ? workEfforts[work] : '') || usual} change={(effort) => set({ effort })} />
          <label className="field">Time<input className="input" type="time" required value={form.at} onChange={(e) => set({ at: e.target.value })} /></label>
        </div>
        <fieldset className="chips days" aria-label="Days">{DAYS.map((d, i) => <label key={d} className="chip"><input type="checkbox" checked={form.days.includes(i + 1)} onChange={(e) => set({ days: e.target.checked ? [...form.days, i + 1] : form.days.filter((x) => x !== i + 1) })} /> {d}</label>)}</fieldset>
        <GoalBox label="Goal" value={form.goal} change={(goal) => set({ goal })} folder={folder} placeholder="Look at the commits since yesterday and list what could break" />
        <div><button className="btn sm primary" type="submit" disabled={!folder || !form.days.length}>Plan it</button></div>
      </form>}
    </SubPage>
  );
}
