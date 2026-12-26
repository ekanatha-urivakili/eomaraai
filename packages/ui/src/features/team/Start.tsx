import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { api, messageOf } from '../../api/client';
import { USUAL } from '../../lib/access';
import { Icon } from '../../shell/Icon';
import { app, ask, currentModel, groupModels, labelOf, navigate, providerOf, toast } from '../../state/app';
import { useStore } from '../../state/store';
import { MODES, plural, STATES, type Kind, type Ready, type SmallTeam, type Team } from '../../state/team';
import { refreshWorkspace, setAccess, setCloud, setEnd, workspace } from '../../state/workspace';
import { AddFolder, WorkspaceNotice } from '../Folders';
import { GoalBox } from '../Mention';
import { EffortField } from '../ModelMenu';
import { NeedsYou, Who } from './bits';

const REVIEW: Kind = { id: 'review', name: 'Review only', about: 'Several agents read what was changed, each with one question. Nothing is changed.' };
const SMALL = { finished: 'done', taken: 'done', paused: 'warn', failed: 'halted' } as Record<string, string>;

/** Give a team a goal. Folder, goal and button are enough, everything else has a first choice. */
export function Start() {
  const info = useStore(workspace, (s) => s.info);
  const models = useStore(app, (s) => s.models);
  const usual = useStore(app, () => currentModel());
  const [folderId, setFolder] = useState('');
  const [adding, setAdding] = useState(false);
  const [kinds, setKinds] = useState<Kind[]>([]);
  const [kind, setKind] = useState('pair');
  const [goal, setGoal] = useState('');
  const [lines, setLines] = useState('');
  const [ready, setReady] = useState<Ready | null>(null);
  const [trouble, setTrouble] = useState('');
  const [teams, setTeams] = useState<SmallTeam[]>([]);
  const [busy, setBusy] = useState(false);
  const [model, setModel] = useState('');
  const [effort, setEffort] = useState('');
  const [mode, setMode] = useState('');
  const [atOnce, setAtOnce] = useState('3');
  const [tests, setTests] = useState<string | null>(null);
  const [bring, setBring] = useState<string | null>(null);
  const [things, setThings] = useState('');
  const [limit, setLimit] = useState('');
  const [minutes, setMinutes] = useState('');
  const [is, setIs] = useState({ unsaved: true, second: true, look: false, strict: false, one_test: false, web: false });
  const [base, setBase] = useState('');
  const [preset, setPreset] = useState('recommended');
  const [passes, setPasses] = useState<Kind[]>([]);
  const [chosen, setChosen] = useState<string[]>([]);

  const folders = info?.folders ?? [];
  const folder = folders.find((f) => f.id === folderId) ?? folders.find((f) => !f.ended && f.access === 'write') ?? folders[0];
  const review = kind === 'review';
  useEffect(() => {
    void refreshWorkspace();
    void api<{ kinds: Kind[] }>('/api/teams/kinds').then((r) => setKinds(r.kinds), (err) => toast(messageOf(err)));
    void api<{ teams: SmallTeam[] }>('/api/teams').then((r) => setTeams(r.teams), () => undefined);
    void api<{ passes: Kind[] }>('/api/teams/passes').then((r) => setPasses(r.passes), () => undefined);
  }, []);
  const at = folder?.id ?? '';
  const lookSeq = useRef(0);
  const look = useCallback(async () => {
    const seq = ++lookSeq.current;
    if (!at) { setReady(null); setTrouble(''); return; }
    setReady(null);
    try {
      const got = await api<Ready>(`/api/teams/ready?folder=${encodeURIComponent(at)}&model=${encodeURIComponent(model)}`);
      if (seq !== lookSeq.current) return;
      setReady(got);
      setTrouble('');
    } catch (err) {
      if (seq !== lookSeq.current) return;
      setReady(null);
      setTrouble(messageOf(err));
    }
  }, [at, model]);
  // access, ended and cloud: what a button here may have changed
  useEffect(() => { void look(); return () => { lookSeq.current += 1; }; }, [look, folder?.access, folder?.ended, folder?.cloud_allowed]);
  useEffect(() => { setTests(null); setBring(null); }, [at]);

  const findings = (ready?.findings ?? []).filter((f) => !(review && ['read_only', 'team_there', 'no_tools'].includes(f.code)));
  const stops = findings.filter((f) => f.stops);
  const provider = providerOf(model || ready?.model || usual);
  const can = !!folder && !busy && !!ready && !stops.length && (review || !!goal.trim()) && (kind !== 'own' || !!lines.trim()) && (preset !== 'custom' || !review || chosen.length > 0);

  const fix = async (code: string, team?: string) => {
    if (!folder) return;
    if (code === 'team_there') { navigate('/app/agents/team/' + team); return; }
    if (code === 'not_top') { setAdding(true); return; }
    if (code === 'no_git' || code === 'no_commit') {
      const files = ready?.files;
      ask({
        title: code === 'no_git' ? 'Set up git here?' : 'Save the first version?', ok: code === 'no_git' ? 'Set up git' : 'Save it',
        text: `Git keeps versions of “${folder.name}” in a hidden folder inside it. The first version takes ${plural(files?.count ?? 0, 'file')}, without those that may hold secrets${files?.some.length ? `: ${files.some.slice(0, 8).join(', ')}${(files.count ?? 0) > 8 ? ' …' : ''}` : ''}. Nothing leaves this computer.`,
        run: async () => { await api('/api/teams/setup', 'POST', { folder: folder.id }); await look(); toast('Git is set up'); },
      });
      return;
    }
    try {
      if (code === 'expired') await setEnd(folder, Number(USUAL));
      else if (code === 'read_only') await setAccess(folder, 'write');
      else if (code === 'cloud_locked') { ask({ title: `Allow cloud models in “${folder.name}”?`, text: 'Agents that use a cloud model then send parts of the files in this folder to its company.', ok: 'Allow', run: async () => { await setCloud(folder, true); await look(); } }); return; }
      await look();
    } catch (err) { toast(messageOf(err)); }
  };

  const options = () => ({
    model, effort: effort || null, ...(mode ? { mode } : {}), at_once: Number(atOnce), ...is, unsaved: is.unsaved,
    tests: tests ?? ready?.tests ?? '', things: things.split('\n'),
    ...(bring === null ? {} : { bring: bring.split('\n') }),
    ...(limit ? { tokens: Number(limit) } : {}), ...(minutes ? { minutes: Number(minutes) } : {}),
  });
  const go = async (e: FormEvent) => {
    e.preventDefault();
    if (!can || !folder) return;
    setBusy(true);
    try {
      const made = await api<Team>('/api/teams', 'POST', review
        ? { kind, folder: folder.id, goal: goal.trim(), base: base.trim(), preset, passes: preset === 'custom' ? chosen : [], unsaved: is.unsaved, options: { model, effort: effort || null } }
        : { kind, folder: folder.id, goal: goal.trim(), options: options(), ...(kind === 'own' ? { tasks: lines.split('\n').map((l) => l.trim()).filter(Boolean) } : {}) });
      navigate('/app/agents/team/' + made.id);
    } catch (err) { toast(messageOf(err)); void look(); }
    finally { setBusy(false); }
  };
  const all = kinds.length ? [...kinds.slice(0, 2), REVIEW, ...kinds.slice(2)] : [];
  const check = (name: keyof typeof is, text: string) => <label className="small"><input type="checkbox" checked={is[name]} onChange={(e) => setIs({ ...is, [name]: e.target.checked })} /> {text}</label>;
  const automatic = ready?.mode ?? 'edits';
  const groups = groupModels(models);
  return (
    <div className="page page-wide" data-scroller="1">
      <div className="page-head-row roomy"><div><h1>Agents</h1><p className="muted">Several agents split the work, check each other, and show you one result. Your folder stays as it is until you take it.</p></div></div>
      <Who team />
      <NeedsYou />
      <WorkspaceNotice />
      {adding && <AddFolder onClose={() => setAdding(false)} onAdded={(f) => setFolder(f.id)} />}
      <form className="card stack" onSubmit={go} aria-label="Give a team a goal">
        <h2 className="card-title">Give a team a goal</h2>
        <div className="field"><label htmlFor="team-folder">Folder</label>
          <div className="row">
            <select id="team-folder" className="input" value={at} disabled={!folders.length} onChange={(e) => setFolder(e.target.value)}>
              {!folders.length && <option value="">{info ? 'Choose the folder of a project first' : 'Loading…'}</option>}
              {folders.map((f) => <option key={f.id} value={f.id}>{f.name}{f.ended ? ' (ended)' : f.access === 'write' ? '' : ' (read only)'}</option>)}
            </select>
            {info?.can_manage && <button className="btn" type="button" onClick={() => setAdding(true)}><Icon name="plus" size="sm" />Add</button>}
          </div></div>
        <div className="stack-sm" role="status" aria-label="Is the folder ready">
          {trouble && <p className="error small">{trouble}</p>}
          {folder && !ready && !trouble && <p className="small muted"><span className="spinner" /> Looking at the folder…</p>}
          {ready && !stops.length && <p className="small ready-line"><Icon name="check" size="sm" />Ready</p>}
          {findings.map((f) => (
            <div key={f.code} className={'ready-finding' + (f.stops ? ' stops' : '')}><span className="small">{f.text}</span>
              {f.code === 'unsaved' ? <label className="small"><input type="checkbox" checked={is.unsaved} onChange={(e) => setIs({ ...is, unsaved: e.target.checked })} /> Include them</label>
                : f.fix && info?.can_manage !== false && <button className="btn sm" type="button" onClick={() => void fix(f.code, f.team)}>{f.fix}</button>}</div>
          ))}
        </div>
        <GoalBox label={review ? 'What was the change for? (not required)' : 'What should be done?'} value={goal} change={setGoal} folder={at} needed={!review}
          placeholder={review ? 'The reviewers then also look at whether that is reached.' : 'Add a login page with tests and a section in the README'} />
        <fieldset className="kinds"><legend>Team</legend>
          {all.map((k) => <label key={k.id} className={k.id === kind ? 'on' : ''}><input type="radio" name="team-kind" checked={k.id === kind} onChange={() => setKind(k.id)} /><span><b>{k.name}</b><small className="muted">{k.about}</small></span></label>)}
        </fieldset>
        {kind === 'own' && <label className="field"><span>Tasks, one on each line</span><textarea className="input area" rows={4} maxLength={8000} value={lines} onChange={(e) => setLines(e.target.value)} placeholder={'Add the form and its page\nCheck the password on the server'} required /></label>}
        {review && <div className="stack-sm">
          <label className="field"><span>Compare with</span><input className="input" value={base} maxLength={200} placeholder="The last version. Or a branch, such as main" onChange={(e) => setBase(e.target.value)} /></label>
          <PassPicker passes={passes} preset={preset} setPreset={setPreset} chosen={chosen} setChosen={setChosen} />
        </div>}
        <details className="options"><summary>Options <span className="small muted">{labelOf(model || ready?.model || usual) || 'no model'} {provider ? `from ${provider}` : 'on this computer, one task at a time'}</span></summary>
          <div className="stack">
            <div className="agent-grid">
              <label className="field"><span>Model</span><select className="input" aria-label="Model of the team" value={model} onChange={(e) => setModel(e.target.value)}>
                <option value="">Automatic{ready?.model ? ` (${labelOf(ready.model)})` : ''}</option>
                {groups.map((g) => <optgroup key={g.provider} label={g.provider}>{g.models.map((m) => <option key={m} value={m}>{labelOf(m)}</option>)}</optgroup>)}</select></label>
              <EffortField model={model || usual} value={effort} change={setEffort} />
            </div>
            {!review && <>
              <label className="field"><span>How much agents ask</span><select className="input" value={mode} onChange={(e) => setMode(e.target.value)}>
                <option value="">Automatic ({MODES.find((m) => m[0] === automatic)?.[1]})</option>{MODES.map(([id, name]) => <option key={id} value={id}>{name}</option>)}</select>
                <small className="muted">{MODES.find((m) => m[0] === (mode || automatic))?.[2]}{!ready?.sandboxed && (mode || automatic) === 'auto' ? ' On this computer nothing fences commands in, so they still ask.' : ''}</small></label>
              <label className="field"><span>A task is done when this command passes</span><input className="input mono-input" value={tests ?? ready?.tests ?? ''} maxLength={300} placeholder="No tests, for example: npm test" onChange={(e) => setTests(e.target.value)} />
                {tests === null && ready?.tests && <small className="muted">Found in the project. It runs in the copies, and never without your start.</small>}</label>
              <div className="agent-grid">
                {provider && <label className="field"><span>Tasks at once</span><select className="input" value={atOnce} onChange={(e) => setAtOnce(e.target.value)}>{['1', '2', '3', '4', '5', '6'].map((n) => <option key={n}>{n}</option>)}</select></label>}
                <label className="field"><span>Most tokens</span><select className="input" value={limit} onChange={(e) => setLimit(e.target.value)}><option value="">{provider ? 'Automatic, by the number of tasks' : 'No limit on this computer'}</option><option value="500000">500,000</option><option value="2000000">2 million</option><option value="10000000">10 million</option><option value="0">No limit</option></select></label>
                <label className="field"><span>Longest time</span><select className="input" value={minutes} onChange={(e) => setMinutes(e.target.value)}><option value="">No limit</option><option value="30">30 minutes</option><option value="120">2 hours</option><option value="480">8 hours</option></select></label>
              </div>
              <div className="stack-sm">
                {check('second', 'A second agent reads each change')}
                {check('look', 'Let me look at each task before it is put together with the others')}
                {check('strict', 'Keep each task to its own files')}
                {check('one_test', 'Only one test at a time, for example when tests need the same port')}
                {check('web', 'Agents may ask to open web pages')}
              </div>
              <label className="field"><span>Bring along into the copies, one on each line</span><textarea className="input area mono-input" rows={2} value={bring ?? (ready?.bring ?? []).join('\n')} placeholder="What git leaves out and the tests need, such as node_modules" onChange={(e) => setBring(e.target.value)} /></label>
              <label className="field"><span>Things that only one test may use, one on each line</span><textarea className="input area" rows={2} value={things} placeholder="For example: the test database" onChange={(e) => setThings(e.target.value)} /></label>
            </>}
          </div>
        </details>
        <div className="row wrap space-between">
          <p className="small muted grow">{provider ? `${provider} gets parts of the files in this folder, and it costs tokens.` : 'The files stay on this computer. Tasks run one after the other.'}</p>
          <button className="btn primary" type="submit" disabled={!can}>{busy ? 'One moment…' : review ? 'Start the review' : kind === 'feature' ? 'Make a plan' : 'Show the tasks'}</button>
        </div>
      </form>
      {teams.length > 0 && <section aria-label="Your teams"><h2>Your teams</h2><div className="group">{teams.map((t) => (
        <button key={t.id} className="cell" type="button" onClick={() => navigate('/app/agents/team/' + t.id)}><Icon name="cpu" size="sm" />
          <span className="cell-main"><b>{t.name}</b><small>{t.folder.split(/[\\/]/).pop()}. {t.says}</small></span>
          {t.needs_you > 0 ? <span className="pill warn">Needs you {t.needs_you}</span> : <span className={'pill ' + (SMALL[t.state] ?? '')}>{t.state === 'running' && t.all > 0 ? `${t.done} of ${t.all}` : STATES[t.state]}</span>}</button>
      ))}</div></section>}
    </div>
  );
}

