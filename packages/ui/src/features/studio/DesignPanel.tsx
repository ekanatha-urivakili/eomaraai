import { useMemo, useState, type FormEvent } from 'react';
import { Icon } from '../../shell/Icon';
import type { BrandKitConfig, Density, FormatId, Reference, SavedTemplate, Slide, ThemeId, ThemeSpec } from './engine/types';
import { TemplateBox, type Template } from './TemplateBox';
import { selectWithKeys, Thumb } from './Thumb';

interface Shown { slide: Slide; total: number; format: FormatId; density: Density; brand: BrandKitConfig; label: string }

function Card({ name, hint, on, choose, remove, removeLabel, themeId, reference, shown }: {
  name: string; hint: string; on: boolean; choose(): void; remove?(): void; removeLabel?: string; themeId: ThemeId; reference?: Reference; shown: Shown;
}) {
  const { brand } = shown;
  const look = useMemo<BrandKitConfig>(() => ({ ...brand, accent: '', background: '', reference: reference ?? brand.reference }), [brand, reference]);
  return (
    <div className={'studio-card' + (on ? ' active' : '')}>
      <button type="button" role="radio" aria-checked={on} aria-label={name} tabIndex={on ? 0 : -1} title={`${name} — ${hint}`} onKeyDown={selectWithKeys} onClick={choose}>
        <span className="studio-card-pic"><Thumb slide={shown.slide} index={0} total={shown.total} format={shown.format} density={shown.density} themeId={themeId} brand={look} label={shown.label} width={104} /></span>
        <span className="studio-card-name">{name}</span>
      </button>
      {remove && <button type="button" className="studio-card-x" aria-label={removeLabel} title={removeLabel} onClick={remove}><Icon name="trash" size="xs" /></button>}
    </div>
  );
}

export function DesignPanel({ shown, templates, themes, own, themeId, activeTemplate, chooseTemplate, chooseTheme, deleteTemplate, removeTheme, removable, removed, restore, keepAsTemplate, themeName, fromFile, model, useFile, editor }: {
  shown: Shown | null; templates: SavedTemplate[]; themes: ThemeSpec[]; own?: Reference; themeId: ThemeId; activeTemplate: SavedTemplate | null;
  chooseTemplate(t: SavedTemplate): void; chooseTheme(id: ThemeId): void; deleteTemplate(t: SavedTemplate): void;
  removeTheme(t: ThemeSpec): void; removable(id: ThemeId): boolean; removed: number; restore(): void;
  keepAsTemplate(): void; themeName: string; fromFile: boolean; model: string; useFile(t: Template): void; editor: TemplateEditing;
}) {
  const [file, setFile] = useState(fromFile);
  return (
    <>
      <div role="radiogroup" aria-label="Carousel themes" className="studio-shelf">
        {templates.length > 0 && <p className="studio-label">Your templates</p>}
        {templates.length > 0 && <div className="studio-cards">
          {shown && templates.map((t) => (
            <Card key={t.id} name={t.name} hint="Your template" on={activeTemplate?.id === t.id} choose={() => chooseTemplate(t)}
              remove={() => deleteTemplate(t)} removeLabel={'Delete ' + t.name} themeId="reference" reference={t.config} shown={shown} />
          ))}
        </div>}
        {activeTemplate && <TemplateEditor key={activeTemplate.id} template={activeTemplate} {...editor} />}
        <p className="studio-label">Themes</p>
        <div className="studio-cards">
          {shown && own && <Card name={own.name} hint="From your brand kit" on={!activeTemplate && themeId === 'reference'} choose={() => chooseTheme('reference')} themeId="reference" reference={own} shown={shown} />}
          {shown && themes.map((t) => (
            <Card key={t.id} name={t.name} hint={t.tagline} on={!activeTemplate && themeId === t.id} choose={() => chooseTheme(t.id)}
              remove={removable(t.id) ? () => removeTheme(t) : undefined} removeLabel={'Remove ' + t.name} themeId={t.id} shown={shown} />
          ))}
        </div>
      </div>
      {removed > 0 && <button type="button" className="btn sm" onClick={restore}><Icon name="refresh" size="sm" />Restore removed themes ({removed})</button>}
      <div className="studio-actions">
        {!activeTemplate && <button type="button" className="btn sm" onClick={keepAsTemplate} title={`Makes a copy of “${themeName}” that you can change`}><Icon name="copy" size="sm" />Save as my template</button>}
        <button type="button" className="btn sm" aria-expanded={file} onClick={() => setFile(!file)}><Icon name="file" size="sm" />Template from file</button>
      </div>
      {file && <TemplateBox model={model} done={(t) => { setFile(false); useFile(t); }} />}
    </>
  );
}

export interface TemplateEditing {
  update(patch: Partial<Reference>, name?: string): void; state: 'saving' | 'saved' | 'error' | 'idle'; refining: boolean; refine(instruction: string): Promise<boolean>;
}
const SAYS = { saving: 'Saving…', saved: 'Saved automatically', error: 'Changes could not be saved', idle: 'Changes are saved automatically' };

function TemplateEditor({ template, update, state, refining, refine }: { template: SavedTemplate } & TemplateEditing) {
  const [wish, setWish] = useState('');
  const { config } = template;
  const submit = (e: FormEvent) => { e.preventDefault(); if (wish.trim()) void refine(wish.trim()).then((done) => { if (done) setWish(''); }); };
  return (
    <details className="studio-fold" open>
      <summary>Edit “{template.name}”</summary>
      <fieldset disabled={refining}>
        <label className="field">Name<input className="input" aria-label="Template name" maxLength={80} value={template.name} onChange={(e) => update({}, e.target.value)} /></label>
        <div className="studio-colors">
          {([['bg', 'Background'], ['ink', 'Text'], ['accent', 'Accent']] as const).map(([key, label]) => (
            <label key={key}><input type="color" aria-label={`Template ${label.toLowerCase()} color`} value={config[key]} onChange={(e) => update({ [key]: e.target.value })} />{label}</label>
          ))}
        </div>
        <div className="pair">
          <label className="field">Paper
            <select className="input" aria-label="Template paper" value={config.paper} onChange={(e) => update({ paper: e.target.value as Reference['paper'] })}>
              <option value="plain">Plain</option><option value="lined">Lined</option><option value="grid">Grid</option><option value="dots">Dots</option>
            </select>
          </label>
          <label className="field">Frame
            <select className="input" aria-label="Template frame" value={config.frame} onChange={(e) => update({ frame: e.target.value as Reference['frame'] })}>
              <option value="none">None</option><option value="single">Single</option><option value="double">Double</option>
            </select>
          </label>
        </div>
        <label className="check-row"><input type="checkbox" checked={!!config.spiral} onChange={(e) => update({ spiral: e.target.checked })} />Spiral binding</label>
      </fieldset>
      <form className="row" onSubmit={submit}>
        <input className="input grow" aria-label="Ask for a change of the template" placeholder="Ask AI: warmer, serif headings…" value={wish} disabled={refining} onChange={(e) => setWish(e.target.value)} />
        <button type="submit" className="btn" disabled={refining || !wish.trim()}>{refining ? 'Changing…' : 'Change'}</button>
      </form>
      <p className="small muted" role="status">{SAYS[state]}</p>
    </details>
  );
}
