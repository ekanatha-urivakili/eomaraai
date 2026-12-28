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
