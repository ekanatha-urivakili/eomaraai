import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { api, messageOf } from '../api/client';
import type { Collection, FileRef, Passage } from '../api/types';
import { readAsDataURL } from '../lib/util';
import { Icon } from '../shell/Icon';
import { ask, navigate, toast } from '../state/app';
import { openChat } from '../state/chat';
import { knowledge, refreshKnowledge } from '../state/knowledge';
import { useStore } from '../state/store';
import { refreshWorkspace, workspace } from '../state/workspace';
import { Failure, SubPage, Switch } from './parts';

const STAGE: Record<string, string> = { reading: 'Reading', meaning: 'Learning the meaning of' };
const amount = (n: number, one: string) => `${n.toLocaleString()} ${one}${n === 1 ? '' : 's'}`;

/** The documents that answers can come from. */
export function KnowledgePage() {
  const list = useStore(knowledge, (s) => s.list);
  const embedder = useStore(knowledge, (s) => s.embedder);
  const [error, setError] = useState('');
  const [name, setName] = useState('');
  const [open, setOpen] = useState('');
  const load = useCallback(() => refreshKnowledge().then(() => setError(''), (err) => setError(messageOf(err))), []);
  useEffect(() => { void load(); }, [load]);
  const create = async (e: FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return;
    try { const { knowledge: k } = await api<{ knowledge: Collection }>('/api/knowledge', 'POST', { name }); setName(''); await load(); setOpen(k.id); }
    catch (err) { toast(messageOf(err)); }
  };
  const shown = list?.find((k) => k.id === open) ? open : list?.length === 1 ? list[0]!.id : '';
  return (
    <SubPage title="Knowledge" note="Answers from your own documents, with a number at each statement that shows where it comes from. The documents stay on your Mac.">
      <form className="row memory-add" onSubmit={(e) => void create(e)}>
        <input className="input grow" aria-label="Name of a new collection" placeholder="Name of a new collection, such as Travel rules" maxLength={80} value={name} onChange={(e) => setName(e.target.value)} />
        <button className="btn primary" type="submit" disabled={!name.trim()}>Create</button>
      </form>
      {error && <Failure text={error} retry={() => void load()} />}
      {list && !list.length && <div className="card stack-sm"><b>How it works</b>
        <p className="small muted">1. Create a collection, and add files, a folder or a text. 2. In a chat, press the book beside the message box and choose it. 3. Ask. Each statement gets a number, and a press on it shows the passage.</p>
        <p className="small muted">When nothing in the documents fits, the answer says so. Statements that are not in the sources are marked. That catches a lot, but not everything: open the passage before you rely on something important.</p></div>}
      {!!list?.length && <div className="group">{list.map((k) => (
        <button key={k.id} className="cell" type="button" aria-expanded={k.id === shown} onClick={() => setOpen(k.id === shown ? '' : k.id)}><Icon name="book" />
          <span className="cell-main"><b>{k.name}</b><small>{amount(k.documents, 'document')}{k.strict ? '' : ' · with what the model knows'}{k.cloud_allowed ? ' · cloud models too' : ''}</small></span><Icon name={k.id === shown ? 'chevron' : 'chevron-r'} size="sm" /></button>))}</div>}
      {shown && <Details key={shown} id={shown} changed={load} embedder={embedder} />}
    </SubPage>
  );
}

