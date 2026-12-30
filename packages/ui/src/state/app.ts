import { ApiError, actAs, api, messageOf, whenSignedOut } from '../api/client';
import type { Conversation, HandedOn, ModelList, Plugin, Project, SearchHit, Skill, User } from '../api/types';
import { readStored, store as keep } from '../lib/util';
import { CALM, type Wellbeing } from '../lib/wellbeing';
import { createStore } from './store';

export interface Prefs {
  color_mode: string; theme: string; high_contrast: string; accent: string; bg_color: string; fg_color: string;
  font_size: string; font_family: string; default_model: string; send_on_enter: boolean; expand_thinking: boolean;
  effort: string; work_efforts: Record<string, string>; // empty: what the model does by itself
  transcript: string; response_font: string; width: string; motion: string; keep_popups: boolean; scroll_on_send: boolean; single_keys: boolean;
  code_light: string; code_dark: string; code_font: string; code_size: string;
  greet: boolean; branch_prefix: string; agent_copy: boolean; agent_workflow: boolean;
  [other: string]: unknown; // settings that only the classic page knows are kept when this app saves
}
const DEFAULT_PREFS: Prefs = {
  color_mode: 'system', theme: 'default', high_contrast: 'system', accent: 'default', bg_color: '', fg_color: '',
  font_size: 'medium', font_family: 'system', default_model: '', send_on_enter: true, expand_thinking: false,
  effort: '', work_efforts: {}, transcript: '', response_font: 'system', width: 'normal', motion: 'system', keep_popups: false, scroll_on_send: true, single_keys: false,
  code_light: 'default', code_dark: 'default', code_font: 'system', code_size: '13', greet: true, branch_prefix: '', agent_copy: false, agent_workflow: false,
};
/** How much of the work a chat or a task shows. focus: only answers. verbose: everything, opened. */
export type Transcript = 'focus' | 'normal' | 'thinking' | 'verbose';
export const transcriptOf = (p: Prefs): Transcript => ((['focus', 'normal', 'thinking', 'verbose'] as string[]).includes(p.transcript) ? p.transcript as Transcript : p.expand_thinking ? 'thinking' : 'normal');
export const showTranscript = (view: Transcript) => setPrefs({ transcript: view, expand_thinking: view === 'thinking' || view === 'verbose' });

export interface Instructions { enabled: boolean; about: string; style: string }
export interface Voice { voice_name: string; rate: number; auto_send: boolean; read_replies: boolean }
/** facts: keep and use facts. chats: look into earlier chats. cloud: also for models in a cloud. */
export interface Remember { facts: boolean; chats: boolean; cloud: boolean }
export interface Alerts { agent_approvals: boolean; completion_toasts: boolean; agent_done: boolean; planned_tasks: boolean; reviews: boolean }
/** Websites that agents do not open, and no picture is fetched from. */
export interface Sites { blocked: string[] }
/** The settings besides the preferences. Each is one document at the gateway, and is saved as a whole. */
interface Docs { instructions: Instructions; voice: Voice; notifications: Alerts; memory: Remember; wellbeing: Wellbeing; sites: Sites }
const DEFAULT_DOCS: Docs = {
  instructions: { enabled: false, about: '', style: '' }, voice: { voice_name: '', rate: 1, auto_send: false, read_replies: false },
  notifications: { agent_approvals: true, completion_toasts: true, agent_done: true, planned_tasks: true, reviews: true }, memory: { facts: true, chats: true, cloud: false },
  wellbeing: CALM, sites: { blocked: [] },
};

export interface Ask { title: string; text: string; ok: string; danger?: boolean; input?: string; run(value: string): Promise<void> | void }
export interface Picture { src: string; alt: string }
/** from: the task begins with this result. The title is only shown here. */
export interface AgentPreset { agent: string; goal: string; folder?: string; workflow?: boolean; from?: HandedOn & { title: string } }
export interface ReviewPreset { folder: string; number: number }
/** Without a project, the form makes a new one. */
export interface ProjectForm { project?: Project; done?(saved: Project): void }
export interface ModelGroup { provider: string; models: string[] }

