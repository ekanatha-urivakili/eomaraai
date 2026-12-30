import type { FormEvent } from 'react';
import { Icon } from '../../shell/Icon';
import { app, labelOf, providerOf } from '../../state/app';
import { useStore } from '../../state/store';
import { RECIPES } from './engine/themes';
import type { Density } from './engine/types';

export const TONES = ['executive', 'educational', 'storytelling', 'technical', 'punchy'] as const;
export type Source = 'brief' | 'news' | 'x';
export interface Order { source: Source; brief: string; count: number; tone: (typeof TONES)[number]; model: string }
/** As much text as the engine takes. */
export const MOST_TEXT = 32768;

export function WritePanel({ way, setWay, order, change, busy, error, generate, stop, text, setText, density, setDensity, follows, refit, recipe }: {
  way: 'model' | 'text'; setWay(way: 'model' | 'text'): void;
  order: Order; change(patch: Partial<Order>): void; busy: boolean; error: string; generate(e: FormEvent): void; stop(): void;
  text: string; setText(text: string): void; density: Density; setDensity(d: Density): void;
  follows: boolean; refit(): void; recipe(id: string): void;
}) {
  const models = useStore(app, (s) => s.models);
  const cloud = order.model ? providerOf(order.model) : '';
  return (
    <>
      <div className="segments flat" role="radiogroup" aria-label="How to write">
        <label><input type="radio" name="studio-way" checked={way === 'model'} onChange={() => setWay('model')} /><span>Write with AI</span></label>
        <label><input type="radio" name="studio-way" checked={way === 'text'} onChange={() => setWay('text')} /><span>Use my text</span></label>
      </div>

      {way === 'model' ? (
        <form className="studio-form" onSubmit={generate}>
          <label className="field">Start from
            <select className="input" value={order.source} disabled={busy} onChange={(e) => change({ source: e.target.value as Source })}>
              <option value="brief">A topic or my notes</option>
              <option value="news">Google Trends</option>
              <option value="x">X Trends</option>
            </select>
          </label>
          {order.source === 'brief' && (
            <label className="field">What is it about?
              <textarea className="input area" aria-label="Topic or notes" rows={6} maxLength={MOST_TEXT} value={order.brief} disabled={busy}
                placeholder="For example: five habits for better tea at home, for beginners. Paste notes or an article, and the slides keep to its facts."
                onChange={(e) => change({ brief: e.target.value })} />
            </label>
          )}
          <div className="pair">
            <label className="field">Slides
              <select className="input" aria-label="Number of slides" value={order.count} disabled={busy} onChange={(e) => change({ count: Number(e.target.value) })}>
                {[3, 4, 5, 6, 7, 8, 10, 12, 15].map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </label>
            {order.source === 'brief' && (
              <label className="field">Tone
                <select className="input" value={order.tone} disabled={busy} onChange={(e) => change({ tone: e.target.value as Order['tone'] })}>
                  {TONES.map((t) => <option key={t} value={t}>{t[0]!.toUpperCase() + t.slice(1)}</option>)}
                </select>
              </label>
            )}
          </div>
          {order.source === 'brief' ? (
            <label className="field">Model
              <select className="input" value={order.model} disabled={busy} onChange={(e) => change({ model: e.target.value })}>
                <option value="">Default model</option>
                {(models?.models ?? []).map((m) => <option key={m} value={m}>{labelOf(m)}{providerOf(m) ? ` (${providerOf(m)})` : ''}</option>)}
              </select>
              {cloud && <small className="muted">Your text goes to {cloud}.</small>}
            </label>
          ) : <p className="muted small">Reads a public list of trends from the internet. No model is used.</p>}
          {error && <p className="error small" role="alert">{error}</p>}
          <div className="row">
            <button type="submit" className="btn primary grow" disabled={busy || (order.source === 'brief' && !order.brief.trim())}>
              {busy ? <span className="spinner" /> : <Icon name="spark" size="sm" />}{busy ? 'Writing…' : order.source === 'brief' ? 'Generate slides' : 'Get the trends'}
            </button>
            {busy && <button type="button" className="btn" onClick={stop}>Stop</button>}
          </div>
        </form>
      ) : (
        <>
          <label className="field">
            <span className="studio-line"><span>Your text</span><small className="muted">{text.length.toLocaleString()} / {MOST_TEXT.toLocaleString()}</small></span>
            <textarea className="input area" aria-label="Carousel content" rows={12} maxLength={MOST_TEXT} value={text} onChange={(e) => setText(e.target.value)}
              placeholder="Paste an article, a post or notes. A # heading or a line with --- begins a new slide." />
          </label>
          <p className="muted small">{follows ? 'The slides follow this text while you write.' : 'The slides were changed or written in another way, so they do not follow this text now.'}</p>
          {!follows && <button type="button" className="btn sm" disabled={!text.trim()} onClick={refit}>Make slides from this text</button>}
          <div>
            <p className="studio-label">Examples</p>
            <div className="studio-chips">{RECIPES.map((r) => <button key={r.id} type="button" className="chip" onClick={() => recipe(r.id)}>{r.name}</button>)}</div>
          </div>
        </>
      )}
      <label className="field">Text size
        <select className="input" aria-label="Text size" value={density} onChange={(e) => setDensity(e.target.value as Density)}>
          <option value="airy">Large, with much room</option>
          <option value="balanced">Medium</option>
          <option value="compact">Small, for long text</option>
        </select>
      </label>
    </>
  );
}
