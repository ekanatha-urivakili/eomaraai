# Risk and Security Requirements

Reference baselines: `policies/owasp.md` (OWASP Web Top 10, API Top 10, LLM Top 10, Agentic Top 10) and `SECURITY.md`.

## Worst-Case Risks & Bounds
| Risk | Worst-case impact | Bound / Control |
|---|---|---|
| Cross-user data leak via new PWA endpoints (pin, project metadata, Code sessions, Artifacts index) | One local account reads or mutates another account's projects, sessions, or artifacts | Every DB query filters by `user_id`; unauthorized or missing rows return HTTP 404 (never 403) |
| XSS or script injection via artifact preview cards, project titles, or hostnames | Session hijacking or arbitrary DOM execution in the PWA | Render all user/model strings as escaped text or sanitized Markdown; diagrams stay in sandboxed frames |
| Unintended agent execution from the new `Code` or `Artifacts` composers | Agent edits files or runs commands without user review | Reuse existing agent approval workflow and folder permissions; never auto-approve from UI redesign |
| Secret or PII leakage in screenshots, GIFs, logs, or API responses | Exposure of API keys, tokens, or personal data | Never return secret values in Settings/overview APIs; use disposable synthetic data (`EOMARA_DATA` temp dir) for tests and demo GIFs |

## Risk Requirements
- [RR-1] Must: Prevent cross-account access to pinned items, project links, coding sessions, and artifacts by scoping every query and mutation to the authenticated `user_id` and returning 404 for non-owned IDs (source: AGENTS.md and SECURITY.md, trace: BR-3, BR-5)
- [RR-2] Must: Prevent unapproved file edits, shell commands, or external network calls when launching coding sessions or artifact creation from the redesigned composers (source: open-questions.md Q-5 and SECURITY.md, trace: BR-5, CR-2)
- [RR-3] Must: Prevent loss of existing navigation workflows by ensuring all secondary Eomara features (Pilot, Knowledge, Teams, Planned/Scheduled, Plugins, Archive, Jobs, Inbox, Security, Data) remain reachable from the drawer or Settings sheet (source: 01-discovery.md non-goals, trace: BR-2)

## Security Requirements (OWASP-aligned)
- [SR-1] Must: Enforce server-side object-level authorization (`user_id` match, HTTP 404 on mismatch) and session authentication on all new and modified HTTP endpoints per OWASP API Top 10 BOLA controls (source: policies/owasp.md and AGENTS.md, trace: RR-1)
- [SR-2] Must: Validate and bound all new request fields (pin flags, project repo/folder link strings, icon identifiers, artifact filter queries) with parameterized SQL queries and length limits per OWASP Injection controls (source: policies/owasp.md and SECURITY.md, trace: RR-1)
- [SR-3] Must: Render all artifact previews, project descriptions, device names, and session titles without raw HTML injection or inline event handlers per OWASP XSS and LLM Output Handling controls (source: policies/owasp.md and SECURITY.md, trace: RR-1, CR-2)
- [SR-4] Must: Preserve human-in-the-loop approval gates, macOS command sandboxing, and `guard::wrap_untrusted` boundaries for all agent runs started from the Code tab or composer per OWASP Agentic Top 10 (ASI01, ASI02, ASI05) (source: policies/owasp.md and SECURITY.md, trace: RR-2)
- [SR-5] Must: Never expose API keys, session tokens, or private local filesystem secrets in the Settings sheet, `(i)` info popover, Code device card, or Service Worker cache per OWASP Secrets controls (source: policies/owasp.md and SECURITY.md, trace: CR-1, CR-4)

## Hand-off

| Risk | Worst-case impact | Bound / Control |
|---|---|---|
| Text of a locked folder or collection reaches a cloud model inside a result | Private content leaves the computer | RR-4: refused before anything is sent |
| An order hidden in a document reaches an agent inside a result | A file is changed or a command runs that nobody wanted | RR-5: every change and command asks first |
| Text from the screen reaches other agents | What Pilot saw gets past its own lock | RR-6: refused |

