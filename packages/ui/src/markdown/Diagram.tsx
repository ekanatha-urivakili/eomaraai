import { createContext, memo, useContext, useEffect, useState } from 'react';
import { copyText, saveFile } from '../lib/util';
import { Icon } from '../shell/Icon';
import { openPicture, toast } from '../state/app';
import { drawDiagram, drawnBefore } from './draw';

type Editor = typeof import('./DiagramEditor').DiagramEditor;

/** Puts a changed diagram in place of the old one. Without it, as in a shared chat, a diagram can only be looked at. */
export const SaveDiagram = createContext<((before: string, after: string) => Promise<void>) | null>(null);

/** A diagram with its text behind a button. The text stays in view while it is written, and when it cannot be drawn. */
export const Diagram = memo(function Diagram({ code, lang, complete }: { code: string; lang: string; complete: boolean }) {
  const [drawing, setDrawing] = useState(() => (complete ? drawnBefore(code) : undefined));
  const [error, setError] = useState('');
  const [asText, setAsText] = useState(false);
  const [editor, setEditor] = useState<{ Editor: Editor } | null>(null);
  const save = useContext(SaveDiagram);
  useEffect(() => {
    if (!complete) return;
    let here = true;
    setError('');
    drawDiagram(code).then((d) => { if (here) setDrawing(d); }, (err: Error) => { if (here) { setDrawing(undefined); setError(err.message); } });
    return () => { here = false; };
  }, [code, complete]);
  const picture = drawing && !asText;
  // Most people only look, so the editor is loaded when it is asked for. After an update its file may be gone.
  const edit = () => void import('./DiagramEditor').then((m) => setEditor({ Editor: m.DiagramEditor }), () => toast('The editor could not be loaded. Reload the app and try again.'));
  const download = () => void saveFile(new Blob([drawing!.file], { type: 'application/xml' }), 'diagram.drawio').catch(() => toast('Could not save the file.'));
  return (
    <div className="codeblock">
      <div className="codehead"><span>{picture ? 'diagram' : lang}</span><span className="grow" />
        {drawing && <button className="mini-btn" type="button" onClick={() => setAsText(!asText)}>{asText ? 'Show diagram' : 'Show text'}</button>}
        {drawing && save && <button className="mini-btn" type="button" title="Move, rename, add and connect shapes" onClick={edit}><Icon name="pencil" size="sm" />Edit</button>}
        {drawing && <button className="mini-btn" type="button" title="Save as a file that draw.io can open and change" onClick={download}><Icon name="download" size="sm" />draw.io</button>}
        {!picture && <button className="mini-btn" type="button" onClick={async () => { toast(await copyText(code) ? 'Copied' : 'Could not copy'); }}><Icon name="copy" size="sm" />Copy</button>}
      </div>
      {picture ? <button className="diagram" type="button" aria-label="Open diagram" onClick={() => openPicture({ src: drawing.src, alt: 'Diagram' })}><img src={drawing.src} alt="Diagram" /></button>
        : <pre tabIndex={0}><code>{code}</code></pre>}
      {editor && save && <editor.Editor code={code} save={(file) => save(code, file)} close={() => setEditor(null)} />}
      {error && <p className="diagram-note" role="status">This diagram could not be drawn: {error}.</p>}
    </div>
  );
});
