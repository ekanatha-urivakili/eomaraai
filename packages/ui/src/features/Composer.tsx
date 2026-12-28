import { useEffect, useLayoutEffect, useRef, useState, type ClipboardEvent, type DragEvent, type KeyboardEvent } from 'react';
import { Icon } from '../shell/Icon';
import { app, navigate } from '../state/app';
import { attach, chat, detach, send, stopReply, toggleWeb } from '../state/chat';
import { useStore } from '../state/store';
import { DOCUMENTS } from '../lib/files';
import { insertAt } from '../lib/speech';
import { askedByVoice, cancelDictation, dictate, voice } from '../state/voice';
import { KnowledgeMenu, KnowledgeNote } from './KnowledgeMenu';
import { ModelMenu } from './ModelMenu';

const MEDIA = [
  { id: 'generate-image', hint: 'Make a picture, or change an attached photo' },
  { id: 'style-images', hint: 'Pictures in the look of your examples' },
  { id: 'generate-gifs', hint: 'Up to three looping GIFs' },
  { id: 'remix-images', hint: 'A new set from pictures or a link, in another theme' },
  { id: 'generate-video', hint: 'A portrait clip of 5 seconds, or as long as you say' },
  { id: 'pilot', hint: 'Let Pilot do something in an app of this computer' },
];

