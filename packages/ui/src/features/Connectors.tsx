import { useState, type FormEvent } from 'react';
import { api, messageOf } from '../api/client';
import type { Plugin } from '../api/types';
import { Modal } from '../shell/Dialogs';
import { SecretField } from '../shell/SecretField';
import { toast } from '../state/app';
import { useElsewhere } from './parts';
import { saysNothing, type useSecured } from './Security';

// The windows and lists of the page Tool servers: connect an app, add or edit a server, decide about tools.

export const POLICIES = [['ask', 'Ask before each call'], ['allow', 'Allow tools you have seen'], ['read_only', 'Reading tools only'], ['blocked', 'Blocked']] as const;
export type Suggested = {
  id: string; name: string; category: string; transport: string; access: string; policy: string; description: string;
  endpoint?: string; needs?: string; secret_name?: string; docs?: string; scope?: string; reading?: string;
};
export type Found = { app: string; name: string; transport: string; endpoint: string; secrets: string[]; hidden: boolean };
export type Tool = { name: string; description: string; read_only: boolean; destructive?: boolean; digest: string; state: 'new' | 'changed' | 'same'; permission: string | null; now: string };
export type Prompt = { name: string; description: string; arguments: { name: string; description: string; required: boolean }[] };
export type Offer = { tools: Tool[]; reading: Tool | null; resources: { uri: string; name: string; description: string }[]; prompts: Prompt[]; most: number };
type Secured = ReturnType<typeof useSecured>['secured'];

/** Where a sign-in sends the browser back to. An app that the person registers must know this address. */
export const backTo = () => location.origin + '/app/connect/server';
/** Words of a command, with "quotes" for one that has a space. */
export const words = (line: string) => [...line.matchAll(/"([^"]*)"|'([^']*)'|(\S+)/g)].map((m) => m[1] ?? m[2] ?? m[3] ?? '');
/** What a tool does when it has no permission of its own. The engine decides the same way. */
export const byServer = (policy: string, reads: boolean) => policy === 'blocked' || (policy === 'read_only' && !reads) ? 'Block' : policy === 'ask' ? 'Ask' : 'Allow';

function Secret({ label, what, value, required, change }: { label: string; what: string; value: string; required?: boolean; change(value: string): void }) {
  return <SecretField label={label} what={what} autoComplete="off" required={required} value={value} onValue={change} />;
}
function OwnApp({ id, secret, required, change }: { id: string; secret: string; required?: boolean; change(patch: { client_id?: string; client_secret?: string }): void }) {
  return <>
    <p className="small">Give the app that you register this address to come back to:</p>
    <pre className="code-mini"><code>{backTo()}</code></pre>
    <label className="field">Client ID<input className="input" value={id} required={required} maxLength={500} autoCapitalize="none" autoComplete="off" spellCheck={false} onChange={(e) => change({ client_id: e.target.value })} /></label>
    <Secret label="Client secret" what="secret" value={secret} change={(client_secret) => change({ client_secret })} />
  </>;
}

