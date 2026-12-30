# Product Requirements Document (PRD)

## User Journeys & Stories

- [US-1] Must: As a PWA user, I want cohesive Light and Dark themes and a 4-tab primary navigation bar (Chat, Projects, Code, Artifacts) so that the app matches the target editorial aesthetic on both phone and desktop (source: user request 2026-12-28, trace: BR-1, BR-2, CR-3, NF-1, NF-2)
  AC: Given the user opens Eomara AI on a 390x844 mobile viewport, when the app renders in Dark theme or Light theme, then a floating 4-tab bottom bar displays Chat, Projects, Code, and Artifacts with a pill highlight on the active tab and zero horizontal overflow.
  AC: Given the user switches theme between Light, Dark, and System in Settings -> Appearance, when the preference saves, then all surfaces, cards, drawer, popovers, and text immediately update with at least 4.5:1 text contrast.

- [US-2] Must: As a user on the Chat home screen, I want a clean empty state with a top menu button, top-right utility pill, centered Eomara emblem and time-of-day greeting, and a pill composer with a `+` popover menu (Camera, Photos, Files, Project, Plugins, More) so I can start chats and attach inputs effortlessly (source: user request 2026-12-28, trace: BR-1, BR-2, LR-1, IR-2, IR-3)
  AC: Given the user opens a new chat, when the screen loads, then the top bar shows the circular drawer menu button on the left and a utility pill (web search and temporary chat toggles) on the right, and the center shows the Eomara emblem and time-of-day greeting with the user's display name.
  AC: Given the user taps the `+` button in the pill composer, when the popover opens, then it displays Camera, Photos, Files, Project, Plugins, and More actions, and selecting Files opens the file picker while selecting Project or Plugins navigates to or attaches the corresponding context.

- [US-3] Must: As a user, I want a slide-over navigation drawer with collapsible Pinned items, Projects, Recents with filtering and Show more, More (Scheduled, Plugins, and secondary tools), and a sticky bottom bar (Settings gear, Search pill, New chat button) so I can jump anywhere quickly (source: user request 2026-12-28, trace: BR-2, BR-3, LR-2, RR-3)
  AC: Given the user taps the top-left menu button on mobile (or uses the persistent sidebar on desktop), when the drawer opens, then it shows the Eomara AI logo, More section (History, Scheduled, Plugins, Knowledge, Pilot, All tools), collapsible Pinned section, Projects, Recents list with filter control and Show more toggle, and sticky footer with Settings gear, Search input, and New chat button.
  AC: Given the user types a query in the drawer Search pill, when the list filters, then matching chats and projects appear immediately and tapping one opens it and closes the drawer on mobile.

- [US-4] Must: As a user on the Projects tab and Project detail view, I want to browse projects, pin/unpin a project, view its linked workspace or repo info, access Instructions, Files, and Memory cards, view Recents in that project, and start a new project chat with a floating `+` button (source: user request 2026-12-28, trace: BR-2, BR-3, LR-2, RR-1, SR-1, SR-2)
  AC: Given the user opens a project from the Projects tab or drawer, when the Project detail page renders, then it shows a back button, project title, Pin + options pill, linked folder/repo info card, three quick-action cards (Instructions, Files, Memory), Recents list of chats in that project, and a floating `+` button to start a new chat in that project.
  AC: Given the user toggles Pin on a project or chat, when the API request completes, then the pin state persists in SQLite for that `user_id` only and updates the drawer's Pinned section after page reload.

- [US-5] Must: As a developer on the Code tab, I want to see my connected local host device, recent coding sessions (agent runs and team sessions) with status, and a "Start a coding session" composer so I can launch and monitor local coding agents from one place (source: user request 2026-12-28, trace: BR-2, BR-3, IR-1, LR-3, RR-2, SR-1, SR-4)
  AC: Given the user opens the Code tab, when `/api/code/overview` responds, then the Devices section displays the local daemon hostname with an online indicator and the Recent sessions section lists recent agent runs and team sessions with status and navigation to each session.
  AC: Given the user submits a prompt in the "Start a coding session" composer, when the session starts, then it opens the agent run with all existing folder permission and approval-before-action safeguards enforced.

