import { useEffect, useMemo, useRef, useState, type FormEvent, type MouseEvent } from 'react';
import { api, messageOf } from '../api/client';
import type { Conversation, Folder, Project, Workspace } from '../api/types';
import { shortDate } from '../lib/util';
import { MenuButton, Modal } from '../shell/Dialogs';
import { Icon } from '../shell/Icon';
import { app, changeConv, deleteProject, navigate, openDrawer, saveProject, toast, toggleProjectPin, type ProjectForm } from '../state/app';
import { useStore } from '../state/store';
import { convMenu } from './ChatList';
import { Documents } from './Space';

/** A press opens the page here. With a key held, the browser opens it in a tab or window of its own. */
const go = (path: string) => (e: MouseEvent) => { if (e.metaKey || e.ctrlKey || e.shiftKey || e.button) return; e.preventDefault(); navigate(path); };

export const projectMenu = (p: Project) => [
  { label: 'New chat', icon: 'compose' as const, run: () => navigate(`/app/p/${p.id}/new`) },
  { label: p.pinned_at ? 'Unpin' : 'Pin', icon: 'pin' as const, run: () => void toggleProjectPin(p) },
  { label: 'Edit project', icon: 'pencil' as const, run: () => app.set({ projectForm: { project: p } }) },
  { label: 'Delete', icon: 'trash' as const, danger: true, run: () => deleteProject(p) },
];

export function ProjectsHub() {
  const projects = useStore(app, (s) => s.projects);
  const convs = useStore(app, (s) => s.convs);
  const [query, setQuery] = useState('');
  const [searching, setSearching] = useState(false);

  const q = query.trim().toLowerCase();
  const filtered = useMemo(() => (projects ?? []).filter((p) => !q || (p.name + ' ' + p.description).toLowerCase().includes(q)), [projects, q]);
  const pinned = filtered.filter((p) => p.pinned_at);
  const rest = filtered.filter((p) => !p.pinned_at);
  const countOf = (id: string) => (convs ?? []).filter((c) => c.project_id === id).length;

  return (
    <section className="hub projects-hub" aria-label="Projects">
      <header className="hub-bar">
        <button className="circle-btn only-narrow" type="button" aria-label="Open menu" onClick={openDrawer}><Icon name="menu-2" /></button>
        <span className="grow" />
        <div className="pill-group">
          <button className="pill-icon-btn" type="button" aria-label="Search projects" aria-pressed={searching} onClick={() => { setSearching(!searching); setQuery(''); }}><Icon name="search" size="sm" /></button>
          <button className="pill-icon-btn" type="button" aria-label="New project" onClick={() => app.set({ projectForm: {} })}><Icon name="plus" size="sm" /></button>
        </div>
      </header>

      <div className="hub-scroll" data-scroller="1">
        <div className="hub-inner">
          <h1 className="hub-title">Projects</h1>
          {searching && (
            <label className="hub-search">
              <Icon name="search" size="sm" />
              <input type="search" placeholder="Search projects" value={query} onChange={(e) => setQuery(e.target.value)} autoFocus />
            </label>
          )}

          {projects === null ? (
            <p className="muted" aria-busy="true">Loading…</p>
          ) : !filtered.length ? (
            <div className="empty-card">
              <p className="muted">{q ? 'No matching projects.' : 'Group related chats, instructions, files, and local workspace folders into a project.'}</p>
              <button className="btn sm primary" type="button" onClick={() => app.set({ projectForm: {} })}><Icon name="plus" size="sm" />New project</button>
            </div>
          ) : (
            <>
              {pinned.length > 0 && (
                <section className="hub-section" aria-label="Pinned projects">
                  <h2 className="hub-label">Pinned</h2>
                  <div className="project-card-grid">
                    {pinned.map((p) => <ProjectCard key={p.id} project={p} chats={countOf(p.id)} />)}
                  </div>
                </section>
              )}
              {rest.length > 0 && (
                <section className="hub-section" aria-label="All projects">
                  {pinned.length > 0 && <h2 className="hub-label">All projects</h2>}
                  <div className="project-card-grid">
                    {rest.map((p) => <ProjectCard key={p.id} project={p} chats={countOf(p.id)} />)}
                  </div>
                </section>
              )}
            </>
          )}
        </div>
      </div>

      <button className="fab" type="button" aria-label="New project" onClick={() => app.set({ projectForm: {} })}>
        <Icon name="plus" />
      </button>
    </section>
  );
}

