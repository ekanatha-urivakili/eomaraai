# Discovery: Eomara AI PWA Redesign (Light & Dark Themes)

## Problem
Eomara AI's current PWA uses a five-tab layout (`Chats`, `Create`, `Agents`, `Space`, `More`) with utilitarian cards and separate pages that feel fragmented on phones and narrow viewports. Users want a cohesive, calm, mobile-first PWA experience in both Light and Dark themes that surfaces everyday workflows—Chat, Projects, Code sessions, and Artifacts—through a unified 4-tab bottom bar, a slide-over navigation drawer, and an organized grouped Settings sheet, backed by real Eomara AI data.

## Users
- **Primary**: Individual developers and power users self-hosting Eomara AI on their own Mac, Windows, or Linux machine and accessing it via desktop browser or installed phone PWA.
- **Secondary**: Open-source contributors evaluating or customizing Eomara AI locally.
- **Excluded**: Children under 16 and hosted multi-tenant SaaS subscribers.

## Scope
1. **Visual & Theme System**: Refined editorial Light and Dark themes (plus existing accessibility contrast support) with warm neutral surfaces, pill-shaped glass/elevated controls, serif display greeting, and clean iconography.
2. **4-Tab Primary Navigation**: `Chat`, `Projects`, `Code`, and `Artifacts` in a floating bottom tab bar on mobile and harmonized responsive navigation on desktop.
3. **Slide-Over Navigation Drawer**: Collapsible `Pinned` section (pinned chats and projects), project quick list, `Recents` with sort/filter and `Show more`, `More` links (`Scheduled`, `Plugins`, and existing secondary pages like `Pilot`, `Knowledge`, `Archive`), plus sticky footer (`Settings` gear, `Search` pill, `New chat` button).
4. **Chat Home & Composer**: Centered Eomara emblem and time-of-day greeting, top-bar menu and utility pill (web search / temporary chat), pill-shaped composer with `+` popover menu (`Camera`, `Photos`, `Files`, `Project`, `Plugins`, `More`), voice dictation, and send/voice action.
5. **Projects Hub & Detail View**: Project list and project detail page with back navigation, Pin toggle, `...` menu, linked repository/folder summary card, three quick-action cards (`Instructions`, `Files`, `Memory`), `Recents` chat list, and floating `+` new-chat button.
6. **Code Tab**: Connected local device/host indicator, recent coding sessions (agent runs and team sessions with status), and a dedicated "Start a coding session" composer.
7. **Artifacts Tab**: Dismissible template/widget strip, stacked preview cards of generated artifacts (architecture docs, carousels, diagrams, generated media) with type and relative time, and a "Make a doc, deck, or design" composer.
8. **Grouped Settings Sheet**: Modal/sheet Settings view with `X` close, `(i)` version/policy/help popover, profile card, grouped rounded sections (mapping Billing to `Models & keys`), Appearance (Light/Dark/System), and Sign out.
9. **Targeted Backend Support**: Minimal, user-scoped endpoints and schema additions for pinning projects/chats, linking a project to a workspace/repo path, summarizing connected local host and recent coding sessions, and indexing user artifacts.

## Non-goals
- Hosted cloud SaaS, user billing, subscriptions, or payment processing.
- Cloud-synced multi-device accounts or telemetry/analytics servers.
- Removing existing Eomara AI capabilities (Pilot, Knowledge, Teams, Jobs, Inbox, MCP, Passkeys remain reachable via the drawer and Settings).
- Weakening any existing agent approval, sandbox, or local-first privacy boundary.

## Success measures
- Every primary workflow (`Chat`, `Projects`, `Code`, `Artifacts`, Drawer, Settings) is reachable within 1–2 taps on a 390×844 mobile PWA viewport and scales cleanly to desktop (1280×800+).
- Both Light and Dark themes achieve at least WCAG 2.1 AA text contrast (4.5:1 for normal text, 3:1 for large text and UI controls).
- All existing and new automated checks pass (Rust formatting, clippy, unit/API tests, UI unit tests, UI build, and browser verification with a recorded walkthrough GIF).

# Discovery: Hand-off of a result to an agent

## Problem
Chat, agents and code review each make results. To use one in another place, a person copies its text by hand. The copied text then counts as the person's own words: it is not marked as untrusted, and a lock on the folder or collection that it came from no longer protects it.

