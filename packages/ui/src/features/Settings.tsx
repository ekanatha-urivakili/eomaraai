import { useCallback, useEffect, useRef, useState, type ComponentType, type FormEvent } from 'react';
import { api, messageOf } from '../api/client';
import type { Desktop, Report, SharedChat, Usage } from '../api/types';
import { effortName, explain, LEVELS, levelsOf, usedEffort } from '../lib/effort';
import { chooseMode, MODES } from '../lib/look';
import { hostName, voiceSetupMessage } from '../lib/setup';
import { copyText, fileSize, saveFile, shortDate } from '../lib/util';
import { Markdown } from '../markdown/Markdown';
import { Icon, type IconName } from '../shell/Icon';
import { app, ask, currentModel, installed, labelOf, loadSettings, navigate, routeOf, saveDoc, saveProfile, setPrefs, showTranscript, signOut, toast, transcriptOf, type Alerts, type Transcript, type Voice } from '../state/app';
import { bannersHere, device, setBanners, setSound } from '../state/alerts';
import { useStore } from '../state/store';
import { localVoices, speak } from '../state/voice';
import { type Wellbeing } from '../lib/wellbeing';
import { Diff } from './Agents';
import { WORK } from './LocalModels';
import { Failure, OnlyHere, Pick, Switch, useElsewhere } from './parts';
import { PilotSettings } from './PilotParts';
import { Devices } from './Security';
import { UpdateSettings } from './Updates';

const LOOK = { color_mode: 'system', theme: 'default', high_contrast: 'system', accent: 'default', bg_color: '', fg_color: '', font_size: 'medium', font_family: 'system',
  response_font: 'system', width: 'normal', motion: 'system', code_light: 'default', code_dark: 'default', code_font: 'system', code_size: '13' };
const says = (err: unknown) => toast('Could not save: ' + messageOf(err));

interface Section { id: string; label: string; icon: IconName; words: string; page: ComponentType; group: string; local?: boolean; badge?: string; linkTo?: string }
const SECTIONS: Section[] = [
  { id: 'account', label: 'Account', icon: 'user', words: 'display name work greet password two-step passkey devices signed in log out', page: Account, group: 'Account' },
  { id: 'models', label: 'Models & keys', icon: 'card', words: 'default model effort thinking level coding review low medium high extra max api keys billing plan', page: ModelSettings, group: 'Account' },
  { id: 'usage', label: 'Usage', icon: 'clock', words: 'tokens replies models effort storage report', page: UsageSettings, group: 'Account' },
  { id: 'appearance', label: 'Appearance', icon: 'palette', words: 'theme color dark light font size width accent contrast motion popups scroll code theme', page: Appearance, group: 'Preferences' },
  { id: 'instructions', label: 'Your Eomara', icon: 'spark', words: 'instructions style about memory remember import export', page: YourAI, group: 'Preferences' },
  { id: 'capabilities', label: 'Capabilities', icon: 'work', words: 'voice dictation read aloud speed blocked sites websites enter sends', page: Capabilities, group: 'Preferences' },
  { id: 'notifications', label: 'Notifications', icon: 'bell', words: 'banner sound alerts agent planned review reply', page: AlertSettings, group: 'Preferences' },
  { id: 'privacy', label: 'Privacy', icon: 'shield', words: 'data shared chats export delete files cloud location', page: Privacy, group: 'Preferences' },
  { id: 'wellbeing', label: 'Wellbeing', icon: 'heart', words: 'break reminders quiet hours reflect report', page: WellbeingSettings, group: 'Preferences' },
  { id: 'plugins', label: 'Plugins', icon: 'plug', words: 'mcp tool servers connectors plugins', page: Account, group: 'Workspace', linkTo: '/app/plugins' },
  { id: 'code', label: 'Code', icon: 'code-box', words: 'branch prefix worktree separate copy transcript focus verbose thinking plan check workflow agents', page: CodeSettings, group: 'Workspace' },
  { id: 'desktop', label: 'App', icon: 'phone', words: 'startup login menu bar tray shortcut keep awake downloads storage folder pwa', page: DesktopSettings, group: 'App', local: true },
  { id: 'keyboard', label: 'Keyboard & shortcuts', icon: 'grid', words: 'shortcuts keys single-key', page: Keys, group: 'App' },
  { id: 'pilot', label: 'Voice & Pilot', icon: 'waveform', words: 'voice control computer apps open without asking ask first practice on off', page: PilotSettings, group: 'App', local: true, badge: 'Beta' },
  { id: 'updates', label: 'Updates', icon: 'refresh', words: 'new version install download latest release', page: UpdateSettings, group: 'App', local: true },
];

const GROUPS = ['Account', 'Preferences', 'Workspace', 'App'] as const;

function initialsOf(name: string, email: string): string {
  const parts = (name || email || 'EA').trim().split(/[\s@._-]+/).filter(Boolean);
  return ((parts[0]?.[0] ?? '') + (parts[1]?.[0] ?? parts[0]?.[1] ?? '')).toUpperCase() || 'EA';
}

