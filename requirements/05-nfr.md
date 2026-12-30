# Non-Functional Quality Requirements (NFR)

Reference baseline: ISO/IEC 25010 quality characteristics (`policies/standards.md`, checked 2026-12-28).

## Quality Requirements
- [NF-1] Must: Support full Light and Dark themes (plus System auto-detection and High Contrast mode) using CSS custom properties with zero flash of unstyled theme on load and at least 4.5:1 text contrast (source: user request 2026-12-28 and CR-3, trace: BR-1, CR-3)
- [NF-2] Must: Render cleanly with zero horizontal overflow across mobile PWA viewports (390x844, 375x812 with safe-area insets) and desktop viewports (1280x800+), with interactive tap targets at least 40x40 CSS pixels on touch devices (source: 01-discovery.md, trace: BR-1, BR-2, CR-3)
- [NF-3] Must: Keep new backend overview and artifact index queries synchronous, short, and non-blocking (p95 response under 100 ms on local SQLite with 1,000 rows) without holding the database lock across `.await` (source: AGENTS.md Rules for code, trace: BR-3)
- [NF-4] Must: Compile and pass all Rust and web checks cleanly on both macOS and Windows without Unix-only imports outside `#[cfg(unix)]` (source: AGENTS.md Layout, trace: BR-3)
- [NF-5] Should: Respect `prefers-reduced-motion` for slide-over drawer, popover, and tab transitions while maintaining smooth 60 fps animation when motion is enabled (source: policies/standards.md WCAG pointer, trace: BR-1, CR-3)

## Hand-off
- [NF-6] Must: Add less than 100 ms to the start of a task for a chat with 1,000 messages, with the time for the model left out (source: NF-3, trace: BR-7)
- [NF-7] Must: Make every new control usable with the keyboard and a screen reader, at 390x844 and 1280x800, in light and dark (source: CR-3 and NF-2, trace: BR-7)

## Plans (Phases 2-4)
- [NF-8] Must: Keep daemon startup recovery for Plans free of git subprocesses and model calls so startup stays fast, and never hold the SQLite connection lock across `.await` in any Plan or trigger handler (source: AGENTS.md and docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md LLD-04, trace: BR-9, BR-10)
- [NF-9] Must: Register Plan worktrees in `db::copies_in_use`, account export, and account deletion, and exclude Plan runs from standard agent/team listings so `eomara doctor` and cleanup tools never treat active Plan copies as orphaned (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md section 6.1, trace: BR-9, BR-10)
- [NF-10] Must: Use the user-facing label "Plan" (never "orchestrator" or "worktree") across the web UI and CLI, meeting WCAG 2.1 AA contrast, keyboard navigation, and 390x844 / 1280x800 responsiveness in both Light and Dark themes (source: Q-16, CR-3, NF-2, trace: BR-9, BR-11)

## Pilot Particle Live Screen
- [NF-11] Must: Maintain smooth 60 fps particle animation with a bounded particle count, pause the animation loop when `document.hidden` is true, and render a calm reduced-motion visual when `prefers-reduced-motion` or Eomara's reduced-motion preference is active (source: NF-5, CR-10, trace: BR-14, CR-10)
- [NF-12] Must: Render cleanly with zero horizontal overflow across the desktop floating Pilot window (320x420+), mobile PWA (390x844), and full desktop (1280x800+) viewports in both Light and Dark themes, with all interactive controls keyboard-reachable and at least 40x40 CSS pixels on touch devices (source: NF-2, CR-10, trace: BR-13, CR-10)

## Pilot Full Control & Live Action Visibility
- [NF-13] Must: Keep the Tauri desktop live action banner and highlight frame click-through (`ignore_cursor_events`), non-focusable, and updated within 250 ms while a Pilot task is active, without blocking user input or window focus (source: Q-25, apps/desktop/src-tauri/src/main.rs, trace: BR-17)
- [NF-14] Must: Render the Full Control toggle, Full Control badge, and live step feed cleanly with zero horizontal overflow at 320x420+, 390x844, and 1280x800+ in both Light and Dark themes while honoring `prefers-reduced-motion` (source: Q-25, CR-11, NF-12, trace: BR-17, BR-18)

## Sidebar, History and Carousel Studio
- [NF-15] Must: Show the new sidebar, History, Settings list and studio without sideways scrolling at 390x844 and 1280x800, in light and dark, with every control reachable by keyboard and named for screen readers (source: NF-2, trace: BR-20, BR-21)
- [NF-16] Must: Keep each label of the Settings list on one line at 1280x800 (source: user request 2026-12-30, trace: BR-20)