/** Shows what will be contacted. Only the button in it connects. */
export function Connect({ from, secured, onClose, onAdded }: { from: Suggested; secured: Secured; onClose(): void; onAdded(id: string): Promise<void> }) {
  const [form, setForm] = useState({ token: '', client_id: '', client_secret: '', reading: false });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const signsIn = from.access === 'sign_in' || from.access === 'own_app';
  const endpoint = (form.reading && from.reading) || from.endpoint || '';
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    setBusy(true); setError('');
    const secrets = form.token ? { token: form.token } : form.client_secret ? { client_secret: form.client_secret } : undefined;
    const config = { endpoint, description: from.description, scope: from.scope, client_id: form.client_id.trim() || undefined };
    let id;
    try { id = (await secured<{ plugin: Plugin }>('/api/plugins', 'POST', { name: from.name, transport: from.transport, policy_profile: from.policy, enabled: false, config, secrets })).plugin.id; }
    catch (err) { if (!saysNothing(err)) setError(messageOf(err)); setBusy(false); return; }
    if (signsIn) {
      try { location.assign((await api<{ url: string }>(`/api/plugins/${id}/sign-in`, 'POST', {})).url); return; }
      catch (err) { toast(`${from.name} was added, but you are not signed in. ${messageOf(err)}`); }
    }
    onClose();
    await onAdded(signsIn ? '' : id);
  };
  return (
    <Modal title={'Connect ' + from.name} onClose={onClose}>
      <form className="dlg" onSubmit={submit}>
        <h2>Connect {from.name}</h2>
        <p className="small">{from.description}</p>
        <p className="muted small">This app will contact:</p>
        <pre className="code-mini"><code>{endpoint}</code></pre>
        {from.needs && <p className="small">It needs {from.needs}.</p>}
        {from.access === 'token' && <Secret label="Access token" what="token" value={form.token} required change={(token) => setForm({ ...form, token })} />}
        {from.access === 'own_app' && <OwnApp id={form.client_id} secret={form.client_secret} required change={(p) => setForm({ ...form, ...p })} />}
        {from.reading && <label className="row small"><input type="checkbox" checked={form.reading} onChange={(e) => setForm({ ...form, reading: e.target.checked })} />Only let it read</label>}
        <p className="muted small">{signsIn && `You sign in at ${from.name} in the browser. `}The server stays off until you have looked at its tools, and agents then ask before each call.</p>
        {from.docs && <p className="small"><a href={from.docs} target="_blank" rel="noreferrer">What {from.name} says about it</a></p>}
        {error && <p className="error" role="alert">{error}</p>}
        <div className="dlg-foot"><button className="btn" type="button" onClick={onClose}>Cancel</button><button className="btn primary" type="submit" disabled={busy}>{signsIn ? 'Connect and sign in' : 'Connect'}</button></div>
      </form>
    </Modal>
  );
}

