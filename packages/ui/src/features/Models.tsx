import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { api, messageOf } from '../api/client';
import type { Provider, Providers } from '../api/types';
import { Icon } from '../shell/Icon';
import { app, ask, refreshModels, toast } from '../state/app';
import { useStore } from '../state/store';
import { Failure, SubPage } from './parts';
import { saysNothing, useSecured } from './Security';

const NAMES = { anthropic: 'Claude (Anthropic)', openai: 'OpenAI', gemini: 'Gemini (Google)' } as const;
type Check = { ok: boolean; models?: number; error?: string } | null;

/** Where answers come from: Ollama on this Mac, and cloud models with a key of the owner. */
export function Models() {
  const models = useStore(app, (s) => s.models);
  const admin = useStore(app, (s) => s.user?.is_admin);
  const [info, setInfo] = useState<Providers | null>(null);
  const [error, setError] = useState('');
  const load = useCallback(async () => {
    void refreshModels();
    if (!admin) return;
    try { setInfo(await api<Providers>('/api/providers')); setError(''); } catch (err) { setError(messageOf(err)); }
  }, [admin]);
  useEffect(() => { void load(); }, [load]);
  const local = models?.models.filter((name) => !/^(anthropic|openai|gemini)\//.test(name)) ?? [];
  const cloud = models?.models.filter((name) => /^(anthropic|openai|gemini)\//.test(name)) ?? [];
  return (
    <SubPage title="Models and keys" note="Local models keep every word on this Mac. Cloud models need your own key, and see what you send them."
      action={<button className="btn sm" type="button" onClick={() => void load()}><Icon name="refresh" size="sm" />Refresh</button>}>
      {error && <Failure text={error} retry={() => void load()} />}
      <section aria-label="Ollama">
        <h2>On this Mac</h2>
        <div className="card stack">
          <div className="row space-between wrap"><div><h3 className="card-title">Ollama</h3>{info && <p className="muted small">{info.ollama.url}</p>}</div>
            {info && <span className={'pill ' + (info.ollama.up ? 'done' : 'halted')}>{info.ollama.up ? 'Running' : 'Not running'}</span>}</div>
          {local.length ? <ul className="plain">{local.map((name) => <li key={name}><code>{name}</code>{name === models?.default ? ' (default)' : ''}</li>)}</ul> : <p className="muted">No model yet. In the Terminal, run <code>ollama pull qwen3.5:4b</code>.</p>}
        </div>
      </section>
      <section aria-label="Cloud models">
        <h2>In the cloud</h2>
        {!admin && <p className="muted small">Only the admin account can add keys.</p>}
        {info?.providers.map((p) => <ProviderCard key={p.name} provider={p} models={cloud.filter((m) => m.startsWith(p.name + '/'))} changed={load} />)}
      </section>
    </SubPage>
  );
}

function ProviderCard({ provider: p, models, changed }: { provider: Provider; models: string[]; changed(): Promise<void> }) {
  const { secured, prompt } = useSecured();
  const [key, setKey] = useState('');
  const [base, setBase] = useState(p.base_url ?? '');
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState<Check>(null);
  const save = async (body: { key?: string; base_url?: string | null }) => {
    setBusy(true); setSaid(null);
    try { const r = await secured<{ check: Check }>('/api/providers/' + p.name, 'PUT', body); setKey(''); setSaid(r.check); await changed(); }
    catch (err) { if (!saysNothing(err)) setSaid({ ok: false, error: messageOf(err) }); }
    finally { setBusy(false); }
  };
  const submit = (e: FormEvent) => { e.preventDefault(); if (!busy && key.trim()) void save({ key: key.trim(), base_url: base.trim() }); };
  return (
    <form className="card stack" onSubmit={submit} aria-label={NAMES[p.name]}>
      <div className="row space-between wrap"><h3 className="card-title">{NAMES[p.name]}</h3><span className={'pill' + (p.has_key ? ' done' : '')}>{p.has_key ? `Key ends in ${p.tail}` : 'No key'}</span></div>
      {p.from_env ? <p className="muted small">The key comes from the environment of the engine. Change it there.</p> : <>
        <label className="field">API key<input className="input" type="password" autoComplete="off" spellCheck={false} value={key} placeholder={p.has_key ? 'Paste a new key to replace it' : 'Paste your key'} onChange={(e) => setKey(e.target.value)} /></label>
        <details><summary className="small">Another address</summary>
          <label className="field">Address<input className="input" type="url" value={base} placeholder={p.default_base_url} autoCapitalize="none" spellCheck={false} onChange={(e) => setBase(e.target.value)} /></label>
          <p className="muted small">For a compatible service. Leave it empty for the usual one. The key is sent to this address.</p>
        </details>
        <div className="row"><button className="btn sm primary" type="submit" disabled={busy || !key.trim()}>{busy ? 'Checking…' : 'Save and check'}</button>
          {p.has_key && <button className="btn sm danger" type="button" disabled={busy} onClick={() => ask({ title: 'Remove key?', text: `Models of ${NAMES[p.name]} can no longer be used here. The key itself stays valid until you delete it at the provider.`, ok: 'Remove', danger: true, run: async () => { await save({ key: '' }); toast('Key removed'); } })}>Remove</button>}</div>
      </>}
      {said && (said.ok ? <p className="small" role="status">The key works. {said.models} models are available.</p> : <p className="error" role="alert">{said.error}</p>)}
      {models.length > 0 && <p className="muted small">{models.map((m) => m.split('/')[1]).join(', ')}</p>}
      {prompt}
    </form>
  );
}
