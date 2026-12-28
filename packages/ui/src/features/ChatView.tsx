import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { Project } from '../api/types';
import { MenuButton } from '../shell/Dialogs';
import { Icon } from '../shell/Icon';
import { app, currentModel, labelOf, navigate, openDrawer, providerOf } from '../state/app';
import { answerAgain, chat, live, openChat, toggleWeb } from '../state/chat';
import { useStore } from '../state/store';
import { convMenu } from './ChatList';
import { Composer } from './Composer';
import { DocumentPanel } from './Document';
import { LiveMessage, MessageView } from './Message';

export function timeGreeting(hour = new Date().getHours()): string {
  if (hour >= 5 && hour < 12) return 'Morning';
  if (hour >= 12 && hour < 18) return 'Afternoon';
  return 'Evening';
}

export function ChatView({ id, project = '', temporary = false }: { id: string; project?: string; temporary?: boolean }) {
  useEffect(() => { void openChat(id, { project, temporary }); }, [id, project, temporary]);
  const { conv, messages, loading, missing, busy, error, web } = useStore(chat, (s) => s);
  const writing = useStore(live, (s) => s.on);
  const listed = useStore(app, (s) => s.convs?.find((c) => c.id === conv?.id));
  const shown = listed ?? conv;
  const last = messages.at(-1);
  const group = useStore(app, (s) => s.projects?.find((p) => p.id === (shown ? shown.project_id : project)));
  const isHome = !id && !messages.length && !busy;
  const title = temporary ? 'Temporary chat' : shown?.title || 'New chat';
  const { scroller, content, away, toEnd } = useFollow(id, messages.length + (writing ? 1 : 0));

  return (
    <div className="chat-split">
      <section className={'chat' + (isHome ? ' chat-home' : '')} aria-label={title}>
        <header className="chat-head">
          <button className="circle-btn only-narrow" type="button" aria-label="Open menu" onClick={openDrawer}>
            <Icon name="menu-2" />
          </button>
          {!isHome ? (
            <div className="chat-title">
              <h1>{title}</h1>
              {group && (
                <button type="button" aria-label={'Open the project ' + group.name} onClick={() => navigate('/app/p/' + group.id)}>
                  <Icon name="project-box" size="xs" /><span>{group.name}</span>
                </button>
              )}
            </div>
          ) : (
            <div className="grow" />
          )}
          <div className="pill-group">
            {isHome && !project && (
              <>
                <button className={'pill-icon-btn' + (web ? ' active' : '')} type="button" aria-label={web ? 'Web search on' : 'Web search off'} aria-pressed={web} title="Toggle web search" onClick={toggleWeb}>
                  <Icon name="globe" size="sm" />
                </button>
                <button className={'pill-icon-btn' + (temporary ? ' active' : '')} type="button" aria-label="Temporary chat" title="Temporary chat: nothing is saved" aria-pressed={temporary} onClick={() => navigate(temporary ? '/app/new' : '/app/temporary', true)}>
                  <Icon name="ghost" size="sm" />
                </button>
              </>
            )}
            {!isHome && shown && <MenuButton label="Chat options" items={convMenu(shown)} />}
            {!isHome && (
              <button className="pill-icon-btn" type="button" aria-label="New chat" onClick={() => navigate('/app/new')}>
                <Icon name="compose" size="sm" />
              </button>
            )}
          </div>
        </header>

        <div className="scroll" ref={scroller} data-scroller="1">
          <div className="thread" ref={content}>
            {loading && <span className="spinner" role="img" aria-label="Loading" />}
            {missing && <div className="notice" role="alert"><p>{missing}</p><button className="btn" type="button" onClick={() => navigate('/app/', true)}>Back to chats</button></div>}
            {!loading && !missing && !messages.length && !busy && <Welcome project={group} temporary={temporary} />}
            {messages.map((m, i) => <MessageView key={m.id} m={m} question={messages[i - 1]?.content} />)}
            {writing && <LiveMessage />}
            {!busy && last?.role === 'user' && (
              <div className={'retry' + (error ? ' error' : '')} role="status">
                <span>{error || 'There is no reply to this message.'}</span>
                <button className="btn sm" type="button" onClick={() => void answerAgain(last)}><Icon name="refresh" size="sm" />Try again</button>
              </div>
            )}
          </div>
        </div>
        {away && <button className="jump" type="button" aria-label="Go to the newest message" onClick={toEnd}><Icon name="chevron" /></button>}
        {!missing && <Composer onSend={() => { if (app.get().prefs.scroll_on_send) toEnd(); }} />}
      </section>
      <DocumentPanel />
    </div>
  );
}

function Welcome({ project, temporary }: { project?: Project; temporary: boolean }) {
  const fullName = useStore(app, (s) => (s.prefs.greet ? s.name : '')).trim();
  const model = useStore(app, () => currentModel());
  const provider = useStore(app, () => providerOf(model));
  const greet = timeGreeting();
  if (temporary) {
    return (
      <div className="welcome">
        <div className="welcome-emblem muted" aria-hidden="true"><Icon name="ghost" /></div>
        <h2 className="editorial-greeting">Temporary chat</h2>
        <p className="muted small">It is not saved, and it is gone when you leave it or close the app. Your own instructions still apply.{provider && ` Your messages are sent to ${provider} for a reply.`}</p>
      </div>
    );
  }
  return (
    <div className="welcome">
      <div className="welcome-emblem" aria-hidden="true"><Icon name="emblem" /></div>
      <h2 className="editorial-greeting">
        {project ? project.name : fullName ? `${greet}, ${fullName}` : `Good ${greet.toLowerCase()}`}
      </h2>
      {project?.description && <p className="muted small">{project.description}</p>}
      <p className="muted small welcome-sub">
        {provider ? `Your messages are sent to ${provider} for a reply.` : model ? `${labelOf(model)} · Chats stay on your own hardware.` : ''}
      </p>
    </div>
  );
}

/** Stays at the end while a reply grows, until the person scrolls up. */
function useFollow(id: string, count: number) {
  const scroller = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const following = useRef(true);
  const [away, setAway] = useState(false);
  const toEnd = useCallback(() => {
    following.current = true;
    setAway(false); // a shorter chat may open without a scroll event
    const el = scroller.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, []);
  useLayoutEffect(toEnd, [id, toEnd]);
  useLayoutEffect(() => { if (following.current) toEnd(); }, [count, toEnd]);
  useEffect(() => {
    const el = scroller.current;
    const inner = content.current;
    if (!el || !inner) return;
    let top = el.scrollTop;
    const onScroll = () => {
      const left = el.scrollHeight - el.scrollTop - el.clientHeight;
      if (left < 24) following.current = true;
      else if (el.scrollTop < top) following.current = false;
      top = el.scrollTop;
      setAway(left > 220);
    };
    el.addEventListener('scroll', onScroll, { passive: true });
    // Also when a picture has loaded or the keyboard opens.
    const watch = new ResizeObserver(() => { if (following.current) toEnd(); else onScroll(); });
    watch.observe(inner);
    watch.observe(el);
    return () => { el.removeEventListener('scroll', onScroll); watch.disconnect(); };
  }, [toEnd]);
  return { scroller, content, away, toEnd };
}