- [US-6] Must: As a creator on the Artifacts tab, I want to browse a visual feed of my saved documents, carousels, diagrams, and generated media with type and relative timestamp, an optional dismissible templates banner, and a "Make a doc, deck, or design" composer (source: user request 2026-12-28, trace: BR-2, BR-3, CR-2, IR-1, LR-4, LR-5, SR-1, SR-3)
  AC: Given the user opens the Artifacts tab, when `/api/artifacts` responds, then stacked preview cards display each saved artifact's title, safe preview (without raw HTML execution), kind, and relative time, plus a dismissible templates banner linking to Carousel Studio / templates.
  AC: Given the user enters a request in the "Make a doc, deck, or design" composer and submits, when the request is sent, then it initiates artifact creation using Eomara AI's existing chat/document/studio pipeline.

- [US-7] Must: As a user, I want a grouped Settings sheet with a circular `X` close button, an `(i)` info popover (app version, policies, licenses, help), a profile card, grouped rounded rows (Account, Models & keys, Usage, Appearance, Your Eomara, Capabilities, Notifications, Privacy, Wellbeing, Plugins, Code, App, Voice & dictation, Sign out) so all preferences are clean and familiar (source: user request 2026-12-28, trace: BR-1, BR-2, BR-4, CR-4, SR-5)
  AC: Given the user taps the Settings gear in the drawer footer, when the Settings sheet opens, then it renders the `X` close button, centered "Settings" title, `(i)` info button, profile summary card, and grouped rounded sections with no Billing/payment prompts and a Sign out action at the bottom.
  AC: Given the user taps the `(i)` button in Settings, when the popover opens, then it displays Eomara AI's version string and links to documentation, privacy/usage info, licenses, and help without exposing any secrets or tokens.

## Hand-off

- [US-8] Must: As a person with an answer in a chat, I want to continue with an agent, so that the agent knows the answer without my copying it (source: user, 2026-12-28, trace: BR-7, BR-8, CR-6, IR-4, LR-6, LR-7, LR-8, RR-4, RR-5, SR-6, SR-7, SR-8, SR-9, SR-10, NF-6, NF-7)
  AC: Given a complete answer, when I choose "Continue with an agent", then the form for agents opens with a card that names the answer as made by AI, and the goal is empty.
  AC: Given that form, when I write a goal and start the task in the mode auto, then the agent has the answer, and its first change of a file asks me before it happens.
  AC: Given an answer from a collection that is locked for cloud models, when I start the task with a cloud model, then it is refused with the name of the collection, and nothing was sent.
  AC: Given an answer that is longer than the limit, when the task starts, then the task shows that the text was shortened.
  AC: Given that form, when I remove the card, then the task starts without the answer.
  AC: Given the id of an answer of another account, when a task is started with it, then the reply is 404.

- [US-9] Must: As a person with a finished task or review, I want to give its result to an agent, so that it can go on or repair what was found (source: user, 2026-12-28, trace: BR-7, CR-6, LR-6, LR-9, LR-10, RR-4, RR-6, SR-6)
  AC: Given a finished review with findings, when I choose "Continue with an agent", then the form has the folder of the review, and the agent gets the findings with file and line.
  AC: Given a finished task, when I hand its result to an agent in another folder, then the lock of the first folder still counts for a cloud model.
  AC: Given a task that is still working, one of Pilot or one of a team, when a task is started from it, then it is refused with a reason.
  AC: Given a task that used a locked collection, when a cloud model goes on from it with no collection chosen, then it is refused.

- [US-10] Should: As a person who starts an agent in the web app, I want to choose a collection, so that the agent can look up my rules (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md section 1.3, trace: BR-7, LR-11, NF-7)
  AC: Given at least one collection, when I choose it in the form and start the task, then the agent can search it.
  AC: Given no collection, when the form opens, then it has no field for one.

- [US-11] Should: As a person who works in the command line or VS Code, I want to start an agent from an earlier result there too (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md section 7, trace: BR-7, LR-6)
  AC: Given the id of a finished task or review, when I start an agent with it in the command line, then the agent gets that result under the same rules.
  AC: Given an answer in the panel of VS Code, when I choose "Continue with an agent", then the next task gets that answer under the same rules.

