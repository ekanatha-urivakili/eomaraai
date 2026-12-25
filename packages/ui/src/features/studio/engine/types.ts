export type FormatId = 'portrait' | 'square' | 'story' | 'landscape';
export type Density = 'airy' | 'balanced' | 'compact';

export type LayoutId =
  | 'cover_hook'
  | 'standard_body'
  | 'numbered_step'
  | 'checklist_bullets'
  | 'big_stat'
  | 'quote_callout'
  | 'comparison_split'
  | 'code_snippet'
  | 'image_split'
  | 'cta_closing';

export type ThemeId =
  | 'editorial'
  | 'minimal'
  | 'dark-tech'
  | 'mesh-pop'
  | 'bento'
  | 'swiss'
  | 'terminal'
  | 'notebook'
  | 'social-card'
  | 'broadsheet'
  | 'pastel-clay'
  | 'photo-backdrop';

export interface FormatSpec {
  id: FormatId;
  label: string;
  ratio: string;
  width: number;
  height: number;
  platforms: string;
}

export interface ThemeSpec {
  id: ThemeId;
  name: string;
  tagline: string;
  bg: string;
  surface: string;
  ink: string;
  muted: string;
  accent: string;
  border: string;
  headingFont: string;
  bodyFont: string;
  monoFont: string;
  mesh?: [string, string, string];
  motif: 'editorial' | 'minimal' | 'dot-grid' | 'mesh' | 'bento' | 'swiss' | 'terminal' | 'notebook' | 'social' | 'broadsheet' | 'clay' | 'photo';
  dark: boolean;
}

export interface Slide {
  id: string;
  layout: LayoutId;
  title: string;
  lines: string[];
  eyebrow?: string;
  stat?: string;
  quoteAuthor?: string;
  codeLang?: string;
  leftTitle?: string;
  leftLines?: string[];
  rightTitle?: string;
  rightLines?: string[];
  url?: string;
  imageDataUrl?: string;
  locked?: boolean;
}

export type CounterStyle = 'fraction' | 'dots' | 'bar' | 'none';

export interface BrandKitConfig {
  author?: string;
  handle?: string;
  tagline?: string;
  accent?: string;
  background?: string;
  counterStyle?: CounterStyle;
  showSwipe?: boolean;
  seamlessBridge?: boolean;
}

export interface BrandKit {
  id: string;
  name: string;
  is_default: boolean;
  config: BrandKitConfig;
  created_at: string;
  updated_at: string;
}

export interface SavedCarousel {
  id: string;
  brand_kit_id?: string;
  title: string;
  format: FormatId;
  theme_id: ThemeId;
  raw_text: string;
  density: Density;
  slides: Slide[];
  caption: string;
  created_at: string;
  updated_at: string;
}

export interface Recipe {
  id: string;
  name: string;
  theme: ThemeId;
  format: FormatId;
  sample: string;
}
