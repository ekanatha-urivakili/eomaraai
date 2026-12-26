import { useEffect, useRef, useState } from 'react';
import { messageOf } from '../api/client';
import { Modal } from '../shell/Dialogs';
import { Icon } from '../shell/Icon';
import { ask, toast } from '../state/app';

const SHAPES = [['box', 'Box'], ['storage', 'Storage'], ['queue', 'Queue'], ['decision', 'Decision'], ['group', 'Group'], ['text', 'Text']] as const;
interface State { undo: boolean; redo: boolean; selected: number; changed: boolean }
interface Said { editor?: boolean; state?: State; saved?: { file: string }; failed?: string }

/** Changes a diagram with the drawing surface of draw.io. It runs in a frame without an origin, a session or a network. */
export function DiagramEditor({ code, save, close }: { code: string; save(file: string): Promise<void>; close(): void }) {
  const frame = useRef<HTMLIFrameElement>(null);
  const [state, setState] = useState<State | null>(null);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const tell = (message: object) => frame.current?.contentWindow?.postMessage(message, '*'); // a page without an origin cannot be named
  const act = (name: string, shape?: string) => {
    if (/^(add|rename|join|remove)$/.test(name)) frame.current?.focus(); // or a browser does not let the frame take what is typed next
    tell({ act: name, shape });
  };
  const latest = useRef({ save, close });
  latest.current = { save, close };
  const mounted = useRef(true);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  useEffect(() => {
    const hear = async (e: MessageEvent<Said>) => {
      if (!frame.current || e.source !== frame.current.contentWindow || !e.data || typeof e.data !== 'object') return;
      const { editor, state: now, saved, failed } = e.data;
      if (editor === true) tell({ edit: code });
      else if (editor === false) setError('The diagram editor is not part of this build.');
      if (now) setState(now);
      if (typeof failed === 'string' && failed) { setError(`The diagram could not be opened: ${failed}.`); setBusy(false); }
      if (saved && typeof saved.file === 'string') {
        try {
          await latest.current.save(saved.file);
          if (!mounted.current) return;
          latest.current.close();
          toast('Diagram saved');
        } catch (err) {
          if (!mounted.current) return;
          setBusy(false);
          toast('Could not save: ' + messageOf(err));
        }
      }
    };
    addEventListener('message', hear);
    return () => removeEventListener('message', hear);
  }, [code]);
  const leave = () => {
    if (busy) return;
    if (!state?.changed) { close(); return; }
    ask({ title: 'Discard your changes?', text: 'The diagram in the chat stays as it was.', ok: 'Discard', danger: true, run: close });
  };
  const ready = !!state && !busy;
  return (
    <Modal title="Edit diagram" onClose={leave} className="editor">
      <div className="editor-bar">
        <button className="btn sm" type="button" disabled={busy} onClick={leave}>Cancel</button>
        <b className="grow">Edit diagram</b>
        <button className="btn sm primary" type="button" disabled={!ready || !state.changed} onClick={() => { setBusy(true); act('save'); }}>{busy ? 'Saving…' : 'Save'}</button>
      </div>
      <div className="editor-tools" role="toolbar" aria-label="Diagram tools">
        {SHAPES.map(([id, label]) => <button key={id} className="btn sm" type="button" disabled={!ready} aria-label={'Add ' + label.toLowerCase()} onClick={() => act('add', id)}><Icon name="plus" size="xs" />{label}</button>)}
        <span className="editor-gap" />
        <button className="btn sm" type="button" disabled={!ready || state.selected < 2} title="Select two or more shapes first" onClick={() => act('join')}>Connect</button>
        <button className="btn sm" type="button" disabled={!ready || state.selected !== 1} onClick={() => act('rename')}>Rename</button>
        <button className="btn sm" type="button" disabled={!ready || !state.selected} onClick={() => act('remove')}>Delete</button>
        <span className="editor-gap" />
        <button className="btn sm" type="button" disabled={!ready || !state.undo} onClick={() => act('undo')}>Undo</button>
        <button className="btn sm" type="button" disabled={!ready || !state.redo} onClick={() => act('redo')}>Redo</button>
        <button className="btn sm" type="button" disabled={!ready} aria-label="Zoom out" onClick={() => act('smaller')}>−</button>
        <button className="btn sm" type="button" disabled={!ready} aria-label="Zoom in" onClick={() => act('bigger')}>+</button>
        <button className="btn sm" type="button" disabled={!ready} onClick={() => act('fit')}>Fit</button>
      </div>
      {error && <p className="diagram-note error" role="alert">{error}</p>}
      <iframe ref={frame} className="editor-stage" title="Diagram" sandbox="allow-scripts" src="/app/diagrams/edit.html" />
      <p className="editor-help">Double-click a shape or an arrow to change its text. Drag from the middle of a shape to another one to connect them.</p>
    </Modal>
  );
}