## Plans (Phases 2-4)

- [US-12] Must: As a developer, I want to create, edit, and start a multi-step Plan with `passages`, `agent`, and `review` steps so that Eomara AI runs connected steps in order in one isolated copy (source: Q-14, Q-16, trace: BR-9, CR-7, CR-8, IR-5, LR-12, LR-13, LR-14, LR-17, NF-9, NF-10, RR-7, SR-11, SR-14)
  AC: Given a valid Plan with a `passages` step feeding an `agent` step and a `review` step, when I create it via `POST /api/missions` and start it with matching `rev`, then steps run in dependency order, `GET /api/missions/{id}?since=MARK` returns `204` when unchanged, and a second user gets `404`.
  AC: Given a Plan with a dependency cycle, more than 12 steps, an unknown kind, or Turbo mode, when I submit it, then the engine rejects it with a clear validation error before saving.
  AC: Given a Plan with only local Ollama steps, when it runs, then steps execute one local step at a time and complete without deadlocking the LLM turn or lane.

- [US-13] Must: As a developer, I want review steps in a Plan to inspect changes in the Plan's isolated copy and retry the writing step up to 2 times when findings exist so that defects are caught before I take the changes (source: Q-17, trace: BR-9, LR-15, LR-16, RR-8, RR-9, SR-12, SR-13, SR-16)
  AC: Given a `review` step after an `agent` step that edited files in the Plan's copy, when the review reports findings, then the Plan restores or feeds the findings marked as untrusted and retries the writing step at most 2 times.
  AC: Given an `agent` step that received output from a `passages` or earlier step, when it tries to edit a file or run a command, then it asks for explicit per-action approval in `Needs you` regardless of Plan acceptance.
  AC: Given a step whose upstream source folder or collection is cloud-locked, when a downstream step uses a cloud model, then that step is blocked before anything is sent to the cloud provider.

- [US-14] Must: As a developer, I want to let a model propose a Plan from my goal and review or edit it before starting so that I can build multi-step Plans quickly without giving up control (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md HLD-03 and section 7, trace: BR-9, CR-8, LR-12, LR-18, SR-13, SR-16)
  AC: Given a goal submitted for model planning, when the model returns a valid acyclic Plan, then the Plan enters `ready` labeled as AI-proposed and waits for me to edit or press Start.
  AC: Given a model that fails to produce a valid Plan after 2 attempts, when validation fails, then the Plan enters `failed` with a clear reason and lets me retry or write steps manually.

- [US-15] Must: As a developer, I want to pause, stop, and delete Plans from the Code tab in the web app and from the `eomara` CLI so I stay in full control of multi-step work (source: Q-16, trace: BR-9, NF-9, NF-10, SR-11, SR-17)
  AC: Given a running Plan in the Code tab or CLI, when I press Pause or Stop, then Pause stops launching new steps while Stop immediately terminates active runs and reviews and moves the Plan to `stopped`.
  AC: Given a finished or stopped Plan, when I delete it, then its database rows and isolated git copy are removed; deleting an open Plan is refused.
  AC: Given the Code tab on 390x844 mobile and 1280x800 desktop viewports in Light and Dark themes, when I open Plans, then every label uses "Plan" (never "orchestrator" or "worktree") and all controls work by keyboard.

- [US-16] Must: As a developer, I want running Plans to pause safely on a daemon restart and show any interrupted actions so that no action runs twice without my knowledge (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md LLD-04, trace: BR-10, LR-19, LR-20, NF-8, RR-10, SR-15)
  AC: Given a Plan that was `running` with a step working or waiting for approval when the daemon restarts, when `App::build` runs on the same database, then the Plan becomes `paused` with reason `restart`, completed child runs are adopted as `done`, interrupted steps become `stuck` with reason `restart`, and no step resumes automatically.
  AC: Given an agent step that was interrupted mid-tool-call, when I inspect the stuck step after restart, then the pre-execution action record shows what action may have been cut off.

