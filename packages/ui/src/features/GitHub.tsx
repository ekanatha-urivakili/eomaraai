import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { api, messageOf } from '../api/client';
import type { Folder, FolderAccess, GitHub, Pull, Repo } from '../api/types';
import { timeLeft, USUAL } from '../lib/access';
import { fileSize, shortDate } from '../lib/util';
import { Modal } from '../shell/Dialogs';
import { Icon } from '../shell/Icon';
import { SecretField } from '../shell/SecretField';
import { app, ask, navigate, toast } from '../state/app';
import { useStore } from '../state/store';
import { refreshWorkspace, removeFolder, setAccess, setEnd, workspace } from '../state/workspace';
import { WorkspaceNotice } from './Folders';
import { Failure, HowLong, OnlyHere, SubPage, useElsewhere } from './parts';

/** What an agent can start with in a repository. The person sees the goal, and can change it, before it runs. */
const TASKS = [
  ['Change and pull request', 'github-engineer', 'Look at the working style of this repository first. Then make this change on a new branch, run the tests, commit, push, and open a pull request: '],
  ['Unit tests', 'test-writer', 'Look at the working style of this repository first. Then write unit tests for the most important code that has none, in the way its other tests are written, and run them.'],
  ['Integration tests', 'test-writer', 'Look at the working style of this repository first. Then write integration tests for how its main parts work together, with its own test tools, and run them.'],
  ['Playwright tests', 'test-writer', 'Look at the working style of this repository first. Then write Playwright end-to-end tests for its most important path through the app. Find elements by role and label, and do not wait for fixed times. Run them if Playwright is installed, and say what is missing if not.'],
] as const;

/** GitHub: a connection with an end, repositories with an end, and what agents can do in them. */
export function GitHubPage() {
  const folders = useStore(workspace, (s) => s.info?.folders);
  const [info, setInfo] = useState<GitHub | null>(null);
  const [error, setError] = useState('');
  const [opening, setOpening] = useState(false);
  const elsewhere = useElsewhere();
  const load = useCallback(async () => {
    try { setInfo(await api<GitHub>('/api/github')); setError(''); } catch (err) { setError(messageOf(err)); }
  }, []);
  useEffect(() => {
    void load(); void refreshWorkspace();
    const timer = setInterval(() => { void load(); void refreshWorkspace(); }, 30_000); // the time that is left
    return () => clearInterval(timer);
  }, [load]);
  const mine = folders?.filter((f) => f.repo) ?? [];
  return (
    <SubPage title="GitHub" note="Work on repositories with agents, for a time that you choose. Nothing is committed, pushed or sent to GitHub before you have seen it and agreed.">
      {error && <Failure text={error} retry={() => void load()} />}
      <WorkspaceNotice />
      {info && !info.can_manage && <p className="muted">Only the admin account can connect GitHub, because the repositories are kept on the owner’s computer.</p>}
      {info?.can_manage && (info.connection ? <Connected info={info} changed={load} /> : elsewhere ? <OnlyHere what="Connecting GitHub works only at the computer itself, because it gives agents the key to your repositories." path="/app/github" /> : <Connect info={info} done={setInfo} />)}

      {(info?.connection || !!mine.length) && <section aria-label="Repositories">
        <div className="page-head-row">
          <div><h2>Repositories</h2><p className="muted small">Agents can use these until their time is over. The files stay on your computer after that.</p></div>
          {info?.connection && <button className="btn sm primary" type="button" onClick={() => setOpening(true)}><Icon name="plus" size="sm" />Open a repository</button>}
        </div>
        {mine.map((f) => <RepoCard key={f.id} folder={f} connected={!!info?.connection} />)}
        {!mine.length && <div className="card"><p className="muted">None yet. Open one to work on it, to review its pull requests, or to write tests.</p></div>}
      </section>}
      {opening && info && <OpenRepo place={info.place ?? ''} onClose={() => setOpening(false)} />}
    </SubPage>
  );
}

