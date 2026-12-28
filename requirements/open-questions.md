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
