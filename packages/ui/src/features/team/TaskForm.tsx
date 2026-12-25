import { useEffect, useState, type FormEvent } from 'react';
import { api, messageOf } from '../../api/client';
import type { AgentDef } from '../../api/types';
import { Modal } from '../../shell/Dialogs';
import { app, groupModels, labelOf } from '../../state/app';
import { useStore } from '../../state/store';
import type { Card, Team } from '../../state/team';
import { EffortField } from '../ModelMenu';

export interface Draft { title: string; detail: string; role: string; needs: number[]; points: string[]; paths: string[]; model: string; effort: string }
/** Usual tasks, ready to use, so that nobody has to know the roles. */
export const USUAL_TASKS: { name: string; role: string; title: string; detail: string }[] = [
  { name: 'Write tests', role: 'test-writer', title: 'Write tests', detail: 'Write or extend the tests for what the other tasks changed. Test what a user of the code relies on, also with empty and wrong values. Do not change the code itself.' },
  { name: 'Describe it', role: 'doc-writer', title: 'Describe it in the documentation', detail: 'Describe what the other tasks changed, where a user of the project looks first. Check each statement and each example against the code.' },
  { name: 'Look at the security', role: 'security-auditor', title: 'Look at the security', detail: 'Look at what the other tasks changed. Name missing access checks, secrets and input that is trusted, each with file and line and the smallest repair.' },
  { name: 'Clean up the code', role: 'refactorer', title: 'Clean up the code', detail: 'Make what the other tasks changed simpler, without changing what it does. Run the tests before and after.' },
];
let roles: AgentDef[] | null = null;
export function useRoles(): AgentDef[] {
  const [l, setL] = useState(roles ?? []);
  useEffect(() => { if (!roles) void api<{ agents: AgentDef[] }>('/api/agents').then((r) => { roles = r.agents; setL(r.agents); }, () => undefined); }, []);
  return l;
}

/** One task: what it is, when it is done, and closed below that who does it. */
export function TaskForm({ team, card, start, save, close }: { team: Team; card?: Card; start?: Partial<Draft>; save(d: Record<string, unknown>): Promise<void>; close(): void }) {
  const all = useRoles();
  const models = useStore(app, (s) => s.models);
  const [d, setD] = useState<Draft>({
    title: card?.title ?? '', detail: card?.detail ?? '', role: card?.role ?? 'engineer', needs: card?.needs ?? [], points: card?.points ?? [], paths: card?.paths ?? [], model: card?.own_model ?? '', effort: card?.effort ?? '', ...start,
  });
  const [points, setPoints] = useState(d.points.join('\n'));
  const [paths, setPaths] = useState(d.paths.join('\n'));
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const others = team.cards.filter((c) => c.n !== card?.n && !['dropped', 'done'].includes(c.state));
  const lines = (s: string) => s.split('\n').map((x) => x.trim()).filter(Boolean);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy || !d.title.trim()) return;
    setBusy(true);
    try { await save({ title: d.title.trim(), detail: d.detail.trim(), role: d.role, needs: d.needs, points: lines(points), paths: lines(paths), model: d.model || null, effort: d.effort || null }); close(); }
    catch (err) { setError(messageOf(err)); setBusy(false); }
  };
  const title = card ? `Task ${card.n}` : 'A new task';
  return (
    <Modal title={title} onClose={close} className="wide-dialog">
      <form className="dlg" onSubmit={submit}>
        <h2>{title}</h2>
        <label className="field"><span>What should be done?</span><input className="input" value={d.title} maxLength={200} onChange={(e) => setD({ ...d, title: e.target.value })} required autoFocus /></label>
        <label className="field"><span>More about it</span><textarea className="input area" rows={5} maxLength={8000} value={d.detail} onChange={(e) => setD({ ...d, detail: e.target.value })} /></label>
        <label className="field"><span>It is done when, one on each line</span><textarea className="input area" rows={3} value={points} placeholder="A wrong password shows an error" onChange={(e) => setPoints(e.target.value)} /></label>
        {others.length > 0 && <fieldset className="field plain"><legend>It begins after</legend><div className="pass-list">{others.map((c) => <label key={c.id} className="small"><input type="checkbox" checked={d.needs.includes(c.n)} onChange={(e) => setD({ ...d, needs: e.target.checked ? [...d.needs, c.n] : d.needs.filter((n) => n !== c.n) })} /> <span>{c.n} {c.title}</span></label>)}</div></fieldset>}
        <details className="options"><summary>Who does it, and where</summary><div className="stack">
          <label className="field"><span>Role</span><select className="input" value={d.role} onChange={(e) => setD({ ...d, role: e.target.value })}>{!all.some((a) => a.id === d.role) && <option value={d.role}>{d.role}</option>}{all.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}</select></label>
          <label className="field"><span>Model</span><select className="input" value={d.model} onChange={(e) => setD({ ...d, model: e.target.value })}><option value="">As the team</option>
            {groupModels(models).map((g) => <optgroup key={g.provider} label={g.provider}>{g.models.map((m) => <option key={m} value={m}>{labelOf(m)}</option>)}</optgroup>)}</select></label>
          <EffortField model={d.model || team.options.model || team.options.usual} value={d.effort} change={(effort) => setD({ ...d, effort })} />
          <label className="field"><span>Its files and folders, one on each line</span><textarea className="input area mono-input" rows={2} value={paths} placeholder="src/login" onChange={(e) => setPaths(e.target.value)} /></label>
        </div></details>
        {error && <p className="error" role="alert">{error}</p>}
        <div className="dlg-foot"><button className="btn" type="button" onClick={close}>Cancel</button><button className="btn primary" type="submit" disabled={busy || !d.title.trim()}>{card ? 'Save' : 'Add the task'}</button></div>
      </form>
    </Modal>
  );
}
