import { useEffect, useLayoutEffect, useRef, useState, type FormEvent, type ReactNode } from 'react';
import { api, messageOf } from '../api/client';
import { copyText, mediaName, readAsDataURL, readPicture, saveFile } from '../lib/util';
import { MoveDialog, ProjectDialog } from '../features/Projects';
import { PostDialog } from '../features/Post';
import { altOf, imageModel, uploadOf } from '../lib/media';
import { app, toast, type Ask, type Picture } from '../state/app';
import { appendMediaMessage, changePicture, chat } from '../state/chat';
import { useStore } from '../state/store';
import { Icon, type IconName } from './Icon';

/** Opens as soon as it is on the page. Escape, a tap beside it and the caller all close it. */
export function Modal({ title, onClose, className = '', children }: { title: string; onClose(): void; className?: string; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null);
  // Before the page is painted, and closed while it is still there: only then does the browser give the focus back.
  useLayoutEffect(() => {
    const dialog = ref.current;
    if (dialog && !dialog.open) dialog.showModal();
    return () => dialog?.close();
  }, []);
  return (
    <dialog ref={ref} className={className} aria-label={title} onCancel={(e) => { e.preventDefault(); onClose(); }} onClick={(e) => { if (e.target === ref.current) onClose(); }}>
      {children}
    </dialog>
  );
}

export function Dialogs() {
  const question = useStore(app, (s) => s.ask);
  const picture = useStore(app, (s) => s.picture);
  const editingVideo = useStore(app, (s) => s.editingVideo);
  const shareId = useStore(app, (s) => s.shareId);
  const posting = useStore(app, (s) => s.posting);
  const moving = useStore(app, (s) => s.moving);
  const projectForm = useStore(app, (s) => s.projectForm);
  return (
    <>
      {question && <Question key={question.title} question={question} />}
      {picture && <Viewer picture={picture} />}
      {editingVideo && <VideoEditor video={editingVideo} />}
      {shareId && <Share id={shareId} />}
      {posting && <PostDialog picture={posting} />}
      {moving && <MoveDialog conv={moving} />}
      {projectForm && <ProjectDialog form={projectForm} />}
    </>
  );
}

function Question({ question }: { question: Ask }) {
  const [value, setValue] = useState(question.input ?? '');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const close = () => app.set({ ask: null });
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy || (question.input !== undefined && !value.trim())) return;
    setBusy(true);
    try { await question.run(value.trim()); if (app.get().ask === question) close(); }
    catch (err) { setError(messageOf(err)); setBusy(false); }
  };
  return (
    <Modal title={question.title} onClose={close}>
      <form className="dlg" onSubmit={submit}>
        <h2>{question.title}</h2>
        {question.text && <p className="muted">{question.text}</p>}
        {question.input !== undefined && <input className="input" value={value} onChange={(e) => setValue(e.target.value)} aria-label={question.title} maxLength={200} autoFocus />}
        {error && <p className="error" role="alert">{error}</p>}
        <div className="dlg-foot">
          <button className="btn" type="button" onClick={close}>Cancel</button>
          <button className={'btn ' + (question.danger ? 'danger' : 'primary')} type="submit" disabled={busy}>{question.ok}</button>
        </div>
      </form>
    </Modal>
  );
}

function Viewer({ picture }: { picture: Picture }) {
  const close = () => app.set({ picture: null });
  const temporary = useStore(chat, (s) => s.temporary); // it cannot make pictures
  const canChange = useStore(app, (s) => !!s.models?.images && !!imageModel(s.models, '', true)) && !temporary && !picture.src.startsWith('data:image/svg');
  const canPost = useStore(app, (s) => s.canPost) && !!uploadOf(picture.src);
  const save = async (share: boolean) => {
    try {
      const blob = await readPicture(picture.src);
      await saveFile(blob, mediaName(picture.alt, blob.type, 'picture'), share);
    } catch { toast('Could not save the picture.'); }
  };
  return (
    <Modal title={picture.alt || 'Picture'} onClose={close} className="viewer">
      <div className="viewer-bar">
        <button className="icon-btn" type="button" aria-label="Close" onClick={close}><Icon name="x" /></button>
        {canChange && <button className="icon-btn" type="button" aria-label="Change this picture" onClick={() => { close(); changePicture(picture.src, picture.alt).catch(() => toast('Could not attach the picture.')); }}><Icon name="pencil" /></button>}
        {canPost && <button className="btn sm" type="button" onClick={() => app.set({ picture: null, posting: picture })}>Post with Buffer</button>}
        <button className="icon-btn" type="button" aria-label="Download" onClick={() => void save(false)}><Icon name="download" /></button>
        <button className="icon-btn" type="button" aria-label="Share or save" onClick={() => void save(true)}><Icon name="share" /></button>
      </div>
      <div className="viewer-stage"><img src={picture.src} alt={picture.alt} /></div>
    </Modal>
  );
}

