import { useEffect, useRef, useState, type ComponentType } from 'react';
import { Agents } from '../features/Agents';
import { ArtifactsHub } from '../features/ArtifactsHub';
import { Auth } from '../features/Auth';
import { ChatView } from '../features/ChatView';
import { CodeHub } from '../features/CodeHub';
import { Create } from '../features/Create';
import { Dot } from '../features/Dot';
import { Guide } from '../features/Guide';
import { History } from '../features/History';
import { More } from '../features/More';
import { PilotBar } from '../features/PilotParts';
import { ProjectPage, ProjectsHub } from '../features/Projects';
import { Reminder } from '../features/Reminder';
import { Space } from '../features/Space';
import { NewVersion } from '../features/Updates';
import { applyUpdate } from '../pwa';
import { app, hideToast, routeOf, sharedToken, start, type Route } from '../state/app';
import { chat } from '../state/chat';
import { useStore } from '../state/store';
import { Dialogs } from './Dialogs';
import { later } from './later';
import { Logo } from './Logo';
import { Drawer, Sidebar, TabBar } from './Navigation';

// Seldom opened, so they do not make the start slower.
const Code = later(() => import('../features/Code').then((m) => m.Code));
const GitHub = later(() => import('../features/GitHub').then((m) => m.GitHubPage));
const Models = later(() => import('../features/Models').then((m) => m.Models));
const Work = later(() => import('../features/Work').then((m) => m.Work));
const Planned = later(() => import('../features/Planned').then((m) => m.Planned));
const Computer = later(() => import('../features/Computer').then((m) => m.Computer));
const Data = later(() => import('../features/Data').then((m) => m.Data));
const Inbox = later(() => import('../features/Inbox').then((m) => m.Inbox));
const Jobs = later(() => import('../features/Jobs').then((m) => m.Jobs));
const Memory = later(() => import('../features/Memory').then((m) => m.MemoryPage));
const Knowledge = later(() => import('../features/Knowledge').then((m) => m.KnowledgePage));
const Pilot = later(() => import('../features/Pilot').then((m) => m.PilotPage));
const Logs = later(() => import('../features/Logs').then((m) => m.Logs));
const Plugins = later(() => import('../features/Plugins').then((m) => m.Plugins));
const TeamStart = later(() => import('../features/team/Start').then((m) => m.Start));
const TeamPage = later<{ id: string; card: number }>(() => import('../features/team/TeamPage').then((m) => m.TeamPage));
const Plans = later<{ id: string }>(() => import('../features/Plans').then((m) => m.Plans));
const Security = later(() => import('../features/Security').then((m) => m.Security));
const Settings = later(() => import('../features/Settings').then((m) => m.Settings));
const Shared = later<{ token: string }>(() => import('../features/Shared').then((m) => m.Shared));

const PAGES: Partial<Record<NonNullable<Route['page']>, ComponentType>> = {
  guide: Guide, 'code-review': Code, models: Models, dot: Dot, plugins: Plugins, logs: Logs, settings: Settings,
  security: Security, data: Data, inbox: Inbox, jobs: Jobs, work: Work, planned: Planned, computer: Computer,
  github: GitHub, memory: Memory, knowledge: Knowledge, pilot: Pilot, space: Space, more: More, create: Create, history: History,
};

export function App() {
  const phase = useStore(app, (s) => s.phase);
  const toastText = useStore(app, (s) => s.toast);
  const stays = useStore(app, (s) => s.prefs.keep_popups);
  const toastRef = useRef<HTMLDivElement>(null);
  const [token] = useState(sharedToken);
  useEffect(() => {
    const el = toastRef.current as (HTMLDivElement & { showPopover?: () => void; hidePopover?: () => void }) | null;
    if (!el || typeof el.showPopover !== 'function') return;
    try {
      if (toastText) el.showPopover();
      else if (el.matches(':popover-open')) el.hidePopover?.();
    } catch { /* ignore unsupported or state errors */ }
  }, [toastText]);
  return (
    <>
      {token ? <Shared token={token} /> : phase === 'ready' ? <Shell /> : phase === 'signed-out' ? <Auth /> : <Waiting phase={phase} />}
      <Dialogs />
      <div ref={toastRef} popover="manual" className={'toast' + (toastText ? ' show' : '') + (stays ? ' stays' : '')} role="status">{toastText}{stays && toastText && <button type="button" onClick={hideToast}>Close</button>}</div>
    </>
  );
}

