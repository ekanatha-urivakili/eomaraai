import { useRef, type ChangeEvent } from 'react';
import { Icon } from '../../shell/Icon';
import { LAYOUT_LABELS } from './engine/themes';
import type { LayoutId, Slide } from './engine/types';

export function SlideEditor({ slide, at, count, most, update, add, remove, move, photo }: {
  slide: Slide; at: number; count: number; most: number; update(patch: Partial<Slide>): void; add(): void; remove(): void; move(by: -1 | 1): void; photo(file: File): void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const picked = (e: ChangeEvent<HTMLInputElement>) => { const file = e.target.files?.[0]; if (file) photo(file); e.target.value = ''; };
  const lines = (label: string, value: string[] | undefined, set: (lines: string[]) => void, rows = 4) => (
    <textarea className="input area" aria-label={label} rows={rows} value={(value ?? []).join('\n')} onChange={(e) => set(e.target.value.split('\n'))} />
  );
  return (
    <>
      <div className="studio-line">
        <h2>Slide {at + 1} of {count}</h2>
        <div className="studio-tools">
          <button type="button" className="icon-btn sm" onClick={() => move(-1)} disabled={at === 0} aria-label="Move slide left" title="Move left"><Icon name="arrow-left" size="sm" /></button>
          <button type="button" className="icon-btn sm flip" onClick={() => move(1)} disabled={at >= count - 1} aria-label="Move slide right" title="Move right"><Icon name="arrow-left" size="sm" /></button>
          <button type="button" className="icon-btn sm" onClick={add} disabled={count >= most} aria-label="Add slide" title="Add a slide after this one"><Icon name="plus" size="sm" /></button>
          <button type="button" className="icon-btn sm" onClick={remove} disabled={count <= 1} aria-label="Remove slide" title="Remove this slide"><Icon name="trash" size="sm" /></button>
        </div>
      </div>
      <label className="field">Layout
        <select className="input" aria-label="Slide layout" value={slide.layout} onChange={(e) => update({ layout: e.target.value as LayoutId })}>
          {(Object.keys(LAYOUT_LABELS) as LayoutId[]).map((id) => <option key={id} value={id}>{LAYOUT_LABELS[id]}</option>)}
        </select>
      </label>
      {slide.layout === 'big_stat' && <label className="field">Number<input className="input" value={slide.stat ?? ''} placeholder="87% or 10×" onChange={(e) => update({ stat: e.target.value })} /></label>}
      <label className="field">Title<input className="input" aria-label="Slide title" value={slide.title} onChange={(e) => update({ title: e.target.value })} /></label>
      {slide.layout === 'comparison_split' ? (
        <div className="pair">
          <label className="field">Left<input className="input" aria-label="Left column heading" value={slide.leftTitle ?? ''} placeholder="Before" onChange={(e) => update({ leftTitle: e.target.value })} />
            {lines('Left column points', slide.leftLines, (leftLines) => update({ leftLines }))}</label>
          <label className="field">Right<input className="input" aria-label="Right column heading" value={slide.rightTitle ?? ''} placeholder="After" onChange={(e) => update({ rightTitle: e.target.value })} />
            {lines('Right column points', slide.rightLines, (rightLines) => update({ rightLines }))}</label>
        </div>
      ) : <label className="field">Text{lines('Slide body', slide.lines, (l) => update({ lines: l }), 5)}</label>}
      {slide.layout === 'quote_callout' && <label className="field">Who said it<input className="input" value={slide.quoteAuthor ?? ''} onChange={(e) => update({ quoteAuthor: e.target.value })} /></label>}
      <div className="studio-actions">
        <button type="button" className="btn sm" onClick={() => input.current?.click()}><Icon name="image" size="sm" />{slide.imageDataUrl ? 'Change photo' : 'Add photo'}</button>
        {slide.imageDataUrl && <button type="button" className="btn sm" onClick={() => update({ imageDataUrl: undefined })}>Remove photo</button>}
        <input ref={input} type="file" accept="image/*" hidden aria-label="Slide photo" onChange={picked} />
      </div>
    </>
  );
}