/** Adds a server of your own, or changes one. */
export function ServerForm({ from, found, edit, secured, onClose, onSaved }: { from?: Suggested; found?: Found; edit?: Plugin; secured: Secured; onClose(): void; onSaved(): Promise<void> }) {
  const elsewhere = useElsewhere();
  const start = edit?.config ?? from ?? found;
  const [form, setForm] = useState({
    name: edit?.name ?? from?.name ?? found?.name ?? '', transport: edit?.transport ?? from?.transport ?? found?.transport ?? (elsewhere ? 'streamable_http' : 'stdio'), target: start?.endpoint ?? '',
    description: edit?.config.description ?? from?.description ?? '', client_id: edit?.config.client_id ?? '', client_secret: '', scope: edit?.config.scope ?? '', token: '',
  });
  const [vars, setVars] = useState((from?.secret_name ? [from.secret_name] : found?.transport === 'stdio' && found.secrets.length ? found.secrets : ['']).map((name) => ({ name, value: '' })));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const local = form.transport === 'stdio';
  const target = form.target.trim();
  const moved = !!edit && target !== edit.config.endpoint;
  const resign = !!edit && (moved || form.client_id.trim() !== (edit.config.client_id ?? '') || form.scope.trim() !== (edit.config.scope ?? ''));
  const set = (patch: Partial<typeof form>) => setForm({ ...form, ...patch });
  const setVar = (at: number, patch: { name?: string; value?: string }) => setVars(vars.map((v, i) => i === at ? { ...v, ...patch } : v));
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    setBusy(true); setError('');
    const [command, ...args] = words(target);
    // An unchanged command keeps its words as they are stored, so that nothing counts as moved.
    const run = !local ? {} : edit && !moved ? { command: edit.config.command, args: edit.config.args } : { command, args };
    const config = { ...edit?.config, ...run, endpoint: target, description: form.description.trim(), client_id: (!local && form.client_id.trim()) || undefined, scope: (!local && form.scope.trim()) || undefined };
    const given = vars.filter((v) => v.name.trim() && v.value);
    const secrets = local ? (given.length ? Object.fromEntries(given.map((v) => [v.name.trim(), v.value])) : undefined)
      : form.token ? { token: form.token } : form.client_secret ? { client_secret: form.client_secret } : undefined;
    try {
      if (edit) await secured('/api/plugins/' + edit.id, 'PATCH', { name: form.name.trim(), config, secrets });
      else await secured('/api/plugins', 'POST', { name: form.name.trim(), transport: form.transport, policy_profile: from?.policy ?? 'ask', enabled: false, config, secrets });
      onClose(); await onSaved(); toast(edit ? 'Saved' : 'Added. Look at its tools, then switch it on.');
    } catch (err) { if (!saysNothing(err)) setError(messageOf(err)); setBusy(false); }
  };
  const title = edit ? `Edit ${edit.name}` : 'Add a tool server';
  const open = !!from?.secret_name || !!found?.secrets.length || !!edit?.config.client_id;
  return (
    <Modal title={title} onClose={onClose}>
      <form className="dlg" onSubmit={submit}>
        <h2>{title}</h2>
        {from?.needs && <p className="muted small">It needs {from.needs}.</p>}
        {found && <p className="muted small">{found.app} uses this server. Its settings there stay as they are.{found.secrets.length > 0 && ` It has secrets there, which were not read: ${found.secrets.join(', ')}.`}</p>}
        {found?.hidden && <p className="small">A part that may be a secret was left out. {target.includes('…') ? 'Fill in what stands as …, or remove it.' : 'Add it here if the server needs it.'}</p>}
        <label className="field">Name<input className="input" value={form.name} maxLength={80} required autoFocus onChange={(e) => set({ name: e.target.value })} /></label>
        {!edit && <label className="field">Kind<select className="input" value={form.transport} onChange={(e) => set({ transport: e.target.value })}><option value="stdio" disabled={!!elsewhere}>{elsewhere ? 'Program (only at the computer itself)' : 'Program on this computer'}</option><option value="streamable_http">Web address</option></select></label>}
        <label className="field">{local ? 'Command' : 'Address'}<input className="input" value={form.target} required maxLength={2000} autoCapitalize="none" spellCheck={false} placeholder={local ? '/path/to/server --option' : 'https://'} onChange={(e) => set({ target: e.target.value })} /></label>
        {local && <p className="muted small">The program runs with your rights, without a sandbox. It starts when you look at its tools, and for each task while the server is on.</p>}
        <label className="field">Description<input className="input" value={form.description} maxLength={300} onChange={(e) => set({ description: e.target.value })} /></label>
        {local ? <details open={open}><summary className="small">It needs a secret</summary>
          {vars.map((v, i) => <div key={i} className="pair"><label className="field">Name of the variable<input className="input" value={v.name} autoCapitalize="none" spellCheck={false} onChange={(e) => setVar(i, { name: e.target.value })} /></label>
            <Secret label="Value" what="value" value={v.value} change={(value) => setVar(i, { value })} /></div>)}
          <button className="btn sm" type="button" onClick={() => setVars([...vars, { name: '', value: '' }])}>Another variable</button>
        </details> : <>
          <details open={found && open}><summary className="small">It needs an access token</summary><Secret label="Access token" what="token" value={form.token} change={(token) => set({ token })} /></details>
          <details open={!!edit?.config.client_id}><summary className="small">It needs an app that you registered</summary>
            <OwnApp id={form.client_id} secret={form.client_secret} change={set} />
            <label className="field">Scopes<input className="input" value={form.scope} maxLength={2000} autoCapitalize="none" spellCheck={false} placeholder="Empty: what the server asks for" onChange={(e) => set({ scope: e.target.value })} /></label>
          </details></>}
        <p className="muted small">Secrets are stored encrypted, and given only to this server.{edit && ' The stored ones are not shown. New ones replace all of them.'}</p>
        {moved ? <p className="small" role="status">This is another {local ? 'program' : 'address'}: the server is switched off, and its secrets and permissions are forgotten.</p> : resign && <p className="small" role="status">Secrets are forgotten. Enter them again, or sign in again.</p>}
        {error && <p className="error" role="alert">{error}</p>}
        <div className="dlg-foot"><button className="btn" type="button" onClick={onClose}>Cancel</button><button className="btn primary" type="submit" disabled={busy || !form.name.trim() || !target || target.includes('…') || (local && vars.some((v) => v.value && !v.name.trim()))}>{edit ? 'Save' : 'Add'}</button></div>
      </form>
    </Modal>
  );
}