/** Grouped iOS-style Settings sheet on mobile, 2-column layout on desktop. */
export function Settings() {
  const state = useStore(app, (s) => s.settings);
  const user = useStore(app, (s) => s.user);
  const displayName = useStore(app, (s) => s.name);
  const model = useStore(app, () => currentModel());
  const admin = useStore(app, (s) => !!s.user?.is_admin);
  const asked = useStore(app, (s) => routeOf(s.path).section ?? '');
  const [query, setQuery] = useState('');
  const [infoOpen, setInfoOpen] = useState(false);
  const infoRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!infoOpen) return;
    const onDown = (e: PointerEvent) => { if (!infoRef.current?.contains(e.target as Node)) setInfoOpen(false); };
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') setInfoOpen(false); };
    document.addEventListener('pointerdown', onDown);
    document.addEventListener('keydown', onKey);
    return () => { document.removeEventListener('pointerdown', onDown); document.removeEventListener('keydown', onKey); };
  }, [infoOpen]);

  const open = SECTIONS.find((s) => s.id === asked && !s.linkTo && (!s.local || admin));
  const needle = query.trim().toLowerCase();
  const shown = SECTIONS.filter((s) => (!s.local || admin) && (s.label + ' ' + s.words).toLowerCase().includes(needle));
  const section = open ?? SECTIONS[0]!;
  const Page = section.page;
  const profileLabel = displayName.trim() || user?.email || 'Local Profile';

  return (
    <div className={'page settings settings-sheet' + (open ? ' in-section' : '')} data-scroller="1">
      <aside className="settings-nav">
        <header className="settings-top-bar">
          <button className="circle-btn sm" type="button" aria-label="Close settings" onClick={() => navigate('/app/')}><Icon name="x" size="sm" /></button>
          <h1 className="bar-title">Settings</h1>
          <div className="info-wrap" ref={infoRef}>
            <button className="circle-btn sm" type="button" aria-label="About Eomara AI" aria-expanded={infoOpen} onClick={() => setInfoOpen((v) => !v)}><Icon name="info" size="sm" /></button>
            {infoOpen && (
              <div className="info-popover" role="dialog" aria-label="About Eomara AI">
                <div className="info-pop-head">
                  <b>Eomara AI v1.2.0</b>
                  <small className="muted">Local-first Rust &amp; PWA</small>
                </div>
                <div className="pop-sep" />
                <button type="button" onClick={() => { setInfoOpen(false); navigate('/app/guide'); }}><Icon name="arrow-up-right" size="sm" /><span>Guide &amp; Usage</span></button>
                <button type="button" onClick={() => { setInfoOpen(false); navigate('/app/settings/privacy'); }}><Icon name="shield" size="sm" /><span>Privacy &amp; Data</span></button>
                <button type="button" onClick={() => { setInfoOpen(false); navigate('/app/logs'); }}><Icon name="file" size="sm" /><span>Activity &amp; Licenses</span></button>
                <div className="pop-sep" />
                <button type="button" onClick={() => { setInfoOpen(false); navigate('/app/guide'); }}><Icon name="book" size="sm" /><span>Help and support</span></button>
              </div>
            )}
          </div>
        </header>

        <button className="settings-profile-card" type="button" onClick={() => navigate('/app/settings/account')}>
          <span className="avatar">{initialsOf(displayName, user?.email ?? '')}</span>
          <span className="cell-main">
            <b>{profileLabel}</b>
            <small>Personal · Local</small>
          </span>
          <Icon name="chevron-r" size="xs" />
        </button>

        <label className="search"><Icon name="search" size="sm" /><input type="search" placeholder="Find a setting" aria-label="Find a setting" value={query} onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => { if (e.key === 'Enter' && shown[0]) navigate(shown[0].linkTo ?? '/app/settings/' + shown[0].id); }} /></label>

        <nav className="settings-groups" aria-label="Settings">
          {GROUPS.map((g) => {
            const list = shown.filter((s) => s.group === g);
            if (!list.length) return null;
            return (
              <div key={g} className="settings-card-group">
                {list.map((s) => {
                  const href = s.linkTo ?? '/app/settings/' + s.id;
                  return (
                    <a key={s.id} href={href} aria-current={s === section ? 'page' : undefined}
                      onClick={(e) => { if (e.metaKey || e.ctrlKey || e.shiftKey) return; e.preventDefault(); navigate(href); }}>
                      <Icon name={s.icon} size="sm" />
                      <span className="grow">{s.label}</span>
                      {s.id === 'models' && model && <small className="muted settings-meta">{labelOf(model)}</small>}
                      {s.badge && <span className="pill-badge">{s.badge}</span>}
                      <Icon name="chevron-r" size="xs" />
                    </a>
                  );
                })}
              </div>
            );
          })}
          {!shown.length && <p className="muted small">No setting has this name.</p>}
          {!needle && (
            <div className="settings-card-group">
              <button className="settings-signout" type="button" onClick={() => void signOut()}>
                <Icon name="logout" size="sm" /><span>Sign out</span>
              </button>
            </div>
          )}
        </nav>
      </aside>
      <div className="settings-body">
        <button className="link-btn back-link only-narrow" type="button" onClick={() => navigate('/app/settings')}><Icon name="arrow-left" size="sm" />Settings</button>
        <h2 className="settings-title">{section.label}</h2>
        {state === 'loading' && <p className="muted" aria-busy="true">Loading…</p>}
        {state === 'failed' && <Failure text="Your settings could not be loaded." retry={() => void loadSettings()} />}
        {state === 'ready' && <Page key={section.id} />}
      </div>
    </div>
  );
}

function Go({ to, icon, label, hint }: { to: string; icon: IconName; label: string; hint: string }) {
  return <button className="cell" type="button" onClick={() => navigate(to)}><Icon name={icon} /><span className="cell-main"><b>{label}</b><small>{hint}</small></span><Icon name="chevron-r" size="sm" /></button>;
}
/** Reads something once, and again on demand. */
function useRead<T>(path: string): [T | null, string, () => Promise<void>] {
  const [got, setGot] = useState<T | null>(null);
  const [error, setError] = useState('');
  const seq = useRef(0);
  const load = useCallback(async () => {
    const mine = ++seq.current;
    try {
      const next = await api<T>(path);
      if (mine === seq.current) { setGot(next); setError(''); }
    } catch (err) {
      if (mine === seq.current) setError(messageOf(err));
    }
  }, [path]);
  useEffect(() => { void load(); return () => { seq.current += 1; }; }, [load]);
  return [got, error, load];
}

// ---- Account ----

