import { useCallback, useEffect, useRef, useState, type FormEvent, type MouseEvent } from 'react';
import { api, messageOf } from '../api/client';
import type { ArtifactItem, ArtifactsResponse } from '../api/types';
import { readStored, shortDate, store as keep } from '../lib/util';
import { MenuButton } from '../shell/Dialogs';
import { Icon } from '../shell/Icon';
import { app, navigate, openDrawer } from '../state/app';
import { chat } from '../state/chat';
import { useStore } from '../state/store';
import { openDeck } from '../state/studio';
import { Failure } from './parts';

export function ArtifactsHub() {
  const [data, setData] = useState<ArtifactsResponse | null>(null);
  const [error, setError] = useState('');
  const [query, setQuery] = useState('');
  const [searching, setSearching] = useState(false);
  const [prompt, setPrompt] = useState('');
  const [bannerHidden, setBannerHidden] = useState(() => readStored<boolean>('eai.artifacts.bannerHidden', false));
  const user = useStore(app, (s) => s.user?.id);

  const words = query.trim();
  const newest = useRef(0);
  const load = useCallback(async () => {
    const turn = ++newest.current; // a slow answer to earlier words must not replace a later one
    setError('');
    try {
      const got = await api<ArtifactsResponse>('/api/artifacts' + (words ? '?q=' + encodeURIComponent(words) : ''));
      if (turn === newest.current) setData(got);
    } catch (err) {
      if (turn === newest.current) setError(messageOf(err));
    }
  }, [user, words]);
  useEffect(() => {
    const t = setTimeout(() => void load(), words ? 200 : 0);
    return () => { clearTimeout(t); newest.current++; };
  }, [load]);

  const dismissBanner = () => {
    setBannerHidden(true);
    keep('eai.artifacts.bannerHidden', true);
  };

  const createArtifact = (e: FormEvent) => {
    e.preventDefault();
    const text = prompt.trim();
    if (!text) return;
    setPrompt('');
    chat.set({ draft: text });
    navigate('/app/new');
  };

  const items = data?.artifacts ?? [];

  return (
    <section className="hub artifacts-hub" aria-label="Artifacts">
      <header className="hub-bar">
        <button className="circle-btn only-narrow" type="button" aria-label="Open menu" onClick={openDrawer}><Icon name="menu-2" /></button>
        <span className="grow" />
        <div className="pill-group">
          <button className="pill-icon-btn" type="button" aria-label="Search artifacts" aria-pressed={searching} onClick={() => { setSearching(!searching); setQuery(''); }}><Icon name="search" size="sm" /></button>
          <MenuButton label="Artifacts options" items={[
            { label: 'Carousel Studio & Templates', icon: 'image', run: () => navigate('/app/create') },
            { label: 'Space & saved files', icon: 'space', run: () => navigate('/app/space') },
            { label: 'New design doc', icon: 'file', run: () => { chat.set({ draft: '/design-doc ' }); navigate('/app/new'); } },
          ]} />
        </div>
      </header>

      <div className="hub-scroll" data-scroller="1">
        <div className="hub-inner">
          <h1 className="hub-title">Artifacts</h1>
          {searching && (
            <label className="hub-search">
              <Icon name="search" size="sm" />
              <input type="search" placeholder="Search docs, decks, and files" aria-label="Search artifacts by text" maxLength={100} value={query} onChange={(e) => setQuery(e.target.value)} autoFocus />
            </label>
          )}
          {error && <Failure text={error} retry={() => void load()} />}

          {!bannerHidden && (
            <div className="artifact-banner">
              <div className="artifact-banner-thumb" aria-hidden="true">
                <span className="mini-kicker">Studio</span>
                <b>{data?.templates_count ? `${data.templates_count} saved` : 'Templates'}</b>
                <small>Decks &amp; Docs</small>
              </div>
              <div className="artifact-banner-body">
                <div className="artifact-banner-top">
                  <b>Make docs, decks &amp; templates</b>
                  <button className="icon-btn sm" type="button" aria-label="Dismiss banner" onClick={dismissBanner}><Icon name="x" size="xs" /></button>
                </div>
                <p className="muted small">Architecture docs, carousels, diagrams, and reusable local templates.</p>
                <button className="btn sm" type="button" onClick={() => navigate('/app/create')}>Browse templates</button>
              </div>
            </div>
          )}

          {data === null && !error ? (
            <p className="muted" aria-busy="true">Loading…</p>
          ) : items.length ? (
            <ul className="artifact-grid">
              {items.map((item) => (
                <li key={`${item.kind}-${item.id}`}>
                  <Card item={item} />
                </li>
              ))}
            </ul>
          ) : (
            <div className="empty-card">
              <p className="muted">{query ? 'No matching artifacts.' : 'Your architecture docs, carousel decks, and generated files will appear here.'}</p>
              <button className="btn sm" type="button" onClick={() => navigate('/app/create')}>Open Create Studio</button>
            </div>
          )}
        </div>
      </div>

      <form className="hub-composer" onSubmit={createArtifact}>
        <button className="composer-plus" type="button" aria-label="Open Create Studio" onClick={() => navigate('/app/create')}><Icon name="plus" /></button>
        <input className="hub-input" type="text" value={prompt} placeholder="Make a doc, deck, or design" aria-label="Make a doc, deck, or design" onChange={(e) => setPrompt(e.target.value)} />
        <button className="circle-action" type="submit" aria-label="Create artifact" disabled={!prompt.trim()}><Icon name="arrow-up" /></button>
      </form>
    </section>
  );
}

/** Where an artifact opens: a file by itself, a deck in the studio, and what a reply holds in its chat. */
function Card({ item }: { item: ArtifactItem }) {
  const file = item.kind === 'file';
  const href = file ? item.url : item.kind === 'deck' ? '/app/create' : '/app/c/' + item.conversation_id;
  const open = (e: MouseEvent) => {
    if (file || e.metaKey || e.ctrlKey || e.shiftKey || e.button) return;
    e.preventDefault();
    if (item.kind === 'deck') openDeck(item.id);
    navigate(href!);
  };
  return (
    <a className="artifact-card" href={href} onClick={open} {...(file ? { target: '_blank', rel: 'noopener' } : {})}>
      <span className={'artifact-preview kind-' + item.kind} aria-hidden="true">
        {item.kind === 'media' ? (item.video ? <video src={item.url} preload="metadata" muted playsInline tabIndex={-1} /> : <img src={item.url} alt="" loading="lazy" />) : (
          <span className="artifact-preview-sheet">
            <span className="artifact-pill">{item.label}</span>
            <b>{item.title}</b>
            <span className="artifact-text">{item.preview || (item.slide_count ? `${item.slide_count} slides · ${item.format ?? 'portrait'}` : 'Saved on this computer')}</span>
          </span>
        )}
      </span>
      <span className="artifact-meta">
        <b>{(item.kind === 'media' && item.preview) || item.title}</b>
        <small className="muted">{[item.label, item.ai && 'Made by AI', shortDate(item.updated_at)].filter(Boolean).join(' · ')}</small>
      </span>
    </a>
  );
}
