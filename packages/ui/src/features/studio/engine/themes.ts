import type { FormatId, FormatSpec, LayoutId, Recipe, ThemeId, ThemeSpec } from './types';

export const FORMATS: Record<FormatId, FormatSpec> = {
  portrait: { id: 'portrait', label: 'Portrait', ratio: '4:5', width: 1080, height: 1350, platforms: 'Instagram · Threads · LinkedIn PDF' },
  square: { id: 'square', label: 'Square', ratio: '1:1', width: 1080, height: 1080, platforms: 'LinkedIn · Instagram · Threads · X' },
  story: { id: 'story', label: 'Story / Reel', ratio: '9:16', width: 1080, height: 1920, platforms: 'TikTok · Stories · YouTube Shorts' },
  landscape: { id: 'landscape', label: 'Widescreen', ratio: '16:9', width: 1920, height: 1080, platforms: 'YouTube · X · Slide Decks' },
};

export const FORMAT_LIST: FormatSpec[] = Object.values(FORMATS);

const SANS = 'ui-sans-serif, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif';
const SERIF = 'Georgia, "Times New Roman", serif';
const MONO = 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace';

export const THEMES: Record<Exclude<ThemeId, 'reference'>, ThemeSpec> = {
  editorial: {
    id: 'editorial',
    name: 'Editorial Magazine',
    tagline: 'Warm paper & serif display',
    bg: '#f4eddf',
    surface: '#fbf7ee',
    ink: '#242525',
    muted: '#655f56',
    accent: '#a94c32',
    border: '#d6cbb7',
    headingFont: SERIF,
    bodyFont: SANS,
    monoFont: MONO,
    motif: 'editorial',
    dark: false,
  },
  minimal: {
    id: 'minimal',
    name: 'Minimalist Memo',
    tagline: 'Executive B2B whitespace',
    bg: '#fbfbfa',
    surface: '#ffffff',
    ink: '#141414',
    muted: '#5f6368',
    accent: '#2563eb',
    border: '#e5e7eb',
    headingFont: SANS,
    bodyFont: SANS,
    monoFont: MONO,
    motif: 'minimal',
    dark: false,
  },
  'dark-tech': {
    id: 'dark-tech',
    name: 'Dark Mode Tech',
    tagline: 'Obsidian canvas & neon pop',
    bg: '#0b0f17',
    surface: '#131b2b',
    ink: '#f8fafc',
    muted: '#94a3b8',
    accent: '#34d399',
    border: '#1f2b42',
    headingFont: SANS,
    bodyFont: SANS,
    monoFont: MONO,
    motif: 'dot-grid',
    dark: true,
  },
  'mesh-pop': {
    id: 'mesh-pop',
    name: 'Mesh Gradient Pop',
    tagline: 'Vibrant mesh & glass card',
    bg: '#1e1b4b',
    surface: 'rgba(15, 23, 42, 0.72)',
    ink: '#ffffff',
    muted: '#cbd5e1',
    accent: '#fb7185',
    border: 'rgba(255,255,255,0.22)',
    headingFont: SANS,
    bodyFont: SANS,
    monoFont: MONO,
    mesh: ['#312e81', '#7c3aed', '#f43f5e'],
    motif: 'mesh',
    dark: true,
  },
  bento: {
    id: 'bento',
    name: 'Bento Grid Modern',
    tagline: 'Modular rounded surface cards',
    bg: '#eef1f6',
    surface: '#ffffff',
    ink: '#111827',
    muted: '#4b5563',
    accent: '#6366f1',
    border: '#d9e0ec',
    headingFont: SANS,
    bodyFont: SANS,
    monoFont: MONO,
    motif: 'bento',
    dark: false,
  },
  swiss: {
    id: 'swiss',
    name: 'Swiss Typographic',
    tagline: 'Bold asymmetric grid & bars',
    bg: '#f5f2eb',
    surface: '#ffffff',
    ink: '#111111',
    muted: '#525252',
    accent: '#e11d48',
    border: '#111111',
    headingFont: SANS,
    bodyFont: SANS,
    monoFont: MONO,
    motif: 'swiss',
    dark: false,
  },
  terminal: {
    id: 'terminal',
    name: 'Code Terminal',
    tagline: 'IDE window chrome & mono',
    bg: '#181825',
    surface: '#1e1e2e',
    ink: '#cdd6f4',
    muted: '#9399b2',
    accent: '#89b4fa',
    border: '#313244',
    headingFont: MONO,
    bodyFont: SANS,
    monoFont: MONO,
    motif: 'terminal',
    dark: true,
  },
  notebook: {
    id: 'notebook',
    name: 'Lined Notebook',
    tagline: 'Ruled paper & margin line',
    bg: '#fffdf2',
    surface: '#fffdf2',
    ink: '#1e3650',
    muted: '#4a607a',
    accent: '#9f3850',
    border: '#d9e4ee',
    headingFont: '"Chalkboard SE", "Marker Felt", Georgia, serif',
    bodyFont: '"Chalkboard SE", "Segoe Print", system-ui, sans-serif',
    monoFont: MONO,
    motif: 'notebook',
    dark: false,
  },
  'social-card': {
    id: 'social-card',
    name: 'Social Thread Card',
    tagline: 'Clean post card & thread line',
    bg: '#f1f5f9',
    surface: '#ffffff',
    ink: '#0f172a',
    muted: '#475569',
    accent: '#0284c7',
    border: '#cbd5e1',
    headingFont: SANS,
    bodyFont: SANS,
    monoFont: MONO,
    motif: 'social',
    dark: false,
  },
  broadsheet: {
    id: 'broadsheet',
    name: 'Newspaper Broadsheet',
    tagline: 'Dateline & double rules',
    bg: '#efece6',
    surface: '#f7f5f0',
    ink: '#1a1a1a',
    muted: '#55524d',
    accent: '#7f1d1d',
    border: '#2c2a27',
    headingFont: SERIF,
    bodyFont: SERIF,
    monoFont: MONO,
    motif: 'broadsheet',
    dark: false,
  },
  'pastel-clay': {
    id: 'pastel-clay',
    name: 'Pastel Soft Clay',
    tagline: 'Calm sage, sand & warm clay',
    bg: '#f6f1ea',
    surface: '#ffffff',
    ink: '#263333',
    muted: '#5c6b6b',
    accent: '#d97757',
    border: '#e5d9cc',
    headingFont: SERIF,
    bodyFont: SANS,
    monoFont: MONO,
    motif: 'clay',
    dark: false,
  },
  'photo-backdrop': {
    id: 'photo-backdrop',
    name: 'Photo Backdrop',
    tagline: 'Full-bleed art + contrast scrim',
    bg: '#111827',
    surface: 'rgba(17, 24, 39, 0.65)',
    ink: '#ffffff',
    muted: '#e2e8f0',
    accent: '#f59e0b',
    border: 'rgba(255,255,255,0.28)',
    headingFont: SANS,
    bodyFont: SANS,
    monoFont: MONO,
    motif: 'photo',
    dark: true,
  },
};

