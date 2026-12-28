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
