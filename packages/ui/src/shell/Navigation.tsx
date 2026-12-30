import { useEffect, useMemo, useState, type MouseEvent } from 'react';
import type { Conversation, Project, SearchHit } from '../api/types';
import { convMenu } from '../features/ChatList';
import { PilotRow } from '../features/PilotParts';
import { projectMenu } from '../features/Projects';
import { readStored, store as keep, withoutPictures } from '../lib/util';
import { app, closeDrawer, navigate, openTab, searchMessages, tabOf, tabRoot, TABS, type Tab } from '../state/app';
import { useStore } from '../state/store';
import { needs } from '../state/team';
import { MenuButton, Modal } from './Dialogs';
import { Icon, type IconName } from './Icon';
import { Logo } from './Logo';

const LOOK: Record<Tab, { label: string; icon: IconName }> = {
  chats: { label: 'Chat', icon: 'chat-bubble' },
  projects: { label: 'Projects', icon: 'project-box' },
  code: { label: 'Code', icon: 'code-box' },
  artifacts: { label: 'Artifacts', icon: 'artifacts' },
};

const TOOLS: { to: string; icon: IconName; label: string }[] = [
  { to: '/app/history', icon: 'clock', label: 'History' },
  { to: '/app/planned', icon: 'refresh', label: 'Scheduled' },
  { to: '/app/plugins', icon: 'plug', label: 'Plugins' },
  { to: '/app/knowledge', icon: 'book', label: 'Knowledge' },
];
const FEW = 10; // recent chats before Show more
const PIN_COLORS = ['#a78bfa', '#94a3b8', '#f472b6', '#818cf8', '#60a5fa', '#fb923c', '#4ade80'];

function TabLink({ tab, current }: { tab: Tab; current: Tab | null }) {
  const waiting = useStore(needs, (s) => s.count);
  const go = (e: MouseEvent) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.button) return; // a new browser tab or window
    e.preventDefault();
    openTab(tab);
  };
  return (
    <a href={tabRoot(tab)} onClick={go} aria-current={tab === current ? 'page' : undefined}>
      <Icon name={LOOK[tab].icon} />
      <span className="tab-label">{LOOK[tab].label}</span>
      {tab === 'code' && waiting > 0 && <b className="badge" aria-label={`${waiting} ${waiting === 1 ? 'needs' : 'need'} you`}>{waiting}</b>}
    </a>
  );
}

/** Floats over the content on a phone. It gets smaller while the content moves down, as in iOS 26. */
export function TabBar() {
  const path = useStore(app, (s) => s.path);
  const current = tabOf(path);
  const [small, setSmall] = useState(false);
  useEffect(() => {
    setSmall(false);
    const seen = new WeakMap<EventTarget, number>();
    const onScroll = (e: Event) => {
      const el = e.target;
      if (!(el instanceof HTMLElement) || !el.dataset.scroller) return;
      const before = seen.get(el) ?? el.scrollTop;
      if (Math.abs(el.scrollTop - before) < 12 && el.scrollTop > 0) return;
      seen.set(el, el.scrollTop);
      setSmall(el.scrollTop > before && el.scrollTop > 40 && el.scrollHeight - el.scrollTop - el.clientHeight > 40);
    };
    document.addEventListener('scroll', onScroll, { capture: true, passive: true }); // scroll does not bubble
    return () => document.removeEventListener('scroll', onScroll, { capture: true });
  }, [path]);
  return <nav className={'tabbar' + (small ? ' small' : '')} aria-label="Main">{TABS.map((t) => <TabLink key={t} tab={t} current={current} />)}</nav>;
}

