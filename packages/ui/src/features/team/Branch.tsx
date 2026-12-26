import { useEffect, useState, type FormEvent } from 'react';
import { api, messageOf } from '../../api/client';
import { Modal } from '../../shell/Dialogs';
import { app, navigate } from '../../state/app';
import { plural, type Team } from '../../state/team';
import { workspace } from '../../state/workspace';
import type { Do } from './TeamPage';

interface Look { name: string; author: string; digest: string; commits: { n: number | null; message: string; files: number }[] }

/** The result as a branch with one commit for each task. The person sees and changes every word before anything is made. */
export function Branch({ team, act, close }: { team: Team; act: Do; close(): void }) {
  const [look, setLook] = useState<Look | null>(null);
  const [name, setName] = useState('');
  const [words, setWords] = useState<string[]>([]);
  const [made, setMade] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    api<Look>(`/api/teams/${team.id}/branch`).then((l) => { setLook(l); setName(l.name); setWords(l.commits.map((c) => c.message)); }, (e) => setError(messageOf(e)));
  }, [team.id]);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy || !look) return;
    setBusy(true); setError('');
    try { await act.raw('/branch', { name: name.trim(), digest: look.digest, messages: words }); setMade(name.trim()); }
    catch (err) { setError(messageOf(err)); }
    setBusy(false);
  };
  const pull = () => {
    const folder = workspace.get().info?.folders.find((f) => f.path === team.folder.path);
    app.set({ agentPreset: { agent: 'github-engineer', goal: `Push the branch ${made} and open a pull request for it. It has one commit for each task of this goal:\n\n${team.goal}`, folder: folder?.id } });
    navigate('/app/agents');
  };
  return (
    <Modal title="Make a branch" onClose={close} className="wide-dialog">
      {made ? <div className="dlg"><h2>The branch is there</h2>
        <p><code>{made}</code> has {plural(look?.commits.length ?? 0, 'commit')}. It is only on this computer, and your folder is as it was.</p>
        <p className="small muted">An agent can send it to GitHub and open a pull request. It asks you before each of these steps.</p>
        <div className="dlg-foot"><button className="btn" type="button" onClick={pull}>Open a pull request…</button><button className="btn primary" type="button" autoFocus onClick={close}>Done</button></div></div>
        : <form className="dlg" onSubmit={submit}><h2>Make a branch</h2>
          <p className="muted">One commit for each task, so that others can read them one by one. Your folder and its branch stay as they are.</p>
          {look && <>
            <label className="field"><span>Name of the branch</span><input className="input mono-input" value={name} maxLength={200} onChange={(e) => setName(e.target.value)} required autoFocus /></label>
            <ol className="commit-list">{look.commits.map((c, i) => <li key={i}><label className="field"><span>{c.n ? `Task ${c.n}` : i === 0 ? 'What you had not committed when the team began' : 'What came last'}, {plural(c.files, 'file')}</span>
              <input className="input" value={words[i] ?? ''} maxLength={2000} required onChange={(e) => setWords(words.map((w, k) => k === i ? e.target.value : w))} /></label></li>)}</ol>
            <p className="small muted">By {look.author}. It stays on this computer. No hooks run, and nothing is signed.</p></>}
          {!look && !error && <p className="muted" aria-busy="true"><span className="spinner" /> Loading…</p>}
          {error && <p className="error" role="alert">{error}</p>}
          <div className="dlg-foot"><button className="btn" type="button" onClick={close}>Cancel</button><button className="btn primary" type="submit" disabled={busy || !look}>Make the branch</button></div>
        </form>}
    </Modal>
  );
}