/** What a review looks at. */
export function PassPicker({ passes, preset, setPreset, chosen, setChosen }: { passes: Kind[]; preset: string; setPreset(p: string): void; chosen: string[]; setChosen(l: string[]): void }) {
  return (
    <div className="stack-sm">
      <div className="segments flat" role="radiogroup" aria-label="What is looked at">{[['quick', 'Quick'], ['recommended', 'Recommended'], ['all', 'All'], ['custom', 'Choose']].map(([id, name]) => <label key={id}><input type="radio" name="preset" checked={preset === id} onChange={() => setPreset(id!)} /><span>{name}</span></label>)}</div>
      <p className="small muted">{{ quick: 'Code and tests.', recommended: 'Code, tests, and what fits the changed files. The report says why each one was chosen.', all: 'All 12 questions. This takes the longest.', custom: 'Choose the questions yourself.' }[preset]}</p>
      {preset === 'custom' && <div className="pass-list">{passes.map((p) => <label key={p.id} className="small"><input type="checkbox" checked={chosen.includes(p.id)} onChange={(e) => setChosen(e.target.checked ? [...chosen, p.id] : chosen.filter((x) => x !== p.id))} /> <span><b>{p.name}</b> <span className="muted">{p.about}</span></span></label>)}</div>}
    </div>
  );
}