- [US-17] Must: As a developer, I want to retry a stuck Plan step from its kept pre-step git tree ("Again") or skip it ("Leave out") so I can finish a Plan cleanly after a crash or failure (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md LLD-04 and section 7, trace: BR-10, LR-19, LR-20, RR-10, SR-15)
  AC: Given a stuck writing step with a recorded `start_tree` and a dirty worktree after a crash, when I call `POST /api/missions/{id}/nodes/{n}/again`, then the engine resets the isolated copy to `start_tree`, marks the step `todo`, and resumes the Plan.
  AC: Given a stuck optional step, when I call `POST /api/missions/{id}/nodes/{n}/leave`, then the step is marked left out and downstream unblocked work or completion proceeds.

- [US-18] Must: As a developer, I want to save an accepted Plan as an event trigger on a schedule, new git commit, or new GitHub pull request so repeatable checks start automatically within safe bounds (source: Q-18, Q-19, trace: BR-11, BR-12, IR-6, LR-21, RR-11, SR-11, SR-13, SR-16, SR-18)
  AC: Given an enabled git-commit trigger on a folder with a saved human-accepted Plan, when a new commit arrives on the watched ref, then the engine records `last_mark` first, starts the Plan tainted by the commit metadata, and ignores the same commit on subsequent ticks or commits created by the engine itself.
  AC: Given an enabled trigger during engine-side quiet hours, inside its cooldown window, or when its daily token budget is exhausted, when a matching event occurs, then no Plan starts and `last_error` / status records why.
  AC: Given a triggered Plan whose step wants to edit a file or run a command, when it reaches that action, then it waits in `Needs you` for explicit human approval.

- [US-19] Should: As a developer, I want to list, create, toggle, and delete Plan triggers via `/api/mission-triggers`, the web UI, and the CLI so I can manage automated Plans cleanly (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md section 6.2, trace: BR-11, NF-10, SR-11)
  AC: Given a saved trigger, when I disable or delete it via `/api/mission-triggers`, then no further Plans start from that trigger and another account receives `404`.

## Pilot Particle Live Screen
- [US-20] Must: As a user, I want turning Pilot on to open a dedicated full-screen particle live view (`/app/pilot/live`) with easy navigation to classic Pilot settings and Switch off so I immediately see Pilot is active (source: Q-20, trace: BR-13, LR-23, NF-12, RR-14, SR-19)
  AC: Given Pilot is off on this computer, when I switch Pilot on from the sidebar, Settings, or `/app/pilot` (Practice or Real), then the app navigates to `/app/pilot/live` showing the full-viewport particle screen.
  AC: Given I am on `/app/pilot/live`, when I press Settings/Controls, then the app opens `/app/pilot`; when I press Switch off, then Pilot turns off and releases any active microphone or animation loop.
  AC: Given I open `/app/pilot/live` from a remote (non-localhost) device, then task creation and local window pictures remain blocked while status, non-picture approvals, and Stop remain available.

- [US-21] Must: As a user, I want the particle visualizer to visibly change shape, motion, and palette across Pilot's states (`idle`, `listening`, `transcribing`, `thinking`, `working`, `speaking`, `awaiting_approval`, `paused`, `halted`) and react to my voice so I can tell what Pilot is doing at a glance (source: Q-21, trace: BR-14, CR-9, CR-10, IR-7, LR-22, LR-24, NF-11)
  AC: Given each Pilot and voice state (`idle`, `listening`, `transcribing`, `thinking`, `working`, `speaking`, `awaiting_approval`, `paused`, `halted`), when the state changes, then the deterministic mode resolver selects the matching mode, updates the `role="status"` label, and smoothly transitions the particle field.
  AC: Given the microphone is listening, when audio level changes in the Web Audio `AnalyserNode`, then the particle amplitude responds in real time without sending audio to any third party.
  AC: Given `prefers-reduced-motion: reduce` or Eomara's reduced-motion preference is enabled, when `/app/pilot/live` renders, then continuous particle motion stops and a calm static/minimal-pulse state indicator is shown instead.