function ProjectCard({ project, chats }: { project: Project; chats: number }) {
  return (
    <a className="project-card" href={'/app/p/' + project.id} onClick={go('/app/p/' + project.id)}>
      <span className="project-card-top">
        <span className="project-card-ic"><Icon name="project-box" size="sm" /></span>
        <span className="grow" />
        {project.pinned_at && <Icon name="pin" size="xs" />}
      </span>
      <b>{project.name}</b>
      <small className="muted">{project.description || project.folder_name || project.repo_url || `${chats} ${chats === 1 ? 'chat' : 'chats'}`}</small>
    </a>
  );
}

export function ProjectPage({ id }: { id: string }) {
  const projects = useStore(app, (s) => s.projects);
  const convs = useStore(app, (s) => s.convs);
  const filesRef = useRef<HTMLDivElement>(null);
  const [showFiles, setShowFiles] = useState(false);
  const chats = useMemo(() => (convs ?? []).filter((c) => c.project_id === id), [convs, id]);
  const project = projects?.find((p) => p.id === id);

  if (!project) {
    return (
      <div className="page" data-scroller="1">
        {projects ? (
          <div className="notice" role="alert">
            <p>This project no longer exists.</p>
            <button className="btn" type="button" onClick={() => navigate('/app/projects', true)}>Back to projects</button>
          </div>
        ) : (
          <span className="spinner" role="img" aria-label="Loading" />
        )}
      </div>
    );
  }

  return (
    <section className="hub project-detail" aria-label={project.name}>
      <header className="hub-bar">
        <button className="circle-btn" type="button" aria-label="Back to projects" onClick={() => navigate('/app/projects')}>
          <Icon name="arrow-left" size="sm" />
        </button>
        <h1 className="bar-title">{project.name}</h1>
        <div className="pill-group">
          <button className={'pill-icon-btn' + (project.pinned_at ? ' active' : '')} type="button" aria-label={project.pinned_at ? 'Unpin project' : 'Pin project'} aria-pressed={!!project.pinned_at} onClick={() => void toggleProjectPin(project)}>
            <Icon name="pin" size="sm" />
          </button>
          <MenuButton label={'Options for ' + project.name} items={projectMenu(project)} />
        </div>
      </header>

      <div className="hub-scroll" data-scroller="1">
        <div className="hub-inner">
          <button className="project-info-card" type="button" onClick={() => app.set({ projectForm: { project } })}>
            <span className="info-line">
              <Icon name="info" size="sm" />
              <span>{project.repo_url || project.description || 'Add a repository URL or description'}</span>
            </span>
            <span className="info-line muted">
              <Icon name="folder" size="sm" />
              <span>{project.folder_name ? `Linked to files in ${project.folder_name}` : 'Link a local workspace folder'}</span>
            </span>
          </button>

          <div className="action-trio" role="group" aria-label="Project tools">
            <button className="trio-card" type="button" onClick={() => app.set({ projectForm: { project } })}>
              <Icon name="pencil" />
              <span>Instructions</span>
            </button>
            <button className={'trio-card' + (showFiles ? ' active' : '')} type="button" aria-pressed={showFiles} onClick={() => { setShowFiles((v) => !v); setTimeout(() => filesRef.current?.scrollIntoView({ behavior: 'smooth', block: 'nearest' }), 50); }}>
              <Icon name="file" />
              <span>Files{project.file_count ? ` (${project.file_count})` : ''}</span>
            </button>
            <button className="trio-card" type="button" onClick={() => navigate('/app/memory')}>
              <Icon name="brain" />
              <span>Memory</span>
            </button>
          </div>

          <section className="hub-section" aria-label="Chats of the project">
            <h2 className="hub-label">Recents</h2>
            {chats.length ? (
              <ul className="project-recents">
                {chats.map((c) => (
                  <li key={c.id}>
                    <a className="recent-row" href={'/app/c/' + c.id} onClick={go('/app/c/' + c.id)}>
                      <span className="conv-title">{c.title || 'New chat'}</span>
                      {c.generating ? <span className="live-dot" role="img" aria-label="Replying" /> : <time className="muted small" dateTime={c.updated_at}>{shortDate(c.updated_at)}</time>}
                    </a>
                    <MenuButton label={'Options for ' + (c.title || 'chat')} items={convMenu(c)} />
                  </li>
                ))}
              </ul>
            ) : (
              <div className="empty-card">
                <p className="muted">No chats yet. Start one with +, or choose “Move to project” in the options of a chat.</p>
              </div>
            )}
          </section>

          <div ref={filesRef} hidden={!showFiles}>
            <Documents project={id} />
          </div>
        </div>
      </div>

      <button className="fab" type="button" aria-label={'New chat in ' + project.name} onClick={() => navigate(`/app/p/${id}/new`)}>
        <Icon name="plus" />
      </button>
    </section>
  );
}