There is no record yet of how often this happens. The owner decided to build it without one (Q-8).

## Users
The same as above: one person on their own computer, with the web app, the command line or VS Code.

## Scope
1. "Continue with an agent" below a chat answer, a finished agent task and a finished review.
2. A choice of a collection in the form for agents of the web app.
3. The same lock for cloud models when a task goes on from an earlier one.

## Non-goals
- Missions of several steps, a plan by a model, a router, and starts after an event.
- Any step that starts without a person.
- Handing on results of Pilot, of teams or of tasks in a team.

## Success measures
- The example "find the rules in the handbook, add the endpoint, review it, fix what the review found" works without copying text.
- No test can bring text of a locked folder or collection to a cloud model through a hand-off.

# Discovery: Multi-step Plans, Restart Recovery, and Event Triggers (Phases 2-4)

## Problem
Phase 1 hand-off lets a person pass one result to an agent, but multi-step work across Knowledge, coding agents, and code review still requires starting each step manually, tracking dependencies by hand, recovering manually after a daemon restart, and manually starting repeatable plans when new commits or pull requests arrive.

## Users
The same local-first self-hosted adult users on macOS, Windows, and Linux using the web app/PWA, desktop app, or CLI (`eomara`).

## Scope
1. **Phase 2 (Plans):** Multi-step Plans with dependency graphs (`passages`, `agent`, and `review` steps, up to 12 steps, up to 2 review corrections), sharing the deterministic scheduler rules with Teams, working in one isolated git copy when a repository is configured, with token/time/concurrency limits, start/pause/stop controls, optional model-proposed plans (always reviewed and started by a person), Code tab UI, and CLI (`eomara plan`).
2. **Phase 3 (Crash-safe restart recovery):** Keeping the git tree state before each writing step, logging both approved and unprompted agent actions before execution so interrupted actions are visible, safe pause on restart (never resuming automatically), and per-step "Again" (restoring the kept tree) or "Leave out" recovery.
3. **Phase 4 (Event-driven triggers):** Saved human-accepted Plans triggered on day/time schedules, new git commits in a folder (ref polling, no repo hooks), or new GitHub pull requests (polling), with cooldowns, daily token limits, engine-side quiet hours, and tainting from untrusted event metadata.

## Non-goals
- Pilot or Teams as automated Plan steps (a Plan may offer a link to open them, never start them automatically).
- Automatic resumption of any Plan or step after a daemon restart.
- Model-generated plans running unattended from an event trigger.
- Mail triggers, filesystem watcher dependencies, or an automatic engine router.

## Success measures
- A multi-step Plan (`passages` -> `agent` -> `review`) runs end-to-end with local and cloud models without deadlocking the local model turn/lane.
- Stopping the daemon at any point during a Plan leaves it safely paused on restart with no action silently re-executed and full recovery via "Again" or "Leave out".
- Duplicate events, self-made commits, quiet hours, and exhausted daily token budgets never cause runaway or repeated triggered Plans.

# Discovery: Pilot Particle Live Screen

## Problem
When Pilot is turned on today, it stays inside a form-heavy settings card (`/app/pilot`) or a plain compact box (`/app/pilot/small`) that does not give immediate, glanceable ambient feedback about whether Pilot is idle, listening to voice, transcribing, thinking, working on steps, speaking aloud, paused, or waiting for an approval.

## Users
The same local-first self-hosted adult users operating Pilot on their own computer via the web app/PWA or the Tauri desktop floating Pilot window.

## Scope
1. **Dedicated Full-Screen Live View (`/app/pilot/live`)**: Automatically opens when Pilot is switched on at this computer, with a one-click toggle back to the classic Pilot controls/settings page (`/app/pilot`) and a direct Switch off action.
2. **Upgraded Desktop Floating Window (`/app/pilot/small`)**: Uses the same particle visualizer and minimal ambient HUD scaled for the compact always-on-top Tauri Pilot window.
3. **State-Driven Particle Visualizer**: Distinct, smooth particle-field animations for `idle`, `listening` (with live microphone amplitude reactivity), `transcribing`, `thinking`, `working`, `speaking` (voice), `awaiting_approval`, `paused`, and `halted`, with full Light/Dark theme adaptation and `prefers-reduced-motion` support.
4. **Minimal Ambient HUD & Slide-In Cards**: Clean top bar (practice indicator, settings link, switch off), centered particle canvas and state label, bottom voice/keep-listening/text/stop pill, and slide-in cards for text input and required Pilot approval prompts (preserving risky-step button enforcement and window screenshot previews).