export const THEME_LIST: ThemeSpec[] = Object.values(THEMES);

export const LAYOUT_LABELS: Record<LayoutId, string> = {
  cover_hook: 'Cover / Hook',
  standard_body: 'Standard Body',
  numbered_step: 'Numbered Step',
  checklist_bullets: 'Checklist / Bullets',
  big_stat: 'Hero Metric / Stat',
  quote_callout: 'Quote Callout',
  comparison_split: 'Before vs. After',
  code_snippet: 'Code Snippet',
  image_split: 'Image + Copy',
  cta_closing: 'CTA Closing',
};

export const RECIPES: Recipe[] = [
  {
    id: 'howto',
    name: '5-Step How-To',
    theme: 'editorial',
    format: 'portrait',
    sample: `# 5 Habits That Make Local AI 10× Faster

Stop waiting on cloud queues. Here is how top builders ship privately on a single laptop.

## 01. Pick the Right Model Size
Match model weight to the job. A fast 4B model handles drafts and outlines in seconds while larger models tackle deep architecture.

## 02. Keep Prompts Reusable
Avoid injecting timestamps into your system prompt so KV caches stay warm across turns.

## 03. Structure Your Output
Ask for crisp sections, numbered lists, or JSON schemas. Clear constraints cut hallucinations dramatically.

## 04. Ground Answers in Your Docs
Index your PDFs and notes locally so every claim cites a real source instead of guessing.

## Save This Framework
Follow for daily local-first AI workflows, or bookmark this post for your next sprint.`,
  },
  {
    id: 'myth-reality',
    name: 'Old Way vs. New Way',
    theme: 'bento',
    format: 'square',
    sample: `# Why Teams Are Moving to Local-First AI

The architecture of developer tools is shifting fast.

---
Old Way:
- Send proprietary code to third-party servers
- Pay per-seat cloud subscriptions forever
- Lose access whenever Wi-Fi drops

New Way:
- Run models directly on your own hardware
- Zero telemetry and full offline ownership
- Opt into cloud models only when you choose

---
87%
Of engineering teams cite data privacy as their #1 blocker to adopting AI coding agents.

---
Ready to own your stack?
Save this carousel and share it with a teammate building internal tools.`,
  },
  {
    id: 'code-tip',
    name: 'Code Tip of the Day',
    theme: 'terminal',
    format: 'portrait',
    sample: `# Stop Cloning Strings in Hot Rust Loops

One small borrow change can drop allocations to zero.

\`\`\`rust
fn summarize(lines: &[&str]) -> usize {
    lines.iter().filter(|l| !l.is_empty()).count()
}
\`\`\`

> "Make illegal states unrepresentable, and let the borrow checker do the heavy lifting." — Rust Proverb

## Follow for More Rust Tips
Bookmark this snippet for your next code review.`,
  },
  {
    id: 'article-paste',
    name: 'Long Article Auto-Split',
    theme: 'minimal',
    format: 'portrait',
    sample: `Designing Software That Respects Your Attention

Most modern tools compete for every spare second of your day with badges, popups, and endless feeds. Yet the tools people love most after ten years share the opposite trait: they get out of the way and let you finish your work calmly.

When you paste a long essay or set of meeting notes into Carousel Studio, you should never have to manually count characters or fight overflow warnings. The layout engine measures every word against the real canvas width and automatically balances paragraphs across clean, readable slides.

Each slide preserves generous whitespace, legible typography, and consistent brand framing. Switch from a 4:5 Instagram portrait to a 1:1 LinkedIn PDF or 9:16 vertical story, and the exact same text reflows instantaneously.

Save this workflow and try pasting your own blog post or notes right here.`,
  },
];
