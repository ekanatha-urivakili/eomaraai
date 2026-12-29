import { useCallback, useEffect, useRef, useState, type Dispatch, type FormEvent, type SetStateAction } from 'react';
import { api, messageOf } from '../api/client';
import type { PlanDetail, PlanNode, PlanSummary, PlanTrigger } from '../api/types';
import { shortDate } from '../lib/util';
import { Icon } from '../shell/Icon';
import { app, ask, navigate, toast } from '../state/app';
import { useStore } from '../state/store';
import { Failure, SubPage } from './parts';

interface StepDraft {
  n: number;
  kind: 'passages' | 'agent' | 'review';
  role: string;
  title: string;
  detail: string;
  needs: string;
  model?: string;
  effort?: string;
}

const MODES = [
  ['ask', 'Ask before every change'],
  ['edits', 'Allow file edits, ask before commands'],
  ['plan', 'Plan only (read-only)'],
  ['auto', 'Auto (still asks when untrusted data is present)'],
] as const;

const ROLES = [
  ['engineer', 'Engineer'],
  ['explorer', 'Explorer'],
  ['reviewer', 'Reviewer'],
  ['github-engineer', 'GitHub Engineer'],
] as const;

function emptyStep(n: number, previous?: number): StepDraft {
  return { n, kind: 'agent', role: 'engineer', title: '', detail: '', needs: previous?.toString() ?? '' };
}

function planSteps(steps: StepDraft[]) {
  return steps.map((step) => ({
    ...step,
    role: step.kind === 'agent' ? step.role : '',
    title: step.title.trim(),
    detail: step.detail.trim(),
    needs: step.needs.split(',').map((value) => value.trim()).filter(Boolean).map(Number),
  }));
}

function StepFields({ steps, setSteps }: { steps: StepDraft[]; setSteps: Dispatch<SetStateAction<StepDraft[]>> }) {
  return (
    <div className="stack">
      <h3>Steps</h3>
      {steps.map((st, idx) => (
        <div key={st.n} className="card stack">
          <div className="row wrap">
            <b>Step {st.n}</b>
            <span className="grow" />
            {steps.length > 1 && (
              <button className="btn sm" type="button" onClick={() => setSteps((list) => list.filter((_, i) => i !== idx))}>Remove</button>
            )}
          </div>
          <div className="row wrap">
            <label className="field grow">Kind
              <select className="input" value={st.kind} onChange={(e) => setSteps((list) => list.map((x, i) => i === idx ? { ...x, kind: e.target.value as StepDraft['kind'] } : x))}>
                <option value="passages">Knowledge passages</option>
                <option value="agent">Coding agent</option>
                <option value="review">Code review</option>
              </select>
            </label>
            {st.kind === 'agent' && (
              <label className="field grow">Role
                <select className="input" value={st.role} onChange={(e) => setSteps((list) => list.map((x, i) => i === idx ? { ...x, role: e.target.value } : x))}>
                  {!ROLES.some(([id]) => id === st.role) && <option value={st.role}>{st.role}</option>}
                  {ROLES.map(([id, lbl]) => <option key={id} value={id}>{lbl}</option>)}
                </select>
              </label>
            )}
            <label className="field grow">Waits for steps
              <input className="input" value={st.needs} onChange={(e) => setSteps((list) => list.map((x, i) => i === idx ? { ...x, needs: e.target.value } : x))} placeholder="e.g. 1" />
            </label>
          </div>
          <label className="field">Title<input className="input" required value={st.title} onChange={(e) => setSteps((list) => list.map((x, i) => i === idx ? { ...x, title: e.target.value } : x))} placeholder="Short imperative title" /></label>
          <label className="field">Details<textarea className="input" rows={2} value={st.detail} onChange={(e) => setSteps((list) => list.map((x, i) => i === idx ? { ...x, detail: e.target.value } : x))} placeholder="Instructions or search query" /></label>
        </div>
      ))}
      {steps.length < 12 && (
        <div><button className="btn sm" type="button" onClick={() => setSteps((list) => [...list, emptyStep(Math.max(...list.map((step) => step.n)) + 1, list.at(-1)?.n)])}>Add step</button></div>
      )}
    </div>
  );
}

