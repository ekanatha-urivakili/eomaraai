# Architecture: Create Studio & Carousel Studio (v2)

**Status:** Proposed Design (Pre-Implementation)  
**Scope:** `packages/ui` (React Studio UI & Canvas Layout Engine), `crates/eomara-core` (`carousel.rs`, `media.rs`, `buffer.rs`, `pdf.rs`, SQLite storage), and CLI (`eomara carousel`)  
**Design Principle:** *Paste any content into one big textbox → pick a format, theme, and template → watch it auto-fit cleanly across multiple publication-ready images, offline-first and stored against your email profile.*

---

## 1. Executive Summary & Problem Statement

### What Exists Today (As-Is)
- **Create Studio** (`packages/ui/src/features/Create.tsx`) is currently a 6-row shortcut menu that redirects the user into a chat with slash commands (`/generate-image`, `/style-images`, `/remix-images`, `/generate-gifs`, `/generate-video`) plus a link to a standalone page.
- **Carousel Studio** (`packages/ui/public/carousel/index.html` + `studio.js` + `crates/eomara-core/src/carousel.rs`) is a standalone vanilla-JS utility with:
  - Only **4 hardcoded themes** (`editorial`, `notebook`, `midnight`, `minimal`) and a single stacked layout.
  - A hard **2–6 slide** limit, **1080 × 1350 only**, and a **4 KB** brief limit.
  - **No auto-pagination:** pasting long text triggers an error (*"This slide has too much text. Shorten the body before exporting"*) instead of flowing content cleanly into multiple slides.
  - **No persistence:** refreshing the page loses the draft; no Brand Kit, no ZIP/PDF export, and no direct multi-slide Buffer publishing.

### What We Are Designing (To-Be)
A unified, first-class **Create Studio** inside the React app (`/app/create`) with two tightly integrated workspaces:

1. **Carousel Studio (Text-to-Multi-Image Engine):**
   - Centered on a **large paste-anywhere content editor** (up to 32 KB: raw notes, blog posts, Markdown, bullet lists, code snippets, or chat excerpts).
   - **Instant Deterministic Auto-Fit & Pagination (0 ms, offline, no LLM required):** automatically parses headings, lists, quotes, code blocks, and long paragraphs, measures real glyph widths against the active template's safe box, and flows content seamlessly across as many slides as needed—with zero text clipping.
   - **Optional AI Structuring & Hook Polishing:** one-click local Ollama (or opt-in cloud) rewrite into a high-engagement *Hook → Value Beats → CTA* arc, plus existing Google Trends / X Trends / Chat-to-Carousel / Knowledge-to-Carousel sources.
   - **Rich Composable Design System:** 4 platform aspect ratios × 12 curated visual themes × 10 slide layout blueprints × saved per-email **Brand Kits**.
   - **Pro Export & Publishing:** one-click PNG ZIP bundle, LinkedIn-ready multi-page PDF, and direct multi-image posting to Buffer (up to 10 slides).
2. **Create Studio (Media Lab & Asset Library):**
   - Dedicated visual workbench for local image generation (`z-image-turbo`, `flux2-klein`), photo editing, style transfer, remix sets, GIFs, and 5-second portrait videos—plus a per-email **Asset Gallery** where any generated image can be sent directly into a Carousel slide background.

---

## 2. High-Level System Architecture

