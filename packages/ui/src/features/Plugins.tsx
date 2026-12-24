import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { api, messageOf } from '../api/client';
import type { Plugin } from '../api/types';
import { Modal } from '../shell/Dialogs';
import { Icon } from '../shell/Icon';
import { app, ask, navigate, refreshPlugins, toast } from '../state/app';
import { useStore } from '../state/store';
import { Failure, SubPage } from './parts';
import { saysNothing, useSecured } from './Security';

const POLICIES = [['ask', 'Ask before each call'], ['read_only', 'Reading tools only'], ['blocked', 'Blocked']] as const;
type Tool = { name: string; description: string; read_only: boolean };
type Prompt = { name: string; description: string; arguments: { name: string; description: string; required: boolean }[] };
type Suggested = { id: string; name: string; transport: string; access: string; policy: string; description: string; endpoint?: string; needs?: string; secret_name?: string };
type Offer = { tools: Tool[]; resources: { uri: string; name: string; description: string }[]; prompts: Prompt[] };

/** Servers of the Model Context Protocol. Their tools join the built-in tools of agents. */
export function Plugins() {
  const admin = useStore(app, (s) => s.user?.is_admin);
  const { secured, prompt } = useSecured();
  const [plugins, setPlugins] = useState<Plugin[] | null>(null);
  const [tools, setTools] = useState<Record<string, Offer | string>>({});
  const [picked, setPicked] = useState<{ server: Plugin; prompt: Prompt } | null>(null);
  const [error, setError] = useState('');
  const [adding, setAdding] = useState<true | Suggested | null>(null);
  const [catalog, setCatalog] = useState<Suggested[]>([]);
  useEffect(() => { api<{ connectors: Suggested[] }>('/api/connectors/catalog').then((r) => setCatalog(r.connectors), () => {}); }, []);
  const load = useCallback(async () => {
    try { setPlugins((await api<{ plugins: Plugin[] | null }>('/api/plugins')).plugins ?? []); setError(''); } catch (err) { setError(messageOf(err)); }
  }, []);
  useEffect(() => { void load(); }, [load]);
  const [busy, setBusy] = useState(false);
  useEffect(() => { // Buffer sends the browser back with a code. It leaves the address at once.
    const from = location.pathname;
    if (from !== '/app/connect/buffer' && from !== '/app/connect/server') return;
    const q = new URLSearchParams(location.search);
    navigate('/app/plugins', true);
    if (from === '/app/connect/server') {
      if (!q.get('code')) { toast('You are not signed in to the server.'); return; }
      api<{ name: string }>('/api/plugins/sign-in/complete', 'POST', { code: q.get('code'), state: q.get('state') ?? '', iss: q.get('iss') ?? '' })
        .then((r) => toast(`Signed in to ${r.name}. Look at its tools, then switch it on.`), (err) => toast('Not signed in: ' + messageOf(err)))
        .then(load);
      return;
    }
    if (!q.get('code')) { toast('Buffer was not connected.'); return; }
    api('/api/buffer/complete', 'POST', { code: q.get('code'), state: q.get('state') ?? '' })
      .then(() => toast('Buffer is connected. Open a picture in a chat to post it.'), (err) => toast('Buffer was not connected: ' + messageOf(err)))
      .then(() => Promise.all([load(), refreshPlugins()]));
  }, [load]);
  const connect = async () => {
    setBusy(true);
    try { location.assign((await api<{ url: string }>('/api/buffer/connect', 'POST', {})).url); } catch (err) { setBusy(false); toast(messageOf(err)); }
  };
  const disconnect = () => ask({
    title: 'Disconnect Buffer?', ok: 'Disconnect', danger: true, text: 'This app forgets its access. Posts and drafts in Buffer stay. To remove the app there too, open the settings of Buffer.',
    run: async () => { await api('/api/buffer', 'DELETE'); await Promise.all([load(), refreshPlugins()]); toast('Buffer is disconnected'); },
  });
  const signIn = async (p: Plugin) => {
    setBusy(true);
    try { location.assign((await api<{ url: string }>(`/api/plugins/${p.id}/sign-in`, 'POST', {})).url); } catch (err) { setBusy(false); toast(messageOf(err)); }
  };
  const signOut = (p: Plugin) => ask({
    title: `Sign out of ${p.name}?`, ok: 'Sign out', danger: true, text: 'This app forgets its access to the server.',
    run: async () => { await api(`/api/plugins/${p.id}/sign-in`, 'DELETE'); await load(); },
  });
  const buffer = plugins?.find((p) => p.config.slug === 'buffer');
  const others = plugins?.filter((p) => p !== buffer);
  const open = catalog.filter((c) => !plugins?.some((p) => p.name === c.name || (!!c.endpoint && p.config.endpoint === c.endpoint)));
  const change = async (p: Plugin, patch: { enabled?: boolean; policy_profile?: string }) => {
    try { await secured('/api/plugins/' + p.id, 'PATCH', patch); } catch (err) { if (!saysNothing(err)) toast('Could not change the server: ' + messageOf(err)); }
    await Promise.all([load(), refreshPlugins()]);
  };
  const test = async (p: Plugin) => {
    setTools((t) => ({ ...t, [p.id]: 'Connecting…' }));
    try { const r = await secured<Offer>(`/api/plugins/${p.id}/test`, 'POST', {}); setTools((t) => ({ ...t, [p.id]: r })); }
    catch (err) { setTools((t) => ({ ...t, [p.id]: saysNothing(err) ? '' : messageOf(err) })); }
  };
  return (
    <SubPage title="Tool servers" note="Agents can use tools of servers that speak the Model Context Protocol (MCP)." action={admin && <button className="btn sm" type="button" onClick={() => setAdding(true)}><Icon name="plus" size="sm" />Add</button>}>
      {adding && <NewServer from={adding === true ? undefined : adding} onClose={() => setAdding(null)} onSaved={load} secured={secured} />}
      {error && <Failure text={error} retry={() => void load()} />}
      <div className="callout warn"><Icon name="shield" /><p className="small">Add only servers that you trust. A local program runs with your rights on this Mac. What a server returns is treated as untrusted text, and after it an agent asks before every step that could send or change something.</p></div>
      {!plugins && !error && <p className="muted" aria-busy="true">Loading…</p>}
      {others && !others.length && <div className="card"><p className="muted">No server yet. Agents work with their built-in tools.</p></div>}
      {others?.map((p) => { const seen = tools[p.id]; return (
        <article key={p.id} className="card stack" aria-label={p.name}>
          <div className="row space-between wrap"><div><h2 className="card-title">{p.name}</h2><p className="muted small">{p.config.description || (p.transport === 'stdio' ? 'Local program' : 'Web address')}</p></div>
            <input className="toggle" type="checkbox" role="switch" disabled={!admin} aria-label={'Use ' + p.name} checked={p.enabled} onChange={(e) => void change(p, { enabled: e.target.checked })} /></div>
          <pre className="code-mini"><code>{p.config.endpoint}</code></pre>
          {admin && <div className="row wrap">
            <select className="input access" aria-label={'Policy of ' + p.name} value={p.policy_profile} onChange={(e) => void change(p, { policy_profile: e.target.value })}>{POLICIES.map(([id, label]) => <option key={id} value={id}>{label}</option>)}</select>
            <button className="btn sm" type="button" onClick={() => void test(p)}>Show tools</button>
            {p.transport === 'streamable_http' && <button className="btn sm" type="button" disabled={busy} onClick={() => p.connected ? signOut(p) : void signIn(p)}>{p.connected ? 'Sign out' : 'Sign in'}</button>}
            <button className="btn sm danger" type="button" onClick={() => ask({ title: 'Remove server?', text: `Agents can no longer use “${p.name}”.`, ok: 'Remove', danger: true, run: async () => { await api('/api/plugins/' + p.id, 'DELETE'); await load(); } })}>Remove</button>
          </div>}
          {typeof seen === 'string' ? seen && <p className="small" role="status">{seen}</p> : seen && <>
            <ul className="plain">{seen.tools.map((t) => <li key={t.name}><code>{t.name}</code>{t.read_only && ' (says it only reads)'} <span className="muted small">{t.description}</span></li>)}</ul>
            {seen.resources.length > 0 && <><h3 className="card-title">Resources that agents can read</h3>
              <ul className="plain">{seen.resources.map((r) => <li key={r.uri}><code>{r.uri}</code> <span className="muted small">{r.name}</span></li>)}</ul></>}
            {seen.prompts.length > 0 && <><h3 className="card-title">Prompts</h3>
              <ul className="plain">{seen.prompts.map((x) => <li key={x.name} className="row space-between"><span><code>{x.name}</code> <span className="muted small">{x.description}</span></span><button className="btn sm" type="button" aria-label={'Use ' + x.name} onClick={() => setPicked({ server: p, prompt: x })}>Use</button></li>)}</ul></>}
          </>}
        </article>
      ); })}
      {buffer && <section aria-label="Buffer">
        <h2>Posting</h2>
        <article className="card stack">
          <div className="row space-between"><div><h3 className="card-title">Buffer</h3><p className="muted small">Posts pictures and GIFs to your social channels. Nothing is sent before you press the button, and no model can reach it.</p></div>
            <input className="toggle" type="checkbox" role="switch" aria-label="Use Buffer" checked={buffer.enabled} onChange={(e) => void change(buffer, { enabled: e.target.checked })} /></div>
          <div className="row wrap plugin-row">
            {buffer.connected ? <span className="pill done">Connected</span> : <span className="pill">Not connected</span>}
            <button className={'btn sm' + (buffer.connected ? '' : ' primary')} type="button" disabled={busy} onClick={buffer.connected ? disconnect : () => void connect()}>{buffer.connected ? 'Disconnect' : 'Connect'}</button>
            <span className="grow" />
            <select className="input access" aria-label="Policy of Buffer" value={buffer.policy_profile} onChange={(e) => void change(buffer, { policy_profile: e.target.value })}><option value="ask">Post when I press the button</option><option value="read_only">Only show channels</option><option value="blocked">Blocked</option></select>
          </div>
          {buffer.connected && <p className="muted small">{buffer.enabled && buffer.policy_profile === 'ask' ? 'Open a picture in a saved chat, and press Post with Buffer.' : 'To post, switch it on and allow posting.'}</p>}
        </article>
      </section>}
      {plugins && open.length > 0 && <section aria-label="Suggested">
        <h2>Suggested</h2>
        <p className="muted small">Nothing here runs or is contacted before you add it, look at its tools and switch it on.</p>
        {open.map((c) => <article key={c.id} className="card row space-between" aria-label={c.name}>
          <div><h3 className="card-title">{c.name}</h3><p className="muted small">{c.description}{c.access === 'sign_in' && ' You sign in in the browser.'}{c.needs && ` Needs ${c.needs}.`}</p></div>
          {c.transport === 'builtin' ? <span className="pill done">Built in</span> : admin && <button className="btn sm" type="button" aria-label={'Add ' + c.name} onClick={() => setAdding(c)}>Add</button>}
        </article>)}
      </section>}
      {picked && <UsePrompt server={picked.server} prompt={picked.prompt} onClose={() => setPicked(null)} />}
      {prompt}
    </SubPage>
  );
}