## Non-goals
- Changing Pilot's backend safety rules, allowed/blocked app policies, or voice transcription pipeline.
- Adding third-party WebGL/3D libraries, cloud telemetry, or external font/asset CDNs.
- Allowing remote devices (non-localhost) to switch Pilot on or start new tasks.

## Success measures
- Turning Pilot on opens `/app/pilot/live` immediately and renders the particle visualizer smoothly in both Light and Dark themes.
- Every Pilot and voice state produces a visually distinct, deterministic particle animation and accessible status label.
- Approval prompts (including risky-step button-only approvals) slide in cleanly without obstructing or weakening any existing Pilot safety check, and all unit, build, and Playwright browser tests pass.

# Pilot Full Control & Live Action Visibility

## Problem
Today Pilot hard-blocks terminals, code editors/IDEs, System Settings, and most keyboard shortcuts even when the owner explicitly wants Pilot to operate them on their own computer. In addition, while Pilot is executing a task, users on `/app/pilot/live` cannot see the live step stream, and the Tauri desktop overlay only flashes a highlight box when an element has accessibility bounds—leaving app opens, key presses, menus, and typing invisible on screen.

## Users
The same local-first self-hosted adult owners operating Pilot on their own computer via the web app/PWA and Tauri desktop app.

## Scope
1. **Opt-in Full Control Mode**: A localhost-only owner setting (`full_control`, off by default) that unlocks terminals, code editors/IDEs, System Settings, admin utilities, and expanded keyboard shortcuts while keeping Eomara AI itself, password managers, password fields, secret redaction, and click-to-approve on risky/destructive actions strictly enforced in Rust.
2. **Desktop Always-On-Top Live Action HUD & Highlight Overlay**: Upgrade the Tauri desktop overlay so every active Pilot step displays a click-through, non-focusable floating action banner (action type, engine-generated description, target app, step number) plus an animated target highlight box whenever element coordinates exist.
3. **Web Live Action Feed**: Add a live step feed to `/app/pilot/live` and `/app/pilot/small` showing each step as Pilot runs, alongside a clear badge whenever Full Control mode is active.
4. **3D Humanoid Bust Particle Avatar**: Upgrade `ParticleAgent` and `particleMath.ts` from a 420-point sphere to a procedural Canvas 2D 3D humanoid bust point cloud (~1,500–2,500 particles: head, jaw, neck, shoulders, softly fading upper chest) with Fresnel rim-lit depth shading and distinct state animations.

## Non-goals
- Allowing Pilot to operate Eomara AI's own windows or self-approve prompts.
- Allowing Pilot to inspect or type into password managers or password fields.
- Enabling Full Control from remote (non-localhost) devices or automatically by a model.

## Success measures
- With Full Control enabled, Pilot can inspect and act inside apps such as VS Code, Terminal, and System Settings and press expanded shortcuts while still blocking Eomara AI, password managers, and password fields and requiring click-to-approve on risky actions.
- Every Pilot step is visibly shown in the live feed on `/app/pilot/live` and in the Tauri desktop always-on-top overlay (both banner and highlight frame when bounds exist).
- All Rust, Tauri, React, and Playwright tests pass with zero regressions.

# Discovery: Sidebar, History and Carousel Studio

Date: 2026-12-30. Source: user request 2026-12-30.

## Problem
The sidebar shows the name as plain text and not the logo. Dates beside each chat take the room of its title. The tools under More are below a long list of chats. Older chats can only be reached through "Show more". The list in Settings is so narrow that "Models & keys" breaks into two lines. In Carousel Studio, writing with a model is hidden in a closed panel, and a theme cannot be removed.

## Scope
1. The Eomara AI logo in the web app, PWA, desktop app and the VS Code panel.
2. A wider, evenly aligned list in Settings.
3. A sidebar without dates, with More above the chats.
4. A History page for all chats, with search and filters.
5. A new Carousel Studio: write with a model, choose a look, edit, download.

## Non-goals
- Posting to a social network from the studio.
- Changing the prompt or the limits of the slide writer.

## Success measures
- A person gets from a topic to downloaded slides on one page, without opening a hidden panel.
- Any chat, also an archived one, is found from one page.