/** The tools of a server with a permission for each. What is saved holds only for the tools as they are shown here. */
export function ToolRules({ server, offer, fixed, onSaved }: { server: Plugin; offer: Offer; fixed: boolean; onSaved(on: boolean): Promise<void> }) {
  const all = [...offer.tools, ...(offer.reading ? [offer.reading] : [])];
  const [own, setOwn] = useState<Record<string, string>>(() => Object.fromEntries(all.map((t) => [t.name, t.permission ?? ''])));
  const [find, setFind] = useState('');
  const [busy, setBusy] = useState(false);
  const fresh = all.filter((t) => t.state !== 'same').length;
  const given = offer.tools.filter((t) => (own[t.name] || byServer(server.policy_profile, t.read_only).toLowerCase()) !== 'block').length;
  const changed = fresh > 0 || all.some((t) => (t.permission ?? '') !== own[t.name]);
  const save = async (on: boolean) => {
    if (busy) return;
    setBusy(true);
    try {
      await api(`/api/plugins/${server.id}/tools`, 'PUT', { tools: all.map((t) => ({ name: t.name, digest: t.digest, permission: own[t.name] || null })) });
      await onSaved(on);
    } catch (err) { toast('Could not save the permissions: ' + messageOf(err)); }
    setBusy(false);
  };
  const shown = all.filter((t) => (t.name + ' ' + t.description).toLowerCase().includes(find.trim().toLowerCase()));
  return (
    <section className="stack" aria-label={'Permissions of ' + server.name}>
      {fresh > 0 && <p className="small" role="status">{fresh === 1 ? '1 tool is' : `${fresh} tools are`} new or changed. Until you save, agents ask before using {fresh === 1 ? 'it' : 'them'}.</p>}
      {given > offer.most && <p className="small" role="status">An agent gets at most {offer.most} tools of a server, and {given} are not blocked. Block those that you do not need.</p>}
      {all.length > 12 && <input className="input" type="search" aria-label="Find a tool" placeholder="Find a tool" value={find} onChange={(e) => setFind(e.target.value)} />}
      <ul className="plain">{shown.map((t) => {
        const name = t === offer.reading ? 'Read its resources' : t.name;
        return <li key={t.name} className="tool-rule">
          <div><code>{name}</code> {t.state !== 'same' && <span className="pill medium">{t.state === 'new' ? 'New' : 'Changed'}</span>}{t !== offer.reading && t.read_only && <span className="muted small"> (says it only reads)</span>}{t.destructive && <span className="muted small"> (says it can delete or overwrite)</span>}
            {t.description && <p className="muted small lines">{t.description}</p>}</div>
          <select className="input access" disabled={fixed} aria-label={'Permission of ' + name} value={own[t.name]} onChange={(e) => setOwn({ ...own, [t.name]: e.target.value })}>
            <option value="">As the server: {byServer(server.policy_profile, t.read_only)}</option><option value="allow">Allow</option><option value="ask">Ask</option><option value="block">Block</option></select>
        </li>; })}</ul>
      {!all.length && <p className="muted small">This server has no tools.</p>}
      {!fixed && <div className="row wrap">
        {!server.enabled && <button className="btn sm primary" type="button" disabled={busy} onClick={() => void save(true)}>Save and switch on</button>}
        <button className="btn sm" type="button" disabled={busy || !changed} onClick={() => void save(false)}>Save permissions</button>
      </div>}
      <p className="muted small">Allowed tools still ask when text from outside is in a task. If the server changes a tool, it asks again until you look at it here.</p>
    </section>
  );
}

