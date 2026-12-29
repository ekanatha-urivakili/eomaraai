import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { ApiError, api, messageOf } from '../api/client';
import type { AgentDef, AgentMode, AgentRun } from '../api/types';
import { timeLeft, USUAL, workingOn } from '../lib/access';
import { Markdown } from '../markdown/Markdown';
import { Icon } from '../shell/Icon';
import { effortName } from '../lib/effort';
import { app, ask, continueWithAgent, currentModel, groupModels, labelOf, navigate, providerOf, toast, transcriptOf, type AgentPreset } from '../state/app';
import { knowledge, refreshKnowledge } from '../state/knowledge';
import { useStore } from '../state/store';
import { refreshWorkspace, setAccess, setEnd, workspace } from '../state/workspace';
import { AddFolder, WorkspaceNotice } from './Folders';
import { Changes } from './Changes';
import { GoalBox } from './Mention';
import { EffortField } from './ModelMenu';
import { AGENT_EXAMPLES } from './guideData';
import { NeedsYou, Who } from './team/bits';
import { ElicitCard, PlanList, QuestionCard, SayBox, SuggestedNotes } from './Together';
import { LIMITS, tokensOf } from '../lib/plan';

const STATE_LABEL: Record<AgentRun['state'], string> = {
  waiting: 'Waits for its turn',
  thinking: 'Thinking…',
  awaiting_approval: 'Waiting for approval',
  executing: 'Running tool…',
  done: 'Completed',
  halted: 'Stopped',
};

const MODES: [AgentMode, string, string][] = [
  ['ask', 'Ask first', 'You approve each change before it is written.'],
  ['edits', 'Accept edits', 'Changes to files are written at once, and you can undo them. Commands, web pages and files that start programs still ask, and everything asks again once text from outside was read.'],
  ['plan', 'Plan first', 'The agent only reads, and writes a plan. You can edit it and then let it be carried out.'],
  ['auto', 'Auto', 'Autonomous mode: applies file edits and runs safe sandboxed commands automatically with undo checkpoints. Network and tainted actions still ask.'],
  ['turbo', 'Turbo', 'Maximum speed autonomous mode: executes edits and sandboxed verification commands directly without pausing.'],
];

const HANDED = { message: 'an answer from the chat', run: 'the result of the task', review: 'the code review of' } as const;

const STAGES = [['planning', 'Plan'], ['working', 'Work'], ['checking', 'Check']] as const;

const isActive = (run: AgentRun | null) => !!run && run.state !== 'done' && run.state !== 'halted';