export function ProjectDialog({ form }: { form: ProjectForm }) {
  const { project, done } = form;
  const [name, setName] = useState(project?.name ?? '');
  const [description, setDescription] = useState(project?.description ?? '');
  const [instructions, setInstructions] = useState(project?.instructions ?? '');
  const [repoUrl, setRepoUrl] = useState(project?.repo_url ?? '');
  const [folderId, setFolderId] = useState(project?.folder_id ?? '');
  const [pinned, setPinned] = useState(!!project?.pinned_at);
  const [folders, setFolders] = useState<Folder[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  useEffect(() => {
    api<Workspace>('/api/workspace').then((w) => setFolders(w.folders ?? []), () => {});
  }, []);

  const close = () => app.set({ projectForm: null });
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy || !name.trim()) return;
    setBusy(true);
    try {
      const saved = await saveProject(
        {
          name: name.trim(),
          description: description.trim(),
          instructions: instructions.trim(),
          repo_url: repoUrl.trim(),
          folder_id: folderId,
          pinned,
        },
        project,
      );
      close();
      if (done) done(saved); else if (!project) navigate('/app/p/' + saved.id);
    } catch (err) { setError(messageOf(err)); setBusy(false); }
  };
  const title = project ? 'Edit project' : 'New project';
  return (
    <Modal title={title} onClose={close}>
      <form className="dlg" onSubmit={submit}>
        <h2>{title}</h2>
        <label className="field">Name<input className="input" value={name} onChange={(e) => setName(e.target.value)} maxLength={80} required autoFocus /></label>
        <label className="field">Description<input className="input" value={description} onChange={(e) => setDescription(e.target.value)} maxLength={400} placeholder="Optional" /></label>
        <label className="field">Repository URL<input className="input" value={repoUrl} onChange={(e) => setRepoUrl(e.target.value)} maxLength={300} placeholder="https://github.com/org/repo (optional)" /></label>
        {folders.length > 0 && (
          <label className="field">Linked workspace folder
            <select className="input" value={folderId} onChange={(e) => setFolderId(e.target.value)}>
              <option value="">None</option>
              {folders.map((f) => <option key={f.id} value={f.id}>{f.name} ({f.path})</option>)}
            </select>
          </label>
        )}
        <label className="field">Instructions<textarea className="input area" rows={4} value={instructions} onChange={(e) => setInstructions(e.target.value)} maxLength={3000} placeholder="Optional. Sent with every chat in this project." /></label>
        <label className="check-row"><input type="checkbox" checked={pinned} onChange={(e) => setPinned(e.target.checked)} /><span>Pin in navigation drawer</span></label>
        {error && <p className="error" role="alert">{error}</p>}
        <div className="dlg-foot"><button className="btn" type="button" onClick={close}>Cancel</button><button className="btn primary" type="submit" disabled={busy || !name.trim()}>Save</button></div>
      </form>
    </Modal>
  );
}

export function MoveDialog({ conv }: { conv: Conversation }) {
  const projects = useStore(app, (s) => s.projects) ?? [];
  const close = () => app.set({ moving: null });
  const move = async (to: string, name = '') => {
    close();
    if (to !== (conv.project_id ?? '') && await changeConv(conv, { project_id: to })) toast(to ? `Moved to ${name}` : 'Taken out of the project');
  };
  const choice = (id: string, name: string) => (
    <button key={id} type="button" aria-current={id === (conv.project_id ?? '') ? 'true' : undefined} onClick={() => void move(id, name)}>
      <Icon name={id ? 'project-box' : 'x'} /><span className="grow">{name}</span>{id === (conv.project_id ?? '') && <Icon name="check" size="sm" />}
    </button>
  );
  return (
    <Modal title="Move to project" onClose={close} className="sheet">
      {choice('', 'No project')}
      {projects.map((p) => choice(p.id, p.name))}
      <button type="button" onClick={() => { close(); app.set({ projectForm: { done: (p) => void move(p.id, p.name) } }); }}><Icon name="plus" />New project</button>
      <button type="button" className="cancel" onClick={close}>Cancel</button>
    </Modal>
  );
}
