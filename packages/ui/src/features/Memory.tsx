import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { api, messageOf } from '../api/client';
import type { Memory } from '../api/types';
import { copyText, saveFile, shortDate } from '../lib/util';
import { Icon } from '../shell/Icon';
import { app, ask, navigate, saveDoc, toast, type Remember } from '../state/app';
import { useStore } from '../state/store';
import { Failure, SubPage, Switch } from './parts';

const MOST = 300;

/** What the app remembers about the person, and whether it does. */
export function MemoryPage() {
  const ready = useStore(app, (s) => s.settings === 'ready');
  const memory = useStore(app, (s) => s.memory);
  const [list, setList] = useState<Memory[] | null>(null);
  const [error, setError] = useState('');
  const [text, setText] = useState('');
  const [editing, setEditing] = useState<Memory | null>(null);
  const [saving, setSaving] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const load = useCallback(async () => { try { setList((await api<{ memories: Memory[] }>('/api/memories')).memories); setError(''); } catch (err) { setError(messageOf(err)); } }, []);
  useEffect(() => { void load(); }, [load]);
  const save = (patch: Partial<Remember>) => saveDoc('memory', { ...app.get().memory, ...patch }).catch((err) => toast('Could not save: ' + messageOf(err)));
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!text.trim() || saving) return;
    setSaving(true);
    try {
      if (editing) await api('/api/memories/' + editing.id, 'PATCH', { text }); else await api('/api/memories', 'POST', { text });
      setText(''); setEditing(null); await load();
    } catch (err) { toast(messageOf(err)); }
    setSaving(false);
  };
  const remove = async (m: Memory) => { try { await api('/api/memories/' + m.id, 'DELETE'); if (editing?.id === m.id) { setEditing(null); setText(''); } await load(); } catch (err) { toast(messageOf(err)); } };
  const clear = () => ask({ title: 'Forget everything?', text: 'All entries on this page are removed for good. Your chats stay.', ok: 'Forget', danger: true, run: async () => { await api('/api/memories', 'DELETE'); await load(); } });
  return (
    <SubPage title="Memory" note="So that you do not have to say things twice. It is kept on your Mac, and only you can see it.">
      {ready && <div className="group">
        <Switch label="Remember facts about me" hint="From /remember, “remember that…”, and what you say about yourself in chats" on={memory.facts} change={(facts) => void save({ facts })} />
        <Switch label="Look into my earlier chats" hint="When a question is about something you discussed before" on={memory.chats} change={(chats) => void save({ chats })} />
        <Switch label="Also with cloud models" hint="Off: Claude, OpenAI and Gemini get nothing of this" on={memory.cloud} change={(cloud) => void save({ cloud })} />
      </div>}
      <h2>Saved</h2>
      <form className="row memory-add" onSubmit={(e) => void submit(e)}>
        <input ref={inputRef} className="input grow" aria-label={editing ? 'Change this entry' : 'Something to remember'} placeholder="I prefer answers with code first" value={text} maxLength={MOST} onChange={(e) => setText(e.target.value)} />
        <button className="btn primary" type="submit" disabled={!text.trim() || saving}>{editing ? 'Save' : 'Add'}</button>
        {editing && <button className="btn" type="button" onClick={() => { setEditing(null); setText(''); }}>Cancel</button>}
      </form>
      {error && <Failure text={error} retry={() => void load()} />}
      {list && <div className="group">
        {list.map((m) => <div key={m.id} className="cell"><span className="cell-main memory"><b>{m.text}</b><small>{m.learned ? 'From a chat' : 'Saved by you'}, {shortDate(m.updated_at)}
          {m.conversation_id && <> · <button className="text-btn" type="button" onClick={() => navigate('/app/c/' + m.conversation_id)}>Open the chat</button></>}</small></span>
          <button className="icon-btn" type="button" aria-label={'Change: ' + m.text} onClick={() => { setEditing(m); setText(m.text); inputRef.current?.focus(); inputRef.current?.scrollIntoView({ block: 'nearest' }); }}><Icon name="pencil" size="sm" /></button>
          <button className="icon-btn" type="button" aria-label={'Forget: ' + m.text} onClick={() => void remove(m)}><Icon name="trash" size="sm" /></button></div>)}
        {!list.length && <div className="cell muted">Nothing yet. Add something above, or write /remember in a chat.</div>}
      </div>}
      <p className="muted small">An entry from a chat goes when you delete its message or chat. Temporary chats neither read nor save any of this. What looks like a password or a key is refused.</p>
      <Move list={list ?? []} added={load} />
      {!!list?.length && <div className="row"><button className="btn sm danger" type="button" onClick={clear}>Forget everything</button></div>}
    </SubPage>
  );
}

const QUESTION = 'Write down everything you remember about me, and the instructions I gave you for your answers. One entry for each line, each starting with "- ", in my own words where you have them. Leave out passwords and keys. Write only the list.';
/** Takes the memory along to another assistant, or from one. */
function Move({ list, added }: { list: Memory[]; added(): Promise<void> }) {
  const [text, setText] = useState('');
  const [said, setSaid] = useState('');
  const [busy, setBusy] = useState(false);
  const take = async (e: FormEvent) => {
    e.preventDefault();
    if (busy || !text.trim()) return;
    setBusy(true);
    try {
      const r = await api<{ added: number; known: number; skipped: { text: string; why: string }[] }>('/api/memories/import', 'POST', { text });
      setSaid(`${r.added} ${r.added === 1 ? 'entry was' : 'entries were'} added.${r.known ? ` ${r.known} were here already.` : ''}${r.skipped.length ? ` ${r.skipped.length} were left out: ${r.skipped[0]!.why}` : ''}`);
      setText('');
      await added();
    } catch (err) { setSaid(messageOf(err)); }
    setBusy(false);
  };
  const file = () => saveFile(new Blob(['# What Eomara AI remembers about me\n\n' + list.map((m) => `- ${m.text}`).join('\n') + '\n'], { type: 'text/markdown' }), 'eomara-memory.md').catch(() => toast('Could not save the file.'));
  return (
    <section aria-label="Move your memory"><h2>From and to another assistant</h2>
      <div className="group"><button className="cell" type="button" disabled={!list.length} onClick={() => void file()}><Icon name="download" /><span className="cell-main"><b>Export memory</b><small>One Markdown file with every entry. Other assistants can read it</small></span></button>
        <button className="cell" type="button" onClick={async () => { toast(await copyText(QUESTION) ? 'Copied. Ask the other assistant with it, and paste its answer below' : 'Could not copy'); }}><Icon name="copy" /><span className="cell-main"><b>Copy the question for another assistant</b><small>Its answer is a list that you can paste here</small></span></button></div>
      <form className="card stack-sm" onSubmit={(e) => void take(e)}><label className="field">Paste a list<textarea className="input area" rows={4} maxLength={60000} value={text} placeholder={'- I work with Rust\n- I like short answers'} onChange={(e) => setText(e.target.value)} /></label>
        {said && <p className="small" role="status">{said}</p>}<div><button className="btn sm primary" type="submit" disabled={busy || !text.trim()}>Import memory</button></div></form>
    </section>
  );
}