- [RR-4] Must: Prevent a cloud model from getting a result when any of its origins is locked for cloud models, has ended or no longer exists, checked at the start of the task and again when a task goes on from it (source: SECURITY.md, trace: BR-8, CR-5)
- [RR-5] Must: Prevent a change of a file, a command or a call of a tool that writes from running without a question in any mode of a task that began with a hand-off (source: Q-9 and SECURITY.md, trace: BR-8)
- [RR-6] Must: Prevent results of Pilot, of teams and of tasks in a team from being handed on (source: Q-12 and SECURITY.md, trace: BR-8)
- [SR-6] Must: Answer with 404 when the result belongs to another account or does not exist (source: policies/owasp.md and AGENTS.md, trace: RR-1, RR-4)
- [SR-7] Must: Give the result to the model only as marked untrusted text, whose end no text inside it can fake (source: policies/owasp.md and AGENTS.md, trace: RR-5)
- [SR-8] Must: Refuse a request with an unknown kind, and never let a request set the marks, the origin or the text of a result (source: policies/owasp.md, trace: RR-4, RR-5)
- [SR-9] Must: Take known forms of secrets out of a result before it goes to a cloud model (source: SECURITY.md, trace: CR-5)
- [SR-10] Must: Record each hand-off in the audit log with the kind of result and without its text or title (source: SECURITY.md, trace: BR-8)

## Plans (Phases 2-4)

| Risk | Worst-case impact | Bound / Control |
|---|---|---|
| Local model deadlock when a Plan holds the turn/lane and starts a local step | Engine hangs permanently on local inference | RR-7 / LR-13: Plan never acquires turn or lane; only engines do |
| Locked folder or collection text leaks to a cloud model via step hand-off | Private content leaves the machine | RR-8 / SR-12: live source lock check before every step starts |
| Prompt injection in step output or event metadata executes unapproved actions | Arbitrary file edit, command, or external action | RR-9 / SR-13 / SR-14: `wrap_untrusted`, taint propagation, every write/command asks, no Turbo mode |
| Duplicate action execution after daemon crash or restart | Unintended double write, commit, or command | RR-10 / SR-15: never auto-resume on restart; log actions before execution; restore kept tree on "Again" |
| Runaway trigger loop (self-triggered commits or unbounded automated runs) | Exhausted tokens, CPU, or disk | RR-11 / SR-16: persist `last_mark` before start, ignore engine-made refs, enforce cooldown, daily token cap, and quiet hours |
| Cross-user access or forged `node_id` / worktree path injection | Account data leak or sandbox escape | RR-12 / SR-11 / SR-17: `user_id` filter with 404 on every query; `node_id` and worktree assigned only by engine |

- [RR-7] Must: Prevent local LLM turn/lane deadlocks and unbounded concurrency by ensuring Plans never hold inference permits and share per-user concurrency limits with Teams (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md D3 and R1, trace: BR-9)
- [RR-8] Must: Prevent content from any cloud-locked or deleted folder or collection from reaching a cloud model across chained Plan steps by re-checking live locks and permissions before every step starts and before every action (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md D5, R2, and section 9, trace: BR-12)
- [RR-9] Must: Prevent untrusted step outputs, document passages, or event metadata from executing unapproved writes or commands by tainting downstream steps, disabling Turbo mode for Plans, and requiring explicit per-action approval (source: Q-15, docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md D4, D11, and section 9, trace: BR-12)
- [RR-10] Must: Prevent silent re-execution of actions after a crash or restart by pausing all running Plans on startup and surfacing any interrupted action to the person before retry (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md D8, R5, R6, and LLD-04, trace: BR-10)
- [RR-11] Must: Prevent runaway event-triggered Plans by requiring a pre-saved human-accepted Plan, enforcing cooldowns, daily token caps, and quiet hours in Rust, and ignoring changes created by the engine itself (source: Q-18, Q-19, docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md LLD-06, trace: BR-11)
- [RR-12] Must: Prevent Pilot or Teams from being started automatically by a Plan step and prevent any step from adding steps or starting another Plan (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md D6, R3, and section 9, trace: BR-12)

