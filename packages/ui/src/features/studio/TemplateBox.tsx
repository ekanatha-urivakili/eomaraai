import { useEffect, useRef, useState } from 'react';
import { asMe, checkFetchError, currentUserHeader, messageOf } from '../../api/client';
import { TEMPLATES } from '../../lib/files';
import { readLines, type Line } from '../../lib/media';
import { readAsDataURL } from '../../lib/util';
import { useStore } from '../../state/store';
import { studio } from '../../state/studio';
import type { Look } from './engine/types';

export interface Template { name: string; look: Look; text: string; unread: string[] }
type Told = Omit<Line, 'progress'> & { template?: Template; progress?: { stage?: string; at?: number; of?: number } };

/** Asks for a file, and reads its colours, fonts and paper, and its text when that is wanted. */
export function TemplateBox({ model, done }: { model: string; done: (t: Template) => void }) {
  const file = useStore(studio, (s) => s.file);
  const [withText, setWithText] = useState(false);
  const [state, setState] = useState('');
  const [error, setError] = useState('');
  const stop = useRef<AbortController | null>(null);
  const fileInput = useRef<HTMLInputElement>(null);
  useEffect(() => () => stop.current?.abort(), []);

  const run = async (source: { file_id: string } | { name: string; data: string }) => {
    const control = new AbortController();
    stop.current = control;
    setError('');
    setState('Looking at the colours and fonts…');
    try {
      const who = currentUserHeader();
      const resp = await fetch('/api/studio/template', {
        method: 'POST',
        headers: { ...asMe(), 'Content-Type': 'application/json' },
        credentials: 'same-origin',
        signal: control.signal,
        body: JSON.stringify({ ...source, with_text: withText, model }),
      });
      await checkFetchError(resp, who);
      let made: Template | undefined;
      await readLines(resp, async (line) => {
        const t = line as Told;
        if (t.error) throw new Error(t.error);
        if (t.progress?.stage === 'reading') setState(`Reading page ${t.progress.at} of ${t.progress.of}…`);
        if (t.template) made = t.template;
      });
      if (!made) throw new Error('The connection ended too early. Try again.');
      studio.set({ file: null });
      done(made);
    } catch (err) {
      if ((err as Error).name !== 'AbortError') setError(messageOf(err));
    } finally {
      stop.current = null;
      setState('');
    }
  };
  const choose = async (picked: File | undefined) => {
    if (!picked) return;
    if (picked.size > 20 * 1024 * 1024) { setError(`${picked.name} exceeds 20 MB.`); return; }
    const data = await readAsDataURL(picked);
    await run({ name: picked.name, data: data.slice(data.indexOf(',') + 1) });
  };

  return (
    <div className="studio-brand-box">
      <p className="small muted">Takes the colours, fonts and paper of a PDF, a picture, a Word or PowerPoint file, a web page or a style sheet. A font that is not on this computer is replaced by a similar one.</p>
      <div className="row" style={{ alignItems: 'center', flexWrap: 'wrap' }}>
        {file && <button type="button" className="btn sm primary" disabled={!!state} onClick={() => void run({ file_id: file.id })}>Use {file.name}</button>}
        <button type="button" className={'btn sm' + (file ? '' : ' primary')} disabled={!!state} onClick={() => fileInput.current?.click()}>
          Choose a file
        </button>
        <input ref={fileInput} type="file" hidden aria-label="Template file" disabled={!!state} accept={TEMPLATES} onChange={(e) => { void choose(e.target.files?.[0]); e.target.value = ''; }} />
        <label className="row small" style={{ alignItems: 'center', cursor: 'pointer' }}>
          <input type="checkbox" checked={withText} disabled={!!state} onChange={(e) => setWithText(e.target.checked)} />
          Bring its text into the slides too
        </label>
        {state && <button type="button" className="btn sm" onClick={() => stop.current?.abort()}>Stop</button>}
        <span className={'small ' + (error ? 'error' : 'muted')} role="status">{error || state}</span>
      </div>
    </div>
  );
}