function VideoEditor({ video }: { video: Picture }) {
  const close = () => app.set({ editingVideo: null });
  const [audioFile, setAudioFile] = useState<File | null>(null);
  const [captions, setCaptions] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const videoId = uploadOf(video.src.replace(/\?type=video$/, ''));
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy || !videoId) return;
    if (!audioFile && !captions.trim()) { setError('Add an audio file, lyrics/captions, or both.'); return; }
    setBusy(true); setError('');
    const { conv, temporary } = chat.get(); // another chat can be open when it is ready
    try {
      let audio = '';
      if (audioFile) {
        if (audioFile.size > 20 * 1024 * 1024) throw new Error('Audio file can be at most 20 MB.');
        const dataUrl = await readAsDataURL(audioFile);
        audio = dataUrl.slice(dataUrl.indexOf(',') + 1);
      }
      const res = await api<{ url: string }>('/api/videos/compose', 'POST', {
        video_id: videoId,
        ...(audio ? { audio, audio_name: audioFile!.name } : {}),
        ...(captions.trim() ? { captions: captions.trim() } : {}),
      });
      const label = altOf(video.alt || 'video').replace(/, edited$/, '') + ', edited';
      const added = !!conv && !temporary && await appendMediaMessage(conv, `![${label}](${res.url}?type=video)`).then(() => true, () => false);
      if (!added) {
        const blob = await readPicture(res.url);
        await saveFile(blob, mediaName(label, blob.type, 'video'), false); // or the work would be lost
      }
      toast(added ? 'Updated video added to chat.' : 'Updated video downloaded.');
      close();
    } catch (err) {
      setError(messageOf(err));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Modal title="Add audio and captions" onClose={close}>
      <form className="dlg" onSubmit={submit}>
        <h2>Add audio &amp; captions</h2>
        <video src={video.src} controls playsInline style={{ width: '100%', maxHeight: 220, borderRadius: 12, background: '#000' }} />
        <label className="field">
          Audio track (optional, MP3/WAV/M4A, max 20 MB)
          <input className="input" type="file" accept="audio/*,.mp3,.wav,.m4a,.aac,.ogg,.opus,.flac" onChange={(e) => setAudioFile(e.target.files?.[0] ?? null)} />
        </label>
        <label className="field">
          Lyrics or captions (optional)
          <textarea className="input" rows={5} value={captions} onChange={(e) => setCaptions(e.target.value)} placeholder={'Plain lines (auto-timed), LRC ([00:04.50] line), or SRT'} />
        </label>
        {error && <p className="error" role="alert">{error}</p>}
        <div className="dlg-foot">
          <button className="btn" type="button" onClick={close}>Cancel</button>
          <button className="btn primary" type="submit" disabled={busy || (!audioFile && !captions.trim())}>{busy ? 'Rendering…' : 'Apply to video'}</button>
        </div>
      </form>
    </Modal>
  );
}

function Share({ id }: { id: string }) {
  const [shared, setShared] = useState(false);
  const [link, setLink] = useState('');
  const [error, setError] = useState('');
  const path = `/api/conversations/${id}/share`;
  useEffect(() => {
    let cancelled = false;
    api<{ shared: boolean }>(path).then(
      (s) => { if (!cancelled) setShared(s.shared); },
      (err) => { if (!cancelled) setError(messageOf(err)); },
    );
    return () => { cancelled = true; };
  }, [path]);
  const run = (fn: () => Promise<void>) => async () => { setError(''); try { await fn(); } catch (err) { setError(messageOf(err)); } };
  const create = run(async () => { setLink(location.origin + (await api<{ path: string }>(path, 'POST')).path); setShared(true); });
  const stop = run(async () => { await api(path, 'DELETE'); setLink(''); setShared(false); toast('Sharing stopped.'); });
  const close = () => app.set({ shareId: '' });
  return (
    <Modal title="Share chat" onClose={close}>
      <div className="dlg">
        <h2>Share chat</h2>
        <p className="muted">{shared ? 'This chat is shared. Anyone who has the link and can reach this address can read the copy.' : 'A link shows a frozen copy of this chat to anyone who can reach this address.'}</p>
        {link && <div className="row"><input className="input" readOnly value={link} aria-label="Share link" /><button className="btn" type="button" onClick={async () => { if (await copyText(link)) toast('Link copied'); }}>Copy</button></div>}
        {error && <p className="error" role="alert">{error}</p>}
        <div className="dlg-foot">
          {shared && <button className="btn danger" type="button" onClick={stop}>Stop sharing</button>}
          <button className="btn" type="button" onClick={close}>Close</button>
          <button className="btn primary" type="button" onClick={create}>{shared ? 'Create new link' : 'Create link'}</button>
        </div>
      </div>
    </Modal>
  );
}

export interface MenuItem { label: string; icon: IconName; danger?: boolean; run(): void }

/** A sheet from the bottom on a phone, a small box in the middle on a wide screen. face: the class of a button that shows its label too. */
export function MenuButton({ label, items, icon = 'more', face, disabled }: { label: string; items: MenuItem[]; icon?: IconName; face?: string; disabled?: boolean }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button className={face ?? 'icon-btn'} type="button" aria-label={label} aria-haspopup="dialog" disabled={disabled} onClick={() => setOpen(true)}><Icon name={icon} size={face ? 'sm' : ''} />{face && label}</button>
      {open && (
        <Modal title={label} onClose={() => setOpen(false)} className="sheet">
          {items.map((item) => (
            <button key={item.label} type="button" className={item.danger ? 'danger' : ''} onClick={() => { setOpen(false); item.run(); }}><Icon name={item.icon} />{item.label}</button>
          ))}
          <button type="button" className="cancel" onClick={() => setOpen(false)}>Cancel</button>
        </Modal>
      )}
    </>
  );
}