- [SR-11] Must: Enforce server-side `user_id` authorization returning HTTP 404 for non-owned Plans, steps, events, and triggers on every endpoint per OWASP API Top 10 BOLA controls (source: policies/owasp.md and AGENTS.md, trace: RR-1, RR-12)
- [SR-12] Must: Re-evaluate folder permissions, collection locks, model cloud locks, and tool rules in Rust before every Plan step starts and before every tool action executes per OWASP Agentic ASI03 (source: policies/owasp.md and docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md section 9, trace: RR-8)
- [SR-13] Must: Wrap all inter-step results and trigger event metadata in `guard::wrap_untrusted`, taint receiving runs from the start, reject Turbo mode in Plans, and never treat Plan acceptance as approval for any tool action per OWASP Agentic ASI01, ASI02, and ASI05 (source: policies/owasp.md and Q-15, trace: RR-9)
- [SR-14] Must: Enforce foreign-key isolation on `mission_needs` over `(mission_id, id)` and assign `node_id` and worktree paths exclusively inside engine Rust code so no HTTP request can attach a run to another Plan or arbitrary folder per OWASP Agentic ASI03 (source: policies/owasp.md and docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md section 6.1 and 9, trace: RR-12)
- [SR-15] Must: Persist pre-execution action records for both approved and unprompted tool calls and never auto-resume Plans after a restart per OWASP Agentic ASI10 (source: policies/owasp.md and docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md LLD-04, trace: RR-10)
- [SR-16] Must: Enforce hard bounds in Rust of at most 12 steps per Plan, at most 2 corrections per review step, per-Plan token and wall-clock limits, and per-trigger cooldown, daily token budget, and quiet hours per OWASP Agentic ASI08 (source: policies/owasp.md and Q-17, Q-19, trace: RR-11, RR-12)
- [SR-17] Must: Terminate all active runs and reviews belonging to a Plan immediately when the person calls Stop, and refuse to delete an open Plan per OWASP Agentic ASI10 (source: policies/owasp.md and docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md section 6.2 and 9, trace: RR-10, RR-12)
- [SR-18] Must: Redact known secret patterns before sending step hand-off text to any cloud model and never store secrets in `mission_events` or `mission_triggers` logs per OWASP Secrets controls (source: policies/owasp.md and SECURITY.md, trace: RR-8, CR-7)

## Pilot Particle Live Screen

| Risk | Worst-case impact | Bound / Control |
|---|---|---|
| Minimal ambient HUD hides an approval prompt or Stop button | User cannot review or halt a Pilot action in time | RR-13 / LR-25: approval card slides in automatically with `role="alert"` and Stop button is always visible while active |
| Remote browser accesses `/app/pilot/live` to start tasks or view local window screenshots | Unauthorized remote control or screen disclosure | RR-14 / SR-19: `atThisComputer()` gates task start and picture display; engine enforces the same checks server-side |
| Microphone or animation loop stays open after leaving the live screen | Background audio capture or battery drain | SR-20 / NF-11: unmount and `document.hidden` clean up `requestAnimationFrame`, mic tracks, and `AudioContext` |