```mermaid
flowchart TB
    subgraph UI["packages/ui — Unified Create Studio (React + Canvas Engine)"]
        HUB["Create Studio Hub (/app/create)<br/>Media Lab · Asset Gallery · Saved Carousels"]
        EDITOR["Big Textbox Input (32 KB)<br/>Raw Text / Markdown / AI Brief / Trends / Chat"]
        PARSER["Smart Content Parser<br/>Headings, Lists, Quotes, Code, Splits, Prose"]
        PAGINATOR["Auto-Pagination & Text-Fit Engine<br/>Canvas measureText() + Safe-Box Budgeting"]
        COMPOSER["Template & Theme Compositor<br/>Format × Theme Tokens × Slide Blueprints × Brand Kit"]
        PREVIEW["Live Multi-Slide Strip & Interactive Editor<br/>Drag Reorder · Per-Slide Layout Override · Contrast Guard"]
        EXPORTER["Client Export Engine<br/>PNG Bundle (.zip) · LinkedIn PDF · Caption Copy"]
    end

    subgraph Core["crates/eomara-core — Local Rust Engine"]
        CAR_API["/api/carousel/*<br/>Draft (AI / Trends) · CRUD Projects · Brand Kits"]
        MED_API["/api/images/* & /api/gifs/* & /api/videos/*<br/>Local sd-server (Z-Image Turbo / FLUX.2 klein)"]
        BUF_API["/api/buffer/posts<br/>Multi-Image Social Publishing (<=10 slides)"]
        PDF_API["/api/documents/pdf (optional server fallback)"]
        DB[("SQLite (WAL) — Scoped by user_id (Email Profile)<br/>studio_carousels · studio_brand_kits · uploads")]
    end

    EDITOR --> PARSER
    EDITOR -->|"Optional AI Polish"| CAR_API
    CAR_API -->|"Structured Slide JSON"| PARSER
    PARSER --> PAGINATOR
    PAGINATOR --> COMPOSER
    COMPOSER --> PREVIEW
    PREVIEW --> EXPORTER
    PREVIEW -->|"Save Draft / Brand Kit"| CAR_API
    PREVIEW -->|"Post Carousel (up to 10 PNGs)"| BUF_API
    HUB -->|"Generate / Remix Background"| MED_API
    MED_API -->|"Upload ID"| COMPOSER
    CAR_API --> DB
    MED_API --> DB
```

---

## 3. Core Innovation: The "Big Textbox → Multi-Image" Auto-Pagination Engine

This is the centerpiece of Carousel Studio. Users should be able to **paste an entire article, LinkedIn post, meeting notes, or thread into one big textbox** and immediately see a live strip of clean, balanced, non-overflowing slide images.

### 3.1 Dual Input Modes

| Mode | How It Works | Latency & Privacy | Best For |
|---|---|---|---|
| **Direct Auto-Fit (Default)** | Deterministic parser + Canvas text-measurement paginator. **Preserves the user's exact words verbatim.** | Instant (<15 ms per keystroke), 100% offline, works even when Ollama is stopped. | Pasting a finished essay, checklist, code walkthrough, study notes, or newsletter. |
| **AI Restructure (Optional)** | Sends pasted text to local Ollama (or selected cloud model) with a strict JSON schema to distill into Hook + Body + CTA slides, with tone & slide-count controls. | 5–30 s (uses `Llm::take_lane`). | Turning rough brain-dumps, long articles, or Knowledge docs into punchy social copy. |

### 3.2 Smart Content Parser (Markdown & Plain-Text Aware)

Before paginating, the parser converts the big textbox string into typed **Semantic Blocks**, automatically suggesting the best slide layout blueprint for each block:

| User Input Pattern in Big Textbox | Detected Semantic Block | Auto-Selected Slide Blueprint |
|---|---|---|
| First paragraph / `# Heading` | `cover` (Title + optional subtitle) | `cover_hook` |
| `---` or `===` on its own line | Explicit hard slide break | Starts a new slide immediately |
| `## Heading` followed by prose | `section` (Title + body) | `standard_body` |
| `1. ... 2. ...` or `- ...` (3+ items) | `list` (Title + bullet items) | `checklist_bullets` or `numbered_step` |
| `> "Quote text" — Author` | `quote` | `quote_callout` |
| ` ```lang ... ``` ` | `code` | `code_snippet` |
| `Before: ... / After: ...` or `Old vs New` | `comparison` | `comparison_split` |
| Leading hero stat (`87%`, `3.4x`, `$1.2M` on line 1) | `metric` | `big_stat` |
| Final short block with CTA cue (`Follow`, `Save`, `Comment`, `Link`) | `cta` | `cta_closing` |
| Plain multi-paragraph text (no Markdown) | `prose_stream` | Flows across `cover_hook` → `standard_body` slides |

