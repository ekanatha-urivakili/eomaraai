import { useCallback, useEffect, useMemo, useState, type MouseEvent } from 'react';
import { messageOf } from '../api/client';
import type { Conversation } from '../api/types';
import { byDay, matching, NO_FILTERS, type Filters, type Span, type State } from '../lib/history';
import { MenuButton } from '../shell/Dialogs';
import { Icon } from '../shell/Icon';
import { app, beforeLeaving, loadConvs, navigate, openDrawer } from '../state/app';
import { createStore, useStore } from '../state/store';
import { convMenu } from './ChatList';
import { Failure } from './parts';

const STATES: [State, string][] = [['all', 'All'], ['active', 'Active'], ['pinned', 'Pinned'], ['archived', 'Archived']];
const SPANS: [Span, string][] = [['any', 'Any time'], ['today', 'Today'], ['week', 'Last 7 days'], ['month', 'Last 30 days'], ['older', 'Older than 30 days']];
const MANY = 100; // chats before Show more

/** Kept while a chat is open, so that going back shows the same list. */
const filters = createStore<Filters>(NO_FILTERS);
beforeLeaving(() => filters.set(NO_FILTERS));

/** Every chat of the person, also the archived ones. */
export function History() {
  const active = useStore(app, (s) => s.convs);
  const projects = useStore(app, (s) => s.projects);
  const path = useStore(app, (s) => s.path);
  const f = useStore(filters, (s) => s);
  const [archived, setArchived] = useState<Conversation[] | null>(null);
  const [error, setError] = useState('');
  const [most, setMost] = useState(MANY);
  const change = (patch: Partial<Filters>) => { filters.set(patch); setMost(MANY); };

  useEffect(() => { if (path === '/app/archive') filters.set({ ...NO_FILTERS, state: 'archived' }); }, [path]); // the address of the earlier page
  const load = useCallback(() => loadConvs(true).then((list) => { setArchived(list); setError(''); }, (err) => setError(messageOf(err))), []);
  useEffect(() => { void load(); }, [load, active]); // each change of a chat brings a new list of the active ones

  const names = useMemo(() => new Map((projects ?? []).map((p) => [p.id, p.name])), [projects]);
  const loading = active === null || (archived === null && !error);
  const found = useMemo(() => matching([...(archived ?? []), ...(active ?? [])], f), [archived, active, f]);
  const days = useMemo(() => byDay(found.slice(0, most)), [found, most]);
  const filtered = !!f.words.trim() || f.state !== 'all' || !!f.project || f.span !== 'any';
  const open = (c: Conversation) => (e: MouseEvent) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.button) return;
    e.preventDefault();
    navigate('/app/c/' + c.id);
  };

  return (
    <div className="page page-wide chat-history" data-scroller="1">
      <header className="history-head">
        <button className="circle-btn only-narrow" type="button" aria-label="Open menu" onClick={openDrawer}><Icon name="menu-2" /></button>
        <h1 className="grow">History</h1>
        <button className="btn sm" type="button" onClick={() => navigate('/app/new')}><Icon name="compose" size="sm" />New chat</button>
      </header>
      <div className="history-filters" role="search" aria-label="Filter chats">
        <label className="search"><Icon name="search" size="sm" /><input type="search" placeholder="Search titles" aria-label="Search chat titles" value={f.words} onChange={(e) => change({ words: e.target.value })} /></label>
        <div className="segments flat" role="radiogroup" aria-label="Show">
          {STATES.map(([id, label]) => <label key={id}><input type="radio" name="history-state" checked={f.state === id} onChange={() => change({ state: id })} /><span>{label}</span></label>)}
        </div>
        <select className="access" aria-label="Project" value={f.project} onChange={(e) => change({ project: e.target.value })}>
          <option value="">All projects</option>
          <option value="none">No project</option>
          {(projects ?? []).map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
        </select>
        <select className="access" aria-label="Time" value={f.span} onChange={(e) => change({ span: e.target.value as Span })}>
          {SPANS.map(([id, label]) => <option key={id} value={id}>{label}</option>)}
        </select>
      </div>
      {error && <Failure text={'Archived chats could not be loaded: ' + error} retry={() => void load()} />}
      <div className="history-count">
        <p className="muted small" role="status">{loading ? 'Loading…' : `${found.length} ${found.length === 1 ? 'chat' : 'chats'}`}</p>
        {filtered && <button className="link-btn" type="button" onClick={() => change(NO_FILTERS)}>Clear filters</button>}
      </div>
      {!loading && !found.length && <div className="card"><p className="muted">{filtered ? 'No matching chats.' : 'No chats yet.'}</p></div>}
      {!loading && days.map(({ day, chats }) => (
        <section key={day} aria-label={day}>
          <h2>{day}</h2>
          <ul className="group history-list">
            {chats.map((c) => (
              <li key={c.id}>
                <a href={'/app/c/' + c.id} className="history-row" onClick={open(c)}>
                  <Icon name={c.archived ? 'archive' : c.pinned_at ? 'pin' : 'chat-bubble'} size="sm" />
                  <span className="conv-title">{c.title || 'New chat'}</span>
                  {c.generating && <span className="live-dot" role="img" aria-label="Replying" />}
                  {c.project_id && names.has(c.project_id) && <span className="chip">{names.get(c.project_id)}</span>}
                  {c.pinned_at && <span className="chip">Pinned</span>}
                  {c.archived && <span className="chip">Archived</span>}
                </a>
                <MenuButton label={'Options for ' + (c.title || 'chat')} items={convMenu(c)} />
              </li>
            ))}
          </ul>
        </section>
      ))}
      {!loading && found.length > most && <button className="btn sm" type="button" onClick={() => setMost((n) => n + MANY)}>Show more</button>}
    </div>
  );
}
