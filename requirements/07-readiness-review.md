# Readiness Review

Date: 2026-12-28

## Checks Performed
1. **Structure & traceability (`python3 scripts/check_requirements.py`)**: All required files (`open-questions.md`, `01-discovery.md` through `06-prd.md`) are present with valid IDs (`BR`, `CR`, `IR`, `LR`, `RR`, `SR`, `NF`, `US`), sources, traces, and `AC:` criteria on every user story.
2. **Open questions**: `Q-1` through `Q-7` in `requirements/open-questions.md` are all answered by the user on 2026-12-28; zero blocking questions remain.
3. **Consistency & conflicts**: All files align on local-first adult self-hosted scope, $0 hosted budget, no SaaS billing (`BR-4`, `CR-4`), approval-before-action agent safety (`BR-5`, `RR-2`, `SR-4`), and both Light and Dark themes (`BR-1`, `CR-3`, `NF-1`).
4. **External facts & compliance**: Every external reference in `02-market.md`, `04-compliance.md`, `04-integrations.md`, `05-risk.md`, and `05-nfr.md` includes a link and checked date (`2026-12-28`). Zero `UNVERIFIED` facts appear in any `Must` requirement or `AC:` line.
5. **Security & risk bounds**: Worst-case risks (cross-user data leak, XSS in previews, unapproved agent actions, secret exposure) have explicit bounds in `05-risk.md` mapped to `SR-1` through `SR-5`.
6. **Implementation neutrality**: Requirements specify observable behavior, quality thresholds, and security boundaries without leaking low-level UI component internals or unapproved architecture.

## Findings
- None blocking. Ready for human confirmation via `python3 scripts/confirm_requirements.py`.

# Readiness review: hand-off

Date: 2026-12-28. The part above is about the redesign, which was merged with pull request 59. Its requirements stay in force.

## Checks performed
1. `python3 scripts/check_requirements.py` finds no error in form, source or trace.
2. **Questions:** Q-8 to Q-10 come from the owner. Q-11 to Q-13 are proposals, and the confirmation accepts them. None blocks.
3. **Conflicts:** none found. Q-5 (nothing is done without approval) and RR-5 fit together. RR-5 is stricter than the modes edits, auto and turbo, because the text comes from outside.
4. **Bounds:** each risk in the table of the hand-off has a control and a test in US-8 or US-9.
5. **Facts from outside:** no new one. No `UNVERIFIED` fact is in a Must.
6. **Design:** the size in LR-8 is a limit that people notice, and no choice of technology.

## Findings
- The need was never measured. The owner accepts this (Q-8).
- More questions than usual are the price of RR-5. Whether people accept that is not known.
- RR-4 also closes a gap of today: a task that goes on with no collection chosen is not checked against the collection of the task before.

# Readiness review: Plans (Phases 2, 3, and 4)

Date: 2026-12-29.

## Checks performed
1. **Structure & traceability (`python3 scripts/check_requirements.py`)**: All new IDs (`BR-9`–`BR-12`, `CR-7`–`CR-8`, `IR-5`–`IR-6`, `LR-12`–`LR-21`, `NF-8`–`NF-10`, `RR-7`–`RR-12`, `SR-11`–`SR-18`, `US-12`–`US-19`) have valid priority, source, trace, and testable `AC:` criteria.
2. **Open questions**: `Q-14` through `Q-16` were answered by the user on 2026-12-29 (proceed with Phases 2–4, allow marked untrusted hand-off with per-action approvals, user-facing name "Plan"). `Q-17` through `Q-19` are non-blocking proposals accepted upon confirmation. Zero blocking questions remain.
3. **Consistency & conflicts**: No conflicts with existing redesign or hand-off requirements. ASI07 taint propagation (`Q-15`, `RR-9`, `SR-13`) extends the Phase 1 rule cleanly to multi-step Plans while keeping Teams unchanged; `SECURITY.md` will be updated in the same PR.
4. **Security & risk bounds**: Every High/Medium risk from `docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md` sections 8, 9, and 11 (turn/lane deadlock, cloud lock bypass, prompt injection, crash duplicate execution, runaway triggers, BOLA/forged `node_id`) is bounded in `RR-7`–`RR-12` and `SR-11`–`SR-18` and covered by `US-12`–`US-19`.
5. **External facts**: Zero `UNVERIFIED` facts in any `Must` requirement or `AC:` line. No new external service or Cargo dependency required.
6. **Human confirmation**: Ready for human confirmation via `python3 scripts/confirm_requirements.py`.