interface AppState extends Docs {
  phase: 'starting' | 'signed-out' | 'ready' | 'unreachable' | 'no-accounts';
  user: User | null; name: string; work: string; prefs: Prefs; // work: what the person does, in their words
  settings: 'loading' | 'ready' | 'failed'; // the name, the preferences and the documents of the account
  models: ModelList | null; skills: Skill[];
  convs: Conversation[] | null; unread: number;
  projects: Project[] | null;
  canPost: boolean; // Buffer is connected and may be used
  path: string; updateReady: boolean;
  toast: string; ask: Ask | null; picture: Picture | null; editingVideo: Picture | null; shareId: string;
  posting: Picture | null; moving: Conversation | null; projectForm: ProjectForm | null;
  agentPreset: AgentPreset | null; agentRun: string; reviewPreset: ReviewPreset | null;
  signInAs: string; // the locked profile that somebody wants to open
  pilotGoal: string; // a request for Pilot that was written in a chat
  jobs: number; // pictures and videos being made, in any chat; a reload would end them
  drawerOpen: boolean; // the menu that slides in on a narrow window
}

export const app = createStore<AppState>({
  phase: 'starting', user: null, name: '', work: '', prefs: { ...DEFAULT_PREFS, ...readStored<Partial<Prefs>>('eai.prefs', {}) },
  settings: 'loading', ...DEFAULT_DOCS, models: null, skills: [], convs: null, unread: 0, projects: null, canPost: false,
  path: location.pathname, updateReady: false, toast: '', ask: null, picture: null, editingVideo: null, shareId: '', posting: null, moving: null, projectForm: null,
  agentPreset: null, agentRun: '', reviewPreset: null, pilotGoal: '', signInAs: '', jobs: 0, drawerOpen: false,
});

export const openDrawer = () => app.set({ drawerOpen: true });
export const closeDrawer = () => app.set({ drawerOpen: false });

// ---- Messages to the person ----

let toastTimer = 0;
export function toast(text: string): void {
  clearTimeout(toastTimer);
  app.set({ toast: text });
  if (!app.get().prefs.keep_popups) toastTimer = window.setTimeout(hideToast, 3600);
}
export const hideToast = () => app.set({ toast: '' });
export const ask = (question: Ask) => app.set({ ask: question });
export const openPicture = (picture: Picture) => app.set({ picture });
export const openVideoEditor = (editingVideo: Picture) => app.set({ editingVideo });

// ---- Addresses ----

export const TABS = ['chats', 'projects', 'code', 'artifacts'] as const;
export type Tab = (typeof TABS)[number];
export const tabRoot = (tab: Tab) => (tab === 'chats' ? '/app/' : `/app/${tab}`);

const MORE = ['guide', 'dot', 'plugins', 'logs', 'settings', 'security', 'data', 'inbox', 'jobs', 'code-review', 'models', 'work', 'planned', 'plans', 'computer', 'github', 'memory', 'knowledge', 'pilot', 'space', 'more', 'create', 'agents'] as const; // pages that are no tab of their own
export type Route = { tab: Tab; chat?: string; project?: string; page?: 'history' | (typeof MORE)[number]; section?: string; team?: string; card?: number; plan?: string }; // section: of the settings. chat: an id, 'new' or 'temporary'. team: empty for the page that starts one
const ID = /^[0-9A-Za-z-]{1,64}$/;
export function routeOf(path: string): Route {
  const [first = '', second = '', third = '', fourth = ''] = path.replace(/^\/app\/?/, '').split('/');
  if (first === 'new' || first === 'temporary') return { tab: 'chats', chat: first };
  if (first === 'c' && ID.test(second)) return { tab: 'chats', chat: second };
  if (first === 'projects') return { tab: 'projects' };
  if (first === 'p' && ID.test(second)) return third === 'new' ? { tab: 'chats', chat: 'new', project: second } : { tab: 'projects', project: second };
  if (first === 'code' && !second) return { tab: 'code' };
  if (first === 'agents' && second === 'team') return { tab: 'code', page: 'agents', team: ID.test(third) ? third : '', card: Number(fourth) || 0 };
  if (first === 'agents') return { tab: 'code', page: 'agents' };
  if (first === 'plans') return { tab: 'code', page: 'plans', plan: ID.test(second) ? second : '' };
  if (first === 'artifacts') return { tab: 'artifacts' };
  if (first === 'create') return { tab: 'artifacts', page: 'create' };
  if (first === 'history' || first === 'archive') return { tab: 'chats', page: 'history' };
  if (first === 'connect') return { tab: 'chats', page: 'plugins' }; // Buffer sends the browser back here
  const page = MORE.find((name) => name === first);
  if (page === 'pilot' && (second === 'small' || second === 'live')) return { tab: 'chats', page, section: second }; // the compact desktop window or full-screen live particle screen
  if (page === 'settings' && ID.test(second)) return { tab: 'chats', page, section: second };
  if (page) return { tab: 'chats', page };
  return { tab: (TABS as readonly string[]).includes(first) ? first as Tab : 'chats' };
}

