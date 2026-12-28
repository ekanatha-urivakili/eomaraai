# Product Requirements Document (PRD)

## User Journeys & Stories

- [US-1] Must: As a PWA user, I want cohesive Light and Dark themes and a 4-tab primary navigation bar (Chat, Projects, Code, Artifacts) so that the app matches the target editorial aesthetic on both phone and desktop (source: user request 2026-12-28, trace: BR-1, BR-2, CR-3, NF-1, NF-2)
  AC: Given the user opens Eomara AI on a 390x844 mobile viewport, when the app renders in Dark theme or Light theme, then a floating 4-tab bottom bar displays Chat, Projects, Code, and Artifacts with a pill highlight on the active tab and zero horizontal overflow.
  AC: Given the user switches theme between Light, Dark, and System in Settings -> Appearance, when the preference saves, then all surfaces, cards, drawer, popovers, and text immediately update with at least 4.5:1 text contrast.

- [US-2] Must: As a user on the Chat home screen, I want a clean empty state with a top menu button, top-right utility pill, centered Eomara emblem and time-of-day greeting, and a pill composer with a `+` popover menu (Camera, Photos, Files, Project, Plugins, More) so I can start chats and attach inputs effortlessly (source: user request 2026-12-28, trace: BR-1, BR-2, LR-1, IR-2, IR-3)
  AC: Given the user opens a new chat, when the screen loads, then the top bar shows the circular drawer menu button on the left and a utility pill (web search and temporary chat toggles) on the right, and the center shows the Eomara emblem and time-of-day greeting with the user's display name.
  AC: Given the user taps the `+` button in the pill composer, when the popover opens, then it displays Camera, Photos, Files, Project, Plugins, and More actions, and selecting Files opens the file picker while selecting Project or Plugins navigates to or attaches the corresponding context.

- [US-3] Must: As a user, I want a slide-over navigation drawer with collapsible Pinned items, Projects, Recents with filtering and Show more, More (Scheduled, Plugins, and secondary tools), and a sticky bottom bar (Settings gear, Search pill, New chat button) so I can jump anywhere quickly (source: user request 2026-12-28, trace: BR-2, BR-3, LR-2, RR-3)
  AC: Given the user taps the top-left menu button on mobile (or uses the persistent sidebar on desktop), when the drawer opens, then it shows the Eomara wordmark, collapsible Pinned section, Projects with chevrons, Recents list with filter control and Show more toggle, More section (Scheduled, Plugins, Pilot, Knowledge, Archive), and sticky footer with Settings gear, Search input, and New chat button.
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