### 3.3 Deterministic Text-Fitting & Auto-Pagination Algorithm

To guarantee **zero clipped text and zero ugly orphan slides**, pagination runs directly against real font metrics using an `OffscreenCanvas` (or hidden `<canvas>`):

```mermaid
flowchart LR
    A[Semantic Blocks] --> B[Compute Template Safe Box<br/>W_safe × H_safe for Aspect Ratio]
    B --> C{Fits in 1 slide at<br/>preferred font size?}
    C -- Yes --> D[Emit Slide]
    C -- No --> E{Fits if scaled down within<br/>legible min bounds?<br/>Title >= 44px, Body >= 28px}
    E -- Yes --> D
    E -- No --> F[Auto-Split Block at<br/>Paragraph / Sentence / Bullet Boundary]
    F --> G[Rebalance Split Slides<br/>Avoid 1-line orphan tail slide]
    G --> D
    D --> H[Assign Auto Slide Numbers<br/>& Seamless Bridge Indices]
```

**Fitting Controls Exposed to the User:**
- **Density preset:** `Airy` (more slides, larger type, ~45–60 words/slide) · `Balanced` (~60–90 words/slide) · `Compact` (fewer slides, ~90–130 words/slide).
- **Split strategy:** `Auto (Smart)` · `By Headings / ---` · `Fixed Slide Count (2–15)` (dynamically adjusts font scale & split thresholds to hit the target count).
- **Per-slide lock & override:** Clicking any slide in the preview strip lets the user tweak its individual text, swap its layout blueprint, attach a photo, or drag-reorder without breaking the rest of the deck.

---

## 4. Composable Design System: Formats, Themes, Templates & Brand Kits

Instead of hardcoding monolithic templates, Carousel Studio separates design into **4 orthogonal layers**, giving creators hundreds of cohesive combinations while keeping the rendering engine clean and maintainable.

### 4.1 Layer 1 — Platform Aspect Ratios (Instant Repurpose)

Switching format re-runs the auto-paginator automatically so the same pasted text adapts cleanly to every social platform:

| Format ID | Dimensions | Ratio | Primary Platforms |
|---|---|---|---|
| `portrait` *(default)* | `1080 × 1350 px` | `4:5` | Instagram Feed, LinkedIn Portrait PDF, Threads |
| `square` | `1080 × 1080 px` | `1:1` | LinkedIn Square PDF, Instagram Classic, X |
| `story` | `1080 × 1920 px` | `9:16` | TikTok Photo Mode, Instagram Stories/Reels, YouTube Shorts |
| `landscape` | `1920 × 1080 px` | `16:9` | X/Twitter Cards, Presentation Decks, YouTube Community |

### 4.2 Layer 2 — Visual Themes (12 Curated Design Token Packs)

Each theme is a declarative JSON token pack (colors, typography stack, surface geometry, decorative background motif, and continuous-swipe bridge pattern). All fonts use **local system / bundled font stacks**—zero external Google Fonts CDN calls, preserving Eomara's strict offline & privacy-first guarantee.