/** Fills in a prompt of a server and puts the text into the form for agents, where the person reads it and starts the run. */
function UsePrompt({ server, prompt, onClose }: { server: Plugin; prompt: Prompt; onClose(): void }) {
  const [values, setValues] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    setBusy(true); setError('');
    try {
      const args = Object.fromEntries(Object.entries(values).filter(([, v]) => v));
      const { text } = await api<{ text: string }>(`/api/plugins/${server.id}/prompt`, 'POST', { name: prompt.name, arguments: args });
      app.set({ agentPreset: { agent: 'explorer', goal: text } });
      navigate('/app/agents');
    } catch (err) { setError(messageOf(err)); setBusy(false); }
  };
  return (
    <Modal title={prompt.name} onClose={onClose}>
      <form className="dlg" onSubmit={submit}>
        <h2>{prompt.name}</h2>
        <p className="muted small">The text comes from “{server.name}”. You can read and change it before an agent starts.</p>
        {prompt.arguments.map((a) => <label key={a.name} className="field">{a.name}<input className="input" required={a.required} maxLength={2000} placeholder={a.description} value={values[a.name] ?? ''} onChange={(e) => setValues({ ...values, [a.name]: e.target.value })} /></label>)}
        {error && <p className="error" role="alert">{error}</p>}
        <div className="dlg-foot"><button className="btn" type="button" onClick={onClose}>Cancel</button><button className="btn primary" type="submit" disabled={busy}>Continue</button></div>
      </form>
    </Modal>
  );
}