- [US-22] Must: As a user, I want a minimal ambient HUD on `/app/pilot/live` with voice controls, a slide-in text input, a prominent Stop control, and a slide-in approval card so I can interact hands-free or by keyboard without clutter or safety regressions (source: Q-22, trace: BR-14, BR-15, CR-10, LR-25, NF-12, RR-13, SR-19, SR-20)
  AC: Given `/app/pilot/live` is idle, when I view the screen, then only the top bar, centered particle canvas with state label, and bottom control pill (Mic, Keep listening, Type, Stop when active) are shown.
  AC: Given Pilot needs approval for a step, when `pending_approval` arrives, then an accessible approval card (`role="alert"`) slides in with the action summary, reason, local-only picture preview if present, risky-step notice when applicable, and Yes / No buttons.
  AC: Given I press the Type button on the bottom pill, when the text input drawer opens, then I can submit a Pilot goal or follow-up words by keyboard and close the drawer cleanly.

- [US-23] Must: As a desktop app user, I want the compact always-on-top floating Pilot window (`/app/pilot/small`) to render the same particle visualizer and minimal ambient HUD so the desktop overlay feels cohesive at small sizes (source: Q-20, trace: BR-13, LR-23, NF-12, SR-19)
  AC: Given `/app/pilot/small` is opened at 320x420 or similar compact dimensions, when Pilot is on, then the particle canvas, state label, bottom mic/type/stop controls, and slide-in approval card fit with zero horizontal overflow in both Light and Dark themes.

## Pilot Full Control & Live Action Visibility
- [US-24] Must: As an owner at my computer, I want an opt-in Full Control switch for Pilot so I can let Pilot work inside apps like VS Code, Terminal, and System Settings and use standard app shortcuts while keeping Eomara AI, password managers, password fields, and destructive-action approvals protected (source: Q-24, Q-26, trace: BR-16, BR-18, IR-8, LR-26, LR-27, LR-28, RR-15, RR-16, SR-21, SR-22)
  AC: Given Pilot is configured with defaults, when I inspect Pilot settings, then `full_control` is `false` and Terminal, VS Code, and System Settings remain blocked as before.
  AC: Given I enable Full Control at localhost, when I ask Pilot to work inside VS Code, Terminal, or System Settings, then Pilot can inspect the window and act after I physically click approve for the sensitive app and any risky step, while Eomara AI, password managers (e.g. 1Password, Keychain), and password fields remain hard-refused.
  AC: Given Full Control is enabled, when Pilot requests an expanded shortcut such as `cmd+l`, `cmd+t`, `space`, or `f5`, then Rust allows it (with click-to-approve for destructive/interrupting combos like `cmd+w`, `cmd+enter`, `ctrl+c`, `enter`, `delete`), while `cmd+q` and `ctrl+alt+delete` remain hard-refused.
  AC: Given a remote (non-localhost) browser opens Pilot settings, then Full Control cannot be enabled and a visible `Full control` badge appears on `/app/pilot`, `/app/pilot/live`, and `/app/pilot/small` whenever Full Control is active.

- [US-25] Must: As a desktop app user, I want to see a click-through live action banner and animated highlight box on screen for every step Pilot performs so I can watch its clicks, typing, shortcuts, menus, and app switches in real time (source: Q-25, trace: BR-17, CR-11, IR-8, LR-29, NF-13, RR-17, SR-23)
  AC: Given Pilot executes any step (click, type, press_key, menu, open_app, open_site, scroll, look), when the Tauri desktop app polls `/api/pilot?brief=1&marks=1`, then the engine returns a structured live `action` (kind, text, app, seq, status, and optional element bounds).
  AC: Given a live action arrives with element bounds, when the desktop app draws the overlay, then it displays both the animated highlight frame around the element and the always-on-top floating action banner without stealing focus or blocking mouse clicks.
  AC: Given a live action arrives without element bounds (such as `press_key`, `open_app`, or `menu`), when the desktop app updates the overlay, then the floating action banner still displays the step description and clears cleanly when the task finishes or stops.