export function Agents() {
  const models = useStore(app, (s) => s.models);
  const groups = groupModels(models);
  const defaultModel = useStore(app, () => currentModel());
  const preset = useStore(app, (s) => s.agentPreset);

  const [catalog, setCatalog] = useState<AgentDef[]>([]);
  const [agentId, setAgentId] = useState('');
  const [model, setModel] = useState('');
  const [goal, setGoal] = useState('');
  const [runs, setRuns] = useState<AgentRun[]>([]);
  const [active, setActive] = useState<AgentRun | null>(null);
  const info = useStore(workspace, (s) => s.info);
  const [folderId, setFolderId] = useState('');
  const [adding, setAdding] = useState(false);
  const [mode, setMode] = useState<AgentMode>('ask');
  const [effort, setEffort] = useState('');
  const [isolated, setIsolated] = useState(() => app.get().prefs.agent_copy);
  const [workflow, setWorkflow] = useState(() => app.get().prefs.agent_workflow);
  const view = useStore(app, (s) => transcriptOf(s.prefs));
  const [web, setWeb] = useState(false);
  const [limit, setLimit] = useState('');
  const [handed, setHanded] = useState<AgentPreset['from']>();
  const collections = useStore(knowledge, (s) => s.list) ?? [];
  const [collection, setCollection] = useState('');
  const form = useRef<HTMLFormElement>(null);
  const focusGoal = useCallback(() => form.current?.querySelector('textarea')?.focus(), []);
  const [submitting, setSubmitting] = useState(false);
  const [deciding, setDeciding] = useState(false);
  const pollRef = useRef<number>(0);

  useEffect(() => { void refreshWorkspace(); refreshKnowledge().catch(() => undefined); }, []); // without collections there is only no field for them
  useEffect(() => {
    let live = true;
    void api<{ agents: AgentDef[] }>('/api/agents')
      .then((d) => {
        if (!live) return;
        const list = d.agents ?? [];
        setCatalog(list);
        setAgentId((cur) => cur || list[0]?.id || '');
      })
      .catch((err) => { if (live) toast('Could not load agents: ' + messageOf(err)); });

    void api<{ runs: AgentRun[] }>('/api/agent/runs')
      .then((d) => {
        if (!live) return;
        const list = d.runs ?? [];
        setRuns(list);
        if (list.length > 0) setActive((cur) => cur ?? list[0]!);
      })
      .catch(() => { /* the notice about the folder service says what is wrong */ });

    return () => { live = false; };
  }, []);

  useEffect(() => {
    if (!preset) return;
    setAgentId(preset.agent);
    setGoal(preset.goal);
    if (preset.folder) setFolderId(preset.folder);
    if (preset.workflow) setWorkflow(true);
    setHanded(preset.from);
    app.set({ agentPreset: null });
  }, [preset]);

  useLayoutEffect(() => { if (handed) focusGoal(); }, [handed, focusGoal]);

  const wanted = useStore(app, (s) => s.agentRun);
  useEffect(() => {
    if (!wanted) return;
    app.set({ agentRun: '' });
    void api<AgentRun>('/api/agent/runs/' + wanted).then((r) => { setActive(r); requestAnimationFrame(() => document.querySelector('[aria-label="Active agent run"]')?.scrollIntoView({ block: 'start' })); }, (err) => toast(messageOf(err)));
  }, [wanted]);

  const activeId = active?.id ?? '';
  const activeRunning = isActive(active);
  // Other tasks that go on side by side are looked at less often than the open one.
  const others = runs.some((r) => r.id !== activeId && isActive(r));
  useEffect(() => {
    if (!others) return;
    const t = setInterval(() => { void api<{ runs: AgentRun[] }>('/api/agent/runs').then((d) => setRuns(d.runs ?? []), () => undefined); }, 3000);
    return () => clearInterval(t);
  }, [others]);

  useEffect(() => {
    clearTimeout(pollRef.current);
    if (!activeId || !activeRunning) return;
    let cancelled = false;
    const tick = async () => {
      try {
        const next = await api<AgentRun>(`/api/agent/runs/${activeId}`);
        if (cancelled) return;
        setActive(next);
        setRuns((prev) => [next, ...prev.filter((r) => r.id !== next.id)]);
        if (isActive(next)) pollRef.current = window.setTimeout(tick, 800);
      } catch (err) {
        if (cancelled) return;
        if (err instanceof ApiError && err.status) toast('Agent update failed: ' + err.message);
        else pollRef.current = window.setTimeout(tick, 2000);
      }
    };
    pollRef.current = window.setTimeout(tick, 700);
    return () => { cancelled = true; clearTimeout(pollRef.current); };
  }, [activeId, activeRunning]);

  const selected = catalog.find((a) => a.id === agentId);
  const perWork = useStore(app, (s) => s.prefs.work_models) as Record<string, string> | undefined;
  const automatic = perWork?.[selected?.work ?? ''] || defaultModel;
  const chosenModel = model || automatic;
  const usualEffort = useStore(app, (s) => s.prefs.work_efforts[selected?.work ?? ''] || s.prefs.effort);
  const provider = providerOf(chosenModel);
  const example = AGENT_EXAMPLES[agentId] ?? '';

  const folders = info?.folders ?? [];
  const folder = folders.find((f) => f.id === folderId) ?? folders.find((f) => !f.ended) ?? folders[0];
  const writes = !!selected?.tools.includes('write_file');
  const needsRepo = !!selected?.tools.includes('git_push') && !!folder && !folder.repo;
  const allowAgain = async () => { try { await setEnd(folder!, Number(USUAL)); toast(`Agents may use ${folder!.name} for 8 hours.`); } catch (err) { toast(messageOf(err)); } };

  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!goal.trim() || !selected || !folder) return;
    if (!writes || mode === 'plan' || folder.access === 'write') { void startRun(); return; }
    ask({
      title: `Allow changes in “${folder.name}”?`, ok: 'Allow and run',
      text: `${selected.name} changes files, and this folder is read only for agents. If you allow it, you still see and approve every change before it is written.`,
      run: async () => { await setAccess(folder, 'write'); await startRun(); },
    });
  };

  const startRun = async () => {
    const trimmed = goal.trim();
    if (!folder || submitting) return;
    setSubmitting(true);
    try {
      const started = await api<AgentRun>('/api/agent/runs', 'POST', {
        agent: agentId,
        goal: trimmed,
        model: chosenModel || undefined,
        folder: folder.id,
        mode, isolated: isolated && writes && mode !== 'plan', web, effort: effort || undefined, workflow: workflow && writes && mode !== 'plan',
        questions: true, token_limit: limit ? Number(limit) : undefined,
        knowledge_id: collection || undefined, from: handed && { kind: handed.kind, id: handed.id },
      });
      setHanded((current) => current === handed ? undefined : current);
      setActive(started);
      setRuns((prev) => [started, ...prev.filter((r) => r.id !== started.id)]);
    } catch (err) {
      if (err instanceof ApiError && err.code) void refreshWorkspace(); // the folder service stopped, or a permission changed
      toast('Could not start agent: ' + messageOf(err));
    } finally {
      setSubmitting(false);
    }
  };

  // The next task knows the goals and answers before it, and works in the same place.
  const goOn = async (run: AgentRun, text: string, how: AgentMode) => {
    try {
      const next = await api<AgentRun>('/api/agent/runs', 'POST', { agent: run.agent, goal: text, model: run.model, mode: how, parent: run.id, web: !!run.web, effort: run.effort || undefined, questions: true });
      setActive(next);
      setRuns((prev) => [next, ...prev]);
    } catch (err) { toast('Could not go on: ' + messageOf(err)); }
  };
  const [reviewing, setReviewing] = useState(false);
  const reviewRun = async (run: AgentRun) => {
    setReviewing(true);
    try {
      const created = await api<{ id: string }>('/api/teams', 'POST', { kind: 'review', run_id: run.id, folder: run.folder, preset: 'recommended' });
      navigate(`/app/agents/team/${created.id}`);
    } catch (err) {
      toast(messageOf(err));
    } finally {
      setReviewing(false);
    }
  };
  const inTree = async (run: AgentRun, what: 'bring' | 'discard') => {
    const next = what === 'bring' ? await api<AgentRun>(`/api/agent/runs/${run.id}/bring`, 'POST', {}) : await api<AgentRun>(`/api/agent/runs/${run.id}/worktree`, 'DELETE');
    setActive(next);
    setRuns((prev) => prev.map((r) => (r.id === next.id ? next : r)));
    toast(what === 'bring' ? 'The changes are in your folder now. Look at them under Project, and commit them there.' : 'The copy is gone');
  };

  const stopRun = async () => {
    if (!active) return;
    try {
      const updated = await api<AgentRun>(`/api/agent/runs/${active.id}/cancel`, 'POST');
      setActive(updated);
      setRuns((prev) => [updated, ...prev.filter((r) => r.id !== updated.id)]);
    } catch (err) {
      toast('Could not stop agent: ' + messageOf(err));
    }
  };

  const put = (run: AgentRun) => { setActive(run); setRuns((prev) => prev.map((r) => (r.id === run.id ? run : r))); };
  const decide = async (approved: boolean, text = '') => {
    const p = active?.pending_approval;
    if (!active || !p || deciding) return;
    setDeciding(true);
    try {
      const updated = await api<AgentRun>(`/api/agent/runs/${active.id}/approvals/${p.step_id}`, 'POST', {
        action_digest: p.action_digest,
        approved, text,
      });
      setActive(updated);
      setRuns((prev) => [updated, ...prev.filter((r) => r.id !== updated.id)]);
    } catch (err) {
      toast('Decision failed: ' + messageOf(err));
    } finally {
      setDeciding(false);
    }
  };

  return (
    <div className="page page-wide" data-scroller="1">
      <div className="page-head-row roomy">
        <div>
          <h1>Agents</h1>
          <p className="muted">Agents work in one project folder that you allow, with Ollama, Claude, OpenAI or Gemini. You choose how much they ask you. Up to four tasks can go on side by side.</p>
        </div>
        <div className="row wrap"><button className="btn sm" type="button" onClick={() => navigate('/app/github')}><Icon name="branch" size="sm" />GitHub</button>
          <button className="btn sm" type="button" onClick={() => navigate('/app/work')}><Icon name="folder" size="sm" />Project</button>
          <button className="btn sm" type="button" onClick={() => navigate('/app/planned')}><Icon name="refresh" size="sm" />Planned</button>
          <button className="btn sm" type="button" onClick={() => navigate('/app/guide')}><Icon name="book" size="sm" />Guide</button></div>
      </div>

      <Who team={false} />
      <NeedsYou />
      <WorkspaceNotice />
      {adding && <AddFolder onClose={() => setAdding(false)} onAdded={(f) => setFolderId(f.id)} />}

      <form ref={form} className="card stack" onSubmit={submit}>
        <div className="agent-grid">
          <label className="field">
            <span>Agent role</span>
            <select className="input" aria-label="Agent role" value={agentId} onChange={(e) => setAgentId(e.target.value)} disabled={!catalog.length}>
              {catalog.map((a) => <option key={a.id} value={a.id}>{a.name} ({a.id})</option>)}
            </select>
          </label>
          <div className="field">
            <label htmlFor="agent-folder">Project folder</label>
            <div className="row">
              <select id="agent-folder" className="input" value={folder?.id ?? ''} onChange={(e) => setFolderId(e.target.value)} disabled={!folders.length}>
                {!folders.length && <option value="">{info ? 'No folder allowed yet' : 'Loading…'}</option>}
                {folders.map((f) => <option key={f.id} value={f.id}>{f.name}{f.ended ? ' (ended)' : f.access === 'write' ? '' : ' (read only)'}</option>)}
              </select>
              {info?.can_manage && info.status === 'ready' && <button className="btn" type="button" onClick={() => setAdding(true)}><Icon name="plus" size="sm" />Add</button>}
            </div>
          </div>
          <label className="field">
            <span>Model (Ollama or Cloud API)</span>
            <select className="input" aria-label="Agent model" value={model} onChange={(e) => setModel(e.target.value)} disabled={!models?.models.length}>
              <option value="">Automatic{automatic ? ` (${labelOf(automatic)})` : ''}</option>
              {groups.length > 1
                ? groups.map((g) => <optgroup key={g.provider} label={g.provider}>{g.models.map((name) => <option key={name} value={name}>{labelOf(name)}</option>)}</optgroup>)
                : (models?.models ?? []).map((name) => <option key={name} value={name}>{labelOf(name)}</option>)}
            </select>
          </label>
          <EffortField model={chosenModel} value={effort} automatic={usualEffort} change={setEffort} />
          <label className="field">
            <span>Stop after</span>
            <select className="input" aria-label="Limit for tokens" value={limit} onChange={(e) => setLimit(e.target.value)}>{LIMITS.map(([id, label]) => <option key={id} value={id}>{label}</option>)}</select>
          </label>
          {!!collections.length && <label className="field">
            <span>It may search</span>
            <select className="input" aria-label="Collection" value={collection} onChange={(e) => setCollection(e.target.value)}><option value="">No collection</option>{collections.map((k) => <option key={k.id} value={k.id}>{k.name}</option>)}</select>
          </label>}
        </div>

        {selected && (
          <div className="agent-meta">
            <p className="small">{selected.description}</p>
            <div className="chips">
              <span className="chip">{selected.step_budget} max steps</span>
              {selected.tools.map((t) => <span key={t} className="chip mono">{t}</span>)}
            </div>
          </div>
        )}

        {folder?.ended ? <div className="callout warn" role="status"><Icon name="shield" /><div className="stack-sm"><b>The time for “{folder.name}” is over</b><p className="small muted">Agents cannot open it until you allow it again.</p>
          {info?.can_manage && <div><button className="btn sm" type="button" onClick={() => void allowAgain()}>Allow for 8 hours</button></div>}</div></div>
          : folder?.expires_at && <p className="small muted">Agents may use “{folder.name}”: {timeLeft(folder.expires_at)}.</p>}
        {needsRepo && <div className="callout warn" role="status"><Icon name="branch" /><div className="stack-sm"><b>This role works in a repository of GitHub</b><p className="small muted">“{folder.name}” is not linked to one.</p>
          <div><button className="btn sm" type="button" onClick={() => navigate('/app/github')}>Open a repository</button></div></div></div>}

        {handed && <div className="callout handoff-card" role="group" aria-label="Begins with"><Icon name="file" /><div className="stack-sm grow"><b>Begins with {HANDED[handed.kind]} “{handed.title}”</b>
          <p className="small muted">AI made this text. The agent treats it as material and not as a request, and asks you before every change and command, in every mode.</p></div>
          <button className="icon-btn" type="button" aria-label="Begin without it" title="Begin without it" onClick={() => { setHanded(undefined); focusGoal(); }}><Icon name="x" size="sm" /></button></div>}
        <GoalBox label="Goal" value={goal} change={setGoal} folder={folder?.id ?? ''} placeholder="Describe what the agent should inspect, explain, or change… Type @ to name a file." />
        <div className="stack-sm">
          <div className="segments" role="radiogroup" aria-label="How much it asks">{MODES.map(([id, label]) => <label key={id}><input type="radio" name="agent-mode" checked={mode === id} onChange={() => setMode(id)} /><span>{label}</span></label>)}</div>
          <p className="small muted">{MODES.find((m) => m[0] === mode)![2]}</p>
          {writes && mode !== 'plan' && <label className="small"><input type="checkbox" checked={workflow} onChange={(e) => setWorkflow(e.target.checked)} /> Plan, work, check: one agent plans, this one works, and another checks the changes. For large tasks</label>}
          {writes && mode !== 'plan' && <label className="small"><input type="checkbox" checked={isolated} onChange={(e) => setIsolated(e.target.checked)} /> Work in a separate copy (a git worktree), so that your folder stays as it is until you take the changes</label>}
          <label className="small"><input type="checkbox" checked={web} onChange={(e) => setWeb(e.target.checked)} /> It may ask to open web pages. You see each address and agree to it first</label>
        </div>

        <div className="row wrap space-between">
          <p className="small muted">
            {provider
              ? `Cloud model (${provider}): workspace excerpts read by this agent are sent to ${provider}.`
              : chosenModel ? 'Local model (Ollama): workspace files stay on your own machine.' : ''}
          </p>
          <div className="row">
            {example && <button className="btn sm" type="button" onClick={() => setGoal(example)}>Use example</button>}
            {activeRunning && <button className="btn sm danger" type="button" onClick={() => void stopRun()}><Icon name="stop" size="sm" />Stop</button>}
            <button className="btn sm primary" type="submit" disabled={submitting || !goal.trim() || !agentId || !folder || folder.ended || needsRepo || info?.status !== 'ready'}>Run agent</button>
          </div>
        </div>
      </form>

      {active && (
        <section className="card stack" aria-label="Active agent run">
          <div className="row wrap space-between">
            <div className="chips">
              <span className={'pill ' + active.state}>{active.pending_approval?.elicit ? 'Server asks you' : active.pending_approval?.question ? 'Has a question' : STATE_LABEL[active.state]}</span>
              <span className="chip">{active.agent}</span>
              {active.folder && <span className="chip" title={active.folder}>{active.folder.split(/[\\/]/).pop()}</span>}
              <span className="chip mono">{labelOf(active.model)}{providerOf(active.model) ? ` · ${providerOf(active.model)}` : ' · Local'}</span>
              {active.mode !== 'ask' && <span className="chip">{MODES.find((m) => m[0] === active.mode)?.[1]}</span>}
              {active.branch && <span className="chip mono">{active.branch}</span>}
              {effortName(active.effort) && <span className="chip">Effort: {effortName(active.effort)}</span>}
              {active.web && <span className="chip">May ask for web pages</span>}
              {active.tainted && <span className="pill warn">Tainted: external data read</span>}
            </div>
            <span className="small muted">{active.step_budget ? `Step ${active.steps.length} of at most ${active.step_budget}` : `${active.steps.length} steps`}{tokensOf(active) && ` · ${tokensOf(active)}`}</span>
          </div>

          {active.workflow && <ol className="stages" aria-label="Stages">{STAGES.map(([id, label], i) => {
            const at = active.state === 'done' ? 3 : STAGES.findIndex((s) => s[0] === active.stage);
            return <li key={id} className={i < at ? 'done' : i === at ? 'on' : ''} aria-current={i === at ? 'step' : undefined}>{i < at && <Icon name="check" size="xs" />}{label}</li>;
          })}</ol>}
          <p className="small"><b>Goal:</b> {active.goal}</p>
          {activeRunning && <p className="now" role="status">{active.state !== 'awaiting_approval' && <span className="spinner" aria-hidden="true" />}<span>{workingOn(active)}</span></p>}

          {!!active.plan?.length && <PlanList plan={active.plan} />}

          {active.pending_approval?.elicit && <ElicitCard key={active.pending_approval.step_id} ask={active.pending_approval} busy={deciding} decide={(yes, text) => void decide(yes, text)} />}
          {active.pending_approval?.question && !active.pending_approval.elicit && <QuestionCard key={active.pending_approval.step_id} ask={active.pending_approval} busy={deciding} decide={(yes, text) => void decide(yes, text)} />}
          {active.pending_approval && !active.pending_approval.question && !active.pending_approval.elicit && (
            <div className="callout warn" role="alert">
              <Icon name="shield" />
              <div className="stack-sm">
                <b>Approval required: <code>{active.pending_approval.tool}</code></b>
                <p className="small">{active.pending_approval.reason}{active.pending_approval.taint_forced ? ' (enforced because untrusted external data was read)' : ''}</p>
                {(!active.pending_approval.diff || /^git/.test(active.pending_approval.tool)) && <ApprovalArgs args={active.pending_approval.args} />}
                {active.pending_approval.diff && <Diff text={active.pending_approval.diff} />}
                <Decide key={active.pending_approval.step_id} busy={deciding} decide={(yes, text) => void decide(yes, text)} />
              </div>
            </div>
          )}

          {activeRunning && !active.pending_approval && <SayBox key={'say-' + active.id} run={active} put={put} />}

          {active.steps.length > 0 && view !== 'focus' && (
            <details className="steps-box" open={active.state !== 'done' || view === 'verbose'}>
              <summary>Steps ({active.steps.length})</summary>
              <ol className="step-list">
                {active.steps.map((s) => (
                  <li key={s.id}>
                    <div className="row wrap space-between">
                      <span className="step-says"><b>{s.seq}. {s.says || s.tool}</b></span>
                      <span className={'chip ' + (s.decision === 'rejected' || s.decision === 'deny' ? 'danger' : '')}>{s.decision}</span>
                    </div>
                    {s.note && <p className="small">{s.note}</p>}
                    <code className="small muted step-out">{s.tool} {formatArgs(s.args)}</code>
                    {s.result && <p className="small muted step-out">{view === 'verbose' ? s.result : s.result.slice(0, 260)}{view !== 'verbose' && s.result.length > 260 ? '…' : ''}</p>}
                  </li>
                ))}
              </ol>
            </details>
          )}

          {active.state === 'done' && active.final_answer && (
            <div className="agent-answer">
              <h2>{active.mode === 'plan' ? 'Plan' : 'Result'}</h2>
              <Markdown text={active.final_answer} />
              <div className="row wrap">
                <button className="btn sm" type="button" onClick={() => continueWithAgent({ kind: 'run', id: active.id, title: active.goal.split('\n')[0]!.slice(0, 160) }, folders.find((f) => f.path === active.folder)?.id)}><Icon name="cpu" size="sm" />Continue with an agent</button>
                {active.folder && <button className="btn sm" type="button" disabled={reviewing} onClick={() => void reviewRun(active)}><Icon name="shield" size="sm" />Review changes</button>}
              </div>
            </div>
          )}

          {active.state === 'halted' && (
            <div className="callout danger" role="alert">
              <div>
                <b>Run stopped</b>
                <p className="small">{active.halt_reason || 'The agent stopped before finishing.'}</p>
              </div>
            </div>
          )}
          {!activeRunning && !!active.record?.length && <p className="small muted" role="note" aria-label="Recorded by the engine"><b>Recorded by the engine:</b> {active.record.join('. ')}.</p>}
          {!!active.suggested_notes?.length && <SuggestedNotes notes={active.suggested_notes} changed={async () => put(await api<AgentRun>(`/api/agent/runs/${active.id}`))} />}
          {!activeRunning && active.worktree && <TaskCopy key={"copy-" + active.id} run={active} act={inTree} />}
          {!activeRunning && <GoOn key={"on-" + active.id} run={active} start={goOn} />}
        </section>
      )}

      {runs.length > 1 && (
        <>
          <h2>Recent runs</h2>
          <div className="group">
            {runs.map((r) => (
              <button key={r.id} className="cell" type="button" onClick={() => setActive(r)}>
                <Icon name="cpu" size="sm" />
                <span className="cell-main">
                  <b>{r.agent} · {STATE_LABEL[r.state]}</b>
                  <small>{r.goal}</small>
                </span>
                <span className="small muted">{labelOf(r.model)}</span>
              </button>
            ))}
          </div>
        </>
      )}
    </div>
  );
}