function Shell() {
  const route = routeOf(useStore(app, (s) => s.path));
  const Page = route.page ? PAGES[route.page] : undefined;
  const inChat = route.tab === 'chats' && !route.page;
  const hideTabBar = route.page === 'settings' || route.page === 'pilot';
  useEffect(() => { document.getElementById('main')?.focus({ preventScroll: true }); }, [route.tab, route.page, route.project, route.team, route.chat]);
  if (route.page === 'pilot' && (route.section === 'small' || route.section === 'live')) {
    return <main id="main" className={route.section === 'small' ? 'pilot-small' : 'pilot-live-shell'} tabIndex={-1}><PilotBar /><Pilot /></main>; // the bar shows nothing here, and notices when Pilot is switched off elsewhere
  }
  return (
    <div className={'app' + (inChat && route.chat && route.chat !== 'new' && route.chat !== 'temporary' ? ' in-chat' : '')}>
      <Sidebar />
      <Drawer />
      <main id="main" tabIndex={-1}>
        <UpdateBanner />
        <NewVersion />
        <PilotBar />
        <Reminder />
        {route.page === 'agents' ? (route.team === undefined ? <Agents /> : route.team ? <TeamPage key={route.team} id={route.team} card={route.card ?? 0} /> : <TeamStart />)
          : route.page === 'plans' ? <Plans id={route.plan ?? ''} />
          : Page ? <Page />
          : route.tab === 'chats' ? <div className="chat-slot"><ChatView id={route.chat === 'new' || route.chat === 'temporary' ? '' : route.chat ?? ''} project={route.project} temporary={route.chat === 'temporary'} /></div>
          : route.tab === 'projects' ? (route.project ? <ProjectPage key={route.project} id={route.project} /> : <ProjectsHub />)
          : route.tab === 'code' ? <CodeHub />
          : route.tab === 'artifacts' ? <ArtifactsHub />
          : <More />}
      </main>
      {!hideTabBar && <TabBar />}
    </div>
  );
}

function UpdateBanner() {
  const ready = useStore(app, (s) => s.updateReady);
  const busy = useStore(chat, (s) => s.busy);
  const jobs = useStore(app, (s) => s.jobs);
  if (!ready || busy || jobs) return null;
  return <div className="banner" role="status"><span>A new version is ready.</span><button className="btn sm" type="button" onClick={applyUpdate}>Reload</button></div>;
}

function Waiting({ phase }: { phase: 'starting' | 'unreachable' | 'no-accounts' }) {
  useEffect(() => {
    if (phase !== 'unreachable') return;
    const timer = setInterval(() => { if (!document.hidden) void start(); }, 5000);
    return () => clearInterval(timer);
  }, [phase]);
  if (phase === 'starting') return <div className="waiting" aria-busy="true"><Logo /><span className="spinner" role="img" aria-label="Starting" /></div>;
  return (
    <main className="waiting">
      <Logo />
      {phase === 'unreachable' ? <>
        <h1>Your Mac cannot be reached</h1>
        <p>Eomara AI runs on your Mac. Check that it is awake, that the app is started, and that this device is online. This page connects by itself.</p>
        {/* A full load, because a sign-in page of the tunnel can only show itself that way. */}
        <button className="btn primary" type="button" onClick={() => location.reload()}>Try again</button>
      </> : <>
        <h1>The engine has no accounts</h1>
        <p>Start it again with ./start.sh, and look at what it prints.</p>
        <button className="btn primary" type="button" onClick={() => location.reload()}>Try again</button>
      </>}
    </main>
  );
}