- [US-26] Must: As a web or floating-window Pilot user, I want a live action feed on `/app/pilot/live` and `/app/pilot/small` so I can follow every step Pilot is taking even without the desktop overlay (source: Q-25, trace: BR-17, CR-11, LR-29, NF-14, RR-17, SR-23)
  AC: Given a Pilot task is running or finished on `/app/pilot/live` or `/app/pilot/small`, when steps arrive in `run.steps`, then a scrollable live action feed displays each step's sequence number, engine-generated description, status/decision badge, and brief result as escaped plain text.
  AC: Given a pending approval card slides in on `/app/pilot/live` or `/app/pilot/small`, then the live action feed never obscures the approval prompt or Stop button and renders with zero horizontal overflow across 320x420+, 390x844, and 1280x800+ in Light and Dark themes.

- [US-27] Must: As a Pilot user, I want the particle visualizer to render a Fresnel-rim-lit 3D humanoid bust point cloud in Canvas 2D that animates naturally across every Pilot state so the assistant feels lifelike without adding heavy WebGL dependencies (source: Q-27, trace: BR-14, CR-10, IR-7, LR-30, NF-11)
  AC: Given `/app/pilot/live` or `/app/pilot/small` renders without reduced motion, when particles are initialized, then `createParticles` produces a deterministic 3D humanoid bust (head, neck, shoulders, fading chest) with Fresnel rim intensity and zero external dependencies.
  AC: Given each Pilot state (`idle`, `listening`, `transcribing`, `thinking`, `working`, `speaking`, `awaiting_approval`, `paused`, `halted`), when `stepParticles` advances, then the humanoid bust exhibits distinct, deterministic state motion and audio reactivity while respecting `prefers-reduced-motion` and `document.hidden`.

## Sidebar, History and Carousel Studio
- [US-28] Must: As a user, I want the Eomara AI logo in every app so that I know where I am (source: user request 2026-12-30, trace: BR-19)
  AC: Given the web app, the PWA or the desktop app is open, when the sidebar or the menu shows, then its head has the logo that fits the theme, and it leads to the home page.
  AC: Given the panel of the VS Code extension is open, when it shows, then its head has the mark of Eomara AI.
- [US-29] Must: As a user, I want a calm sidebar so that titles and tools are easy to find (source: user request 2026-12-30, trace: BR-20, NF-15)
  AC: Given I have chats, when I look at the sidebar, then no chat title has a time, a day or a date beside it.
  AC: Given I have chats, when I look at the sidebar, then More stands above the projects and the chats, and it can be closed and opened.
- [US-30] Must: As a user, I want one page with the history of all chats so that I find an old one (source: user request 2026-12-30, trace: BR-20, LR-31, SR-24)
  AC: Given active and archived chats, when I open History from the sidebar, then all of them are listed, and an archived one says so.
  AC: Given the History page, when I type a word or choose a filter for state, project or time, then only matching chats stay, and a button clears the filters.
  AC: Given another person has chats on this engine, when I open History, then none of them is shown.
- [US-31] Must: As a user, I want the list in Settings to be aligned and roomy so that I can read it (source: user request 2026-12-30, trace: BR-20, NF-16)
  AC: Given a window of 1280x800, when I open Settings, then each label stands on one line, and icons and labels start at the same distance in every group.
- [US-32] Must: As a creator, I want to write slides with a model in the studio and download them so that I can post them anywhere (source: user request 2026-12-30, trace: BR-21, LR-32, LR-33, RR-18, SR-24)
  AC: Given the studio is open, when I enter a topic, choose the number of slides, tone and model and press Generate, then the slides appear in the preview and I can change each of them.
  AC: Given slides that I changed, when I generate again, then I am asked before they are replaced, and a failed or stopped run leaves them as they are.
  AC: Given slides in the preview, when I press Download, then I get a ZIP with one PNG per slide and the post text, or a PDF, one PNG, or the text.
- [US-33] Must: As a creator, I want to delete templates so that my list holds only what I use (source: user request 2026-12-30, trace: BR-21, LR-34, RR-18)
  AC: Given a saved template, when I press its delete button and agree, then it is gone after a reload too.
  AC: Given a built-in theme, when I remove it, then it leaves the list after a reload too, and Restore removed themes brings it back.