const JOBS = ['Software development', 'Design', 'Data and analysis', 'Product management', 'Research', 'Writing and editing', 'Teaching', 'Studying', 'Marketing and sales', 'Running a business', 'Health care', 'Law'];
function Account() {
  const email = useStore(app, (s) => s.user?.email);
  const saved = useStore(app, (s) => s.name);
  const savedWork = useStore(app, (s) => s.work);
  const greet = useStore(app, (s) => s.prefs.greet);
  const [name, setName] = useState(saved);
  const [work, setWork] = useState(savedWork);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    setBusy(true);
    setError('');
    try { await saveProfile(name.trim(), work.trim()); toast('Saved'); } catch (err) { setError(messageOf(err)); }
    setBusy(false);
  };
  return <>
    <form className="card stack" onSubmit={submit}>
      <div className="row"><span className="avatar">{(name || email || 'U').slice(0, 2).toUpperCase()}</span><span className="cell-main"><b>{name || email?.split('@')[0]}</b><small>{email}</small></span></div>
      <label className="field">What should Eomara AI call you?<input className="input" aria-label="Display name" value={name} maxLength={80} autoComplete="nickname" onChange={(e) => setName(e.target.value)} /></label>
      <label className="field">What best describes your work?<input className="input" list="jobs-known" value={work} maxLength={120} placeholder="Choose one, or write your own" onChange={(e) => setWork(e.target.value)} />
        <datalist id="jobs-known">{JOBS.map((j) => <option key={j} value={j} />)}</datalist></label>
      <p className="muted small">Both go with your messages, also to a cloud model that you choose.</p>
      {error && <p className="error" role="alert">{error}</p>}
      <div className="dlg-foot"><button className="btn primary" type="submit" disabled={busy}>Save</button></div>
    </form>
    <div className="group"><Switch label="Greet you by name" hint="On the page of a new chat" on={greet} change={(v) => setPrefs({ greet: v })} />
      <Go to="/app/security" icon="shield" label="Password and two-step verification" hint="Passkeys, an authenticator app, recovery codes" /></div>
    <Devices />
  </>;
}

// ---- Usage ----

const offset = () => -new Date().getTimezoneOffset();
function Bars({ label, items }: { label: string; items: { name: string; value: number; says: string }[] }) {
  const most = Math.max(1, ...items.map((i) => i.value));
  return <ul className="bars" aria-label={label}>{items.map((i) => <li key={i.name}><span>{i.name}</span><span className="bar" aria-hidden="true"><i style={{ width: `${(i.value / most) * 100}%` }} /></span><small>{i.says}</small></li>)}</ul>;
}
const times = (n: number, one: string, many = one + 's') => `${n.toLocaleString()} ${n === 1 ? one : many}`;
function UsageSettings() {
  const [days, setDays] = useState('30');
  const [r, error, again] = useRead<Report>(`/api/usage/report?days=${days}&offset=${offset()}`);
  const [u] = useRead<{ usage: Usage }>('/api/usage');
  return <>
    <p className="muted">Counted on this computer, and sent to nobody. A cloud provider counts for itself what its models cost.</p>
    {error && <Failure text={error} retry={() => void again()} />}
    <div className="group"><Pick label="Time" value={days} options={[['7', 'Last 7 days'], ['30', 'Last 30 days'], ['90', 'Last 90 days'], ['365', 'Last year']]} change={setDays} /></div>
    {r && <>
      <dl className="numbers"><div><dt>Your messages</dt><dd>{r.per_day.reduce((n, d) => n + d.messages, 0).toLocaleString()}</dd></div><div><dt>Tokens written</dt><dd>{r.models.reduce((n, m) => n + m.tokens, 0).toLocaleString()}</dd></div>
        <div><dt>Agent tasks</dt><dd>{r.runs.toLocaleString()}</dd></div>{u && <div><dt>Files take</dt><dd>{fileSize(u.usage.storage_bytes)}</dd></div>}</dl>
      {r.models.length > 0 ? <section aria-label="Models"><h2>By model</h2><div className="card"><Bars label="Replies by model" items={r.models.map((m) => ({ name: m.model, value: m.replies, says: `${times(m.replies, 'reply', 'replies')}, ${times(m.tokens, 'token')}` }))} /></div></section>
        : <div className="card"><p className="muted">No replies in this time.</p></div>}
      {!!r.agents?.length && <section aria-label="Agents"><h2>By agents</h2><div className="card"><Bars label="Tokens of agents by model" items={r.agents.map((a) => ({ name: a.model || 'Pilot', value: a.read + a.written, says: `${times(a.runs, 'task')}, ${a.read.toLocaleString()} tokens read, ${a.written.toLocaleString()} written` }))} /></div></section>}
      {r.efforts.length > 0 && <section aria-label="Effort"><h2>By effort</h2><div className="card"><Bars label="Replies by effort" items={r.efforts.map((e) => ({ name: effortName(e.effort) || 'Not set', value: e.replies, says: times(e.replies, 'reply', 'replies') }))} /></div></section>}
    </>}
    <div className="group"><Go to="/app/data" icon="archive" label="Your data" hint="Chats, files and what they take" /></div>
  </>;
}

// ---- Appearance ----

