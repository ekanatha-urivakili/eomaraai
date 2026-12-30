import type { BrandKit, BrandKitConfig, CounterStyle, ThemeSpec } from './engine/types';

export function BrandPanel({ brand, change, kits, kit, chooseKit, save, theme }: {
  brand: BrandKitConfig; change(patch: BrandKitConfig): void; kits: BrandKit[]; kit: string; chooseKit(id: string): void; save(): void; theme: ThemeSpec;
}) {
  return (
    <>
      <p className="muted small">Your name and colors on every slide. A saved kit is used for each new carousel.</p>
      {kits.length > 0 && (
        <label className="field">Brand kit
          <select className="input" aria-label="Saved brand kit" value={kit} onChange={(e) => chooseKit(e.target.value)}>
            <option value="">Not saved yet</option>
            {kits.map((k) => <option key={k.id} value={k.id}>{k.name}</option>)}
          </select>
        </label>
      )}
      <label className="field">Name<input className="input" aria-label="Author name" value={brand.author ?? ''} onChange={(e) => change({ author: e.target.value })} /></label>
      <label className="field">Handle<input className="input" aria-label="Social handle" placeholder="@you" value={brand.handle ?? ''} onChange={(e) => change({ handle: e.target.value })} /></label>
      <div className="studio-colors">
        <label><input type="color" aria-label="Brand accent color" value={brand.accent || theme.accent} onChange={(e) => change({ accent: e.target.value })} />Accent</label>
        <label><input type="color" aria-label="Brand background color" value={brand.background || theme.bg} onChange={(e) => change({ background: e.target.value })} />Background</label>
        {(brand.accent || brand.background) && <button type="button" className="link-btn" onClick={() => change({ accent: '', background: '' })}>Colors of the theme</button>}
      </div>
      <label className="field">Slide counter
        <select className="input" aria-label="Slide counter style" value={brand.counterStyle ?? 'fraction'} onChange={(e) => change({ counterStyle: e.target.value as CounterStyle })}>
          <option value="fraction">01 / 05</option><option value="dots">Dots</option><option value="bar">Progress bar</option><option value="none">None</option>
        </select>
      </label>
      <label className="check-row"><input type="checkbox" checked={brand.showSwipe !== false} onChange={(e) => change({ showSwipe: e.target.checked })} />Show “Swipe →”</label>
      <label className="check-row"><input type="checkbox" checked={!!brand.seamlessBridge} onChange={(e) => change({ seamlessBridge: e.target.checked })} />A wave that connects the slides</label>
      <button type="button" className="btn" onClick={save}>Save brand kit</button>
    </>
  );
}