## Findings
- None blocking.

# Readiness review: Pilot Particle Live Screen

Date: 2026-12-29.

## Checks performed
1. **Structure & traceability (`python3 scripts/check_requirements.py`)**: All new IDs (`BR-13`–`BR-15`, `CR-9`–`CR-10`, `IR-7`, `LR-22`–`LR-25`, `NF-11`–`NF-12`, `RR-13`–`RR-14`, `SR-19`–`SR-20`, `US-20`–`US-23`) have valid priority, source, trace, and testable `AC:` criteria.
2. **Open questions**: `Q-20` through `Q-22` were answered by the user on 2026-12-29 (full-screen `/app/pilot/live` + upgraded `/app/pilot/small`, all live Pilot/voice states, minimal ambient HUD with slide-in approval & text input). `Q-23` is a non-blocking proposal accepted upon confirmation. Zero blocking questions remain.
3. **Consistency & conflicts**: No conflicts with existing PWA redesign, hand-off, or Plans requirements. All existing Pilot safety boundaries (`atThisComputer`, `needs_press`, `wrap_untrusted`, local-only audio) stay intact.
4. **Security & risk bounds**: Approval visibility, remote-viewer restrictions, XSS escaping, and mic/`AudioContext`/`requestAnimationFrame` cleanup are bounded in `RR-13`–`RR-14` and `SR-19`–`SR-20` and covered by `US-20`–`US-23`.
5. **External facts**: Zero `UNVERIFIED` facts in any `Must` requirement or `AC:` line. No new external service or runtime dependency required.
6. **Human confirmation**: Ready for human confirmation via `python3 scripts/confirm_requirements.py`.

## Findings
- None blocking.

# Readiness review: Pilot Full Control & Live Action Visibility

Date: 2026-12-30.

## Checks performed
1. **Structure & traceability (`python3 scripts/check_requirements.py`)**: All new IDs (`BR-16`–`BR-18`, `CR-11`, `IR-8`, `LR-26`–`LR-30`, `NF-13`–`NF-14`, `RR-15`–`RR-17`, `SR-21`–`SR-23`, `US-24`–`US-27`) have valid priority, source, trace, and testable `AC:` criteria.
2. **Open questions**: `Q-24`, `Q-25`, and `Q-27` were answered by the owner on 2026-12-30 (opt-in Full Control with core safety rails; both upgraded Tauri desktop live HUD/overlay and web live action feed; procedural Canvas 2D 3D humanoid bust point cloud). `Q-26` is a non-blocking proposal (off by default, localhost-only, visibly badged) accepted upon confirmation. Zero blocking questions remain.
3. **Consistency & conflicts**: No conflicts with earlier requirements. Existing default behavior (`full_control=false`) stays unchanged; Full Control is strictly opt-in at localhost and preserves all core rails (Eomara AI self-approval block, password manager/field block, secret redaction, physical click-to-approve on risky actions and tainted windows). `SECURITY.md` and `ARCHITECTURE.md` will be updated in the same change.
4. **Security & risk bounds**: Self-approval, credential theft, destructive Terminal/IDE/Settings actions, and overlay XSS/focus stealing are bounded in `RR-15`–`RR-17` and `SR-21`–`SR-23` and covered by `US-24`–`US-26`.
5. **External facts**: Zero `UNVERIFIED` facts in any `Must` requirement or `AC:` line. No new external service or crate/npm dependency required.
6. **Human confirmation**: Ready for human confirmation via `python3 scripts/confirm_requirements.py`.

## Findings
- None blocking.

# Readiness review: Sidebar, History and Carousel Studio

Date: 2026-12-30.

## Checks performed
1. `python3 scripts/check_requirements.py` finds no error in form, source or trace.
2. **Questions:** Q-28 to Q-30 are proposals, and the confirmation accepts them. None blocks.
3. **Conflicts:** US-3 named the wordmark and put More below the chats. Its criterion was changed to the new order. Archived chats moved from the sidebar to History and stay one click away (RR-3).
4. **Security:** no new route and no new table. History reads the list of chats that is already limited to the person. The slide writer stays as it is.
5. **Facts from outside:** no new one in a Must.

## Findings
- None blocking.

GATE: PASS