/** The secret of a shared chat. It is after the #, so that it is never sent with a request for the page. */
export const sharedToken = () => (location.pathname === '/app/shared' ? location.hash.slice(1) : '');

const lastPath = new Map<Tab, string>();
/** The tab that a page belongs to, or none: the settings, Dot and other tools are opened from every tab. */
export function tabOf(path: string): Tab | null {
  const { tab, page } = routeOf(path);
  return tab === 'chats' && page ? null : tab;
}
function remember(path: string): void {
  const tab = tabOf(path);
  if (tab) lastPath.set(tab, path);
}
export function navigate(path: string, replace = false): void {
  if (path !== location.pathname) history[replace ? 'replaceState' : 'pushState'](null, '', path);
  remember(path);
  app.set({ path, drawerOpen: false });
}
/** Opens the form for agents with a result. The goal stays empty, because it has to be the words of the person. */
export function continueWithAgent(from: HandedOn & { title: string }, folder?: string): void {
  app.set({ agentPreset: { agent: 'engineer', goal: '', folder, from } });
  navigate('/app/agents');
}
/** A tab opens where it was left. A tap on the current tab goes to its first screen. */
export function openTab(tab: Tab): void {
  navigate(tab === tabOf(app.get().path) ? tabRoot(tab) : lastPath.get(tab) ?? tabRoot(tab));
}
window.addEventListener('popstate', () => { remember(location.pathname); app.set({ path: location.pathname, drawerOpen: false }); });

// ---- Appearance ----