/** The same in the sidebar and in the menu that slides in. */
function DrawerContent({ inDrawer = false }: { inDrawer?: boolean }) {
  const convs = useStore(app, (s) => s.convs);
  const projects = useStore(app, (s) => s.projects);
  const path = useStore(app, (s) => s.path);
  const current = tabOf(path);
  const unread = useStore(app, (s) => s.unread);
  const [query, setQuery] = useState('');
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [pinnedOpen, setPinnedOpen] = useState(true);
  const [onlyProject, setOnlyProject] = useState(false);
  const [showAll, setShowAll] = useState(false);
  const [moreOpen, setMoreOpen] = useState(() => !readStored<boolean>('eai.moreClosed', false));

  const q = query.trim().toLowerCase();
  useEffect(() => {
    setHits([]);
    if (q.length < 3) return;
    let active = true;
    const timer = setTimeout(() => {
      searchMessages(q).then((found) => { if (active) setHits(found.slice(0, 6)); }, () => {});
    }, 240);
    return () => { active = false; clearTimeout(timer); };
  }, [q]);

  const pinnedProjects = useMemo(() => (projects ?? []).filter((p) => p.pinned_at && (!q || p.name.toLowerCase().includes(q))), [projects, q]);
  const unpinnedProjects = useMemo(() => (projects ?? []).filter((p) => !p.pinned_at && (!q || p.name.toLowerCase().includes(q))), [projects, q]);
  const pinnedConvs = useMemo(() => (convs ?? []).filter((c) => c.pinned_at && (!q || c.title.toLowerCase().includes(q))), [convs, q]);
  const recents = useMemo(() => (convs ?? []).filter((c) => !c.pinned_at && (!onlyProject || !!c.project_id) && (!q || c.title.toLowerCase().includes(q))), [convs, onlyProject, q]);
  const shown = showAll ? recents : recents.slice(0, FEW);
  const titles = useMemo(() => new Map((convs ?? []).map((c) => [c.id, c.title])), [convs]);

  const go = (to: string) => (e: MouseEvent) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.button) return;
    e.preventDefault();
    navigate(to);
  };

  const hasPinned = pinnedProjects.length > 0 || pinnedConvs.length > 0;

  return (
    <div className="drawer-inner">
      <div className="drawer-head">
        <a href="/app/" className="brand" onClick={go('/app/')}><Logo /></a>
        {inDrawer && <button className="circle-btn sm" type="button" aria-label="Close menu" onClick={closeDrawer}><Icon name="x" size="sm" /></button>}
      </div>

      {!inDrawer && (
        <nav className="side-tabs" aria-label="Main">
          {TABS.map((t) => <TabLink key={t} tab={t} current={current} />)}
        </nav>
      )}

      <div className="drawer-scroll" data-scroller="1">
        {hits.length > 0 && (
          <section className="drawer-sec">
            <div className="drawer-sec-head"><h2>Messages</h2></div>
            <ul className="drawer-list">
              {hits.map((h) => (
                <li key={h.id}>
                  <a href={'/app/c/' + h.conversation_id} className="drawer-row" onClick={go('/app/c/' + h.conversation_id)}>
                    <span className="cell-main">
                      <b>{titles.get(h.conversation_id) || 'Chat'}</b>
                      <small>{withoutPictures(h.content, '[picture]').replace(/\s+/g, ' ').slice(0, 80)}</small>
                    </span>
                  </a>
                </li>
              ))}
            </ul>
          </section>
        )}

        <section className="drawer-sec" aria-label="More">
          <button className="drawer-sec-head toggle-head" type="button" aria-expanded={moreOpen} onClick={() => { setMoreOpen(!moreOpen); keep('eai.moreClosed', moreOpen); }}>
            <h2>More</h2>
            <Icon name="chevron" size="xs" />
          </button>
          {moreOpen && (
            <ul className="drawer-list">
              {TOOLS.map(({ to, icon, label }) => (
                <li key={to}>
                  <a href={to} className="drawer-row" aria-current={path === to ? 'page' : undefined} onClick={go(to)}><Icon name={icon} size="sm" /><span className="conv-title">{label}</span></a>
                </li>
              ))}
              <li><PilotRow /></li>
              <li><a href="/app/more" className="drawer-row" aria-current={path === '/app/more' ? 'page' : undefined} onClick={go('/app/more')}><Icon name="grid" size="sm" /><span className="conv-title">All tools</span>{unread > 0 && <b className="badge" aria-label={`${unread} unread`}>{unread > 99 ? '99+' : unread}</b>}</a></li>
            </ul>
          )}
        </section>

        {hasPinned && (
          <section className="drawer-sec">
            <button className="drawer-sec-head toggle-head" type="button" aria-expanded={pinnedOpen} onClick={() => setPinnedOpen((v) => !v)}>
              <h2>Pinned</h2>
              <Icon name="chevron" size="xs" />
            </button>
            {pinnedOpen && (
              <ul className="drawer-list">
                {pinnedProjects.map((p: Project, i: number) => (
                  <li key={'pp-' + p.id}>
                    <a href={'/app/p/' + p.id} className="drawer-row" aria-current={path === '/app/p/' + p.id ? 'page' : undefined} onClick={go('/app/p/' + p.id)}>
                      <span className="pin-ic" style={{ color: p.color || PIN_COLORS[i % PIN_COLORS.length] }}><Icon name="project-box" size="sm" /></span>
                      <span className="conv-title">{p.name}</span>
                    </a>
                    <MenuButton label={'Options for ' + p.name} items={projectMenu(p)} />
                  </li>
                ))}
                {pinnedConvs.map((c: Conversation, i: number) => (
                  <li key={'pc-' + c.id}>
                    <a href={'/app/c/' + c.id} className="drawer-row" aria-current={path === '/app/c/' + c.id ? 'page' : undefined} onClick={go('/app/c/' + c.id)}>
                      <span className="pin-ic" style={{ color: PIN_COLORS[(i + 2) % PIN_COLORS.length] }}><Icon name="spark" size="sm" /></span>
                      <span className="conv-title">{c.title || 'New chat'}</span>
                      {c.generating && <span className="live-dot" role="img" aria-label="Replying" />}
                    </a>
                    <MenuButton label={'Options for ' + (c.title || 'chat')} items={convMenu(c)} />
                  </li>
                ))}
              </ul>
            )}
          </section>
        )}

        <section className="drawer-sec">
          <div className="drawer-sec-head">
            <h2>Projects</h2>
            <button className="icon-btn xs" type="button" aria-label="New project" onClick={() => app.set({ projectForm: {} })}><Icon name="plus" size="xs" /></button>
          </div>
          <ul className="drawer-list">
            {unpinnedProjects.map((p) => (
              <li key={p.id}>
                <a href={'/app/p/' + p.id} className="drawer-row" aria-current={path === '/app/p/' + p.id ? 'page' : undefined} onClick={go('/app/p/' + p.id)}>
                  <Icon name="project-box" size="sm" />
                  <span className="conv-title">{p.name}</span>
                </a>
                <MenuButton label={'Options for ' + p.name} items={projectMenu(p)} />
              </li>
            ))}
          </ul>
        </section>

        <section className="drawer-sec" aria-label="Recents">
          <div className="drawer-sec-head">
            <h2>Recents</h2>
            <button className={'icon-btn xs' + (onlyProject ? ' active' : '')} type="button" aria-label={onlyProject ? 'Show all recents' : 'Filter to project chats'} aria-pressed={onlyProject} title="Filter recents" onClick={() => setOnlyProject((v) => !v)}>
              <Icon name="filter" size="xs" />
            </button>
          </div>
          {convs === null ? (
            <p className="muted small pad-x" aria-busy="true">Loading…</p>
          ) : shown.length ? (
            <>
              <ul className="drawer-list">
                {shown.map((c) => (
                  <li key={c.id}>
                    <a href={'/app/c/' + c.id} className="drawer-row" aria-current={path === '/app/c/' + c.id ? 'page' : undefined} onClick={go('/app/c/' + c.id)}>
                      <span className="conv-title">{c.title || 'New chat'}</span>
                      {c.generating ? <span className="live-dot" role="img" aria-label="Replying" /> : c.project_id && <Icon name="project-box" size="xs" />}
                    </a>
                    <MenuButton label={'Options for ' + (c.title || 'chat')} items={convMenu(c)} />
                  </li>
                ))}
              </ul>
              <div className="row">
                {recents.length > FEW && (
                  <button className="show-more-btn" type="button" onClick={() => setShowAll((v) => !v)}>
                    {showAll ? 'Show less' : 'Show more'}
                  </button>
                )}
                <button className="show-more-btn" type="button" onClick={() => navigate('/app/history')}>All chats</button>
              </div>
            </>
          ) : (
            <p className="muted small pad-x">{q || onlyProject ? 'No matching chats.' : 'No chats yet.'}</p>
          )}
        </section>
      </div>

      <footer className="drawer-foot">
        <button className="circle-btn" type="button" aria-label="Settings" onClick={() => navigate('/app/settings')}><Icon name="gear" size="sm" /></button>
        <label className="drawer-search">
          <input type="search" placeholder="Search" aria-label="Search chats and projects" value={query} onChange={(e) => setQuery(e.target.value)} />
        </label>
        <button className="circle-action" type="button" aria-label="New chat" onClick={() => navigate('/app/new')}><Icon name="compose" size="sm" /></button>
      </footer>
    </div>
  );
}

export function Sidebar() {
  return <aside className="sidebar" aria-label="Navigation"><DrawerContent /></aside>;
}

/** The menu of a narrow window. As a dialog it keeps the keyboard inside, and gives it back to the button that opened it. */
export function Drawer() {
  const open = useStore(app, (s) => s.drawerOpen);
  if (!open) return null;
  return <Modal title="Navigation menu" onClose={closeDrawer} className="drawer-panel"><DrawerContent inDrawer /></Modal>;
}