export function Composer({ onSend }: { onSend(): void }) {
  const { draft, attachments, busy, replyId, web, conv } = useStore(chat, (s) => s);
  const skills = useStore(app, (s) => s.skills);
  const enterSends = useStore(app, (s) => s.prefs.send_on_enter);
  const box = useRef<HTMLTextAreaElement>(null);
  const filePicker = useRef<HTMLInputElement>(null);
  const photoPicker = useRef<HTMLInputElement>(null);
  const cameraPicker = useRef<HTMLInputElement>(null);
  const plusWrap = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState(0);
  const [closed, setClosed] = useState(false);
  const [plusOpen, setPlusOpen] = useState(false);
  const [toolsOpen, setToolsOpen] = useState(false);

  const fit = () => {
    const el = box.current;
    if (!el?.offsetWidth) return;
    el.style.height = 'auto';
    el.style.height = el.scrollHeight + 'px';
  };
  useLayoutEffect(fit, [draft]);
  useEffect(() => {
    let width = 0;
    const seen = new ResizeObserver(([entry]) => { if (entry!.contentRect.width !== width) { width = entry!.contentRect.width; fit(); } });
    seen.observe(box.current!);
    return () => seen.disconnect();
  }, []);
  useEffect(() => {
    if (matchMedia('(min-width: 861px)').matches && box.current) {
      box.current.focus();
      const len = box.current.value.length;
      box.current.setSelectionRange(len, len);
    }
  }, []);
  useEffect(() => {
    if (!plusOpen) return;
    const onDown = (e: PointerEvent) => {
      if (!plusWrap.current?.contains(e.target as Node)) setPlusOpen(false);
    };
    const onKey = (e: globalThis.KeyboardEvent) => { if (e.key === 'Escape') setPlusOpen(false); };
    document.addEventListener('pointerdown', onDown);
    document.addEventListener('keydown', onKey);
    return () => { document.removeEventListener('pointerdown', onDown); document.removeEventListener('keydown', onKey); };
  }, [plusOpen]);

  const typed = /^\/([a-z-]*)$/i.exec(draft)?.[1]?.toLowerCase();
  const commands = typed === undefined || closed ? [] : [...skills.map((k) => ({ id: k.id, hint: k.hint })), ...MEDIA].filter((c) => c.id.includes(typed))
    .sort((a, b) => Number(b.id.startsWith(typed)) - Number(a.id.startsWith(typed)));
  const change = (text: string) => { chat.set({ draft: text }); setAt(0); setClosed(false); };
  const pick = (id: string) => { change('/' + id + ' '); box.current?.focus(); };
  const chosen = /^\/([a-z-]+)\s*$/i.exec(draft)?.[1]?.toLowerCase();
  const skill = skills.find((k) => k.id === chosen);

  useEffect(() => { document.getElementById('command-' + at)?.scrollIntoView({ block: 'nearest' }); }, [at]);

  const hasContent = !!draft.trim() || attachments.length > 0;
  const blocked = busy || attachments.some((a) => !a.ready) || !hasContent || (!!skill && !attachments.length && !chat.get().messages.length);
  const submit = () => { if (blocked) return; onSend(); void send(); };
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    if (commands.length) {
      const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? commands.length - 1 : 0;
      if (step) { e.preventDefault(); setAt((at + step) % commands.length); return; }
      if ((e.key === 'Enter' && !e.shiftKey) || e.key === 'Tab') { e.preventDefault(); pick(commands[at]!.id); return; }
      if (e.key === 'Escape') { e.preventDefault(); setClosed(true); return; }
    }
    if (e.key !== 'Enter' || e.shiftKey) return;
    const touch = matchMedia('(pointer: coarse)').matches && !matchMedia('(any-pointer: fine)').matches;
    if (e.metaKey || e.ctrlKey || (enterSends && !touch)) { e.preventDefault(); submit(); }
  };
  const hear = () => void dictate((words) => {
    const el = box.current;
    const put = insertAt(chat.get().draft, el?.selectionEnd ?? chat.get().draft.length, words);
    change(put.text);
    askedByVoice();
    if (app.get().voice.auto_send && !chat.get().busy) { onSend(); void send(); return; }
    requestAnimationFrame(() => { el?.focus(); el?.setSelectionRange(put.at, put.at); });
  });
  const take = (e: ClipboardEvent | DragEvent, files?: FileList) => { if (files?.length) { e.preventDefault(); void attach([...files]); } };

  return (
    <form className="composer pill-composer" onSubmit={(e) => { e.preventDefault(); submit(); }} onDragOver={(e) => e.preventDefault()} onDrop={(e) => take(e, e.dataTransfer.files)}>
      {commands.length > 0 && (
        <ul className="commands" id="commands" role="listbox" aria-label="Commands">
          {commands.map((c, i) => (
            <li key={c.id} id={'command-' + i} role="option" aria-selected={i === at} onPointerDown={(e) => { e.preventDefault(); pick(c.id); }}>
              <b>/{c.id}</b><span>{c.hint}</span>
            </li>
          ))}
        </ul>
      )}
      {attachments.length > 0 && (
        <ul className="attachments">
          {attachments.map((a) => (
            <li key={a.key} className={a.kind === 'image' ? 'image' : 'file'} aria-busy={!a.ready}>
              {a.kind === 'file' ? <><Icon name="file" size="sm" /><span>{a.name}</span></> : a.kind === 'video' ? <><Icon name="film" size="sm" /><span>{a.name}</span></> : a.src && <img src={a.src} alt={a.name} />}
              {!a.ready && <span className="spinner" role="img" aria-label="Uploading" />}
              <button type="button" aria-label={'Remove ' + a.name} onClick={() => detach(a.key)}><Icon name="x" size="xs" /></button>
            </li>
          ))}
        </ul>
      )}
      <KnowledgeNote />

      <div className="composer-pill-main">
        <input ref={cameraPicker} type="file" hidden accept="image/*" capture="environment" onChange={(e) => { void attach([...(e.target.files ?? [])]); e.target.value = ''; }} />
        <input ref={photoPicker} type="file" multiple hidden accept="image/*,video/mp4,video/webm,video/quicktime" onChange={(e) => { void attach([...(e.target.files ?? [])]); e.target.value = ''; }} />
        <input ref={filePicker} type="file" multiple hidden accept={'image/*,video/mp4,video/webm,video/quicktime,' + DOCUMENTS} onChange={(e) => { void attach([...(e.target.files ?? [])]); e.target.value = ''; }} />

        <div className="plus-wrap" ref={plusWrap}>
          <button className="composer-plus" type="button" aria-label="Add attachments or tools" aria-expanded={plusOpen} aria-haspopup="menu" onClick={() => setPlusOpen((v) => !v)}>
            <Icon name="plus" />
          </button>
          {plusOpen && (
            <div className="plus-popover" role="menu" aria-label="Add to chat">
              <button type="button" role="menuitem" onClick={() => { setPlusOpen(false); cameraPicker.current?.click(); }}><Icon name="camera" size="sm" /><span>Camera</span></button>
              <button type="button" role="menuitem" onClick={() => { setPlusOpen(false); photoPicker.current?.click(); }}><Icon name="image" size="sm" /><span>Photos</span></button>
              <button type="button" role="menuitem" onClick={() => { setPlusOpen(false); filePicker.current?.click(); }}><Icon name="file" size="sm" /><span>Files</span></button>
              <button type="button" role="menuitem" onClick={() => { setPlusOpen(false); if (conv) app.set({ moving: conv }); else navigate('/app/projects'); }}><Icon name="project-box" size="sm" /><span>Project</span></button>
              <div className="pop-sep" role="separator" />
              <button type="button" role="menuitem" onClick={() => { setPlusOpen(false); navigate('/app/plugins'); }}><Icon name="plug" size="sm" /><span>Plugins</span></button>
              <button type="button" role="menuitem" onClick={() => { setPlusOpen(false); setToolsOpen((v) => !v); }}><Icon name="more" size="sm" /><span>More</span></button>
            </div>
          )}
        </div>

        <textarea
          ref={box}
          rows={1}
          value={draft}
          placeholder="Ask Eomara"
          aria-label="Message"
          enterKeyHint="enter"
          onChange={(e) => change(e.target.value)}
          onKeyDown={onKeyDown}
          onBlur={() => setClosed(true)}
          onFocus={() => setClosed(false)}
          onPaste={(e) => take(e, e.clipboardData.files)}
          role="combobox"
          aria-expanded={commands.length > 0}
          aria-controls={commands.length ? 'commands' : undefined}
          aria-autocomplete="list"
          aria-activedescendant={commands.length ? 'command-' + at : undefined}
        />

        <Mic onPress={hear} />

        {busy ? (
          <button className="circle-action stop" type="button" aria-label="Stop" disabled={!replyId} onClick={stopReply}>
            <Icon name="stop" size="sm" />
          </button>
        ) : hasContent ? (
          <button className="circle-action" type="submit" aria-label="Send" disabled={blocked}>
            <Icon name="arrow-up" size="sm" />
          </button>
        ) : (
          <button className="circle-action voice-btn" type="button" aria-label="Voice input" onClick={hear}>
            <Icon name="waveform" size="sm" />
          </button>
        )}
      </div>

      {toolsOpen && (
        <div className="composer-tools-bar">
          <KnowledgeMenu />
          <button className={'icon-btn sm' + (web ? ' active' : '')} type="button" aria-label={web ? 'Web access on' : 'Web access off'} aria-pressed={web} onClick={toggleWeb}>
            <Icon name="globe" size="sm" />
          </button>
          <span className="grow" />
          <ModelMenu />
        </div>
      )}
      {skill && <p className="muted small hint">{skill.name}: {skill.input}.</p>}
    </form>
  );
}