/** Apps that people use a lot, and servers that other apps on this computer have. Nothing is contacted before a button is pressed. */
export function Catalog({ list, admin, pick, pickFound }: { list: Suggested[]; admin: boolean; pick(c: Suggested): void; pickFound(f: Found): void }) {
  const [find, setFind] = useState('');
  const [all, setAll] = useState(false);
  const [found, setFound] = useState<{ servers: Found[]; apps: string[] } | null>(null);
  const elsewhere = useElsewhere();
  const [busy, setBusy] = useState(false);
  const word = find.trim().toLowerCase();
  const hits = list.filter((c) => [c.name, c.category, c.description].join(' ').toLowerCase().includes(word));
  const shown = word || all ? hits : hits.filter((c) => c.transport !== 'builtin').slice(0, 10);
  const look = async () => {
    setBusy(true);
    try { setFound(await api('/api/plugins/found')); } catch (err) { toast(messageOf(err)); }
    setBusy(false);
  };
  return (
    <section aria-label="Connect an app">
      <h2>Connect an app</h2>
      <p className="muted small">Nothing here runs or is contacted before you connect it.</p>
      <input className="input catalog-find" type="search" aria-label="Find an app" placeholder={`Search ${list.length} apps and servers`} value={find} onChange={(e) => setFind(e.target.value)} />
      {shown.map((c) => <article key={c.id} className="card row space-between" aria-label={c.name}>
        <div><h3 className="card-title">{c.name}</h3><p className="muted small">{c.category} · {c.description}{c.needs && ` Needs ${c.needs}.`}</p></div>
        {c.transport === 'builtin' ? <span className="pill done">Built in</span> : c.transport === 'stdio' && elsewhere ? admin && <span className="pill">Only at the computer</span> : admin && <button className="btn sm" type="button" aria-label={(c.transport === 'stdio' ? 'Add ' : 'Connect ') + c.name} onClick={() => pick(c)}>{c.transport === 'stdio' ? 'Add' : 'Connect'}</button>}
      </article>)}
      {!shown.length && <div className="card"><p className="muted">No app with this name. {admin && 'If it has an MCP server, press Add at the top and enter its address.'}</p></div>}
      <div className="row wrap">
        {!word && !all && hits.length > shown.length && <button className="btn sm" type="button" onClick={() => setAll(true)}>Show all {hits.length}</button>}
        {admin && !elsewhere && <button className="btn sm" type="button" disabled={busy} onClick={() => void look()}>Look in other apps on this computer</button>}
      </div>
      {found && <div className="stack found" role="region" aria-label="Found in other apps">
        <p className="muted small">{found.apps.length ? `Looked at the settings of ${found.apps.join(', ')}. ` : 'No other app with tool servers was found. '}{found.apps.length > 0 && (found.servers.length ? 'Values of secrets were not taken over, and nothing was started.' : 'They have no tool servers.')}</p>
        {found.servers.map((f, i) => <article key={i} className="card row space-between" aria-label={`${f.name} in ${f.app}`}>
          <div><h3 className="card-title">{f.name}</h3><p className="muted small">{f.app}</p><pre className="code-mini"><code>{f.endpoint}</code></pre></div>
          <button className="btn sm" type="button" aria-label={`Add ${f.name} from ${f.app}`} onClick={() => pickFound(f)}>Add</button>
        </article>)}
      </div>}
    </section>
  );
}