- [RR-13] Must: Prevent the minimal ambient HUD from obscuring or bypassing required Pilot approval prompts, risky-step physical button checks, or the one-tap Stop and Switch off controls (source: Q-22, SECURITY.md, trace: BR-15)
- [RR-14] Must: Prevent remote (non-localhost) viewers from starting Pilot tasks, switching Pilot on, or viewing local window approval pictures through `/app/pilot/live` or `/app/pilot/small` (source: packages/ui/src/lib/pilot.ts, SECURITY.md, trace: BR-15)
- [SR-19] Must: Enforce all existing Pilot authorization, `atThisComputer` host gating, `needs_press` risky-action button enforcement, and untrusted-text escaping on `/app/pilot/live` and `/app/pilot/small` per OWASP XSS and Agentic ASI02/ASI05 controls (source: policies/owasp.md and SECURITY.md, trace: RR-13, RR-14)
- [SR-20] Must: Release microphone streams, `AudioContext` instances, and `requestAnimationFrame` loops immediately when leaving `/app/pilot/live`, switching Pilot off, or pausing when the document is hidden so audio capture never leaks in the background (source: packages/ui/src/state/voice.ts and SECURITY.md, trace: RR-13, CR-9)

## Pilot Full Control & Live Action Visibility
| Risk | Worst case | Bound |
|---|---|---|
| Self-approval in Full Control mode | Pilot clicks Yes on its own approval dialog or toggles Full Control itself | Eomara AI windows stay hard-blocked (`rules::closed`) in all modes; `full_control` can only be changed via owner localhost HTTP request |
| Credential exposure or theft | Pilot reads or types secrets inside a password manager or password field | Password managers, password fields (`node.password`), and secret/card patterns (`guard::redact`) remain hard-blocked even when `full_control=true` |
| Unintended destructive action in Terminal/IDE/Settings | A model runs a destructive command or closes work via shortcut without consent | First use of any sensitive app and all risky buttons/menus/shortcuts (`enter`, `delete`, `cmd+v`, `cmd+w`, `ctrl+c`, etc.) require physical click-to-approve (`Verdict::Ask`); OS lock/quit combos stay hard-refused |
| Overlay XSS or focus stealing | Malicious window title injects HTML into Tauri HUD or steals keyboard focus from the user | Tauri overlay windows stay click-through and non-focusable, and inject all labels via `textContent` only |

- [RR-15] Must: Keep Eomara AI itself, password managers, password fields, and secret/card text patterns hard-blocked in Rust even when Full Control mode is enabled (source: Q-24, SECURITY.md, trace: BR-16)
- [RR-16] Must: Prevent remote devices, models, or agents from enabling Full Control mode, and require physical click-to-approve on first use of a sensitive app and on all destructive/risky actions and shortcuts (source: Q-24, Q-26, SECURITY.md, trace: BR-16, BR-18)
- [RR-17] Must: Prevent the desktop live HUD and web action feed from stealing focus, intercepting clicks, obscuring approval prompts, or rendering untrusted app text as HTML (source: Q-25, SECURITY.md, trace: BR-17)
- [SR-21] Must: Enforce `full_control` defaulting to `false`, localhost-only owner authorization to toggle it, and permanent Rust-level blocks on Eomara AI, password managers, password fields, and secret patterns per OWASP Agentic ASI02/ASI03/ASI05 (source: policies/owasp.md, SECURITY.md, trace: RR-15, RR-16)
- [SR-22] Must: Enforce physical click-to-approve (`risky=true`, spoken yes refused) in Rust for sensitive-app first use, destructive/interrupting Full Control shortcuts, and all actions after window prompt-injection taint per OWASP Agentic ASI01/ASI02/ASI09 (source: policies/owasp.md, SECURITY.md, trace: RR-16)
- [SR-23] Must: Inject all live action banner and highlight frame labels in `apps/desktop` using plain text (`textContent`) only, keep both overlay windows non-focusable and click-through, and escape all step text in React per OWASP XSS controls (source: policies/owasp.md, SECURITY.md, trace: RR-17, CR-11)

## Sidebar, History and Carousel Studio

- [RR-18] Must: Ask before a template or a draft is deleted for good, and lose no slide edit without a question when new slides are written (source: user request 2026-12-30, trace: BR-21)
- [SR-24] Must: Show on History only the chats of the signed-in person, and send a topic to a cloud only when a cloud model was chosen by name, per OWASP Broken Access Control (source: SECURITY.md, policies/owasp.md, trace: RR-18, BR-20)