const dark = matchMedia('(prefers-color-scheme: dark)');
const contrast = matchMedia('(prefers-contrast: more)');
const oneOf = (value: string, allowed: string[], fallback: string) => (allowed.includes(value) ? value : fallback);
export function applyPrefs(): void {
  const p = app.get().prefs;
  const root = document.documentElement;
  const mode = oneOf(p.color_mode, ['light', 'dark'], dark.matches ? 'dark' : 'light');
  root.dataset.theme = oneOf(p.theme, ['midnight'], mode);
  root.dataset.contrast = oneOf(p.high_contrast, ['on', 'off'], contrast.matches ? 'on' : 'off');
  root.dataset.accent = p.accent;
  root.dataset.font = p.font_size;
  root.dataset.family = p.font_family;
  root.dataset.response = p.response_font;
  root.dataset.width = p.width;
  root.dataset.motion = p.motion;
  root.dataset.code = ['dark', 'midnight'].includes(root.dataset.theme) ? p.code_dark : p.code_light;
  root.dataset.codeFont = p.code_font;
  root.style.setProperty('--code-fs', oneOf(String(p.code_size), ['12', '13', '14', '16', '18'], '13') + 'px');
  for (const [name, value] of [['--bg', p.bg_color], ['--text', p.fg_color]] as const) {
    if (/^#[0-9a-f]{6}$/i.test(value)) root.style.setProperty(name, value); else root.style.removeProperty(name);
  }
  const bar = getComputedStyle(root).getPropertyValue('--bg').trim();
  for (const meta of document.querySelectorAll('meta[name="theme-color"]')) meta.setAttribute('content', bar);
  // iOS reads this when the app is put on the home screen.
  const night = ['dark', 'midnight'].includes(root.dataset.theme);
  document.querySelector('link[rel="apple-touch-icon"]')?.setAttribute('href', `/app/icons/apple-touch-icon${night ? '-dark' : ''}.png`);
}
for (const query of [dark, contrast]) query.addEventListener('change', applyPrefs);

/**
 * Reads what the account holds. Saving writes a whole document, so before this has arrived it would erase what the
 * page does not know yet: the settings page waits for it, and a preference chosen earlier is kept in `early`.
 */
let early: Partial<Prefs> = {};
/** quiet: the page stays as it is meanwhile. */
export async function loadSettings(quiet = false): Promise<boolean> {
  const user = app.get().user?.id;
  if (!quiet) app.set({ settings: 'loading' });
  const got = await api<{ settings?: { preferences?: Partial<Prefs>; profile?: { display_name?: string; work?: string } } & Partial<{ [K in keyof Docs]: Partial<Docs[K]> }> }>('/api/settings').catch(() => null);
  if (app.get().user?.id !== user) return false; // signed out meanwhile
  if (!got) { if (!quiet) app.set({ settings: 'failed' }); return false; }
  const saved = got.settings;
  app.set({
    settings: 'ready', prefs: { ...DEFAULT_PREFS, ...saved?.preferences, ...early } as Prefs, name: saved?.profile?.display_name ?? '', work: saved?.profile?.work ?? '',
    instructions: { ...DEFAULT_DOCS.instructions, ...saved?.instructions },
    voice: { ...DEFAULT_DOCS.voice, ...saved?.voice },
    notifications: { ...DEFAULT_DOCS.notifications, ...saved?.notifications },
    memory: { ...DEFAULT_DOCS.memory, ...saved?.memory },
    wellbeing: { ...DEFAULT_DOCS.wellbeing, ...saved?.wellbeing },
    sites: { ...DEFAULT_DOCS.sites, ...saved?.sites },
  });
  applyPrefs();
  keep('eai.prefs', app.get().prefs);
  if (Object.keys(early).length) { early = {}; savePrefs(); }
  return true;
}

let saveTimer = 0;
export function setPrefs(patch: Partial<Prefs>): void {
  app.set((s) => ({ prefs: { ...s.prefs, ...patch } as Prefs }));
  applyPrefs();
  keep('eai.prefs', app.get().prefs);
  if (app.get().settings === 'ready') { savePrefs(); return; }
  early = { ...early, ...patch };
  if (app.get().settings === 'failed') void loadSettings().then((ok) => { if (!ok) toast('Could not save this in your account.'); });
}
function savePrefs(): void {
  clearTimeout(saveTimer);
  saveTimer = window.setTimeout(() => {
    api('/api/settings', 'PUT', { preferences: app.get().prefs }).catch((err) => toast('Could not save: ' + messageOf(err)));
  }, 300);
}

const docQueue = new Map<string, Promise<void>>();
export function saveDoc<K extends keyof Docs>(name: K, value: Docs[K]): Promise<void> {
  const prev = app.get()[name];
  app.set({ [name]: value });
  const run = (docQueue.get(name) ?? Promise.resolve()).catch(() => {}).then(async () => {
    try {
      const saved = await api<{ settings?: Partial<{ [P in keyof Docs]: Partial<Docs[P]> }> }>('/api/settings', 'PUT', { [name]: value });
      if (saved?.settings?.[name] && app.get()[name] === value) {
        app.set({ [name]: { ...DEFAULT_DOCS[name], ...saved.settings[name] } });
      }
    } catch (err) {
      if (app.get()[name] === value) app.set({ [name]: prev });
      throw err;
    }
  });
  docQueue.set(name, run);
  return run;
}
export async function saveProfile(name: string, work: string): Promise<void> {
  await api('/api/settings', 'PUT', { profile: { display_name: name, work } });
  app.set({ name, work });
}

// ---- Models ----

export function currentModel(): string {
  const { models, prefs } = app.get();
  if (models?.models.includes(prefs.default_model)) return prefs.default_model;
  return models?.default || models?.models[0] || '';
}
export const installed = (model: string) => app.get().models?.installed.find((m) => m.name === model);
/** The company that gets the messages. Empty for a model on this machine. */
export const providerOf = (model: string) => installed(model)?.provider ?? '';
export const labelOf = (model: string) => (providerOf(model) ? model.slice(model.indexOf('/') + 1) : model);
export function groupModels(models: ModelList | null): ModelGroup[] {
  const list = models?.models ?? [];
  const providers = new Map((models?.installed ?? []).map((m) => [m.name, m.provider ?? '']));
  const groups = new Map<string, string[]>();
  for (const name of list) {
    const provider = providers.get(name) || 'Local (Ollama)';
    const bucket = groups.get(provider);
    if (bucket) bucket.push(name);
    else groups.set(provider, [name]);
  }
  return [...groups.entries()]
    .sort(([a], [b]) => Number(a !== 'Local (Ollama)') - Number(b !== 'Local (Ollama)') || a.localeCompare(b))
    .map(([provider, names]) => ({ provider, models: names }));
}
export function modelCan(model: string, what: string): boolean {
  const caps = installed(model)?.capabilities;
  return !caps?.length || caps.includes(what);
}

export async function refreshModels(): Promise<void> {
  const user = app.get().user?.id;
  const models = await api<ModelList>('/api/models').catch(() => null);
  if (models && app.get().user?.id === user) app.set({ models });
}

// ---- Chats ----

export async function loadConvs(archived: boolean): Promise<Conversation[]> {
  const size = 200;
  const all = new Map<string, Conversation>();
  for (let offset = 0; ; offset += size) {
    const page = (await api<{ conversations: Conversation[] | null }>(`/api/conversations?archived=${archived}&limit=${size}&offset=${offset}`)).conversations ?? [];
    for (const c of page) all.set(c.id, c);
    if (page.length < size) return [...all.values()];
  }
}
export async function refreshConvs(): Promise<void> {
  const user = app.get().user?.id;
  const writing = new Set(app.get().convs?.filter((c) => c.generating).map((c) => c.id));
  try {
    const convs = await loadConvs(false);
    if (app.get().user?.id !== user) return;
    app.set({ convs });
    const open = routeOf(app.get().path).chat;
    const done = convs.filter((c) => writing.has(c.id) && !c.generating && c.id !== open);
    if (done.length && app.get().notifications.completion_toasts) toast(done.length > 1 ? `${done.length} replies are ready` : `The reply in “${done[0]!.title || 'New chat'}” is ready`);
  }
  catch (err) { if (app.get().phase === 'ready') toast('Could not load chats: ' + messageOf(err)); }
  watchReplies();
}
let watchTimer = 0;
/** Replies go on without this page, so the dot in the list has to be asked for. */
function watchReplies(): void {
  clearTimeout(watchTimer);
  const { phase, convs } = app.get();
  if (phase === 'ready' && !document.hidden && convs?.some((c) => c.generating)) watchTimer = window.setTimeout(refreshConvs, 3000);
}
export const patchConv = (id: string, patch: Partial<Conversation>) =>
  app.set((s) => ({ convs: s.convs?.map((c) => (c.id === id ? { ...c, ...patch } : c)) ?? null }));

const changed = new Set<(conv: Conversation) => void>();
/** Tells another store about a change. An archived chat is not in the list, so only its page knows it. */
export const afterChange = (fn: (conv: Conversation) => void) => { changed.add(fn); };
/** project_id: empty takes the chat out of its project. */
export async function changeConv(conv: Conversation, body: { title?: string; pinned?: boolean; archived?: boolean; project_id?: string }): Promise<boolean> {
  try {
    const { conversation } = await api<{ conversation: Conversation }>(`/api/conversations/${conv.id}`, 'PATCH', body);
    for (const fn of changed) fn(conversation);
    await refreshConvs();
    return true;
  } catch (err) { toast('Could not change the chat: ' + messageOf(err)); return false; }
}
const deleted = new Set<(id: string) => void>();
/** Lets another store stop what it does for a chat that is gone. */
export const afterDelete = (fn: (id: string) => void) => { deleted.add(fn); };
export function deleteConv(conv: Conversation, done?: () => void): void {
  ask({ title: 'Delete chat?', text: `“${conv.title || 'New chat'}” and its messages are removed for good.`, ok: 'Delete', danger: true, run: async () => {
    await api(`/api/conversations/${conv.id}`, 'DELETE');
    for (const fn of deleted) fn(conv.id);
    if (routeOf(app.get().path).chat === conv.id) navigate('/app/', true);
    if (lastPath.get('chats') === '/app/c/' + conv.id) lastPath.delete('chats');
    done?.();
    await refreshConvs();
  } });
}
export const searchMessages = async (q: string) => (await api<{ results: SearchHit[] | null }>('/api/search?q=' + encodeURIComponent(q))).results ?? [];

// ---- Projects ----

export async function refreshProjects(): Promise<void> {
  const user = app.get().user?.id;
  try {
    const projects = (await api<{ projects: Project[] | null }>('/api/projects')).projects ?? [];
    if (app.get().user?.id === user) app.set({ projects });
  }
  catch (err) { if (app.get().phase === 'ready') toast('Could not load projects: ' + messageOf(err)); }
}
export async function saveProject(
  values: { name?: string; description?: string; instructions?: string; icon?: string; repo_url?: string; folder_id?: string; pinned?: boolean },
  project?: Project,
): Promise<Project> {
  const saved = (await api<{ project: Project }>('/api/projects' + (project ? '/' + project.id : ''), project ? 'PATCH' : 'POST', values)).project;
  await refreshProjects();
  return saved;
}
export async function toggleProjectPin(project: Project): Promise<void> {
  try {
    await saveProject({ pinned: !project.pinned_at }, project);
  } catch (err) {
    toast('Could not update pin: ' + messageOf(err));
  }
}
export function deleteProject(project: Project): void {
  ask({ title: 'Delete project?', text: `“${project.name}” and its instructions are removed. Its chats and documents stay.`, ok: 'Delete', danger: true, run: async () => {
    await api('/api/projects/' + project.id, 'DELETE');
    if (routeOf(app.get().path).project === project.id) navigate('/app/projects', true);
    for (const [tab, path] of lastPath) if (routeOf(path).project === project.id) lastPath.delete(tab);
    await Promise.all([refreshProjects(), refreshConvs()]);
  } });
}

// ---- Plugins ----

/** Posting needs Buffer to be connected, switched on, and set to ask. The gateway checks it again. */
export async function refreshPlugins(): Promise<void> {
  const user = app.get().user?.id;
  const list = (await api<{ plugins: Plugin[] | null }>('/api/plugins').catch(() => null))?.plugins;
  if (list && app.get().user?.id === user) app.set({ canPost: list.some((p) => p.config.slug === 'buffer' && p.connected && p.enabled && p.policy_profile === 'ask') });
}

// ---- Session ----

export async function enter(user: User): Promise<void> {
  actAs(user.id);
  app.set({ user, phase: 'ready', signInAs: '' });
  const quiet = () => null; // each part of the screen works without the others
  const [models, skills, notes] = await Promise.all([
    api<ModelList>('/api/models').catch(quiet),
    api<{ skills: Skill[] | null }>('/api/skills').catch(quiet),
    api<{ unread: number }>('/api/notifications').catch(quiet),
    loadSettings(), refreshConvs(), refreshProjects(), refreshPlugins(),
  ]);
  if (app.get().user?.id !== user.id) return; // signed out meanwhile
  app.set({ models, skills: skills?.skills ?? [], unread: notes?.unread ?? 0 });
}

export async function start(): Promise<void> {
  applyPrefs();
  try { await enter(await api<User>('/api/auth/me')); }
  catch (err) {
    const e = err instanceof ApiError ? err : null;
    if (e?.status === 401) app.set({ phase: 'signed-out' });
    else if (e?.mode === 'local') app.set({ phase: 'no-accounts' });
    else app.set({ phase: 'unreachable' });
  }
}

const leaving = new Set<() => void>();
/** Lets another store forget what belongs to the person who signs out. */
export const beforeLeaving = (fn: () => void) => { leaving.add(fn); };
export function leave(): void {
  clearTimeout(watchTimer);
  clearTimeout(saveTimer);
  lastPath.clear();
  early = {};
  for (const fn of leaving) fn();
  actAs('');
  app.set({ phase: 'signed-out', user: null, name: '', work: '', settings: 'loading', prefs: DEFAULT_PREFS, ...DEFAULT_DOCS, convs: null, models: null, skills: [], unread: 0, projects: null, canPost: false, ask: null, picture: null, editingVideo: null, shareId: '', posting: null, moving: null, projectForm: null, agentPreset: null, agentRun: '', reviewPreset: null, pilotGoal: '', drawerOpen: false });
  applyPrefs();
}
whenSignedOut(leave);
/** Opens another profile. Nothing of the one before stays on the page. */
export async function enterAs(user: User): Promise<void> {
  leave();
  await enter(user);
}
/** Asks for the sign-in of a locked profile. The open one stays as it is until that is done. */
export function signInAs(email: string): void {
  leave();
  app.set({ signInAs: email });
}

export async function signOut(): Promise<void> {
  try { await api('/api/auth/logout', 'POST'); } catch (err) { toast(messageOf(err)); return; }
  // Only files of the app are in there, never chats. Deleting them still leaves nothing behind.
  if ('caches' in window) for (const name of await caches.keys()) if (name.startsWith('eai-app-')) await caches.delete(name);
  leave();
  navigate('/app/', true);
}