const SAMPLE = '```ts\n// Adds the numbers of a list\nexport function sum(list: number[]) {\n  return list.reduce((a, b) => a + b, 0);\n}\n```';
function CodeLook({ dark, value, change }: { dark: boolean; value: string; change(value: string): void }) {
  return (
    <div className="card stack-sm">
      <label className="field">{dark ? 'Code in dark themes' : 'Code in light themes'}<select className="input" value={value} onChange={(e) => change(e.target.value)}>
        {(dark ? [['default', 'Eomara Dark'], ['ocean-dark', 'Ocean Dark'], ['solar-dark', 'Solarized Dark']] : [['default', 'Eomara Light'], ['ocean-light', 'Ocean Light'], ['solar-light', 'Solarized Light']]).map(([id, name]) => <option key={id} value={id}>{name}</option>)}</select></label>
      <div className="code-look" data-code={value === 'default' ? (dark ? 'plain-dark' : 'plain-light') : value} aria-hidden="true"><Diff text={'-return a + b;\n+return Math.round(a + b);'} /><Markdown text={SAMPLE} /></div>
    </div>
  );
}
function Appearance() {
  const prefs = useStore(app, (s) => s.prefs);
  const theme = () => JSON.stringify(Object.fromEntries(Object.keys(LOOK).map((key) => [key, prefs[key]])), null, 2);
  return <>
    <div className="group">
      <div className="segments" role="radiogroup" aria-label="Color mode">
        {MODES.map(([mode, label]) => <label key={mode}><input type="radio" name="mode" checked={prefs.color_mode === mode} onChange={() => chooseMode(mode)} /><span>{label}</span></label>)}
      </div>
      <Pick label="Theme" hint="In place of light and dark" value={prefs.theme} options={[['default', 'Eomara AI'], ['midnight', 'Midnight'], ['sepia', 'Sepia']]} change={(theme) => setPrefs({ theme, bg_color: '', fg_color: '' })} />
      <Pick label="Accent" hint="For links, buttons and what is selected" value={prefs.accent} options={[['default', 'Default'], ['blue', 'Blue'], ['violet', 'Violet'], ['emerald', 'Emerald'], ['rose', 'Rose'], ['amber', 'Amber']]} change={(accent) => setPrefs({ accent })} />
      <Color label="Background" value={prefs.bg_color} variable="--bg" change={(bg_color) => setPrefs({ bg_color })} />
      <Color label="Text color" value={prefs.fg_color} variable="--text" change={(fg_color) => setPrefs({ fg_color })} />
      <Pick label="Text size" value={prefs.font_size} options={[['small', 'Small'], ['medium', 'Medium'], ['large', 'Large'], ['huge', 'Extra large']]} change={(font_size) => setPrefs({ font_size })} />
      <Pick label="Font" hint="Of the whole app" value={prefs.font_family} options={[['system', 'System'], ['serif', 'Serif'], ['mono', 'Monospace']]} change={(font_family) => setPrefs({ font_family })} />
      <Pick label="Font of answers" value={prefs.response_font} options={[['system', 'As the app'], ['sans', 'Sans serif'], ['serif', 'Serif'], ['mono', 'Monospace']]} change={(response_font) => setPrefs({ response_font })} />
      <Pick label="Width of a chat" hint="On a wide screen" value={prefs.width} options={[['normal', 'Normal'], ['wide', 'Wide'], ['full', 'Full']]} change={(width) => setPrefs({ width })} />
    </div>
    <section aria-label="Accessibility"><h2>Accessibility</h2><div className="group">
      <Pick label="High contrast" hint="Makes quiet text and controls easier to see" value={prefs.high_contrast} options={[['system', 'System'], ['on', 'On'], ['off', 'Off']]} change={(high_contrast) => setPrefs({ high_contrast })} />
      <Pick label="Motion" hint="Less of it also stops the moving dots" value={prefs.motion} options={[['system', 'System'], ['reduced', 'Reduced']]} change={(motion) => setPrefs({ motion })} />
      <Switch label="Popups go away by themselves" hint="Off: short messages stay until you close them" on={!prefs.keep_popups} change={(on) => setPrefs({ keep_popups: !on })} />
      <Switch label="Go to the end when you send" hint="Off: the page stays where you are reading" on={prefs.scroll_on_send} change={(scroll_on_send) => setPrefs({ scroll_on_send })} />
    </div></section>
    <section aria-label="Code"><h2>Code</h2>
      <div className="pair looks"><CodeLook dark={false} value={prefs.code_light} change={(code_light) => setPrefs({ code_light })} /><CodeLook dark value={prefs.code_dark} change={(code_dark) => setPrefs({ code_dark })} /></div>
      <div className="group">
        <Pick label="Code font" hint="A font that this device does not have is replaced by its own" value={prefs.code_font} options={[['system', 'System'], ['menlo', 'Menlo'], ['jetbrains', 'JetBrains Mono'], ['fira', 'Fira Code'], ['courier', 'Courier']]} change={(code_font) => setPrefs({ code_font })} />
        <Pick label="Code size" value={String(prefs.code_size)} options={[['12', '12'], ['13', '13'], ['14', '14'], ['16', '16'], ['18', '18']]} change={(code_size) => setPrefs({ code_size })} />
      </div></section>
    <div className="row wrap below-group">
      <button className="btn sm" type="button" onClick={() => { setPrefs(LOOK); toast('The look is as it was at first'); }}>Reset the look</button>
      <button className="btn sm" type="button" onClick={async () => { toast(await copyText(theme()) ? 'Theme copied' : 'Could not copy'); }}>Copy theme</button>
      <button className="btn sm" type="button" onClick={() => saveFile(new Blob([theme()], { type: 'application/json' }), 'eomara-theme.json').catch(() => toast('Could not save the theme.'))}>Export theme</button>
    </div>
  </>;
}

