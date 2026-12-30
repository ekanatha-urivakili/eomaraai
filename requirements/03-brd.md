# Business Requirements (BRD)

## Objectives & Stakeholders
- **Owner / Maintainer**: Product owner maintaining Eomara AI as a free, local-first, open-source AI chat and coding agent.
- **End Users**: Individuals running Eomara AI locally on macOS, Windows, or Linux and accessing it via desktop browser or mobile PWA.
- **Budget & Cost**: $0 hosted infrastructure and $0 recurring SaaS operating cost; all compute runs on the user's hardware (optional cloud API keys are user-supplied).

## Business Requirements
- [BR-1] Must: Deliver a cohesive mobile-first and desktop-responsive PWA redesign in both Light and Dark themes inspired by the approved reference screenshots, using Eomara AI branding and zero hardcoded personal names (source: user request 2026-12-28)
- [BR-2] Must: Organize primary PWA navigation into four tabs (Chat, Projects, Code, Artifacts), a slide-over navigation drawer, and a grouped Settings sheet while keeping all existing Eomara AI features accessible (source: user request 2026-12-28)
- [BR-3] Must: Back the redesigned UI views (pinned items, project workspace metadata, Code devices/sessions, Artifacts index, and Settings preferences) with real local-first backend data and persistence (source: user request 2026-12-28)
- [BR-4] Must: Operate with $0 hosted infrastructure cost and no billing/payment flows, mapping commercial plan sections to Eomara AI's local Models & keys and Usage features (source: open-questions.md Q-6, 2026-12-28)
- [BR-5] Must: Preserve all existing local-first privacy, authentication, and approval-before-action agent safety guarantees across every redesigned screen (source: open-questions.md Q-5 and SECURITY.md, 2026-12-28)
- [BR-6] Should: Demonstrate the completed Light and Dark PWA flows via automated tests and a recorded walkthrough GIF attached to the pull request (source: user request 2026-12-28)

## Hand-off
It costs nothing to run and adds no service.

- [BR-7] Must: Let a person give a chat answer, a finished agent task or a finished review to an agent without copying its text (source: user, 2026-12-28, docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md section 7)
- [BR-8] Must: Give no agent more rights through a hand-off, and take no lock off the content that is handed on (source: Q-9 and SECURITY.md)

## Plans (Phases 2-4)
All three phases run 100% locally on the user's machine with $0 hosted infrastructure cost.

- [BR-9] Must: Let a person create, edit, review, start, pause, and stop a multi-step Plan combining Knowledge passage lookup, coding agent runs, and code reviews across one shared isolated copy when using a repository (source: Q-14, Q-16, docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md section 7)
- [BR-10] Must: Recover safely from any daemon crash or restart by pausing open Plans, showing any interrupted actions, and letting the person retry a step from its pre-step git tree or leave it out (source: Q-14, docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md LLD-04)
- [BR-11] Must: Let a person save an accepted Plan to run automatically on a schedule, new git commit, or new GitHub pull request within strict daily token limits, cooldowns, and quiet hours (source: Q-14, Q-18, Q-19, docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md LLD-06)
- [BR-12] Must: Preserve all existing human-in-the-loop approval gates, taint propagation, and live cloud-lock boundaries across every Plan step and triggered Plan (source: Q-15, SECURITY.md)

## Pilot Particle Live Screen
Runs 100% locally in the browser and Tauri desktop window with $0 hosted infrastructure cost and zero new external dependencies.

- [BR-13] Must: Open a dedicated full-screen particle-agent live screen (`/app/pilot/live`) when Pilot is switched on and upgrade the desktop floating Pilot window (`/app/pilot/small`) with the same ambient visualizer (source: Q-20, 2026-12-29)
- [BR-14] Must: Visualize Pilot's real-time operational and voice states (`idle`, `listening`, `transcribing`, `thinking`, `working`, `speaking`, `awaiting_approval`, `paused`, `halted`) through distinct particle-field animations with a minimal ambient HUD (source: Q-21, Q-22, 2026-12-29)
- [BR-15] Must: Preserve all existing Pilot safety boundaries, local-only control restrictions, and explicit human approval requirements on the live particle screen (source: Q-22 and SECURITY.md, 2026-12-29)

## Pilot Full Control & Live Action Visibility
Runs 100% locally in the Rust daemon, Tauri desktop app, and web UI with $0 hosted infrastructure cost and zero new external dependencies.

- [BR-16] Must: Provide an opt-in, localhost-only Full Control mode for Pilot that unlocks terminals, code editors/IDEs, system settings, and expanded keyboard shortcuts while keeping Eomara AI, password managers, password fields, and click-to-approve on risky actions enforced in Rust (source: Q-24, Q-26, 2026-12-30)
- [BR-17] Must: Display every Pilot action live on screen via an upgraded always-on-top Tauri desktop HUD/highlight overlay and a live step feed on `/app/pilot/live` and `/app/pilot/small` (source: Q-25, 2026-12-30)
- [BR-18] Must: Keep Full Control mode off by default and visibly badged whenever enabled so the owner always knows elevated app access is active (source: Q-24, Q-26, SECURITY.md, 2026-12-30)

## Sidebar, History and Carousel Studio
It costs nothing to run and adds no service.

- [BR-19] Must: Show the Eomara AI logo in every app: web, PWA, desktop and VS Code (source: user request 2026-12-30)
- [BR-20] Must: Make navigation comfortable: an evenly aligned Settings list, chat titles without dates, More above the chats, and one page for all chats (source: user request 2026-12-30)
- [BR-21] Must: Let a person write, style, edit and download a carousel on one page, and remove templates that they do not want (source: user request 2026-12-30)