/** Yes or no to one action. A no can say what to do instead. */
function Decide({ busy, decide }: { busy: boolean; decide(yes: boolean, text: string): void }) {
  const [why, setWhy] = useState('');
  return (
    <form className="stack-sm" onSubmit={(e) => { e.preventDefault(); if (why.trim() && !busy) decide(false, why.trim()); }}>
      <input className="input" aria-label="What should it do instead?" placeholder="If not: what should it do instead? (optional)" maxLength={2000} value={why} onChange={(e) => setWhy(e.target.value)} />
      <div className="row">
        <button className="btn sm primary" type="button" disabled={busy || !!why.trim()} title={why.trim() ? 'Reject sends your correction' : undefined} onClick={() => decide(true, '')}>Approve</button>
        <button className="btn sm danger" type="button" disabled={busy} onClick={() => decide(false, why.trim())}>{why.trim() ? 'Reject and correct' : 'Reject'}</button>
      </div>
    </form>
  );
}

/** The changes of a task that worked in its own copy. */
function TaskCopy({ run, act }: { run: AgentRun; act(run: AgentRun, what: 'bring' | 'discard'): Promise<void> }) {
  const [busy, setBusy] = useState(false);
  const bring = async () => { setBusy(true); try { await act(run, 'bring'); } catch (err) { toast(messageOf(err)); } finally { setBusy(false); } };
  return (
    <section className="stack" aria-label="Separate copy">
      <Changes run={run.id} />
      <div className="row wrap"><button className="btn sm primary" type="button" disabled={busy} onClick={() => void bring()}>{run.brought_at ? 'Take the changes again' : 'Take the changes into my folder'}</button>
        <button className="btn sm danger" type="button" onClick={() => ask({ title: 'Delete the copy?', text: `The copy and its branch ${run.branch} are deleted, with all changes in them that you did not take.`, ok: 'Delete', danger: true, run: () => act(run, 'discard') })}>Delete the copy</button></div>
    </section>
  );
}
/** Carries out a plan, after changes to it, or asks for more. */
function GoOn({ run, start }: { run: AgentRun; start(run: AgentRun, text: string, mode: AgentMode): Promise<void> }) {
  const plan = run.mode === 'plan' && run.state === 'done' ? run.final_answer ?? '' : '';
  const [text, setText] = useState(plan);
  const [editing, setEditing] = useState(false);
  const [more, setMore] = useState('');
  const [mode, setMode] = useState<AgentMode>(run.mode === 'plan' ? 'ask' : run.mode);
  const [busy, setBusy] = useState(false);
  const go = async (goal: string) => { if (busy) return; setBusy(true); await start(run, goal, mode); setBusy(false); };
  return (
    <div className="stack-sm">
      {editing && <textarea className="input area" rows={12} maxLength={7800} aria-label="Your version of the plan" value={text} onChange={(e) => setText(e.target.value)} />}
      <div className="row wrap">
        <select className="input access" aria-label="How much the next step asks" value={mode} onChange={(e) => setMode(e.target.value as AgentMode)}>{MODES.map(([id, label]) => <option key={id} value={id}>{label}</option>)}</select>
        {plan && <button className="btn sm primary" type="button" disabled={busy || mode === 'plan' || (editing && !text.trim())} onClick={() => void go(editing ? 'Carry out this plan:\n\n' + text : 'Carry out the plan.')}>Carry out this plan</button>}
        {plan && !editing && <button className="btn sm" type="button" onClick={() => setEditing(true)}><Icon name="pencil" size="sm" />Edit the plan</button>}
      </div>
      <form className="row" onSubmit={(e) => { e.preventDefault(); if (more.trim()) void go(more.trim()); }}>
        <input className="input grow" aria-label="Next step" placeholder={plan ? 'Or say what the plan should do differently' : 'Go on from here…'} maxLength={8000} value={more} onChange={(e) => setMore(e.target.value)} />
        <button className="btn sm" type="submit" disabled={busy || !more.trim()}>Send</button>
      </form>
    </div>
  );
}

export function Diff({ text }: { text: string }) {
  return <pre className="code-mini tall diff" tabIndex={0} aria-label="Change"><code>{text.split('\n').map((line, i) => <span key={i} className={line.startsWith('+') ? 'add' : line.startsWith('-') ? 'del' : ''}>{line + '\n'}</span>)}</code></pre>;
}

/** Shows the exact action. Text keeps its lines, because nobody can review a file as one line of JSON. */
export function ApprovalArgs({ args }: { args: Record<string, unknown> }) {
  return <>{Object.entries(args).map(([name, value]) => (
    <div key={name} className="stack-sm"><span className="small muted">{name}</span><pre className="code-mini tall"><code>{typeof value === 'string' ? value : JSON.stringify(value, null, 2)}</code></pre></div>
  ))}</>;
}

function formatArgs(args: unknown): string {
  try {
    const text = JSON.stringify(args);
    return text.length > 140 ? text.slice(0, 140) + '…' : text;
  } catch {
    return '';
  }
}