function Details({ id, changed, embedder }: { id: string; changed(): Promise<void>; embedder: string }) {
  const [k, setK] = useState<Collection | null>(null);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [text, setText] = useState<{ name: string; text: string } | null>(null);
  const picker = useRef<HTMLInputElement>(null);
  const folders = useStore(workspace, (s) => s.info?.folders) ?? [];
  const path = '/api/knowledge/' + id;
  const load = useCallback(async () => { try { setK((await api<{ knowledge: Collection }>(path)).knowledge); setError(''); } catch (err) { setError(messageOf(err)); } }, [path]);
  useEffect(() => { void load(); void refreshWorkspace(); }, [load]);
  const working = !!k?.job;
  useEffect(() => { // reading goes on without this page
    if (!working) return;
    const t = setInterval(() => void load(), 900);
    return () => { clearInterval(t); void changed(); };
  }, [working, load, changed]);
  const act = async (what: () => Promise<{ knowledge: Collection }>): Promise<boolean> => {
    setBusy(true);
    let ok = false;
    try { setK((await what()).knowledge); await changed(); ok = true; } catch (err) { toast(messageOf(err)); await load(); }
    setBusy(false);
    return ok;
  };
  const upload = async (files: File[]) => {
    setBusy(true);
    for (const f of files) {
      if (f.size > (/\.(pdf|docx?)$/i.test(f.name) ? 10 : 1) * 1024 * 1024) { toast(`${f.name} is too large. Put it into a folder and add the folder, which takes larger files.`); continue; }
      try {
        const data = await readAsDataURL(f);
        const saved = await api<FileRef>('/api/files', 'POST', { name: f.name, data: data.slice(data.indexOf(',') + 1) });
        setK((await api<{ knowledge: Collection }>(path + '/sources', 'POST', { file_id: saved.id })).knowledge);
      } catch (err) { toast(`${f.name}: ${messageOf(err)}`); }
    }
    await changed();
    setBusy(false);
  };
  if (error) return <Failure text={error} retry={() => void load()} />;
  if (!k) return <span className="spinner" role="img" aria-label="Loading" />;
  const out = (what: string, label: string) => ask({ title: `Take out “${label}”?`, text: 'Answers no longer come from it. The file itself stays where it is.', ok: 'Take out', danger: true, run: async () => { await act(() => api(`${path}/sources/${what}`, 'DELETE')); } });
  const free = folders.filter((f) => !f.ended && !k.folders?.some((x) => x.id === f.id));
  return (
    <section className="card stack knowledge" aria-label={k.name}>
      <div className="row wrap space-between"><h2 className="card-title">{k.name}</h2>
        <div className="row wrap"><button className="btn sm primary" type="button" disabled={!k.documents} onClick={() => void openChat('', { knowledge: k.id }).then(() => navigate('/app/new'))}>Ask about it</button>
          <button className="btn sm danger" type="button" onClick={() => ask({ title: `Delete “${k.name}”?`, text: 'The collection goes. Your files, folders and chats stay.', ok: 'Delete', danger: true, run: async () => { await api(path, 'DELETE'); await changed(); } })}>Delete</button></div></div>
      <div className="row wrap">
        <input ref={picker} type="file" hidden multiple accept=".pdf,.doc,.docx,.txt,.md,.csv,.json,.yaml,.yml,.xml,.log,text/*" onChange={(e) => { void upload([...(e.target.files ?? [])]); e.target.value = ''; }} />
        <button className="btn sm" type="button" disabled={busy} onClick={() => picker.current?.click()}><Icon name="plus" size="sm" />Add files</button>
        <button className="btn sm" type="button" disabled={busy} onClick={() => setText(text ? null : { name: '', text: '' })}><Icon name="pencil" size="sm" />Write a text</button>
        {free.length > 0 && <select className="input access" aria-label="Add a folder" value="" disabled={busy || working} onChange={(e) => void act(() => api(path + '/sources', 'POST', { folder_id: e.target.value }))}>
          <option value="" disabled>Add a folder…</option>{free.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}</select>}
        <button className="btn sm" type="button" onClick={() => navigate('/app/space')}><Icon name="folder" size="sm" />Allow another folder</button>
      </div>
      {text && <form className="stack-sm" onSubmit={(e) => { e.preventDefault(); void act(() => api(path + '/sources', 'POST', text)).then((ok) => { if (ok) setText(null); }); }}>
        <input className="input" aria-label="Name of the text" placeholder="Name, such as House rules" maxLength={200} value={text.name} onChange={(e) => setText({ ...text, name: e.target.value })} />
        <textarea className="input area" aria-label="Text" rows={5} value={text.text} onChange={(e) => setText({ ...text, text: e.target.value })} />
        <div><button className="btn sm primary" type="submit" disabled={busy || !text.name.trim() || !text.text.trim()}>Save the text</button></div></form>}
      {k.job && <div className="stack-sm" role="status"><span className="small">{STAGE[k.job.stage] ?? 'Working on'} {k.job.total ? `${k.job.done} of ${k.job.total}` : 'the documents'}…</span><progress max={k.job.total || 1} value={k.job.done} aria-label="Progress" /></div>}
      {(!!k.folders?.length || !!k.sources?.length) && <div className="group">
        {k.folders?.map((f) => <div key={f.id} className="cell"><Icon name="folder" /><span className="cell-main"><b>{f.name}</b><small>{amount(f.documents, 'document')}{f.over ? ' · the time for this folder is over, so it is left out' : ''}</small></span>
          <button className="icon-btn" type="button" aria-label={'Read again: ' + f.name} title="Read what changed" disabled={busy || working || f.over} onClick={() => void act(() => api(path + '/update', 'POST', {}))}><Icon name="refresh" size="sm" /></button>
          <button className="icon-btn" type="button" aria-label={'Take out: ' + f.name} onClick={() => out(f.id, f.name)}><Icon name="trash" size="sm" /></button></div>)}
        {k.sources?.map((s) => <div key={s.id} className="cell"><Icon name="file" /><span className="cell-main"><b>{s.name}</b><small>{amount(s.chars, 'character')}{s.cut ? ' · only the first part, because it is very long' : ''}</small></span>
          <button className="icon-btn" type="button" aria-label={'Take out: ' + s.name} onClick={() => out(s.id, s.name)}><Icon name="trash" size="sm" /></button></div>)}
      </div>}
      {!!k.left_out?.length && <details className="small"><summary>{amount(k.left_out.length, 'file')} left out</summary><ul className="plain">{k.left_out.map((x, i) => <li key={i}><b>{x.name}</b> <span className="muted">{x.why}</span></li>)}</ul></details>}
      <div className="group">
        <Switch label="Only from these documents" hint="When they say nothing about a question, the answer says so. Off: the model may add what it knows, without a number" on={k.strict} change={(strict) => void act(() => api(path, 'PATCH', { strict }))} />
        <Switch label="Cloud models may read it" hint="Off: only models on this Mac. On: the passages that fit go to Claude, OpenAI or Gemini when you choose one" on={k.cloud_allowed} change={(cloud_allowed) => void act(() => api(path, 'PATCH', { cloud_allowed }))} />
      </div>
      <p className="small muted">{embedder ? (k.with_meaning < k.pieces ? 'Found by words for now. Finding by meaning is being prepared.' : 'Found by words and by meaning.') : 'Found by words. To find by meaning too, get a model such as embeddinggemma under Models and keys.'}</p>
      {k.documents > 0 && <Find path={path} />}
    </section>
  );
}

/** Shows what a question would find, without a model. */
function Find({ path }: { path: string }) {
  const [q, setQ] = useState('');
  const [hits, setHits] = useState<Passage[] | null>(null);
  const go = async (e: FormEvent) => { e.preventDefault(); if (!q.trim()) return; try { setHits((await api<{ passages: Passage[] }>(path + '/search', 'POST', { query: q, limit: 5 })).passages); } catch (err) { toast(messageOf(err)); } };
  return (
    <div className="stack-sm">
      <form className="row" onSubmit={(e) => void go(e)}><input className="input grow" type="search" aria-label="Look into the documents" placeholder="Try what a question finds" maxLength={2000} value={q} onChange={(e) => setQ(e.target.value)} /><button className="btn" type="submit" disabled={!q.trim()}>Find</button></form>
      {hits && !hits.length && <p className="small muted" role="status">Nothing fits.</p>}
      {hits?.map((p) => <details key={p.n} className="small hit"><summary><b>{p.name}</b> <span className="muted">{[p.place, p.heading].filter(Boolean).join(' · ')}</span></summary><pre className="passage" tabIndex={0}>{p.text}</pre></details>)}
    </div>
  );
}