function Connect({ info, done }: { info: GitHub; done(info: GitHub): void }) {
  const [method, setMethod] = useState<'gh' | 'token'>(info.has_gh ? 'gh' : 'token');
  const [token, setToken] = useState('');
  const [hours, setHours] = useState<string>(USUAL);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const connect = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    setBusy(true); setError('');
    try { done(await api<GitHub>('/api/github/connect', 'POST', { method, token: method === 'token' ? token.trim() : undefined, hours: Number(hours) })); toast('GitHub is connected'); }
    catch (err) { setError(messageOf(err)); setBusy(false); }
  };
  return (
    <form className="card stack" aria-label="Connect GitHub" onSubmit={connect}>
      <div><h2 className="card-title">Connect GitHub</h2><p className="muted small">The connection ends by itself. It is used only for the repositories that you open here.</p></div>
      <fieldset className="choices" aria-label="How to connect">
        {info.has_gh && <label><input type="radio" name="method" checked={method === 'gh'} onChange={() => setMethod('gh')} /><span>With the sign-in of the program <code>gh</code> on this computer</span></label>}
        <label><input type="radio" name="method" checked={method === 'token'} onChange={() => setMethod('token')} /><span>With a token</span></label>
      </fieldset>
      {method === 'gh' ? <p className="muted small">This sign-in can open every repository of your account. Eomara AI does not store it. A token for single repositories is safer.</p> : <>
        <SecretField label="Token" what="token" value={token} onValue={setToken} autoComplete="off" required />
        <details className="small"><summary>How to make a token for single repositories</summary>
          <ol className="faq-steps">
            <li>Open <a href="https://github.com/settings/personal-access-tokens/new" target="_blank" rel="noopener noreferrer">Fine-grained tokens</a> on GitHub.</li>
            <li>Choose a short expiration, and only the repositories that you want to work on.</li>
            <li>Under Repository permissions, set Contents and Pull requests to Read and write, and Checks to Read-only if it is offered. For reviews without comments, Read-only is enough for all.</li>
            <li>Paste the token here. It is stored encrypted, and erased when the time is over.</li>
          </ol></details>
      </>}
      <HowLong label="How long" value={hours} change={setHours} />
      {error && <p className="error" role="alert">{error}</p>}
      <div><button className="btn primary" type="submit" disabled={busy || (method === 'token' && !token.trim())}>{busy ? 'Connecting…' : 'Connect'}</button></div>
    </form>
  );
}

function Connected({ info, changed }: { info: GitHub; changed(): Promise<void> }) {
  const c = info.connection!;
  const leave = () => ask({
    title: 'Disconnect GitHub?', ok: 'Disconnect', danger: true,
    text: 'Agents can no longer push or read pull requests. The key is erased here. Repositories that you opened stay on your computer, until you remove them.',
    run: async () => { await api('/api/github', 'DELETE'); await changed(); toast('GitHub is disconnected'); },
  });
  return (
    <section className="card stack" aria-label="Connection">
      <div className="row wrap space-between">
        <div className="chips"><span className="pill done">Connected</span><b>{c.login}</b><span className="chip">{c.method === 'gh' ? 'Sign-in of gh' : 'Token'}</span><span className="chip">{timeLeft(c.expires_at)}</span></div>
        <button className="btn sm danger" type="button" onClick={leave}>Disconnect</button>
      </div>
      {c.wide && <p className="muted small">This key can open every repository of the account. Eomara AI uses it only for those below. For less, connect with a fine-grained token.</p>}
    </section>
  );
}

function RepoCard({ folder: f, connected }: { folder: Folder; connected: boolean }) {
  const [pulls, setPulls] = useState<Pull[] | null>(null);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const look = async () => {
    setBusy(true); setError('');
    try { setPulls((await api<{ pulls: Pull[] }>('/api/github/pulls?folder=' + encodeURIComponent(f.id))).pulls); }
    catch (err) { setError(messageOf(err)); }
    finally { setBusy(false); }
  };
  const again = async () => { try { await setEnd(f, Number(USUAL)); toast(`Agents may use ${f.name} for 8 hours from now.`); } catch (err) { toast(messageOf(err)); } };
  const level = async (access: FolderAccess) => { try { await setAccess(f, access); } catch (err) { toast(messageOf(err)); } };
  const start = (agent: string, goal: string) => { app.set({ agentPreset: { agent, goal, folder: f.id } }); navigate('/app/agents'); };
  const review = (number: number) => { app.set({ reviewPreset: { folder: f.id, number } }); navigate('/app/code-review'); };
  return (
    <article className="card stack" aria-label={f.repo!}>
      <div className="row wrap space-between">
        <div className="chips"><h3 className="card-title">{f.repo}</h3>
          <span className={'chip' + (f.ended ? ' danger' : '')}>{timeLeft(f.expires_at)}</span>
          <span className="chip">{f.license ? (f.license === 'other' ? 'Licence: see its file' : `Licence: ${f.license}`) : 'No licence found'}</span></div>
        <div className="chips"><button className="btn sm" type="button" onClick={() => void again()}>{f.ended ? 'Allow for 8 hours' : '8 hours from now'}</button>
          <button className="icon-btn" type="button" aria-label={'Remove ' + f.repo} onClick={() => removeFolder(f)}><Icon name="trash" size="sm" /></button></div>
      </div>
      <p className="path muted">{f.path}</p>
      {f.license_note && <div className="callout warn" role="note"><Icon name="book" /><p className="small"><b>About the licence.</b> {f.license_note}</p></div>}
      {!f.ended && <>
        <label className="field">What agents may do<select className="input" value={f.access} onChange={(e) => void level(e.target.value as FolderAccess)}>
          <option value="read">Read only</option><option value="write">Read and change; you approve every change</option></select></label>
        <div className="stack-sm"><b className="small">Start an agent</b><div className="row wrap">
          {TASKS.map(([label, agent, goal]) => <button key={label} className="btn sm" type="button" onClick={() => start(agent, goal)}>{label}</button>)}</div></div>
        <div className="stack-sm">
          <div><button className="btn sm" type="button" disabled={busy || !connected} onClick={() => void look()}><Icon name="branch" size="sm" />{pulls ? 'Look again' : 'Show open pull requests'}</button></div>
          {!connected && <p className="muted small">Connect GitHub to see pull requests.</p>}
          {error && <p className="error" role="alert">{error}</p>}
          {pulls && !pulls.length && <p className="muted small">There is no open pull request.</p>}
          {!!pulls?.length && <ul className="pulls" aria-label={'Pull requests of ' + f.repo}>{pulls.map((p) => (
            <li key={p.number}><span className="cell-main"><b>{p.title}</b><small className="muted">#{p.number} by {p.author}, {p.from} into {p.to}, {shortDate(p.updated_at)}{p.draft ? ', draft' : ''}</small></span>
              <span className="row"><button className="btn sm" type="button" aria-label={`Review #${p.number}`} onClick={() => review(p.number)}>Review</button>
                {p.url.startsWith('https://') && <a className="icon-btn" href={p.url} target="_blank" rel="noopener noreferrer" aria-label={`Open #${p.number} on GitHub`}><Icon name="arrow-up-right" size="sm" /></a>}</span></li>
          ))}</ul>}
        </div>
      </>}
    </article>
  );
}