/** Empty: the color of the theme. */
function Color({ label, value, variable, change }: { label: string; value: string; variable: string; change(value: string): void }) {
  const theme = useStore(app, (s) => s.prefs.theme + s.prefs.color_mode);
  const [shown, setShown] = useState('#ffffff');
  useEffect(() => { setShown(value || getComputedStyle(document.documentElement).getPropertyValue(variable).trim()); }, [value, variable, theme]);
  return (
    <div className="cell"><span className="cell-main"><b>{label}</b><small>{value ? value.toUpperCase() : 'From the theme'}</small></span>
      {value && <button className="btn sm" type="button" aria-label={'Reset ' + label.toLowerCase()} onClick={() => change('')}>Reset</button>}
      <input className="swatch" type="color" aria-label={label} value={/^#[0-9a-f]{6}$/i.test(shown) ? shown : '#888888'} onChange={(e) => change(e.target.value.toUpperCase())} /></div>
  );
}

// ---- Your AI ----

function YourAI() {
  const saved = useStore(app, (s) => s.instructions);
  const [form, setForm] = useState(saved);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    setBusy(true);
    setError('');
    try { await saveDoc('instructions', { enabled: form.enabled, about: form.about.trim(), style: form.style.trim() }); toast('Saved'); } catch (err) { setError(messageOf(err)); }
    setBusy(false);
  };
  return <>
    <form className="card stack" onSubmit={submit}>
      <label className="field">What should Eomara AI know about you?<textarea className="input area" rows={3} maxLength={1500} value={form.about} placeholder="I am a developer who works mostly in Go and PostgreSQL." onChange={(e) => setForm({ ...form, about: e.target.value })} /></label>
      <label className="field">How should Eomara AI answer?<textarea className="input area" rows={3} maxLength={1500} value={form.style} placeholder="Be brief. Show code first, then explain." onChange={(e) => setForm({ ...form, style: e.target.value })} /></label>
      <label className="row space-between"><span className="cell-main"><b>Use these instructions</b><small>With every message from now on, also in temporary chats</small></span>
        <input className="toggle" type="checkbox" role="switch" aria-label="Use these instructions" checked={form.enabled} onChange={(e) => setForm({ ...form, enabled: e.target.checked })} /></label>
      {error && <p className="error" role="alert">{error}</p>}
      <div className="dlg-foot"><button className="btn primary" type="submit" disabled={busy}>Save</button></div>
    </form>
    <div className="group"><Go to="/app/memory" icon="bulb" label="Memory" hint="What it remembers about you, and taking it from or to another assistant" /></div>
  </>;
}

// ---- Models and effort ----

function ModelSettings() {
  const models = useStore(app, (s) => s.models);
  const model = useStore(app, () => currentModel());
  const prefs = useStore(app, (s) => s.prefs);
  const info = installed(model);
  const all = LEVELS.map(([id, name]) => [id, name] as const);
  const levels = levelsOf(info);
  const used = usedEffort(info, prefs.effort);
  return <>
    <div className="group">
      <Pick label="Model" hint="For chats, and for everything that is not set below" value={model} options={(models?.models ?? []).map((m) => [m, m] as const)} change={(default_model) => setPrefs({ default_model })} />
      <Pick label="Effort" hint="Higher effort means more thorough answers that take longer" value={prefs.effort} options={[['', 'What the model does by itself'], ...all]} change={(effort) => setPrefs({ effort })} />
    </div>
    {used && <p className="muted small below">{labelOf(model)} has {levels.map(effortName).join(', ')}, and now uses {effortName(used)}. {explain(info)}</p>}
    <section aria-label="Kinds of work"><h2>For each kind of work</h2>
      <p className="muted small">Agents and reviews use these when they are set to Automatic.</p>
      {Object.entries(WORK).map(([w, [name, hint]]) => (
        <div key={w} className="card"><b>{name}</b> <small className="muted">{hint}</small><div className="pair">
          <label className="field">Model<select className="input" aria-label={'Model for ' + w} value={(prefs.work_models as Record<string, string> | undefined)?.[w] ?? ''} onChange={(e) => setPrefs({ work_models: { ...(prefs.work_models as object | undefined), [w]: e.target.value } })}>
            <option value="">Default</option>{models?.models.map((m) => <option key={m} value={m}>{m}</option>)}</select></label>
          <label className="field">Effort<select className="input" aria-label={'Effort for ' + w} value={prefs.work_efforts[w] ?? ''} onChange={(e) => setPrefs({ work_efforts: { ...prefs.work_efforts, [w]: e.target.value } })}>
            <option value="">Default</option>{all.map(([id, label]) => <option key={id} value={id}>{label}</option>)}</select></label></div></div>
      ))}</section>
    <div className="group"><Go to="/app/models" icon="download" label="Models and keys" hint="Get local models, and add keys for Claude, OpenAI and Gemini" /></div>
  </>;
}

// ---- Voice and websites ----

function Capabilities() {
  const enter = useStore(app, (s) => s.prefs.send_on_enter);
  return <><VoiceSettings /><section aria-label="Message box"><h2>Message box</h2><div className="group"><Switch label="Enter sends" hint="With a keyboard. Shift and Enter makes a new line." on={enter} change={(send_on_enter) => setPrefs({ send_on_enter })} /></div></section><BlockedSites /></>;
}
function BlockedSites() {
  const blocked = useStore(app, (s) => s.sites.blocked);
  const [text, setText] = useState('');
  const [saving, setSaving] = useState(false);
  const save = (list: string[]) => saveDoc('sites', { blocked: [...new Set(list)] });
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    const names = text.split(/[\s,]+/).filter(Boolean);
    if (!names.length || saving) return;
    setSaving(true);
    try { await save([...blocked, ...names]); setText(''); } catch (err) { says(err); } finally { setSaving(false); }
  };
  return (
    <section aria-label="Blocked websites"><h2>Blocked websites</h2>
      <p className="muted small">Agents cannot open them, and no picture is fetched from them. Other websites still need your yes each time. A name closes its subdomains too.</p>
      <form className="row memory-add" onSubmit={(e) => void submit(e)}><input className="input grow" aria-label="Website to block" placeholder="example.com" autoCapitalize="none" spellCheck={false} value={text} onChange={(e) => setText(e.target.value)} /><button className="btn primary" type="submit" disabled={!text.trim() || saving}>Block</button></form>
      <div className="group">{blocked.map((name) => <div key={name} className="cell"><span className="cell-main"><b>{name}</b></span><button className="icon-btn" type="button" aria-label={'Allow ' + name} onClick={() => void save(blocked.filter((b) => b !== name)).catch(says)}><Icon name="x" size="sm" /></button></div>)}
        {!blocked.length && <div className="cell muted">No website is blocked.</div>}</div>
    </section>
  );
}
function VoiceSettings() {
  const voice = useStore(app, (s) => s.voice);
  const ready = useStore(app, (s) => !!s.models?.voice);
  const hostOs = useStore(app, (s) => s.models?.host_os);
  const [voices, setVoices] = useState(localVoices);
  useEffect(() => { // browsers load the list after the page
    if (!('speechSynthesis' in window)) return;
    const read = () => setVoices(localVoices());
    speechSynthesis.addEventListener?.('voiceschanged', read);
    return () => speechSynthesis.removeEventListener?.('voiceschanged', read);
  }, []);
  const save = (patch: Partial<Voice>) => saveDoc('voice', { ...app.get().voice, ...patch }).catch((err) => toast('Could not save: ' + messageOf(err)));
  return (
    <section aria-label="Voice">
      <h2>Voice</h2>
      <div className="group">
        <div className="cell"><Icon name="mic" /><span className="cell-main"><b>Voice input</b><small>{ready ? `Ready. The ${hostName(hostOs)} that runs this app turns speech into text, and keeps no recording.` : 'Not set up yet. ' + voiceSetupMessage(hostOs)}</small></span></div>
        <Switch label="Send after dictation" hint="Off: the words wait in the message box for you to check" on={voice.auto_send} change={(auto_send) => void save({ auto_send })} />
        <Switch label="Read replies aloud" hint="The answer to a dictated message" on={voice.read_replies} change={(read_replies) => void save({ read_replies })} />
        <Pick label="Voice" hint="Only voices that work on this device" value={voices.some((v) => v.name === voice.voice_name) ? voice.voice_name : ''} options={[['', 'Automatic'], ...voices.map((v) => [v.name, `${v.name} (${v.lang})`] as const)]} change={(voice_name) => void save({ voice_name })} />
        <Pick label="Speed" value={String(voice.rate || 1)} options={[['0.85', 'Slower'], ['1', 'Normal'], ['1.15', 'Faster'], ['1.3', 'Fast']]} change={(rate) => void save({ rate: Number(rate) })} />
      </div>
      {'speechSynthesis' in window && <div className="row wrap below-group"><button className="btn sm" type="button" onClick={() => speak('sample', 'This is how replies sound.')}>Hear it</button></div>}
    </section>
  );
}