function PlanEditor({ detail, onSave, onCancel }: {
  detail: PlanDetail; onSave: (next: PlanDetail) => void; onCancel: () => void;
}) {
  const { id, rev } = detail.mission;
  const [goal, setGoal] = useState(detail.mission.goal);
  const [steps, setSteps] = useState<StepDraft[]>(() => {
    const numbers = new Map(detail.nodes.map((node) => [node.id, node.n]));
    return detail.nodes.length ? detail.nodes.map((node) => ({
      n: node.n, kind: node.kind, role: node.role || 'engineer', title: node.title,
      detail: node.detail, model: node.model, effort: node.effort,
      needs: node.needs.map((dependency) => numbers.get(dependency)).join(', '),
    })) : [emptyStep(1)];
  });
  const [error, setError] = useState('');
  const [saving, setSaving] = useState(false);

  async function save(event: FormEvent) {
    event.preventDefault();
    if (saving) return;
    setSaving(true);
    setError('');
    try {
      const next = await api<PlanDetail>(`/api/missions/${id}`, 'PATCH', {
        rev, goal: goal.trim(), steps: planSteps(steps),
      });
      onSave(next);
    } catch (err) {
      setError(messageOf(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <form className="card stack" aria-label="Edit Plan" onSubmit={save}>
      <label className="field">Goal<textarea className="input" required value={goal} onChange={(e) => setGoal(e.target.value)} /></label>
      <StepFields steps={steps} setSteps={setSteps} />
      {error && <p className="callout warn small" role="alert">{error}</p>}
      <div className="row wrap">
        <button className="btn sm primary" type="submit" disabled={saving || !goal.trim()}>Save Plan</button>
        <button className="btn sm" type="button" disabled={saving} onClick={onCancel}>Cancel</button>
      </div>
    </form>
  );
}

/** Multi-step Plans across Knowledge, coding agents, and code review (Phases 2-4). */
export function Plans({ id }: { id: string }) {
  const models = useStore(app, (s) => s.models);
  const [folders, setFolders] = useState<{ id: string; name: string }[]>([]);
  const [plans, setPlans] = useState<PlanSummary[] | null>(null);
  const [triggers, setTriggers] = useState<PlanTrigger[] | null>(null);
  const [collections, setCollections] = useState<{ id: string; name: string }[]>([]);
  const [detail, setDetail] = useState<PlanDetail | null>(null);
  const markRef = useRef('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [editing, setEditing] = useState<PlanDetail | null>(null);

  // New Plan form
  const [name, setName] = useState('');
  const [goal, setGoal] = useState('');
  const [folderId, setFolderId] = useState('');
  const [knowledgeId, setKnowledgeId] = useState('');
  const [model, setModel] = useState('');
  const [mode, setMode] = useState<'ask' | 'edits' | 'plan' | 'auto'>('ask');
  const [propose, setPropose] = useState(false);
  const [steps, setSteps] = useState<StepDraft[]>([emptyStep(1)]);

  // New Trigger form
  const [showTriggerForm, setShowTriggerForm] = useState(false);
  const [trName, setTrName] = useState('');
  const [trSource, setTrSource] = useState<'schedule' | 'git_commit' | 'github_pr'>('git_commit');
  const [trFolder, setTrFolder] = useState('');
  const [trTime, setTrTime] = useState('09:00');
  const [trTokensDay, setTrTokensDay] = useState('200000');

  const loadList = useCallback(async () => {
    try {
      const [m, tr, k, ws] = await Promise.all([
        api<{ missions: PlanSummary[] }>('/api/missions'),
        api<{ triggers: PlanTrigger[] }>('/api/mission-triggers'),
        api<{ knowledge: { id: string; name: string }[] }>('/api/knowledge').catch(() => ({ knowledge: [] })),
        api<{ folders: { id: string; name: string }[] }>('/api/workspace').catch(() => ({ folders: [] })),
      ]);
      setPlans(m.missions);
      setTriggers(tr.triggers);
      setCollections(k.knowledge ?? []);
      setFolders(ws.folders ?? []);
      setError('');
    } catch (err) {
      setError(messageOf(err));
    }
  }, []);

  const loadDetail = useCallback(async (planId: string, useMark = false) => {
    if (!planId) return;
    try {
      const q = useMark && markRef.current ? `?since=${encodeURIComponent(markRef.current)}` : '';
      const res = await fetch(`/api/missions/${planId}${q}`, { credentials: 'same-origin' });
      if (res.status === 204) return;
      if (!res.ok) {
        const body = await res.json().catch(() => ({}));
        throw new Error(body.error || `HTTP ${res.status}`);
      }
      const next = (await res.json()) as PlanDetail;
      markRef.current = next.mark;
      setDetail(next);
      setError('');
    } catch (err) {
      setError(messageOf(err));
    }
  }, []);

  useEffect(() => { void loadList(); }, [loadList]);
  useEffect(() => {
    markRef.current = '';
    setDetail(null);
    setEditing(null);
    if (id) void loadDetail(id, false);
  }, [id, loadDetail]);

  useEffect(() => {
    if (!id || !detail) return;
    if (!['planning', 'running'].includes(detail.mission.state)) return;
    const timer = setInterval(() => { void loadDetail(id, true); }, 1500);
    return () => clearInterval(timer);
  }, [id, detail, loadDetail]);

  const createPlan = async (e: FormEvent) => {
    e.preventDefault();
    if (busy || !goal.trim()) return;
    setBusy(true);
    try {
      const payload: Record<string, unknown> = {
        name: name.trim(),
        goal: goal.trim(),
        folder_id: folderId || undefined,
        knowledge_id: knowledgeId || undefined,
        model: model || undefined,
        mode,
        propose,
      };
      if (!propose) {
        payload.steps = planSteps(steps);
      }
      const created = await api<PlanDetail>('/api/missions', 'POST', payload);
      setName('');
      setGoal('');
      setSteps([emptyStep(1)]);
      await loadList();
      navigate('/app/plans/' + created.mission.id);
      toast(propose ? 'AI is drafting your Plan. Review it before starting.' : 'Plan created.');
    } catch (err) {
      toast(messageOf(err));
    } finally {
      setBusy(false);
    }
  };

  const actPlan = async (action: 'start' | 'pause' | 'stop') => {
    if (!detail || busy) return;
    setBusy(true);
    try {
      const body = action === 'start' ? { rev: detail.mission.rev } : {};
      const next = await api<PlanDetail>(`/api/missions/${detail.mission.id}/${action}`, 'POST', body);
      markRef.current = next.mark;
      setDetail(next);
      await loadList();
    } catch (err) {
      toast(messageOf(err));
    } finally {
      setBusy(false);
    }
  };

  const deletePlan = (planId: string) => ask({
    title: 'Delete this Plan?',
    ok: 'Delete',
    text: 'The Plan record and its isolated copy will be removed.',
    run: async () => {
      await api(`/api/missions/${planId}`, 'DELETE');
      toast('Plan deleted.');
      await loadList();
      if (id === planId) navigate('/app/plans');
    },
  });

  const actNode = async (n: PlanNode, what: 'again' | 'leave') => {
    if (!detail || busy) return;
    setBusy(true);
    try {
      const next = await api<PlanDetail>(`/api/missions/${detail.mission.id}/nodes/${n.n}/${what}`, 'POST', {});
      markRef.current = next.mark;
      setDetail(next);
      toast(what === 'again' ? `Retrying step ${n.n} from its saved state.` : `Step ${n.n} left out.`);
    } catch (err) {
      toast(messageOf(err));
    } finally {
      setBusy(false);
    }
  };

  const createTrigger = async (e: FormEvent) => {
    e.preventDefault();
    if (!detail || busy || !trName.trim()) return;
    setBusy(true);
    try {
      const options: Record<string, unknown> = trSource === 'schedule'
        ? { days: [1, 2, 3, 4, 5], at: trTime, zone: Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC' }
        : { folder_id: trFolder || detail.mission.options.folder_id || folders[0]?.id || '' };
      await api('/api/mission-triggers', 'POST', {
        name: trName.trim(),
        source: trSource,
        options,
        tokens_day: Number(trTokensDay) || 200000,
        plan: {
          goal: detail.mission.goal,
          mode: detail.mission.options.mode || 'ask',
          folder_id: detail.mission.options.folder_id || '',
          knowledge_id: detail.mission.options.knowledge_id || '',
          model: detail.mission.options.model || '',
          steps: detail.nodes.map((n) => ({
            n: n.n,
            kind: n.kind,
            role: n.role,
            title: n.title,
            detail: n.detail,
            needs: n.needs
              .map((depId) => detail.nodes.find((x) => x.id === depId)?.n)
              .filter((x): x is number => typeof x === 'number'),
          })),
        },
      });
      setTrName('');
      setShowTriggerForm(false);
      await loadList();
      toast('Plan trigger saved.');
    } catch (err) {
      toast(messageOf(err));
    } finally {
      setBusy(false);
    }
  };

  const toggleTrigger = async (tr: PlanTrigger) => {
    try {
      await api(`/api/mission-triggers/${tr.id}`, 'PATCH', { enabled: !tr.enabled });
      await loadList();
    } catch (err) {
      toast(messageOf(err));
    }
  };

  const deleteTrigger = async (trId: string) => {
    try {
      await api(`/api/mission-triggers/${trId}`, 'DELETE');
      await loadList();
      toast('Trigger deleted.');
    } catch (err) {
      toast(messageOf(err));
    }
  };

  return (
    <SubPage title="Plans" note="Run connected Knowledge, coding agent, and review steps in order with explicit approvals.">
      {error && <Failure text={error} retry={() => void (id ? loadDetail(id) : loadList())} />}

      {id && detail ? (
        <section className="stack" aria-label="Plan details">
          <div className="row wrap">
            <button className="btn sm" type="button" onClick={() => navigate('/app/plans')}><Icon name="arrow-left" size="sm" />All Plans</button>
            <span className="grow" />
            {!editing && ['ready', 'failed'].includes(detail.mission.state) && (
              <button className="btn sm" type="button" disabled={busy} onClick={() => setEditing(detail)}>Edit Plan</button>
            )}
            {!editing && ['ready', 'paused'].includes(detail.mission.state) && (
              <button className="btn sm primary" type="button" disabled={busy} onClick={() => void actPlan('start')}>Start</button>
            )}
            {detail.mission.state === 'running' && (
              <button className="btn sm" type="button" disabled={busy} onClick={() => void actPlan('pause')}>Pause</button>
            )}
            {!['finished', 'stopped'].includes(detail.mission.state) && (
              <button className="btn sm danger" type="button" disabled={busy} onClick={() => void actPlan('stop')}>Stop</button>
            )}
            {['finished', 'stopped', 'failed', 'ready'].includes(detail.mission.state) && (
              <button className="btn sm" type="button" disabled={busy} onClick={() => deletePlan(detail.mission.id)}>Delete</button>
            )}
          </div>

          {editing?.mission.id === detail.mission.id && (
            <PlanEditor detail={editing} onCancel={() => setEditing(null)} onSave={(next) => {
              markRef.current = next.mark;
              setDetail(next);
              setEditing(null);
              void loadList();
            }} />
          )}

          <article className="card stack">
            <div className="chips">
              <span className="pill">{detail.mission.state}</span>
              {detail.mission.options.ai_proposed && <span className="chip">AI-proposed</span>}
              <span className="chip">rev {detail.mission.rev}</span>
              <span className="chip">{detail.mission.tokens_used.toLocaleString()} / {detail.mission.tokens_most.toLocaleString()} tokens</span>
            </div>
            <h2 className="card-title">{detail.mission.name || detail.mission.goal}</h2>
            {detail.mission.name && <p className="muted small">{detail.mission.goal}</p>}
            {detail.mission.why && <div className="callout warn"><p className="small">{detail.mission.why}</p></div>}
            <div className="row wrap">
              <button className="btn sm" type="button" onClick={() => setShowTriggerForm((v) => !v)}>
                {showTriggerForm ? 'Cancel trigger' : 'Save as trigger'}
              </button>
            </div>
            {showTriggerForm && (
              <form className="stack" onSubmit={createTrigger}>
                <label className="field">Trigger name<input className="input" required value={trName} onChange={(e) => setTrName(e.target.value)} placeholder="Nightly review Plan" /></label>
                <label className="field">When to start
                  <select className="input" value={trSource} onChange={(e) => setTrSource(e.target.value as 'schedule' | 'git_commit' | 'github_pr')}>
                    <option value="git_commit">New git commit in folder</option>
                    <option value="github_pr">New GitHub pull request</option>
                    <option value="schedule">Scheduled days and time</option>
                  </select>
                </label>
                {trSource === 'schedule' ? (
                  <label className="field">Time<input className="input" type="time" value={trTime} onChange={(e) => setTrTime(e.target.value)} /></label>
                ) : (
                  <label className="field">Folder
                    <select className="input" value={trFolder || detail.mission.options.folder_id || folders[0]?.id || ''} onChange={(e) => setTrFolder(e.target.value)}>
                      {folders.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}
                    </select>
                  </label>
                )}
                <label className="field">Daily token limit<input className="input" type="number" min="5000" step="5000" value={trTokensDay} onChange={(e) => setTrTokensDay(e.target.value)} /></label>
                <div><button className="btn sm primary" type="submit" disabled={busy}>Save trigger</button></div>
              </form>
            )}
          </article>

          <section className="stack" aria-label="Steps">
            <h3>Steps ({detail.nodes.length})</h3>
            {detail.nodes.map((n) => (
              <article key={n.id} className="card stack">
                <div className="chips">
                  <span className="pill">{n.n}. {n.state}</span>
                  <span className="chip">{n.kind}</span>
                  {n.role && <span className="chip">{n.role}</span>}
                  {n.tainted && <span className="chip">Untrusted input</span>}
                  {n.fixes > 0 && <span className="chip">Fixes: {n.fixes}/2</span>}
                </div>
                <h4 className="card-title">{n.title}</h4>
                {n.detail && <p className="muted small">{n.detail}</p>}
                {n.why && <p className="small">{n.why}</p>}
                {n.cut > 0 && <p className="muted small">Input was shortened by {n.cut.toLocaleString()} characters to fit the model.</p>}
                {!!n.interrupted_actions?.length && (
                  <div className="callout warn">
                    <p className="small"><b>Interrupted actions before restart:</b></p>
                    <ul className="small">
                      {n.interrupted_actions.map((a) => (
                        <li key={a.id}>{a.tool} ({a.decision})</li>
                      ))}
                    </ul>
                  </div>
                )}
                {n.output && (
                  <details>
                    <summary className="small">Output (AI-generated)</summary>
                    <pre className="small" style={{ whiteSpace: 'pre-wrap' }}>{n.output}</pre>
                  </details>
                )}
                {n.state === 'stuck' && (
                  <div className="row wrap">
                    <button className="btn sm primary" type="button" disabled={busy} onClick={() => void actNode(n, 'again')}>Again</button>
                    <button className="btn sm" type="button" disabled={busy} onClick={() => void actNode(n, 'leave')}>Leave out</button>
                  </div>
                )}
              </article>
            ))}
          </section>

          {!!detail.events.length && (
            <section className="card stack" aria-label="Plan history">
              <h3>History</h3>
              <ul className="small stack-sm">
                {detail.events.slice(-15).map((ev) => (
                  <li key={ev.id}><span className="muted">{shortDate(ev.time)}</span> · <b>{ev.kind}</b>: {ev.text}</li>
                ))}
              </ul>
            </section>
          )}
        </section>
      ) : (
        <div className="stack">
          <form className="card stack" onSubmit={createPlan} aria-label="Create a Plan">
            <h2>New Plan</h2>
            <label className="field">Goal<textarea className="input" rows={2} required value={goal} onChange={(e) => setGoal(e.target.value)} placeholder="Describe the outcome you want across steps" /></label>
            <label className="field">Name (optional)<input className="input" value={name} onChange={(e) => setName(e.target.value)} placeholder="Short title for this Plan" /></label>
            <div className="row wrap">
              <label className="field grow">Folder
                <select className="input" value={folderId} onChange={(e) => setFolderId(e.target.value)}>
                  <option value="">None</option>
                  {folders.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}
                </select>
              </label>
              {!!collections.length && (
                <label className="field grow">Knowledge collection
                  <select className="input" value={knowledgeId} onChange={(e) => setKnowledgeId(e.target.value)}>
                    <option value="">None</option>
                    {collections.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
                  </select>
                </label>
              )}
            </div>
            <div className="row wrap">
              <label className="field grow">Approval mode
                <select className="input" value={mode} onChange={(e) => setMode(e.target.value as 'ask' | 'edits' | 'plan' | 'auto')}>
                  {MODES.map(([val, lbl]) => <option key={val} value={val}>{lbl}</option>)}
                </select>
              </label>
              <label className="field grow">Model
                <select className="input" value={model} onChange={(e) => setModel(e.target.value)}>
                  <option value="">Automatic</option>
                  {models?.models.map((m) => <option key={m} value={m}>{m}</option>)}
                </select>
              </label>
            </div>
            <label className="row small">
              <input type="checkbox" checked={propose} onChange={(e) => setPropose(e.target.checked)} />
              <span>Let AI propose the steps (you review and press Start)</span>
            </label>

            {!propose && (
              <StepFields steps={steps} setSteps={setSteps} />
            )}

            <div><button className="btn sm primary" type="submit" disabled={busy || !goal.trim()}>Create Plan</button></div>
          </form>

          <section className="stack" aria-label="Your Plans">
            <h2>Your Plans</h2>
            {plans === null ? <p className="muted" aria-busy="true">Loading…</p> : plans.length ? (
              plans.map((p) => (
                <article key={p.id} className="card row wrap">
                  <div className="cell-main grow">
                    <b>{p.name || p.goal}</b>
                    <small className="muted">{p.state} · {p.done_steps}/{p.total_steps} steps · {shortDate(p.updated_at)}</small>
                  </div>
                  <button className="btn sm" type="button" onClick={() => navigate('/app/plans/' + p.id)}>Open</button>
                </article>
              ))
            ) : (
              <p className="muted small">No Plans yet. Create one above.</p>
            )}
          </section>

          <section className="stack" aria-label="Plan triggers">
            <h2>Plan triggers</h2>
            {triggers === null ? <p className="muted" aria-busy="true">Loading…</p> : triggers.length ? (
              triggers.map((tr) => (
                <article key={tr.id} className="card row wrap">
                  <div className="cell-main grow">
                    <b>{tr.name}</b>
                    <small className="muted">{tr.source} · {tr.enabled ? 'On' : 'Off'} · daily cap {tr.tokens_day.toLocaleString()} tokens{tr.last_error ? ` · ${tr.last_error}` : ''}</small>
                  </div>
                  <button className="btn sm" type="button" onClick={() => void toggleTrigger(tr)}>{tr.enabled ? 'Pause' : 'Enable'}</button>
                  <button className="btn sm danger" type="button" onClick={() => void deleteTrigger(tr.id)}>Delete</button>
                </article>
              ))
            ) : (
              <p className="muted small">No Plan triggers yet. Open any Plan to save it as a trigger.</p>
            )}
          </section>
        </div>
      )}
    </SubPage>
  );
}