/** Choose a repository, then say what agents may do there and for how long. */
function OpenRepo({ place, onClose }: { place: string; onClose(): void }) {
  const folders = useStore(workspace, (s) => s.info?.folders) ?? [];
  const [list, setList] = useState<Repo[] | null>(null);
  const [name, setName] = useState('');
  const [access, setLevel] = useState<FolderAccess>('read');
  const [hours, setHours] = useState<string>(USUAL);
  const [linked, setLinked] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    let live = true;
    api<{ repos: Repo[] }>('/api/github/repos').then((d) => { if (live) setList(d.repos); }, (err) => { if (live) { setList([]); setError(messageOf(err)); } });
    return () => { live = false; };
  }, []);
  const chosen = list?.find((r) => r.name === name.trim());
  const shown = chosen ? [] : (list ?? []).filter((r) => r.name.toLowerCase().includes(name.trim().toLowerCase())).slice(0, 30);
  const open = async (e: FormEvent) => {
    e.preventDefault();
    if (busy || !name.trim()) return;
    setBusy(true); setError('');
    try {
      const got = await api<{ folder: Folder; can_push: boolean }>('/api/github/repos', 'POST', { repo: name.trim(), access, hours: Number(hours), folder_id: linked || undefined });
      await refreshWorkspace();
      toast(got.can_push || access === 'read' ? `${got.folder.repo} is ready` : `${got.folder.repo} is ready. You cannot push to it with this key.`);
      onClose();
    } catch (err) { setError(messageOf(err)); setBusy(false); }
  };
  return (
    <Modal title="Open a repository" onClose={onClose}>
      <form className="dlg" onSubmit={open}>
        <h2>Open a repository</h2>
        <label className="field">Repository<input className="input" value={name} required autoCapitalize="none" autoCorrect="off" spellCheck={false} placeholder="owner/name, or its address" onChange={(e) => setName(e.target.value)} /></label>
        {!list && <p className="muted small" aria-busy="true"><span className="spinner" /> Asking GitHub for your repositories…</p>}
        {!!shown.length && <div className="group folder-list">{shown.map((r) => (
          <button key={r.name} className="cell" type="button" onClick={() => setName(r.name)}><Icon name="branch" size="sm" /><span className="cell-main"><b>{r.name}</b><small>{[r.private ? 'Private' : 'Public', r.about].filter(Boolean).join(', ')}</small></span></button>))}</div>}
        {chosen && <p className="muted small">{[chosen.private ? 'Private' : 'Public', fileSize(chosen.kb * 1024), chosen.license && chosen.license !== 'NOASSERTION' ? `licence ${chosen.license}` : 'no known licence', chosen.can_push ? '' : 'you cannot push to it'].filter(Boolean).join(', ')}</p>}
        <label className="field">Where<select className="input" value={linked} onChange={(e) => setLinked(e.target.value)}>
          <option value="">Download it</option>{folders.filter((f) => !f.repo && !f.ended).map((f) => <option key={f.id} value={f.id}>I have it already: {f.name}</option>)}</select></label>
        {!linked && place && <p className="path muted">{place}</p>}
        <fieldset className="choices" aria-label="What agents may do there">
          <label><input type="radio" name="access" checked={access === 'read'} onChange={() => setLevel('read')} /><span>Read only, for reviews and questions</span></label>
          <label><input type="radio" name="access" checked={access === 'write'} onChange={() => setLevel('write')} /><span>Read and change; you approve every change</span></label>
        </fieldset>
        <HowLong label="How long" value={hours} change={setHours} />
        {error && <p className="error" role="alert">{error}</p>}
        <div className="dlg-foot"><button className="btn" type="button" onClick={onClose}>Cancel</button>
          <button className="btn primary" type="submit" disabled={busy || !name.trim()}>{busy ? (linked ? 'Opening…' : 'Downloading…') : 'Open'}</button></div>
      </form>
    </Modal>
  );
}