function NewServer({ from, onClose, onSaved, secured }: { from?: Suggested; onClose(): void; onSaved(): Promise<void>; secured: ReturnType<typeof useSecured>['secured'] }) {
  const [form, setForm] = useState({ name: from?.name ?? '', transport: from?.transport ?? 'stdio', description: from?.description ?? '', target: from?.endpoint ?? '', secret_name: from?.secret_name ?? '', secret: '' });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const local = form.transport === 'stdio';
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    setBusy(true); setError('');
    const target = form.target.trim();
    // Words, with "quotes" for one that has a space.
    const words = [...target.matchAll(/"([^"]*)"|'([^']*)'|(\S+)/g)].map((m) => m[1] ?? m[2] ?? m[3] ?? '');
    const config = local ? { command: words[0], args: words.slice(1), endpoint: target, description: form.description.trim() } : { endpoint: target, description: form.description.trim() };
    const secrets = !form.secret ? undefined : local ? { [form.secret_name.trim()]: form.secret } : { token: form.secret };
    try { await secured('/api/plugins', 'POST', { name: form.name.trim(), transport: form.transport, policy_profile: from?.policy ?? 'ask', enabled: false, config, secrets }); onClose(); await onSaved(); toast('Added. Look at its tools, then switch it on.'); }
    catch (err) { if (!saysNothing(err)) setError(messageOf(err)); setBusy(false); }
  };
  const set = (patch: Partial<typeof form>) => setForm({ ...form, ...patch });
  return (
    <Modal title="Add a tool server" onClose={onClose}>
      <form className="dlg" onSubmit={submit}>
        <h2>Add a tool server</h2>
        {from?.needs && <p className="muted small">It needs {from.needs}.</p>}
        <label className="field">Name<input className="input" value={form.name} maxLength={80} required autoFocus onChange={(e) => set({ name: e.target.value })} /></label>
        <label className="field">Kind<select className="input" value={form.transport} onChange={(e) => set({ transport: e.target.value })}><option value="stdio">Program on this Mac</option><option value="streamable_http">Web address</option></select></label>
        <label className="field">{local ? 'Command' : 'Address'}<input className="input" value={form.target} required maxLength={500} autoCapitalize="none" spellCheck={false} placeholder={local ? '/path/to/server --option' : 'https://'} onChange={(e) => set({ target: e.target.value })} /></label>
        <label className="field">Description<input className="input" value={form.description} maxLength={300} onChange={(e) => set({ description: e.target.value })} /></label>
        <details open={from?.access === 'token' || from?.access === 'secret'}><summary className="small">It needs a secret</summary>
          {local && <label className="field">Name of the variable<input className="input" value={form.secret_name} autoCapitalize="none" spellCheck={false} onChange={(e) => set({ secret_name: e.target.value })} /></label>}
          <label className="field">{local ? 'Value' : 'Access token'}<input className="input" type="password" autoComplete="off" value={form.secret} onChange={(e) => set({ secret: e.target.value })} /></label>
          <p className="muted small">It is stored encrypted, and given only to this server.</p>
        </details>
        {error && <p className="error" role="alert">{error}</p>}
        <div className="dlg-foot"><button className="btn" type="button" onClick={onClose}>Cancel</button><button className="btn primary" type="submit" disabled={busy || !form.name.trim() || !form.target.trim() || (local && !!form.secret && !form.secret_name.trim())}>Add</button></div>
      </form>
    </Modal>
  );
}