// ---- Notifications ----

function AlertSettings() {
  const alerts = useStore(app, (s) => s.notifications);
  const here = useStore(device, (s) => s);
  const save = (patch: Partial<Alerts>) => saveDoc('notifications', { ...app.get().notifications, ...patch }).catch(says);
  return <>
    <section aria-label="Notes"><h2>What you hear about</h2><div className="group">
      <Switch label="Agent waits for you" hint="A note in Dot when an agent asks for your approval" on={alerts.agent_approvals} change={(agent_approvals) => void save({ agent_approvals })} />
      <Switch label="Agent is done" hint="Also when it stopped before the end" on={alerts.agent_done} change={(agent_done) => void save({ agent_done })} />
      <Switch label="Planned tasks" hint="When a task that starts by itself ends" on={alerts.planned_tasks} change={(planned_tasks) => void save({ planned_tasks })} />
      <Switch label="Reviews" hint="When a code review is ready" on={alerts.reviews} change={(reviews) => void save({ reviews })} />
      <Switch label="Reply is ready" hint="A short message when a reply ends in another chat" on={alerts.completion_toasts} change={(completion_toasts) => void save({ completion_toasts })} />
    </div></section>
    <section aria-label="On this device"><h2>On this device</h2><div className="group">
      <Switch label="Banners of the system" hint={bannersHere() ? 'While the app is open in the background. They show titles, and never the text of an answer.' : 'This browser or window has none. On an iPhone, add the app to the Home Screen first.'} on={here.banners} disabled={!bannersHere()}
        change={(on) => void setBanners(on).then((problem) => { if (problem) toast(problem); })} />
      <Switch label="Sound" hint="Two short tones with each of them" on={here.sound} change={setSound} />
    </div></section>
    <p className="muted small">Both are silent in your quiet hours. This app has no server of its own to wake a device with, so nothing arrives after it is closed.</p>
  </>;
}

// ---- Privacy ----

function Privacy() {
  const memory = useStore(app, (s) => s.memory);
  const [shares, error, again] = useRead<{ shares: SharedChat[] }>('/api/shares');
  const stop = (c: SharedChat) => ask({ title: 'Stop sharing?', text: `The link to “${c.title || 'New chat'}” no longer works.`, ok: 'Stop sharing', danger: true, run: async () => { await api(`/api/conversations/${c.id}/share`, 'DELETE'); await again(); } });
  return <>
    <div className="card stack-sm"><p>Chats, files and memory are in one folder on the computer that runs this app. Local models read them there.</p>
      <p>Something leaves it only when you choose it: a model of Claude, OpenAI or Gemini, a tool server, a website that you agreed to, or a shared link. The app never asks where you are.</p></div>
    <div className="group"><Switch label="Memory also for cloud models" hint="Off: Claude, OpenAI and Gemini get nothing that the app remembers" on={memory.cloud} change={(cloud) => void saveDoc('memory', { ...app.get().memory, cloud }).catch(says)} /></div>
    <section aria-label="Shared chats"><h2>Shared chats</h2>
      {error && <Failure text={error} retry={() => void again()} />}
      <div className="group">{shares?.shares.map((c) => <div key={c.id} className="cell"><Icon name="share" size="sm" /><span className="cell-main"><b>{c.title || 'New chat'}</b><small>Since {shortDate(c.created_at)}</small></span><button className="btn sm danger" type="button" aria-label={'Stop sharing ' + (c.title || 'New chat')} onClick={() => stop(c)}>Stop</button></div>)}
        {shares && !shares.shares.length && <div className="cell muted">No chat is shared.</div>}</div></section>
    <section aria-label="Your data"><h2>Your data</h2><div className="group">
      <Go to="/app/data" icon="archive" label="Export, import and delete" hint="All chats as one file, uploaded files, and what they take" />
      <Go to="/app/memory" icon="bulb" label="Memory" hint="See, change and forget what it knows about you" />
      <Go to="/app/logs" icon="logs" label="Logs" hint="Your sign-ins, and what agents did" /></div></section>
  </>;
}

// ---- Wellbeing ----

const DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
function WellbeingSettings() {
  const w = useStore(app, (s) => s.wellbeing);
  const [r] = useRead<Report>(`/api/usage/report?days=28&offset=${offset()}`);
  const save = (patch: Partial<Wellbeing>) => void saveDoc('wellbeing', { ...app.get().wellbeing, ...patch }).catch(says);
  const total = r?.per_day.reduce((n, d) => n + d.messages, 0) ?? 0;
  const week = DAYS.map((name, i) => ({ name, value: r?.per_day.filter((d) => (new Date(d.day + 'T12:00').getDay() || 7) === i + 1).reduce((n, d) => n + d.messages, 0) ?? 0 }));
  const parts = ([['Morning', 5, 12], ['Afternoon', 12, 18], ['Evening', 18, 23], ['Night', 23, 29]] as const).map(([name, from, to]) => ({ name, value: r?.per_hour.filter((h) => { const at = h.hour < 5 ? h.hour + 24 : h.hour; return at >= from && at < to; }).reduce((n, h) => n + h.messages, 0) ?? 0 }));
  const says_ = (l: { name: string; value: number }[]) => l.map((i) => ({ ...i, says: times(i.value, 'message') }));
  return <>
    <section aria-label="Breaks"><h2>Breaks</h2><div className="group">
      <Pick label="Remind me after" hint="Of time in the app. Five minutes away count as a break" value={String(w.break_after)} options={[['0', 'Never'], ['25', '25 minutes'], ['45', '45 minutes'], ['60', 'An hour'], ['90', '90 minutes']]} change={(v) => save({ break_after: Number(v) })} />
      {w.break_after > 0 && <Pick label="And again after" value={String(w.break_again)} options={[['5', '5 minutes'], ['10', '10 minutes'], ['15', '15 minutes']]} change={(v) => save({ break_again: Number(v) })} />}
    </div></section>
    <section aria-label="Quiet hours"><h2>Quiet hours</h2><div className="group">
      <Switch label="Use quiet hours" hint="No banners and sounds, and a reminder when you open the app. Nothing is locked" on={w.quiet} change={(quiet) => save({ quiet })} />
      {w.quiet && <><div className="cell wrap"><span className="cell-main"><b>From and to</b></span><input className="access" type="time" required aria-label="Quiet from" value={w.from} onChange={(e) => e.target.value && save({ from: e.target.value })} /><input className="access" type="time" required aria-label="Quiet until" value={w.to} onChange={(e) => e.target.value && save({ to: e.target.value })} /></div>
        <div className="cell"><fieldset className="chips days" aria-label="Days on which they begin">{DAYS.map((d, i) => <label key={d} className="chip"><input type="checkbox" checked={w.days.includes(i + 1)} onChange={(e) => save({ days: e.target.checked ? [...w.days, i + 1].sort() : w.days.filter((x) => x !== i + 1) })} /> {d}</label>)}</fieldset></div></>}
    </div></section>
    <section aria-label="Your report"><h2>Your last four weeks</h2>
      {r && !total && <div className="card"><p className="muted">You wrote nothing in this time.</p></div>}
      {r && total > 0 && <div className="card stack"><p>You wrote {times(total, 'message')} on {times(r.per_day.length, 'day')}, and started {times(r.runs, 'agent task')}. Only you can see this.</p>
        <Bars label="Messages by day of the week" items={says_(week)} /><Bars label="Messages by time of day" items={says_(parts)} /></div>}
    </section>
  </>;
}

// ---- Code ----

const VIEWS: [Transcript, string, string][] = [['focus', 'Focus', 'Only questions and answers'], ['normal', 'Normal', 'Thoughts and steps are there, but closed'], ['thinking', 'Thinking', 'Thoughts are open'], ['verbose', 'Verbose', 'Everything is open, with the whole result of each step']];
function CodeSettings() {
  const prefs = useStore(app, (s) => s.prefs);
  const view = transcriptOf(prefs);
  const [prefix, setPrefix] = useState(prefs.branch_prefix);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    try { await api('/api/settings', 'PUT', { preferences: { branch_prefix: prefix.trim() } }); setPrefs({ branch_prefix: prefix.trim() }); toast('Saved'); } catch (err) { says(err); } // checked before the rest of the page takes it over
  };
  return <>
    <section aria-label="Transcript"><h2>What a chat or a task shows</h2><div className="group">
      <div className="segments" role="radiogroup" aria-label="Transcript view">{VIEWS.map(([id, label]) => <label key={id}><input type="radio" name="view" checked={view === id} onChange={() => showTranscript(id)} /><span>{label}</span></label>)}</div>
      <p className="cell muted small">{VIEWS.find((v) => v[0] === view)![2]}.</p></div></section>
    <section aria-label="Agents"><h2>New agent tasks</h2><div className="group">
      <Switch label="Work in a separate copy" hint="A git worktree, so that your folder stays as it is until you take the changes" on={prefs.agent_copy} change={(agent_copy) => setPrefs({ agent_copy })} />
      <Switch label="Plan, work, check" hint="For large tasks: one agent plans, one works, one checks. It takes about three times as long" on={prefs.agent_workflow} change={(agent_workflow) => setPrefs({ agent_workflow })} />
    </div>
      <form className="card stack-sm" onSubmit={(e) => void submit(e)}><label className="field">Branch prefix<span className="row"><input className="input grow" value={prefix} maxLength={30} placeholder="eomara" autoCapitalize="none" spellCheck={false} onChange={(e) => setPrefix(e.target.value)} /><button className="btn" type="submit" disabled={prefix.trim() === prefs.branch_prefix}>Save</button></span></label>
        <p className="muted small">The branch of a separate copy is called {(prefix.trim() || 'eomara') + '/…'}</p></form></section>
    <div className="group"><Go to="/app/settings/models" icon="cpu" label="Models and effort" hint="One for coding, reviews, thinking and architecture" /><Go to="/app/plugins" icon="plugin" label="Tool servers" hint="And what agents may do with each tool" />
      <Go to="/app/computer" icon="download" label="Editor and command line" hint="The VS Code extension and the eomara command" /><Go to="/app/settings/appearance" icon="sun" label="Code theme and font" hint="Under Appearance" /></div>
  </>;
}

