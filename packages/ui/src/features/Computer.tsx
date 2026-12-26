import { useCallback, useEffect, useState } from 'react';
import { api, messageOf } from '../api/client';
import type { HostInfo } from '../api/types';
import { toast } from '../state/app';
import { Failure, OnlyHere, SubPage, useElsewhere } from './parts';

/** What the app can set up on the computer that it runs on. */
export function Computer() {
  const [info, setInfo] = useState<HostInfo | null>(null);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState('');
  const load = useCallback(async () => { try { setInfo(await api<HostInfo>('/api/host')); setError(''); } catch (err) { setError(messageOf(err)); } }, []);
  const elsewhere = useElsewhere();
  useEffect(() => { if (!elsewhere) void load(); }, [load, elsewhere]);
  const act = async (id: string, path: string, body: object, said: string) => {
    setBusy(id);
    try { await api(path, 'POST', body); toast(said); await load(); } catch (err) { toast(messageOf(err)); } finally { setBusy(''); }
  };
  return (
    <SubPage title="Editor and command line" note="Use the same agents, models and keys in VS Code and in your terminal.">
      {error && <Failure text={error} retry={() => void load()} />}
      <OnlyHere what="Installing the extension and the command works only at the computer itself, because it starts programs there." path="/app/computer" />
      {!info && !error && !elsewhere && <p className="muted" aria-busy="true"><span className="spinner" /> Looking for editors…</p>}
      {info && <>
        <h2>Editor extension</h2>
        <div className="group">
          {info.editors.map((e) => <div key={e.id} className="cell"><span className="cell-main"><b>{e.name}</b><small>{!e.installed ? 'The extension is not installed' : e.outdated ? `Version ${e.installed} is installed. This app has version ${info.version}` : `Version ${e.installed} of the extension is installed`}</small></span>
            <button className="btn sm primary" type="button" disabled={!!busy || !info.extension} onClick={() => void act(e.id, '/api/host/extension', { editor: e.id }, `Installed. Reload the window of ${e.name} if it is open.`)}>{busy === e.id ? 'Installing…' : e.outdated ? `Update to ${info.version}` : e.installed ? 'Install again' : 'Install'}</button></div>)}
          {!info.editors.length && <div className="cell muted">No VS Code, Cursor or VSCodium was found on this computer.</div>}
        </div>
        {info.extension && <p className="muted small">When the app is updated, it updates the extension in each editor that has it. There is no marketplace in between.</p>}
        {!info.extension && <p className="muted small">The extension is not part of this build. Run <code>npm run package</code> in <code>apps/vscode</code>.</p>}
        <h2>Command line</h2>
        <div className="group"><div className="cell"><span className="cell-main"><b>eomara</b><small>{info.cli.installed ? `${info.cli.path}. It is updated with the app` : 'Chat, reviews and agents in your terminal'}</small></span>
          <button className="btn sm primary" type="button" disabled={!!busy || info.cli.installed} onClick={() => void act('cli', '/api/host/cli', {}, 'Installed. Open a new terminal and run: eomara')}>{info.cli.installed ? 'Installed' : 'Install'}</button></div></div>
        {info.cli.installed && !info.cli.on_path && info.os !== 'windows' && <p className="muted small">If your terminal does not find it, add this line to <code>~/.zshrc</code>: <code>export PATH="$HOME/.local/bin:$PATH"</code></p>}
        {!info.sandbox && <div className="callout warn" role="note"><p className="small">This system has no fence for commands of agents. Read each command before you approve it, because it can reach all your files.</p></div>}
      </>}
    </SubPage>
  );
}