| # | Theme Name | Visual Aesthetic | Palette & Typography | Best Use Case |
|---|---|---|---|---|
| 1 | **Editorial Magazine** | Warm cream paper, hairline rules, refined serif display | `#F4EDDF` bg, `#242525` ink, `#A94C32` terracotta accent; Georgia + System Sans | Thought leadership, essays, book summaries |
| 2 | **Minimalist Memo** | Stark monochrome, generous whitespace, executive clarity | `#FBFBFA` bg, `#141414` ink, `#2563EB` cobalt accent; Inter/SF Pro | B2B LinkedIn frameworks, founder memos |
| 3 | **Dark Mode Tech** | Deep obsidian canvas, subtle dot-grid, neon mint/cyan pop | `#0B0F17` bg, `#F8FAFC` ink, `#34D399` emerald accent; Geometric Sans | Developer/AI content, SaaS announcements |
| 4 | **Mesh Gradient Pop** | Soft multi-stop radial mesh gradient + frosted glass card | Indigo→Violet→Coral mesh, translucent white/dark glass card | Instagram scroll-stoppers, product launches |
| 5 | **Bento Grid Modern** | Soft neutral backdrop with rounded modular surface cards | `#F1F3F5` canvas, `#FFFFFF` card, `#111827` ink, `#6366F1` accent | Feature breakdowns, comparisons, roadmaps |
| 6 | **Swiss Typographic** | Asymmetric grid, oversized slide numerals, bold bars | `#F5F2EB` bg, `#111111` ink, `#E11D48` Swiss red accent | Design tips, bold opinions, manifestos |
| 7 | **Code Terminal / Dev** | macOS window chrome dots, IDE syntax highlighting | `#1E1E2E` bg, `#CDD6F4` ink, syntax tokens, SF Mono / JetBrains Mono | Code tutorials, architecture tips, Rust/TS snippets |
| 8 | **Lined Notebook** | Ruled paper lines, red margin rule, organic handwritten feel | `#FFFDF2` bg, `#1E3650` ink, `#9F3850` accent; casual/handwritten stack | Personal lessons, checklists, study notes |
| 9 | **Social Thread Card** | Familiar X/Threads post card with avatar, handle & thread line | `#FFFFFF` or `#000000` card, verified accent dot, vertical connector | Repurposing threads & hot takes into carousels |
| 10 | **Newspaper Broadsheet** | Classic dateline header, double-rule dividers, high-contrast ink | `#EFECE6` newsprint, `#1A1A1A` ink, `#7F1D1D` crimson; Times/Georgia | Industry news, Google/X Trends roundups |
| 11 | **Pastel Soft Clay** | Calm sage/sand/blush tones, pill tags, soft rounded shapes | `#F6F4EF` bg, `#2D3A3A` ink, `#D97757` warm clay accent | Coaching, wellness, lifestyle, education |
| 12 | **Photo Backdrop (AI Art)** | Full-bleed uploaded or local `sd-server` image + auto contrast scrim | Dynamic photo + linear dark/light gradient overlay ensuring ≥4.5:1 WCAG AA | Storytelling, travel, brand campaigns |

### 4.3 Layer 3 — Slide Layout Blueprints (10 Structural Templates)

Users can let the Smart Parser assign layouts automatically **or** pick a layout per slide:

1. **`cover_hook`** — Eyebrow pill + giant display headline + concise sub-headline + swipe arrow (`Swipe →`).
2. **`standard_body`** — Accent bar + bold headline + cleanly spaced paragraphs.
3. **`numbered_step`** — Oversized step badge (`01`, `02`, `03`) + micro-headline + focused explanation.
4. **`checklist_bullets`** — Structured rows with custom accent checkmarks or numbered pills inside cards.
5. **`big_stat`** — Hero metric (`87%`, `10×`, `$4.2M`) rendered at `140–180px` + supporting headline & source citation.
6. **`quote_callout`** — Oversized stylized `“` glyph + centered pull-quote + author/source line.
7. **`comparison_split`** — Two-column or top/bottom contrast card (*Old Way vs. New Way*, *Before vs. After*, *Do vs. Don't*).
8. **`code_snippet`** — Syntax-highlighted monospace card with language pill + bottom key takeaway.
9. **`image_split` / `image_bg`** — Top/side image frame (uploaded or generated in Create Studio) paired with text, or full-bleed background with automatic readability scrim.
10. **`cta_closing`** — Centered author avatar/logo + bold closing takeaway + CTA button badge (*Save this post / Follow @handle*) + optional reference link.

### 4.4 Layer 4 — Personal Brand Kit (Saved per Email Profile)

Stored in SQLite against `user_id` so every new carousel inherits the user's identity automatically:
- **Identity:** Display Name, `@handle`, Avatar image (`upload_id`), Brand Logo (`upload_id`), Website/Tagline.
- **Palette Overrides:** Primary color, Accent color, Background color (with **automatic WCAG AA contrast checker** that warns or auto-flips ink color between dark/light).
- **Chrome Options:** Slide counter style (`01 / 07`, progress bar, dots, or none), Swipe arrow toggle, Header/Footer placement, Seamless Bridge background toggle (draws a continuous subtle wave/grid/orb across adjacent slides so swiping feels connected).

---

## 5. Create Studio: Unified Media Lab & Creative Workflows

Upgrading `packages/ui/src/features/Create.tsx` from a link list into a full creative hub at `/app/create`:

| Tab / Area inside `/app/create` | Capabilities | Backend Engine |
|---|---|---|
| **Carousel Studio** (`/app/create/carousel`) | Big textbox auto-fit, 12 themes, 10 layouts, Brand Kit, saved drafts, ZIP/PDF/Buffer export. | Client Canvas + `/api/carousel/*` + `/api/buffer/posts` |
| **Image & Photo Lab** (`/app/create/images`) | Prompt composer, model selector (`Z-Image Turbo`, `FLUX.2 klein`, or custom `sd-server`), aspect ratio presets, photo upload for editing, style-reference picker (up to 4 images), and set remixing. | Existing `/api/images/generations`, `/api/images/remix` (`media.rs`) |
| **Motion Lab (GIF & Video)** (`/app/create/motion`) | Looping GIF maker (up to 3 loops) & 5-second portrait video clips with live progress queue indicator (respecting `Llm::take_lane`). | Existing `/api/gifs/generations`, `/api/videos/generations` (`media.rs`) |
| **Asset & Draft Library** (`/app/create/library`) | Grid of all saved Carousels and generated images/GIFs/videos for the current email profile. One-click actions: *Re-edit*, *Duplicate*, *Use as Carousel Background*, *Download*, *Post with Buffer*. | SQLite `studio_carousels` + `uploads` (scoped by `user_id`) |

### High-Value Cross-Feature Ideas Built Into Eomara
1. **Chat-to-Carousel (1-Click):** Add a *"Make Carousel"* action button on any assistant message in `ChatView` — opens Carousel Studio with the message pre-loaded in the big textbox, instantly paginated into slides!
2. **Knowledge-to-Carousel:** Select a Knowledge collection + topic → drafts grounded slides with numbered source citations in the footer.
3. **AI Background Generator Inside Carousel Studio:** Click *"Generate matching backdrop"* on any slide (or the whole deck) to invoke local `Z-Image Turbo` with an automatically constructed subtle-background prompt matching the active theme's color palette.
4. **Caption & Hashtag Generator:** Alongside the slides, generate a ready-to-paste LinkedIn/Instagram caption + source links, with one-click *"Copy Caption"* or *"Post All Slides to Buffer"*.
5. **Template Presets ("Recipes"):** Quick-start one-click recipes above the big textbox:
   - *5-Step How-To Guide* · *Myth vs. Reality* · *Code Tip of the Day* · *Book / Article Summary* · *Product Launch* · *Weekly News Roundup*

---

## 6. Data Model & Backend API Impact

### 6.1 Database Schema Migration (Per-Email Scoped)

Following `AGENTS.md` (append a new migration; every user table filters by `user_id`):

```sql
-- Brand kits owned by each user (email profile).
CREATE TABLE studio_brand_kits (
  id          TEXT PRIMARY KEY,
  user_id     TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name        TEXT NOT NULL,
  is_default  INTEGER NOT NULL DEFAULT 0,
  config_json TEXT NOT NULL DEFAULT '{}', -- {author, handle, avatar_upload_id, logo_upload_id, colors, font_pair, counter_style, bridge}
  created_at  TEXT NOT NULL,
  updated_at  TEXT NOT NULL,
  UNIQUE(user_id, name)
);

-- Saved carousel projects (re-editable drafts + export history).
CREATE TABLE studio_carousels (
  id            TEXT PRIMARY KEY,
  user_id       TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  brand_kit_id  TEXT REFERENCES studio_brand_kits(id) ON DELETE SET NULL,
  title         TEXT NOT NULL,
  format        TEXT NOT NULL DEFAULT 'portrait',  -- portrait|square|story|landscape
  theme_id      TEXT NOT NULL DEFAULT 'editorial',
  raw_text      TEXT NOT NULL DEFAULT '',          -- original big-textbox content
  density       TEXT NOT NULL DEFAULT 'balanced',  -- airy|balanced|compact
  slides_json   TEXT NOT NULL DEFAULT '[]',        -- [{id, layout, title, lines, stat, code_lang, left, right, image_upload_id, url, locked}]
  caption       TEXT NOT NULL DEFAULT '',
  created_at    TEXT NOT NULL,
  updated_at    TEXT NOT NULL
);
CREATE INDEX studio_carousels_user ON studio_carousels(user_id, updated_at DESC);
```

### 6.2 Backend API Endpoints (`crates/eomara-core/src/carousel.rs` & `server.rs`)

| Method | Endpoint | Purpose |
|---|---|---|
| `POST` | `/api/carousel` *(upgraded)* | Accepts `source: "brief" \| "repurpose" \| "news" \| "x" \| "knowledge"`, raises brief/text limit from 4 KB → **32 KB**, raises slide count from `2..=6` → **`2..=15`**, adds optional `tone` & `template_hint`, and returns typed slide objects (`layout`, `title`, `lines`, `stat`, `comparison`, `caption`). |
| `GET/POST` | `/api/studio/carousels` | List & create saved carousel projects for `u.id`. |
| `GET/PATCH/DELETE` | `/api/studio/carousels/{id}` | Load, auto-save, or delete a carousel (`WHERE id=?1 AND user_id=?2`, 404 otherwise). |
| `GET/POST` | `/api/studio/brand-kits` | List & create Brand Kits for `u.id`. |
| `PATCH/DELETE` | `/api/studio/brand-kits/{id}` | Update or delete a Brand Kit. |
| `POST` | `/api/studio/carousels/{id}/export-pdf` | Optional server-side multi-page PDF assembly from rendered slide PNGs (for LinkedIn Document Carousels) if client-side PDF assembly is bypassed or invoked from CLI. |

*(Existing `/api/uploads`, `/api/images/*`, and `/api/buffer/posts` are reused directly with zero duplication!)*

---

## 7. Frontend Architecture (`packages/ui/src/features/studio/`)

Migrate Carousel Studio out of `packages/ui/public/carousel/` into the typed React + Vite bundle (keeping a redirect from `/app/carousel/index.html` → `/app/create/carousel` for backward compatibility):

```text
packages/ui/src/features/studio/
├── CreateHub.tsx          # Unified /app/create landing & tabs (Carousel, Images, Motion, Library)
├── CarouselStudio.tsx     # Main 3-pane workspace: Big Textbox | Live Canvas & Strip | Theme/Brand Inspector
├── BigTextEditor.tsx      # 32 KB paste area, Markdown toolbar, Quick Recipes, Direct vs AI toggle
├── ThemePicker.tsx        # Visual thumbnail cards for 12 themes + 4 aspect ratios
├── BrandKitModal.tsx      # Per-email Brand Kit editor (avatar, handle, colors, WCAG check)
├── engine/
│   ├── types.ts           # Slide, SemanticBlock, ThemeTokens, FormatSpec, BrandKit types
│   ├── parser.ts          # Deterministic Markdown & plain-text -> SemanticBlock[] parser
│   ├── paginator.ts       # Canvas measureText() auto-fit & balanced multi-slide splitter
│   ├── themes.ts          # 12 declarative visual theme token definitions
│   ├── layouts.ts         # 10 Canvas 2D slide blueprint renderers + seamless bridge renderer
│   ├── contrast.ts        # WCAG 2.1 luminance & contrast ratio guard
│   └── exporter.ts        # High-DPI PNG batch renderer, pure-TS ZIP builder, LinkedIn PDF builder
└── engine/paginator.test.ts  # Comprehensive Vitest suite for text-fitting & overflow prevention
```

### UX Layout (Desktop & Mobile Responsive)
- **Wide screen (Desktop / Web / Tauri):**
  - **Left Pane (~360–420 px):** Big Textbox (`paste your content here`), Direct-Fit vs. AI-Polish toggle, Density selector, Quick Recipes, and active slide fine-tune editor.
  - **Center Stage:** High-DPI live slide canvas preview + bottom horizontal **filmstrip** showing mini-thumbnails of all generated slides (click to jump, drag to reorder, `+` to add slide, layout badge per slide).
  - **Right Pane (~280–320 px):** Visual Theme gallery (thumbnail cards, not a plain `<select>`!), Format switcher (`4:5`, `1:1`, `9:16`, `16:9`), Brand Kit toggle, and **Export Bar** (*Download ZIP*, *Export LinkedIn PDF*, *Post to Buffer*, *Copy Caption*).
- **Narrow screen (Phone PWA):** Clean 3-tab mobile studio (`Content` · `Design` · `Preview & Export`) so users can paste notes on their phone and export slides effortlessly.

---

## 8. CLI & Headless Workflow Support

Extending `crates/eomara-daemon/src/main.rs` enables developer and automation workflows (e.g., turning release notes or docs into carousels):

```bash
# Convert a Markdown file or stdin into a saved carousel draft (uses active email profile)
eomara carousel draft ./blog-post.md --theme dark-tech --format 4:5 --ai

# List saved carousels for the active email profile
eomara carousel list
```

---

## 9. Security, Privacy & Performance Guardrails

- **Untrusted Input Wrapping (`AGENTS.md` rule):** Any external text (Google Trends RSS, X Trends, user-pasted URLs, or Knowledge passages) entering the AI draft prompt in `carousel.rs` MUST pass through `guard::wrap_untrusted`.
- **Zero External Font / Asset Leaks:** All 12 themes use system/bundled font stacks and procedural Canvas patterns—no third-party font CDNs, keeping the app 100% offline-capable and private.
- **CSP Compatibility:** Rendering runs on standard HTML5 `<canvas>` inside `/app/` with `img-src 'self' data: blob:` (already allowed in `server.rs` `CSP`), and ZIP/PDF downloads use `URL.createObjectURL(blob)`—no `eval`, no raw HTML injection.
- **Lane & Memory Discipline:** AI copy polishing (`carousel::draft`) and local AI background generation (`media::images`) both acquire `Llm::take_lane` so they never contend with Ollama/SD on 16 GB Macs.
- **No Unbounded Payloads:** Big textbox capped at 32 KB, max 15 slides per carousel, uploaded brand avatars/backgrounds reuse existing `uploads` size validation and `sweep_uploads` cleanup.

---

## 10. Phased Implementation Plan

| Phase | Deliverables | Verification |
|---|---|---|
| **Phase 1: Layout & Auto-Pagination Engine** | Build `parser.ts`, `paginator.ts`, `themes.ts` (12 themes), `layouts.ts` (10 blueprints), `contrast.ts`, and `exporter.ts` (PNG + ZIP + LinkedIn PDF). | Vitest unit tests verifying: long 5,000-word paste splits with zero overflow, Markdown/code/quote/comparison detection, contrast guard, and 4 aspect ratios. |
| **Phase 2: React Carousel Studio & Persistence** | Add `schema_11.sql` (`studio_brand_kits`, `studio_carousels`), `/api/studio/*` routes, upgraded `/api/carousel` (32 KB, 2–15 slides), and `CarouselStudio.tsx` inside `packages/ui`. Redirect legacy `/app/carousel/index.html`. | Rust API tests (`user_id` isolation, 404 on cross-user access), real Ollama test for AI structuring, Playwright E2E for paste → theme switch → ZIP/PDF export. |
| **Phase 3: Unified Create Studio & Buffer Integration** | Upgrade `Create.tsx` into `CreateHub.tsx` (Image Lab, Motion Lab, Asset Library), add *"Make Carousel"* button in `ChatView`, *"Generate matching backdrop"* via `media.rs`, and one-click multi-slide Buffer posting. | Browser verification across Desktop & mobile widths; automated test against stand-in Buffer and stand-in `sd-server`. |
| **Phase 4: CLI & Polish** | Add `eomara carousel` CLI subcommands, seamless cross-slide bridge motifs, and custom user-saved theme presets. | `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test --workspace`, `npm test && npm run build`. |