function Mic({ onPress }: { onPress(): void }) {
  const { mic, seconds } = useStore(voice, (s) => s);
  const on = mic === 'recording';
  useEffect(() => {
    if (mic === 'idle') return;
    const onKey = (e: globalThis.KeyboardEvent) => { if (e.key === 'Escape' && !document.querySelector('dialog[open]')) cancelDictation(); };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [mic]);
  useEffect(() => cancelDictation, []);
  return (
    <>
      {on && <span className="mic-time" aria-hidden="true">{Math.floor(seconds / 60)}:{String(seconds % 60).padStart(2, '0')}</span>}
      <span className="sr-only" role="status">{{ idle: '', waiting: 'Allow the microphone if you are asked.', recording: 'Listening. Press again when you are done, or Escape to cancel.', busy: 'Turning speech into text' }[mic]}</span>
      <button className={'icon-btn mic ' + mic} type="button" aria-label={on ? 'Stop and use the words' : 'Dictate'} title={on ? 'Stop and use the words (Esc cancels)' : 'Dictate'} aria-pressed={on} disabled={mic === 'waiting' || mic === 'busy'} onClick={onPress}>
        {mic === 'busy' ? <span className="spinner" /> : <Icon name={on ? 'check' : 'mic'} size="sm" />}
      </button>
    </>
  );
}