// ---- Keyboard ----

const mac = /Mac|iPhone|iPad/.test(navigator.userAgent);
const KEYS = [
  ['New chat', mac ? '⇧ ⌘ O' : 'Ctrl Shift O'], ['Search chats', mac ? '⌘ K' : 'Ctrl K'], ['Attach a file', mac ? '⌘ U' : 'Ctrl U'], ['Settings', mac ? '⌘ ,' : 'Ctrl ,'],
  ['Send, also when Enter makes a new line', mac ? '⌘ Enter' : 'Ctrl Enter'], ['New line', 'Shift Enter'], ['Choose a command', '/'], ['Cancel dictation, close a window', 'Esc'],
];
const SINGLE = [['New chat', 'N'], ['Message box', '/'], ['Model and effort', 'M'], ['Search chats', 'S'], ['Allow or refuse, in a task of a team', 'Y N'], ['This list', '?']];
function Keys() {
  const single = useStore(app, (s) => s.prefs.single_keys);
  return <>
    <div className="group">{KEYS.map(([what, keys]) => <div key={what} className="cell"><span className="cell-main">{what}</span><kbd>{keys}</kbd></div>)}</div>
    <div className="group"><Switch label="Single keys" hint="Off if you use a screen reader or control the computer by voice" on={single} change={(single_keys) => setPrefs({ single_keys })} />
      {single && SINGLE.map(([what, key]) => <div key={what} className="cell"><span className="cell-main">{what}</span><kbd>{key}</kbd></div>)}</div>
  </>;
}

// ---- Desktop app ----

/** The keys of an event, as the desktop app reads them. */
export function shortcutOf(e: { key: string; code: string; metaKey: boolean; ctrlKey: boolean; altKey: boolean; shiftKey: boolean }): string {
  const key = /^Key[A-Z]$/.test(e.code) ? e.code.slice(3) : /^Digit\d$/.test(e.code) ? e.code.slice(5) : /^F\d{1,2}$/.test(e.code) || e.code === 'Space' ? e.code : '';
  const held = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Super'].filter(Boolean);
  return key && held.some((h) => h !== 'Shift') ? [...held, key].join('+') : '';
}
function DesktopSettings() {
  return useElsewhere() ? <OnlyHere what="The settings of the desktop app can be changed only at the computer itself." path="/app/settings/desktop" /> : <DesktopHere />;
}
/** A shortcut of the desktop app: the usual one, one of your own, or none. */
function ShortcutKeys({ label, hint, value, change }: { label: string; hint: string; value: string; change(keys: string): void }) {
  const [listening, setListening] = useState(false);
  const what = label.toLowerCase();
  return (
    <div className="cell"><span className="cell-main"><b>{label}</b><small>{hint}</small></span>
      <button className="btn sm" type="button" aria-label={listening ? 'Press the keys now' : 'Change the ' + what} onClick={() => setListening(true)} onBlur={() => setListening(false)}
        onKeyDown={(e) => { if (!listening) return; e.preventDefault(); e.stopPropagation(); if (e.key === 'Escape') { setListening(false); return; } const keys = shortcutOf(e.nativeEvent); if (keys) { setListening(false); change(keys); } }}>{listening ? 'Press the keys…' : value === 'off' ? 'Off' : value || 'Usual'}</button>
      <button className="btn sm" type="button" aria-label={(value === 'off' ? 'Turn on the ' : 'Turn off the ') + what} onClick={() => change(value === 'off' ? '' : 'off')}>{value === 'off' ? 'Turn on' : 'Turn off'}</button></div>
  );
}
function DesktopHere() {
  const [got, error, again] = useRead<{ desktop: Desktop }>('/api/host/desktop');
  const [now, setNow] = useState<Desktop | null>(null);
  const queue = useRef(Promise.resolve());
  const d = now ?? got?.desktop;
  const save = (patch: Partial<Desktop>) => {
    queue.current = queue.current.then(async () => {
      try { setNow((await api<{ desktop: Desktop }>('/api/host/desktop', 'PUT', patch)).desktop); } catch (err) { says(err); }
    });
  };
  if (error) return <><Failure text={error} retry={() => void again()} /><p className="muted">These settings can only be changed on the computer that runs the app.</p></>;
  if (!d) return <p className="muted" aria-busy="true">Loading…</p>;
  return <>
    <p className="muted">For the Eomara AI app of this computer. It takes a change over within a few seconds.</p>
    <section aria-label="Start"><h2>Start</h2><div className="group">
      <Switch label="Open at login" hint="The app starts with the computer, in the background" on={d.login} change={(login) => void save({ login })} />
      <Switch label="Show in the menu bar" hint="On Windows, in the notification area. Off: closing the window ends the app" on={d.tray} change={(tray) => void save({ tray })} />
      <Switch label="Keep the computer awake" hint={d.can_stay_awake ? 'Only while an agent works. The screen may still go dark' : 'Not possible on this system'} on={d.awake} disabled={!d.can_stay_awake} change={(awake) => void save({ awake })} />
    </div></section>
    <section aria-label="Shortcut"><h2>From anywhere</h2><div className="group">
      <ShortcutKeys label="Shortcut" hint="Opens the app over any other program" value={d.shortcut} change={(shortcut) => void save({ shortcut })} />
      <ShortcutKeys label="Shortcut for Pilot" hint="Opens a small window that stays on top, to speak or write to Pilot" value={d.pilot_shortcut} change={(pilot_shortcut) => void save({ pilot_shortcut })} /></div></section>
    <section aria-label="Downloads"><h2>Downloads</h2><div className="group"><Switch label="Ask where to save" hint="Off: files go to your Downloads folder" on={d.ask_downloads} change={(ask_downloads) => void save({ ask_downloads })} /></div></section>
  </>;
}
