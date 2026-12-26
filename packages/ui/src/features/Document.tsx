import { useCallback, useEffect, useRef, useState } from 'react';
import { messageOf } from '../api/client';
import type { Message } from '../api/types';
import { leadOf, makePdf, saveDocument, saveMarkdown, titleOfDocument } from '../lib/document';
import { copyText } from '../lib/util';
import { SaveDiagram } from '../markdown/Diagram';
import { Markdown } from '../markdown/Markdown';
import { Icon } from '../shell/Icon';
import { toast } from '../state/app';
import { chat, live, panel, saveDiagram } from '../state/chat';
import { useStore } from '../state/store';

/** Whether a message is a document, which has its place beside the chat. */
export const isDocument = (m: Message) => m.role === 'assistant' && m.intent === 'design-doc';
export const canBeDocument = (m: Message) => m.role === 'assistant' && m.content.length > 800;

function SaveButtons({ text, pdf }: { text: string; pdf: boolean }) {
  const [busy, setBusy] = useState(false);
  const [made, setMade] = useState<{ text: string; blob: Blob; name: string; note: string } | null>(null);
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  const asPdf = async () => {
    setBusy(true);
    try {
      const pdf = made?.text === text ? made : { ...await makePdf(text), text };
      if (!alive.current) return;
      setMade(pdf);
      await saveDocument(pdf.blob, pdf.name);
      if (pdf.note) toast(pdf.note);
    } catch (err) {
      if (!alive.current) return;
      // An iPhone opens the share sheet only right after a tap, and drawing took longer. The next tap has the file at hand.
      toast((err as Error).name === 'NotAllowedError' ? 'The PDF is ready. Tap “Save PDF” again.' : 'Could not save the PDF: ' + messageOf(err));
    }
    if (alive.current) setBusy(false);
  };
  const asMarkdown = () => void saveMarkdown(text).catch(() => toast('Could not save the file.'));
  return <>
    <button className={'btn sm' + (pdf ? '' : ' primary')} type="button" onClick={asMarkdown}><Icon name="download" size="sm" />Save .md</button>
    <button className={'btn sm' + (pdf ? ' primary' : '')} type="button" disabled={busy} onClick={() => void asPdf()}><Icon name="download" size="sm" />{busy ? 'Making the PDF…' : 'Save PDF'}</button>
  </>;
}

/** Stands in the chat for a document. */
export function DocumentCard({ id, text, question = '' }: { id: string; text: string; question?: string }) {
  const step = useStore(live, (s) => s.step);
  const open = useStore(panel, (s) => s.open === id);
  const writing = id === 'live';
  return (
    <div className="card doc-card" role="group" aria-label="Document">
      <div className="row"><Icon name="file" /><b className="grow">{text ? titleOfDocument(text) : 'Architecture document'}</b></div>
      {writing ? <>
        <p className="muted small" role="status">{step ? `Writing “${step.label}”, part ${step.at} of ${step.of}` : 'Preparing the model…'}</p>
        <progress max={step?.of || undefined} value={step ? Math.max(step.at - 1, 0) : undefined} aria-label="Progress of the document" />
        <p className="muted small">With a model on this computer a long document takes some minutes. You can go on with something else.</p>
      </> : <p className="muted small">{leadOf(text)}</p>}
      <div className="row wrap">
        <button className="btn sm" type="button" aria-pressed={open} disabled={!text} onClick={() => panel.set({ open: open ? '' : id })}><Icon name="eye" size="sm" />{open ? 'Close preview' : 'Preview'}</button>
        {!writing && <SaveButtons text={text} pdf={/\bpdf\b/i.test(question)} />}
      </div>
    </div>
  );
}

/** Shows a document beside the chat, or over it on a narrow screen. */
export function DocumentPanel() {
  const open = useStore(panel, (s) => s.open);
  return open ? <Panel key={open === 'live' ? 'live' : 'saved'} id={open} /> : null;
}
function Panel({ id }: { id: string }) {
  const writing = id === 'live';
  const written = useStore(live, (s) => (writing ? s.text : ''));
  const messages = useStore(chat, (s) => s.messages);
  const step = useStore(live, (s) => s.step);
  const [source, setSource] = useState(false);
  const at = messages.findIndex((m) => m.id === id);
  const text = writing ? written : messages[at]?.content ?? '';
  const save = useCallback((before: string, after: string) => saveDiagram(id, before, after), [id]);
  const close = () => panel.set({ open: '' });
  const box = useRef<HTMLElement>(null);
  useEffect(() => { if (!writing && at < 0) panel.set({ open: '' }); }, [writing, at]);
  useEffect(() => { if (!writing) box.current?.focus({ preventScroll: true }); }, [writing, id]);
  useEffect(() => {
    const key = (e: KeyboardEvent) => { if (e.key === 'Escape' && !e.defaultPrevented && !document.querySelector('dialog[open]')) panel.set({ open: '' }); };
    document.addEventListener('keydown', key);
    return () => document.removeEventListener('keydown', key);
  }, []);
  if (!writing && at < 0) return null; // the message was deleted
  return (
    <aside className="doc-panel" ref={box} tabIndex={-1} aria-label="Preview of the document">
      <header className="doc-head">
        <button className="icon-btn" type="button" aria-label="Close preview" onClick={close}><Icon name="x" /></button>
        <b className="grow">{text ? titleOfDocument(text) : 'Document'}</b>
        <div className="segments doc-view" role="radiogroup" aria-label="View">
          {[false, true].map((raw) => <label key={String(raw)}><input type="radio" name="doc-view" checked={source === raw} onChange={() => setSource(raw)} /><span>{raw ? 'Markdown' : 'Preview'}</span></label>)}
        </div>
      </header>
      <div className="doc-body" data-scroller="1">
        {source ? <pre className="doc-source" tabIndex={0}>{text}</pre> : <SaveDiagram value={writing ? null : save}><Markdown text={text} /></SaveDiagram>}
        {writing && <p className="muted small" role="status">{step ? `Writing “${step.label}”, part ${step.at} of ${step.of}` : 'Preparing the model…'}</p>}
      </div>
      {!writing && <footer className="doc-foot">
        <button className="btn sm" type="button" onClick={async () => { toast(await copyText(text) ? 'Copied' : 'Could not copy'); }}><Icon name="copy" size="sm" />Copy</button>
        <span className="grow" />
        <SaveButtons text={text} pdf={/\bpdf\b/i.test(messages[at - 1]?.content ?? '')} />
      </footer>}
    </aside>
  );
}
