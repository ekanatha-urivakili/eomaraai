import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { api, messageOf } from '../api/client';
import type { CodeOverview, CodeSession } from '../api/types';
import { shortDate } from '../lib/util';
import { MenuButton } from '../shell/Dialogs';
import { Icon } from '../shell/Icon';
import { app, navigate, openDrawer, toast } from '../state/app';
import { useStore } from '../state/store';
import { Failure } from './parts';
import { NeedsYou } from './team/bits';

export function CodeHub() {
  const [data, setData] = useState<CodeOverview | null>(null);
  const [error, setError] = useState('');
  const [query, setQuery] = useState('');
  const [searching, setSearching] = useState(false);
  const [goal, setGoal] = useState('');
  const [folder, setFolder] = useState('');
  const [pickingFolder, setPickingFolder] = useState(false);
  const user = useStore(app, (s) => s.user?.id);

  const load = useCallback(async () => {
    setError('');
    try {
      const got = await api<CodeOverview>('/api/code/overview');
      if (app.get().user?.id === user) setData(got); // another profile can be open by now
    } catch (err) {
      setError(messageOf(err));
    }
  }, [user]);
  useEffect(() => { setData(null); void load(); }, [load]);

  const needle = query.trim().toLowerCase();
  const sessions = (data?.sessions ?? []).filter((s) => !needle || (s.title + ' ' + s.subtitle).toLowerCase().includes(needle));
  const activeFolder = data?.folders.find((f) => f.id === folder) ?? data?.folders[0];

  const openSession = (s: CodeSession) => {
    if (s.kind === 'team') {
      navigate('/app/agents/team/' + s.id);
    } else if (s.kind === 'plan') {
      navigate('/app/plans/' + s.id);
    } else {
      app.set({ agentRun: s.id });
      navigate('/app/agents');
    }
  };

  const startSession = (e: FormEvent) => {
    e.preventDefault();
    const text = goal.trim();
    if (!text) return;
    app.set({ agentPreset: { agent: 'engineer', goal: text, folder: activeFolder?.id } });
    setGoal('');
    navigate('/app/agents');
    toast('Review the folder and approval mode before starting.');
  };

  return (
    <section className="hub code-hub" aria-label="Code">
      <header className="hub-bar">
        <button className="circle-btn only-narrow" type="button" aria-label="Open menu" onClick={openDrawer}><Icon name="menu-2" /></button>
        <span className="grow" />
        <div className="pill-group">
          <button className="pill-icon-btn" type="button" aria-label="Search sessions" aria-pressed={searching} onClick={() => { setSearching(!searching); setQuery(''); }}><Icon name="search" size="sm" /></button>
          <MenuButton label="Code options" items={[
            { label: 'Plans', icon: 'check', run: () => navigate('/app/plans') },
            { label: 'Agents workspace', icon: 'cpu', run: () => navigate('/app/agents') },
            { label: 'Start an agent team', icon: 'branch', run: () => navigate('/app/agents/team') },
            { label: 'Project changes & terminal', icon: 'code-box', run: () => navigate('/app/work') },
            { label: 'Code review', icon: 'file', run: () => navigate('/app/code-review') },
            { label: 'GitHub repositories', icon: 'globe', run: () => navigate('/app/github') },
          ]} />
        </div>
      </header>

      <div className="hub-scroll" data-scroller="1">
        <div className="hub-inner">
          <h1 className="hub-title">Code</h1>
          {searching && (
            <label className="hub-search">
              <Icon name="search" size="sm" />
              <input type="search" placeholder="Filter coding sessions" value={query} onChange={(e) => setQuery(e.target.value)} autoFocus />
            </label>
          )}
          {error && <Failure text={error} retry={() => void load()} />}
          <NeedsYou />

          <section className="hub-section" aria-label="Devices">
            <h2 className="hub-label">Devices</h2>
            <button className="device-row" type="button" aria-expanded={pickingFolder} onClick={() => setPickingFolder((v) => !v)}>
              <span className="device-ic">
                <Icon name="laptop" />
                {data && !error && <i className="status-dot online" role="img" aria-label="Online" />}
              </span>
              <span className="cell-main">
                <b>{data?.device.name || 'This computer'}</b>
                <small>{activeFolder ? `Folder: ${activeFolder.name}` : data ? `${data.device.os} · Eomara AI ${data.device.version}` : 'Local'}</small>
              </span>
              <Icon name="chevrons-ud" size="sm" />
            </button>
            {pickingFolder && (
              <div className="device-folders">
                {(data?.folders ?? []).length ? (
                  data!.folders.map((f) => (
                    <button key={f.id} type="button" className={'folder-chip' + (f.id === activeFolder?.id ? ' active' : '')} onClick={() => { setFolder(f.id); setPickingFolder(false); }}>
                      <Icon name="folder" size="sm" />
                      <span className="grow">{f.name}</span>
                      <small className="muted">{f.access}</small>
                    </button>
                  ))
                ) : (
                  <button type="button" className="folder-chip" onClick={() => navigate('/app/agents')}>
                    <Icon name="plus" size="sm" /><span>Add a workspace folder in Agents</span>
                  </button>
                )}
              </div>
            )}
          </section>

          <section className="hub-section" aria-label="Recent sessions">
            <div className="hub-sec-head">
              <h2 className="hub-label">Recent sessions</h2>
              <div className="row">
                <button className="link-btn small" type="button" onClick={() => navigate('/app/plans')}>Plans</button>
                <button className="link-btn small" type="button" onClick={() => navigate('/app/agents')}>All runs</button>
              </div>
            </div>
            {data === null && !error ? (
              <p className="muted" aria-busy="true">Loading…</p>
            ) : sessions.length ? (
              <ul className="session-list">
                {sessions.map((s) => (
                  <li key={`${s.kind}-${s.id}`}>
                    <button className="session-row" type="button" onClick={() => openSession(s)}>
                      <span className="cell-main">
                        <b>{s.title}</b>
                        <small>{s.subtitle} · {shortDate(s.updated_at)}</small>
                      </span>
                      <span className={'session-ring ' + s.state} aria-hidden="true" />
                    </button>
                  </li>
                ))}
              </ul>
            ) : (
              <div className="empty-card">
                <p className="muted">{needle ? 'No matching coding sessions.' : 'No coding sessions yet. Start one below to run a local coding agent with approval.'}</p>
              </div>
            )}
          </section>
        </div>
      </div>

      <form className="hub-composer" onSubmit={startSession}>
        <button className="composer-plus" type="button" aria-label="Choose workspace folder" onClick={() => setPickingFolder((v) => !v)}><Icon name="plus" /></button>
        <input className="hub-input" type="text" value={goal} placeholder="Start a coding session" aria-label="Start a coding session" onChange={(e) => setGoal(e.target.value)} />
        <button className="circle-action" type="submit" aria-label="Start coding session" disabled={!goal.trim()}><Icon name="arrow-up" /></button>
      </form>
    </section>
  );
}
