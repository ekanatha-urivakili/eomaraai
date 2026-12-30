# Open questions

- [Q-1] answered: What is the product, in one sentence, and which field is it in? -> Eomara AI is a local-first AI chat, coding agent, and document/artifact studio PWA for personal productivity and software development (user, 2026-12-28)
- [Q-2] answered: Who is it for? -> Local-first personal and self-hosted open-source users (user, 2026-12-28)
- [Q-3] answered: Which countries are those people in, and can any of them be children? -> Global self-hosted adult users; not targeted at children (user, 2026-12-28)
- [Q-4] answered: What personal data will it hold, and does it need all of it? -> Only existing local SQLite account profile, preferences, chats, project metadata, and user-created artifacts on the user's own machine; no new sensitive personal data collected (user, 2026-12-28)
- [Q-5] answered: What may it do without a person? -> Show information and draft responses; agents act only after explicit user approval unless the user opts into narrower existing modes, preserving all current approval-before-action safety boundaries (user, 2026-12-28)
- [Q-6] answered: Budget to build, and per month to run? -> $0 hosted infrastructure budget; runs locally on the user's own hardware with optional user-supplied cloud API keys and no SaaS billing (user, 2026-12-28)
- [Q-7] answered: Web, mobile, both, or inside another tool? -> Both mobile PWA and responsive desktop web app, with full Light and Dark themes and targeted backend APIs supporting the 4-tab navigation (Chat, Projects, Code, Artifacts), slide-over drawer, and Settings sheet (user, 2026-12-28)

## Hand-off
- [Q-8] answered: Does the hand-off wait for a two-week record of need? -> No. The owner asked to start now (user, 2026-12-28)
- [Q-9] answered: May a result that holds text from outside go to an agent? -> Yes, marked as untrusted, when a person starts the hand-off and the agent then asks before every change (user, 2026-12-28)
- [Q-10] answered: Is a router that guesses the engine part of this? -> No. Later, after the hand-off is used (user, 2026-12-28)
- [Q-11] non-blocking: Is the first part only the hand-off, without missions of several steps? -> Proposed: yes. Missions, going on after a restart and starts after an event get requirements of their own
- [Q-12] non-blocking: Which results can be handed on? -> Proposed: a chat answer, a finished agent task and a finished review. Not Pilot, and not a team or one of its tasks
- [Q-13] non-blocking: How much of a result does the agent get? -> Proposed: a quarter of the context of its model, and never more than 16,000 characters

## Plans (Phases 2, 3, and 4)
- [Q-14] answered: Should Phases 2, 3, and 4 proceed now despite G1-G4 not being met? -> Yes, draft requirements for Phases 2, 3, and 4 first, confirm, then implement all three phases (user, 2026-12-29)
- [Q-15] answered: For multi-step plans (Q2 / ASI07), may a step's output that touched untrusted text be passed to the next step? -> Yes, marked as untrusted and the next step asks for every change and command (user, 2026-12-29)
- [Q-16] answered: What user-facing name should the UI and CLI use for multi-step work (Q5)? -> Plan (user, 2026-12-29)
- [Q-17] non-blocking: What is the maximum number of steps and review corrections in a Plan? -> Proposed: at most 12 steps per Plan, at most 2 corrections per review step, and at most 3 concurrent cloud steps by default (6 max), matching Teams
- [Q-18] non-blocking: Which event sources are in scope for Phase 4 triggers? -> Proposed: day/time schedules, new git commits in a watched folder (via ref polling, no repo hooks), and new GitHub pull requests (via polling when GitHub access is active); mail and file-watcher triggers stay out of scope
- [Q-19] non-blocking: What is the default daily token cap for event-triggered Plans? -> Proposed: configurable per trigger (default 200,000 tokens/day), plus engine-side quiet hours enforcement and a minimum cooldown between triggers

## Pilot Particle Live Screen
- [Q-20] answered: Where should the new particle screen open when Pilot is turned on? -> Full-screen view in the web app (`/app/pilot/live`) plus upgrade the Tauri desktop floating Pilot window (`/app/pilot/small`) (user, 2026-12-29)
- [Q-21] answered: Which Pilot states should the particle screen visualize? -> All live Pilot and voice states: `idle`, `listening`, `transcribing`, `thinking`, `working`, `speaking` (voice), `awaiting_approval`, `paused`, and `halted` (user, 2026-12-29)
- [Q-22] answered: How much control UI should sit on the particle screen? -> Minimal ambient HUD: particle canvas, state label, mic/stop pill, and slide-in card only for approvals and text input (user, 2026-12-29)
- [Q-23] non-blocking: Should the particle renderer use zero-dependency HTML5 Canvas 2D so bundle size stays minimal and works offline without WebGL driver issues? -> Proposed: yes, a pure Canvas 2D 3D-projected particle engine with `AudioContext` `AnalyserNode` reactivity and full `prefers-reduced-motion` fallback

## Pilot Full Control & Live Action Visibility
- [Q-24] answered: How far should Pilot's app and action access go? -> Opt-in Full Control mode with core safety rails: keep Eomara AI itself and password fields/managers blocked; allow terminals, IDEs, System Settings, and expanded shortcuts when opted in; keep click-to-approve on destructive/risky actions (user, 2026-12-30)
- [Q-25] answered: How do you want to see Pilot's actions on screen while it works? -> Both: upgrade the Tauri desktop always-on-top live HUD/overlay (highlight box + action banner for every step) and add a live action feed to `/app/pilot/live` and `/app/pilot/small` (user, 2026-12-30)
- [Q-26] non-blocking: Should Full Control mode default to off and be toggleable only by the owner at this computer (localhost)? -> Proposed: yes, off by default, localhost-only, with a visible badge whenever Full Control is active
- [Q-27] answered: What visual form should the Pilot particle agent render? -> Procedural 3D Humanoid Bust Point-Cloud in Canvas 2D (~1,500–2,500 particles with Fresnel rim lighting: head, jaw, neck, shoulders, fading chest) animated across all Pilot states (user, 2026-12-30)

## Sidebar, History and Carousel Studio
- [Q-28] non-blocking: What does "delete" mean for a theme that is part of the app? -> Proposed: it leaves the list of that account and can be brought back with "Restore removed themes". A template that the person saved is deleted for good, after a question
- [Q-29] non-blocking: Which model writes the slides? -> Proposed: the model chosen in the studio, with the local default first. A cloud model is used only when it is chosen by name, as everywhere in the app
- [Q-30] non-blocking: Should the studio post to a network by itself? -> Proposed: no. It makes files and text for the person to post
