# Progress and resume notes

Read this first when work resumes. Update it after each step.

## Decisions

- Code lives here. `EminentAiAgent-New` (Go, port 5210, holds real chats) is a read-only reference: never edit it, never test against it.
- Rust edition doc wins where the docs differ: SQLite (WAL, FTS5), one native daemon (`eomarad`), a CLI, shared React UI. No Docker, Postgres or Redis.
- The React app is copied from `EminentAiAgent-New/web`, so the Rust daemon keeps the same `/api` contract.
- Port 5310. Data in `~/.local/share/eomara`. Tests always use a temporary data folder.
- No API keys on this Mac: the Claude and OpenAI adapters can only be tested against local fake servers.

## Steps

- [x] 1 Toolchain (rustup through Homebrew, Node 22 through fnm)
- [x] 2 Guideline docs from web research
- [x] 3 Core: storage, auth, chats, branches, streaming, Ollama, Claude, OpenAI
- [x] 4 Files, projects, search, settings, sharing, notifications
- [x] 5 Agents: tools, approvals, checkpoints and undo, MCP, code review
- [x] 6 Web app and PWA served by the daemon
- [x] 7 Pictures and voice through the engines already on this Mac
- [x] 8 Job search, documents (PDF, Word), CLI
- [x] 9 Tests, browser check, report
- [x] Plans follow-up from PR #66: atomic edits and revision checks at Start, visible git copy setup failures, and review findings preserved for correction steps.
- [x] Plans acceptance follow-up: web proposal editing, shared token reservations, inherited review locks, and additional restart and trigger coverage.
- [x] Teams Section 15 hardening: direct completed-run review (Web + CLI + API), pinned snapshot diff endpoint, deleted-file/old-side evidence (`schema_24.sql`) and binary coverage, revision-bound review mutations, and destination folder fingerprint guard on Take.
- [x] Pilot Particle Live screen (`/app/pilot/live`), upgraded compact desktop Pilot window (`/app/pilot/small`), and pure white Light / neutral Dark themes (removed Sepia).
- [x] Review and repairs of the live screen (29 Dec 2026): questions fit into the small window, a switch-off elsewhere is noticed, and results are said aloud. New README, with films and pictures by `scripts/record-media.mjs`.
- [x] Pilot Full Control mode (`full_control`, localhost-only, core safety rails preserved), live on-screen action visibility (Tauri desktop always-on-top HUD pill + pulsing highlight frame, web live action feed on `/app/pilot/live` & `/app/pilot/small`), and procedural Fresnel-rim-lit 3D humanoid bust particle agent (30 Dec 2026).
- [x] Logo in every app, calm sidebar with More on top, History page, roomier Settings list, and the redesigned Carousel Studio with deletable templates (30 Dec 2026, US-28 to US-33, branch `feat/studio-history-sidebar`).
- [x] Plans LLD-04 real-daemon crash-kill integration tests (`crates/eomara-daemon/tests/plans_crash_recovery.rs`) verifying planning, approval-wait, and mid-write hard-kill recovery on a real `eomarad` process, plus updated status in `docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md`.

## Logo and icons

- 24 Dec 2026, logo: the orbit mark replaces the star in the web app, the PWA, the VS Code extension and the desktop app. All pictures are drawn by `packages/ui/e2e/icons.mjs`; change the shapes there and run it.
- 24 Dec 2026, sign-in and phone: one `Logo` component on every screen before the sign-in, in the sidebar and on shared chats. The https port sends plain http on to the right address and logs `lan_refused`. `start.sh` names the old engine that holds the port. The owner opened the app on a real iPhone at home on the same day: it loads. Its features were not tried there one by one.

## Not done or not testable

See `docs/STATUS.md`.


## Log
- 24 Dec 2026, first window: the Rust core compiles (all modules in crates/eomara-core/src), 43 tests pass (`cargo test`), the web app builds, `start.sh` exists. Next: UI pages (Code, Models, Plugins as MCP servers, folder cloud switch, diff in approvals), start the daemon on 5310, browser check with the real model, then docs/STATUS.md and correcting the guideline files.
- 24 Dec 2026, second part: browser suite adapted and passing, GIFs, videos, new sets and `mcp-serve` added, guideline files corrected, `docs/STATUS.md` written.
- 24 Dec 2026, releases: a version tag on `main` makes `installers.yml` publish both installers with checksums. The app is 1.0.1 now, because the release 1.0.0 was made by hand before that and has no files. Next: after the merge, push the tag 1.0.1 (`docs/STATUS.md`, “A new release”), then compare the files with the run.
- 24 Dec 2026, sign-ins to tool servers and to Buffer: a second sign-in of the same person no longer ends the first. Both keep the waiting ones in `waiting.rs`.
- 24 Dec 2026, show password: every field for a password or a key is a `SecretField` (`shell/SecretField.tsx`), and `secrets.test.ts` fails for one that is not.
- 24 Dec 2026, release 1.0.2: the version is raised, because 1.0.1 was tagged before the show password button and the parallel sign-ins were merged. Next: after the merge and a passing build of `main`, push the tag 1.0.2 (`docs/STATUS.md`, “A new release”).
- 24 Dec 2026, GitHub: built on `feat/github-timed-access` and replayed on `main` after Auto and Turbo were merged. Those modes never commit, push or open a pull request by themselves (`no_mode_commits_by_itself`).

## Second part (from 24 Dec 2026, 00:25)

The features that were missing after the first part. Use made-up data and local stand-ins only: no real chats, mail or posts. Schema changes go into a new migration, because the app on port 5310 has a database already.

- [x] Passkeys
- [x] Carousel Studio
- [x] Import of old chats
- [x] Mail inbox
- [x] Buffer posting
- [x] Search by meaning
- [x] VS Code extension
- [x] Tauri desktop app
- [x] Full test run, STATUS.md, restart the app on 5310, report

## Third part: gaps from the two architecture documents

- [x] Symbols with tree-sitter (`symbols.rs`): `repo_map`, `find_symbol`, pieces at definitions, syntax warning after an edit, heads and callers in reviews
- [x] Helper agents (`ask_agents` in `agents.rs`), read-only
- [x] Google Gemini through its OpenAI interface (`llm.rs`)
- [x] Sign-in (OAuth) for tool servers
- [x] Keys in the macOS keychain, as a choice
- [x] Terminal app (`eomara chat`), `eomara ask --file`, `eomara review --standalone`
- [x] Global shortcut of the desktop app
- [x] Docs, guide texts, full test run, restart on 5310, message with the remaining gaps

## Fourth part: the smaller parts that were left out, and a full try

- [x] Resources and prompts of tool servers (`mcp.rs`, `Plugins.tsx`)
- [x] The whole web app inside VS Code, in its built-in browser (`eomara.app`)
- [x] OpenTelemetry traces (`trace.rs`), only with `EOMARA_OTLP_URL`
- [x] Compared with the earlier app: pictures of readable text were missing (`media.rs`, `words.txt`)
- [x] Tried with real models: label in Logs fixed, answers about files no longer speak of tags (`prompt.rs` rule 5)
- [x] Docs, full test run, restart on 5310

## Fifth part: what the earlier app still had more, with Ollama models only

- [x] Mailpit (`compose.yaml`, `scripts/mail.sh`), tested with the real one
- [x] Hints (`catalog.rs`), secrets in web addresses (`guard.rs`), suggested tool servers (`connectors.json`), job score, `eomara agents`
- [x] Import from the first app (`import_first.rs`, `eomara import-first`)
- [x] `eomara doctor`, own picture server (`EOMARA_IMAGE_URL`)
- [x] Limits per address and setup token for other devices (`server.rs`, `auth.rs`)
- [x] `scripts/https.sh`, `scripts/tunnel.sh`, `scripts/engines.sh`, `docs/PHONE.md`, `lan.rs`. The user asked for all three. Not run for real: trusting the certificate, connecting the tunnel, downloading engines
- Set aside until there is an API key: OpenRouter, other compatible services, cost limits, a server without Ollama

## Sixth part: installers for Mac and Windows, and what the Claude and Codex apps offer

- [x] Engine: modes, follow-ups, separate git copies (`work.rs`), Ollama models (`models.rs`), planned tasks (`schedules.rs`), terminal and file editor (`host.rs`), all portable to Windows
- [x] Screens: `Agents`, `Work`, `Planned`, `LocalModels`, `Computer`, with `e2e/work.spec.ts`
- [x] VS Code extension 0.2.0 with the agent
- [x] Command line: `eomara ask --mode --copy --after`, `eomara pull`, `/mode` in `eomara chat`
- [x] Mac installer, tried from the disk image
- [x] Windows installer, built and tried by GitHub (`.github/workflows/installers.yml`)
- [ ] Full test run, restart on 5310, report

## Eighth part: GitHub and folders for a time

- [x] Folders with an end (`access.rs`, `schema_5.sql`), checked in `tools::folder` before every call
- [x] Connection to GitHub with an end, repositories, pull requests (`github.rs`)
- [x] Tools for commits, pushes and pull requests (`repo.rs`), the role `github-engineer`, tests with `test-writer`
- [x] Working style (`style.rs`), licence (`license.rs`), steps in words, web pages for one task
- [x] Screens: `GitHub.tsx`, time in `Folders.tsx`, pull requests in `Code.tsx`, with `e2e/github.spec.ts` and `fake-github.mjs`
- [ ] The first real connection to GitHub. Only the owner can do it

## Seventh part: connect common apps, own tool servers, permissions for tools

- [x] List of 44 apps with search (`connectors.json`, `Connectors.tsx`), addresses and sign-in checked against the vendors' documentation
- [x] Sign-in with the ID and secret of an own app, scopes, servers that answer without a sign-in first (`mcp_auth.rs`)
- [x] Suggestions from other apps on this computer (`mcp_found.rs`)
- [x] Allow, ask or block for each tool, bound to a digest of the tool (`mcp.rs`, `schema_4.sql`)
- [x] Test, edit and remove own servers. A new address or program loses secrets and permissions
- [ ] The first real sign-in to a service. Only the owner can do it
- [ ] When `SecretField` is on `main`: use it in `Connectors.tsx` in place of the small `Secret` there

## Ninth part: delete a message, the side bar of VS Code, dropdown arrows, the bar on the iPhone, GIFs

- [x] Delete exactly one message for good, also while a reply is written (`data.rs`, `chat.rs`). Before, it took everything after the message with it, and was refused during a reply
- [x] Side bar of VS Code: the page is in `page.ts`, with dropdowns for mode, model and files, and Copy and Delete below each message
- [x] One arrow for every dropdown (end of `styles.css`, and Carousel Studio)
- [x] Bar of the iPhone app at the real edge. On the Home Screen of iOS the page can end 62 pt too early, `100vh` is the screen, and `innerHeight` shrinks with the keyboard (`--screen` in `styles.css`, `viewport.ts`). Tried in the simulator as an installed app, not on a real iPhone
- [x] `scripts/record-gifs.mjs` records the real app and the real side bar page. The GIF of the desktop app had shown an error page, and the one of the code review had shown Space
- [ ] Dictation in VS Code. The page can never record, because VS Code grants a side bar no microphone. It would need a recorder outside the page
- [x] The engine on 5310 runs the new build since 24 December 2026, 17:08
- [ ] Install the new extension in VS Code. Not done unasked

## Tenth part: optional Gemma models, memory, draw.io editor, architecture documents

Branch `feat/gemma-memory-architecture`.

- [x] `gemma4:12b`, `medgemma2:e4b` with a switch for each (`schema_6.sql`, `models.rs`, `LocalModels.tsx`). Models larger than the memory start switched off, large ones leave after two minutes, and Free memory does it at once
- [x] Memory (`memory.rs`, `Memory.tsx`): facts, parts of earlier chats, three switches. Only words of the person are kept, passwords are refused, cloud models get nothing by default
- [x] Diagram editor (`public/diagrams/edit.*`, `DiagramEditor.tsx`, `diagrams.rs`): the drawing surface of draw.io in the frame without an origin or a network. The bundled viewer has all of it, so nothing new is downloaded
- [x] Architecture documents (`design.rs`, `Document.tsx`, `lib/document.ts`). A local model writes a plan first and then one part for each call, because its context is 4096 tokens. Rust makes the headings, the component table, the schedule, and also draws the overview and the data model from checked JSON, because `qwen3.5:4b` drew boxes without connections and made up signs for relations. The rules for Mermaid go only to parts that draw: before, `{{Name}}` showed up in the text. The least number of tables, services and phases is in the JSON schema, because the model stops early when it is only asked. Relations also come from columns that end in `_id`
- [x] PDF without a new dependency (`pdf.rs`). The page draws the diagrams as JPEG, so a PDF from the terminal or VS Code has them as text. Letters outside Latin are not supported and are reported
- [x] Terminal: `eomara design`, `memory`, `models on|off|free`, and `/design`, `/save`, `/remember`, `/memory` in `eomara chat`. VS Code: `/design-doc`, `/remember`, open as Markdown, save as PDF
- [x] The snapshot of a running answer carries the last `context` and `progress` event. Before, a page that began to listen a moment late lost the note about what did not fit
- [x] Tried with a real `qwen3.5:4b`: whole documents (about five minutes each), their PDF, facts and recall between chats. One run failed in its last part, because another program loaded `gemma4:12b` at the same time and 16 GB were not enough. The finished parts were kept and the error was shown
- [ ] One more whole document with the last change, relations from `_id` columns, which has only an automated test
- [x] New GIFs for the README (`scripts/record-gifs.mjs`), with the eleventh part
- [x] A new `eomara.vsix`. It is not installed, and the app on port 5310 was not started again, because both are for the owner

## Eleventh part: effort, planned and checked tasks, settings, desktop choices

Branch `feat/effort-and-settings`, on top of the tenth part. Version 1.1.0, extension 0.3.0.

- [x] Effort (`effort.rs`, `schema_7.sql`): five levels, the nearest one for each model, checked against the documentation of Claude, OpenAI, Gemini and Ollama on 24 December 2026. Agents get other step limits, reviews use it for cloud models only
- [x] Plan, work, check (`agents.rs`, `workflow_plan`, `workflow_check`): two helpers that only read, one check and no loop
- [x] Settings in parts (`Settings.tsx`, `prefs.rs`), account menu, usage, signed-in devices, shared chats, blocked websites, quiet hours, breaks, code themes, transcript views, single keys, memory from a list
- [x] Desktop app: `desktop.json`, start at login, icon, keys, question where to save, `awake.rs`
- [x] Command line (`--effort`, `--workflow`, `effort`, `usage`, `memory import`), terminal app (`/effort`, `/workflow`), VS Code (dropdown, `+` menu, command)
- [x] The recorder shows the real command line and terminal app now, not drawn text. It found two faults: VS Code had two dropdowns that both said Auto, and the menu with five levels was cut off
- [x] Tried with the real `qwen3.5:4b`: Low and High, and the workflow twice. Once it went through all stages. Once, at Low, the model asked three times for a command that was refused, and was stopped before the check
- [x] `eomarad` refuses words that it does not know. Before, `eomarad --version` started an engine on the data of the owner. That happened once here, on 24 December 2026: the database went to schema 7, which only adds columns, and nothing else changed
- [ ] The desktop window by hand: start at login, icon, keys, question where to save
- [ ] Effort with a real cloud model. There is no key on this Mac
- [ ] A release 1.1.0. Only the owner decides that

## Twelfth part: Knowledge and Pilot

Branch `feat/knowledge-and-computer-control`. The design is in `docs/KNOWLEDGE_AND_PILOT.md`, the guide in `docs/KNOWLEDGE_AND_PILOT_GUIDE.md`.

- [x] Knowledge (`knowledge.rs`, `grounded.rs`, `schema_8.sql`): collections, search by words and meaning, one rewrite, “nothing found” without a model, comparison of each sentence with its passage
- [x] Fewer tokens: passages in place of documents, shorter command output (`compact.rs`), only the newest view of a window
- [x] Pilot (`pilot/`): rules, views, approvals, practice computer, the real one through `xa11y`, simple requests without a model
- [x] Voice: works without the picture engine, a hint with typical requests, a spoken yes is refused for risky steps
- [x] Pages, sources below answers, command line, terminal app, VS Code, MCP server for one collection, LangGraph example
- [x] Tried with real `qwen3.5:4b` and `gemma4:12b`, with real apps on a Linux desktop in a container, and with recorded speech
- [ ] Pilot with real apps on macOS. It needs the permission for accessibility, which only the owner can give
- [ ] Pilot with real apps on Windows
- [ ] Search by meaning with a real embedding model, and both features with a real cloud model
- [x] GIFs for Knowledge (`docs/assets/web-knowledge.gif`) and Pilot (`docs/assets/web-pilot.gif`) in `README.md`
- [ ] A new `eomara.vsix`
- [x] Diagrams (`docs/architecture`, `scripts/architecture.mjs`): the high-level design on one page with the explanation on the right, and 95 numbered sequence diagrams, one for each use case of every app. They are draw.io files in HTML, made from short texts in `docs/architecture/source`. Every one was drawn in a browser and searched for text that overlaps, and the import code of draw.io reads each page
- [x] Second review of the whole branch. Each of these has a test that fails without its fix, but for the two that are named: orders that appear just before a step stop it, a stopped call to the system keeps its turn, secrets in kept arguments, earlier requests that do not fit the context, no way between runs of Pilot and of agents, a guess beside “the documents do not say it”, old text of a file that cannot be read any more, a collection keeps its folders (`schema_9.sql`), numbers below an answer. Without a test: a folder that is taken away while another one is read, and Ctrl-C at a question of `eomara pilot do`, which was tried by hand

## Thirteenth part: the way to the local address, and voice control that can be found

Branch `feat/voice-guide-local-address`.

- [x] GitHub and “Editor and command line” said “This works only on the computer where Eomara AI runs” to the owner at that very computer, because the app was open at the address for the phone. The rule stays. The engine now names the local address (`local_url` in `/api/auth/me`, after signing in, and in the refusal), and only to the owner. The pages show it as a link in place of buttons that cannot work (`OnlyHere` in `parts.tsx`)
- [x] Voice control: how to use it is on the page of Pilot, in the in-app guide, in the README and in `docs/KNOWLEDGE_AND_PILOT_GUIDE.md`
- [x] `web-voice.gif` and `voice-control.mp4`, a film with sound (`scripts/record-gifs.mjs web-voice`, `scripts/frames-to-mp4.swift`). The real Whisper hears voices of the system. The first take had 15 sound tracks, of which a browser plays one, and Whisper wrote “by milk” for “buy milk”
- [x] The GIF of the phone shows a question of Pilot, and runs at another name than localhost, as a real phone does
- [ ] Pilot with real apps on macOS, still open from the twelfth part

## Fourteenth part: Pilot opens what people name

Same branch. The owner said “Open VS Code” and “Open argos.co.uk in browser on Chrome” to the practice computer, and both failed.

- [x] Apps by the names that people say (`pilot/said.rs`): “VS Code”, “Chrome”, “Word”, “settings”. Before, only the exact name counted
- [x] Websites and web searches: at once when the person said the address, and as the tool `open_site` for models, with rules for addresses that nobody said
- [x] Terminals, editors, password managers and settings can be opened by the plain words of the person. They are still never looked at or used, and a model cannot open them
- [x] The practice computer has a browser that works, and says when a real app is meant. Its “Browser” was the page of Eomara AI itself, which Pilot always refuses, so a model tried it again and again
- [x] A step that fails three times with the same answer ends with that answer, and no longer with “asked for the same step again and again”
- [x] The real Whisper wrote “OpenArgos.co.uk and browser on Chrome” for a voice of the system. That is understood too
- [x] Tried with real `gemma4:12b` on the practice computer, and with the real VS Code and Chrome on this Mac
- [ ] Working inside real apps on macOS, and `open_site` followed by steps in a real browser. Both need the permission for accessibility
- [ ] Naming a browser on Windows and Linux is only compiled

## Fifteenth part: Pilot next to Skydive, phase 1

Branch `feat/pilot-settings-everywhere`, on top of `feat/pilot-opens-apps-and-websites`. The comparison and all phases are in `docs/PILOT_PLAN.md`.

- [x] The setting `opening`: apps and websites that the person names open without a question (`free`, at first) or ask (`ask`). The other rules stay with either choice
- [x] Opening is apart from using. “Open Word” opens and looks at nothing. The question whether Pilot may use Word comes with the first thing to do in it
- [x] Web: a switch in the sidebar, Settings → Pilot, and a bar on every page with Stop Pilot (`state/pilot.ts`, `features/PilotParts.tsx`)
- [x] Command line: `eomara pilot set`, and `/pilot on|off|stop|set` in `eomara chat`. `eomara pilot on` keeps how much it asks, where it used to go back to “each step”
- [x] Desktop: Open Pilot, Stop Pilot and Turn off Pilot in the menu bar
- [ ] Pressing the menu in the real desktop app
- [x] Phase 0: working inside real apps on macOS, tried in TextEdit and Firefox. What is left stands at the end

## Sixteenth part: Pilot next to Skydive, phases 2 to 6

Branch `feat/pilot-steer-see-speed`, from `main`. The owner asked for all phases in one pull request.

- [x] Phase 2: words during a task (`pilot/live.rs`, `/api/pilot/tasks/{id}/words`), waiting while the person uses the computer, Esc twice, a small window with its own shortcut
- [x] Phase 3: instructions, notes, pace, menus, double click, right click, drag
- [x] Phase 4: `ears.rs` keeps `whisper-server` loaded, the page listens while Pilot works, clear requests start at once, `eomara pilot listen`
- [x] Phase 5: a frame of the desktop app around what is used next, “show me where”
- [x] Phase 6: pictures of windows that say nothing about themselves, off at first, each step with a press
- [x] Found with the real `gemma4:12b`: it pressed “New note” until it was stopped. A step that changed nothing is now refused once, and the practice app says that the note is open. With pictures it pressed on after it was done, until the request and the steps stood beside each new picture
- [x] Of phase 0: a real Esc key and a real mouse during a task, in Safari
- [ ] `eomara pilot listen` with a real microphone
- [ ] Waiting for the person and Esc on Windows and Linux

## Updates of the desktop app, and phase 0 prepared (25 Dec 2026)

Branch `feat/desktop-updates`, from `main`. The owner asked for the newest installer, updates that arrive by themselves with a button, and the rest of the plan for Pilot.

- [x] The files of the README were those of 1.0.2 from 24 Dec, before pull requests 12 to 22. `main` is 1.1.0 and has no release yet
- [x] The builds of `main` for the Mac did not fail in the code: GitHub had no free Mac for them (“not acquired by Runner”). Start such a run again
- [x] Engine: `updates.rs` looks, downloads and compares the checksum. Desktop app: `update.rs` checks and replaces. Web: a line on every page and Settings, Updates. Command line: `eomara update`
- [x] Tried with the real app in the Applications folder and a made-up release: it replaced itself and opened again. Found there: `open` without `-n` only shows another copy that runs, so the new one did not start
- [x] Pilot: a button to the permission of macOS, and what to do after an update
- [ ] After the merge and a passing build of `main`: push the tag 1.1.0 (`docs/STATUS.md`, “A new release”). Only then do the links in the README give the new version
- [x] Phase 0, first find: on macOS 26 and later Pilot needs a second permission, to record the screen, and blamed accessibility for it (`pilot/desk.rs`, `denied`)
- [x] Phase 0, the trial in TextEdit and Firefox, and the repairs: tabs are clicked, refused steps are named by the engine, a key asks once, no invented address for “this website” (`what_the_trial_in_real_apps_found_stays_repaired`)
- [x] Second round in Safari: “Go to the tab …” works. Repaired: the cursor goes into a field before writing, a page is waited for, and the frame of Pilot does not stop its own click
- [x] “Stop listening” right after other words left the microphone on, and stopped the task instead (`joined` in `lib/pilot.ts`)
- [x] Third round: “Search this website for …” on Wikipedia works by one request. A picture could show another app that lay on the window; repaired in `desk::shot`
- [x] With the build after that: a picture of a real window with another one laid over it, twice out of two. Phase 0 is done

## Seventeenth part: an app for iPhone, iPad and Android

The design, all diagrams and the phases are in `docs/MOBILE_APP_ARCHITECTURE.md`. Of the app only the document exists.

- [x] Design: a native shell around the web app from the Mac, paired by QR code, installed by hand
- [x] Tried on the simulator with iOS 27.3: the web view trusts the authority of the Mac without a profile, with live replies. A wrong authority is refused. Native requests to the `.local` name need the Local Network permission
- [x] Phase 0.1, also without the app: a phone paired with a profile without a password no longer passes `User::recent`. Programs as tool servers are added, changed and switched on only at this computer, a pairing code no longer counts as the password, and a new email address asks for it. The pages say what works only at the computer. Section 7.1
- [x] Found on the way: the browser test “a picture goes on while another chat is open” failed, also without this change. It now opens the tab “Image & Motion Lab” first
- [ ] Phase 0: the same proofs on Android and on a real iPhone. This Mac has no Android tools and no signing identity yet
- [ ] Open for the owner: Apple Developer Program, a private network away from home, a version for a second Mac

## Eighteenth part: review of the optional sign-in, and passkeys for everyone

Branch `feat/optional-auth-profiles`, pull request 25. The owner asked for a full review with all findings fixed, sign-up without the setup token, and passkeys with Touch ID, Face ID and Windows Hello. What was built differently from the design is under “As built” in `docs/OPTIONAL_AUTH_ARCHITECTURE.md`.

- [x] Sign-up from any device without a token, never as the administrator, and with a limit for each address
- [x] Passkeys for a new account, for the lock and to confirm a change, also without any password. RS256 for Windows Hello
- [x] Found and fixed: an open browser could replace the password through `/api/auth/lock`, deleting the last administrator made the oldest account one, commands in the sandbox could call an engine without a lock, a proxy or another website could reach the open profile, one limit for all pairing codes let a stranger stop everybody, and a second window wrote into the wrong profile
- [x] Web tests in `e2e/profiles.spec.ts`, with a new installation for each browser
- [ ] A real Touch ID, Face ID and Windows Hello. Only a virtual device was used
- [ ] Merging two profiles, provider keys for each person, and a QR code for pairing

## Nineteenth part: files that looked empty, and slides in the style of a file

Every model called a PDF of 11 scanned pages empty. Only the text layer was read, and this file has none, so the models got 11 page numbers without text.

- [x] Pages that are pictures are drawn (`pages.rs`, with `hayro`, in Rust) and read by a model that sees (`reader.rs`). Each page is kept in `files.text`, and `files.unread` names the rest (`schema_12.sql`)
- [x] PowerPoint, Excel, OpenDocument, EPUB, RTF, HTML, CSS and SVG (`docs.rs`)
- [x] The style of a file as tables and CSS (`look.rs`). `serde_json` sorts the fields of a schema, and a small model then wrote the text before the title and mixed them up. The letters in front of the names keep the order
- [x] A request for the whole text is answered with the text itself, because it does not fit into 4096 tokens. Other requests for the whole file run part by part
- [x] Template from file in the Carousel Studio (`TemplateBox.tsx`, `engine/reference.ts`), also from a file in a chat
- [x] Found in the browser: a code fence that the model never closed made code of all pages after it (`without_fence`)
- [x] AI Restructure takes a long text in parts, each with its share of the slides. Before, a text of more than 4096 tokens was cut without a word (`write` in `carousel.rs`)
- [ ] Scanned files in a folder of a collection. They are named in the list of what was left out
- [ ] A cloud model that sees was not tried

## Twentieth part: a team of agents, only the design (25 Dec 2026)

- [x] `docs/MULTI_AGENT_ARCHITECTURE.md`: several agents on one goal, on a board, in the web app, the desktop app, the command line and VS Code. Only the document exists, no code
- [x] Tried for the design: joining copies with git in a throwaway repository, the SQL on schema 1 to 12, and all diagrams with Mermaid
- [x] Measured with `qwen3.5:4b`: two local tasks that take turns need about 40 s, one after the other about 12 s, because the model reads the prompt again at each change. So a local team works on one task at a time
- [x] `git apply --3way --check` says yes to a patch that conflicts. Apply it, look for unmerged files, and roll back
- [x] Added on request: locks for ports, test browser and Docker, local tasks grouped by model, `eomara team approve` with `y` and `n`, left-over copies in `eomara doctor`, times for teams in `trace.rs`. Changing between two local models takes 3 to 6 s, so grouping is only a small rule
- [x] Compared with the second draft, idea by idea (section 4.1), and with the video and the Reddit post as texts from the owner. New: ready-made teams, points for done, rounds and Later, notes to and between agents, live view, one list of what needs you, specialists at the end with a report, a branch with one commit for each task, tests before the first task, strict paths
- [x] `git gc` deletes saved trees without a name, so each state gets one under `refs/eomara/`. `git push --all` leaves them out, `git push --mirror` sends them
- [x] The owner allowed short notes between agents of a team (question 6). ASI07 in `SECURITY.md` changes in step 2.6, together with the code
- [x] The owner decided question 2: a team begins with Auto on a Mac, with Accept edits on Windows and Linux, and with Read only for reviews
- [x] Mismatches after the review was added: a card waits 24 hours for an answer, the team is called Review only (`--team review`, `eomara team review`), and 7.1 has the tables for rounds, attempts, journal, request keys (`schema_14.sql`) and reviews (`schema_15.sql`)
- [x] The owner decided the other four questions: good results are joined without a click for each, single local tasks run one after the other, 3 cloud tasks at once at first, written tasks before plans by a model
- [x] A second video (Simplilearn) added: corrections stay small, each task says what happens when something goes wrong, the goal as a whole is checked at the end, usual tasks are added with a click
- [x] Found while checking the plan against the code: `launch` in `agents.rs` counts runs at its beginning and registers them much later, so two starts at once can pass the limit of 4. Read in the code, not tried. Step 0.7 repairs it
- [x] Tried: a program goes on after its engine is killed hard, and a committed `.env` is in every copy of git. LLD-15 and LLD-2 say what follows from it
- [x] Phase 0 (0.3 to 0.7). Tokens of runs are counted (`schema_13.sql`) and shown under Usage. Deleting an account takes its copies along, and removing a folder only those without work. `eomara doctor` names left-over copies. A local task keeps its turn until it ends or waits for the person (`Llm::take_turn`), and others say that they wait. A place for a run is taken when it is counted: before, 8 starts at once gave 8 runs, and now 4
- [x] Phase 1: the board in the engine (`crates/eomara-core/src/teams`) and `eomara team` on the command line. `rules.rs` decides what comes next and was tried on 500 made-up boards, `join.rs` puts copies together with git, `drive.rs` moves a team on, `mod.rs` has the routes. A real board with `qwen3.5:4b` took 68 s. Its second task rewrote a test file so that `python3 -m unittest` finds no test any more, which shows why phase 2 checks results
- [x] Simpler than the plan, on purpose: no tables for attempts, operations and request keys. A run names its task, a step that was cut off is seen from the state of its task, and one team for each repository is a unique index. No switch `EOMARA_TEAMS`, because all phases come out in one release. The board is asked for with `?since=MARK`, a digest of the whole board
- [x] Phase 2: a model plans (`planner.rs`), tests and a second agent check each change (`check.rs`), two small corrections, notes (`tell_team`), locks for things that exist once (`shared.rs`), what is missing in a folder and its button (`ready.rs`), and reviews with 12 passes (`report.rs`, `data/passes.json`, `schema_15.sql`). On the command line: `team ready`, `plan`, `tell`, `review`, `report`
- [x] Planned with `qwen3.5:9b` in 46 s: two sensible tasks and four points for the goal. Found while it worked: an agent that wrote a file and then read it again was stopped as a loop. Asking again after a change is no loop now
- [x] Phase 3: web app, PWA and desktop. `packages/ui/src/features/team`: start page, plan, board, one task at the side, result and report. `state/team.ts` asks for the board and for what needs the person, `teams/live.rs` says what a model writes this second. A badge on Agents, a notification that opens the team, Y and N as single keys, and an entry in the menu of the desktop app. `e2e/team.spec.ts` goes from a goal to a result in the folder, on a phone and a desktop
- [x] Phase 4: VS Code and the terminal app. `apps/vscode/src/team.ts`: list, number, status bar, questions, each file before and after, and taking the result. `crates/eomara-daemon/src/board.rs`: `/team GOAL` and `/team` in `eomara chat`, with the board and one task beside each other from 100 columns on. Both were driven for real: a VS Code with its own profile, and a terminal of 120 and of 80 columns
- [x] Phase 5: `teams/ending.rs` makes a branch with one commit for each task from the kept states, after the person saw and changed the words. A committed file with secrets, which no copy has, stays in each commit. Under the result: how long the team waited, what was corrected and what was done again. `eomara team branch`, a dialog in the web app with a way to a pull request through the GitHub engineer, three diagrams in `docs/architecture`, and `web-team.gif`
- [x] Found while everything was tried end to end, and repaired with tests: a stopped team still asked for the person, tests were planned beside the file that they test, and an agent that repeated itself after its work was done lost that work
- [ ] One agent against a team (12.5), only a small sample so far: two goals with `qwen3.5:9b` on this Mac. Goal 1: one agent 190 s and 70,000 tokens, the team 259 s and 108,000, both reached it. Before the repairs the team did not. Goal 2: one agent 190 s and 127,000 tokens, reached. But one of its own test files does not run. The team 381 s and 151,000, not reached: its plan changed `order.py` to `order_total.py`. Its last check named the missing test file, not the wrong name, and called two right things wrong. So with a small local model one agent with "Plan, work, check" is the better choice. The ten goals, and a large cloud model, are still to be measured

## Twenty-first part: one architecture document for the whole app (26 Dec 2026)

Branch `docs/architecture-rust`. The owner asked to bring the design for the Rust edition into `ARCHITECTURE.md`, with a table of contents, for the whole project.

- [x] `ARCHITECTURE.md` written anew from the code: system, processes, modules, API, models, chat, agents, teams, data, security, settings, tests and releases. Section 14 compares the first design with what was built
- [x] The plan of the Go app, which was in this file, is in the history of git (commit `3968a6b`). The first design for the Rust edition stays as a file, with a note at its top
- [x] `AGENTS.md`, `README.md`, `docs/STATUS.md` and `docs/architecture/README.md` point to the new document

## Twenty-second part: agents that work with the person (26 Dec 2026)

Branch `feat/agents-work-with-you`. The owner gave notes about agents in general (loop, parts, RAG, tools, teams, a person in the loop, guardrails) and asked to compare them with this app, and to build what is missing.

- [x] Compared. Already here: search in documents, tool servers, teams, plan-work-check, the sandbox, approvals, undo, tries again with cloud providers. Missing: six things, for a task of one agent
- [x] Engine (`steer.rs`, `notes.rs`, `schema_18.sql`): a question to the person, a reason with a no, words while it works, a plan with one reminder, notes about a project that the person keeps, a limit for tokens, and a record of what happened
- [x] Web app (`Together.tsx`, `lib/plan.ts`) and command line (`--max-tokens`, questions and reasons in the terminal), with `tests/api/steer.rs` and `e2e/together.spec.ts`
- [x] Tried with a real `qwen3.5:4b`: it followed a correction and words in the middle of a task, kept a plan to its end, suggested a note, and asked for the language when the goal told it to. Without that it put the open point into a parameter and did not ask
- [x] Questions are asked for by the client (`questions: true`), so an app that cannot show one never waits for it
- [x] Questions in VS Code (`agent.ts`, `chat.ts`, `page.ts`) and in `eomara chat` (`tui.rs`), with a reason for a no, and the record of a task that ended or was stopped. Tests: `apps/vscode/test/suite.js`, and in `tui.rs` with a small engine of their own
- [x] Driven for real with the fake model and data of their own: the side bar in a VS Code with its own profile, `eomara chat` at 100 and 60 columns, and `eomara ask`, both in a pseudo terminal. `eomara chat` also with `qwen3.5:4b`, which asked and used the answer
- [ ] Words while the agent works and suggested notes in VS Code and in `eomara chat`. Only the web app has them

## Twenty-third part: setup texts for each system, and videos up to 30 seconds (26 Dec 2026)

Branches `fix/os-aware-media-messages` and, on top of it, `docs/oss-community-and-demo-media`. Both were reviewed and repaired.

- [x] What to do when an engine is missing depends on the computer that runs the engine (`lib/setup.ts`, `eomara doctor`). `docs/STATUS.md` lists the files for Windows and Linux
- [x] Videos of 1 to 30 seconds, made of clips of 5 seconds (`media.rs`). They have the length that was asked for. Numbers of the scene, such as “80s disco”, are no length
- [x] The plan for the clips was tried with a real `qwen3.5:4b`. It planned too many clips and changed the subject, until the schema and the prompt said otherwise
- [x] Tried in Chrome on Windows with a stand-in for the video engine and a real `ffmpeg`
- [x] Sound and captions for a saved video (`/api/videos/compose`), and buttons to download pictures and videos. Tried with a real `ffmpeg`
- [ ] A longer video with the real Wan 2.1 VACE. It takes the last frame of a clip only as a reference for the look, so look at the places where clips meet, and measure the time

## Twenty-fourth part: a second review of the day (26 Dec 2026)

Branch `review/dec-26-second-pass`. The owner asked for a review of all pull requests that were merged on this day (#35 to #51, without #45, which does not exist), with repairs and tests.

- [x] Most problems were in the newest parts, templates from a chat, links and web search (#49 to #51). A template with the same name was replaced without a word, and is kept now
- [x] A chat took "Create a carousel about X" or "Edit this email template" for a template of the studio. Now such words go to the model
- [x] Links that were not read, videos that no model saw and an empty search are told to the person and to the model
- [x] Captions: the length of a video without `ffprobe`, times that were shown as words, and LRC lines with several times
- [x] Smaller ones: templates in the export, long titles of pages, links with brackets, "Try again" with web search, frames from the whole video, the video editor after signing out
- [x] Each repair in the engine and the web app that a test can reach has one. The tests of the API and of the web app were also run against the code before, where they fail
- [ ] A reference video with the real Wan 2.1 VACE was not tried
- [ ] A link in a request for a long document: the person sees that it was not read, but a local model that writes the document in parts is not told

## Thin scrollbars

- 27 Dec 2026: every scrollbar in the web app, PWA and desktop app (`styles.css`), standalone pages (`public/carousel/index.html`, `public/diagrams/edit.html`), and in the VS Code panel (`page.ts`) is 8px with a 4px pill thumb, hidden stepper buttons, active drag state, high-contrast theme support, and a transparent track, matching the Claude desktop app. `styles.test.ts` guards all surfaces. The VS Code test `the corrected change waits` fails with or without this change.

## Shared setup for Claude Code

- 28 Dec 2026: `.claude/` holds settings, rules for parts of the code, skills, review agents and hooks for everyone. `.claude/README.md` is the start. Hooks are Python, because Node comes through fnm and is not always on the path. They were tried on macOS only, not on Windows.

## Projects First Agent Skills integration

- 28 Dec 2026: consolidated all 33 canonical skills (11 Eomara workflows + 22 Projects First skills) into `.agents/skills/` with automated sync to `.claude/skills/` via `scripts/sync_skills.py`, added `policies/`, `domains/`, `requirements/`, `.cursor/rules/`, `.github/` Copilot instructions/prompts and `requirements.yml` CI workflow, hardened `guard_files.py` and `.claude/settings.json` to block AI edits to `requirements/confirmation.json`, verified all Rust/UI/Python suites and live app on throw-away data, and added a walkthrough video at `docs/assets/projects-first-skills-setup.mp4`.
- 28 Dec 2026, review of pull request 58: the checker no longer reads `UTF-8` or `ISO-27001` as a trace, reports requirement and question lines that it skipped before (`Blocking:` passed the gate), needs an `SR` line, and refuses unknown options. `guard_commands.py` stops the ways around the confirmation through a shell, and `requirements.yml` runs the hook tests. The owner decided that CI requires `--gate` only for pull requests from `feat/` branches. It stays red there until `requirements/` is filled in and confirmed.

- 28 Dec 2026, follow-up to PR 58: the requirements checker and human confirmation use the same file snapshot. Fenced examples are ignored, additions and removals invalidate confirmation, and changes during the prompt cancel it. Skill validation checks boolean field types. The contributor guide links to walkthrough captions and the policy references cite primary sources for the updated entries.

- 29 Dec 2026: every request starts from the new skill `projects-first`, which picks the procedure and refers to the upstream repository. `AGENTS.md`, the Cursor and Copilot rules, and a `UserPromptSubmit` hook (`projects_first.py`) point to it. The hook downloads nothing.
- 29 Dec 2026: added `agent-self-review` and `dev-e2e-playwright` from upstream. The second is rewritten for the browser tests in `packages/ui/e2e`, without the starter files and the GIF script.
- [ ] Upstream also has nine `design-*` skills, a design gate and requirement profiles that are not here. The owner has not decided whether to take them over.

## Editorial redesign, pull request 59

- 28 Dec 2026, review and repairs on `feat/pwa-redesign`: the browser tests still looked for the old tabs, so every one that signs in stopped there. They use the new navigation now, and `tabs.spec.ts` covers the menu, the tabs and Artifacts. Engine: a refused change of a project changes nothing, the code overview leaves out Pilot and closed folders, and Artifacts has diagrams and media and searches everything. Web: the options of chats and projects, the switch of Pilot and the notice about a cloud model are back, the shortcuts work, reviews open again, and Midnight and Sepia have their own colours.
- [x] The recordings in `docs/assets` show the present design (29 Dec 2026, films in place of GIFs).
- [ ] Not tried on a real iPhone.

## One goal across all engines: the design, and phase 1 (hand-off)

- 28 Dec 2026: `docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md` was reviewed against the code and rewritten. The owner accepted its recommendations: section 12 has the decisions.
- 28 Dec 2026, start of phase 1 on `feat/hand-off`: the owner asked for the hand-off now, without waiting for the list in section 13. The requirements are written (BR-7 and US-8 onwards).
- [x] The owner confirmed the requirements. Built: `handoff.rs`, `from` in `POST /api/agent/runs`, `runs.origin` (`schema_21.sql`), “Continue with an agent” and the choice of a collection in the web app, `--from-task` and `--from-review` of `eomara ask`.
- [x] Repaired on the way: a cloud model could go on from a task with a locked collection when the request named no collection. `Origin::check` now looks at all tasks before it.
- [ ] VS Code (the second half of US-11): its chats are not stored, so the engine cannot load an answer by its id. It needs a decision first, for example to store these chats.
- [x] The same gap in chats, which the owner asked to close: an answer from a locked collection went to a cloud model when the chat went on without the collection, from a temporary chat or VS Code, and as a part of an earlier chat. Tests in `tests/api/chat_locks.rs`. A chat whose collection was deleted needs a local model from that answer on.
- [x] Follow-up to PR 60: local answers now keep the origins of recalled excerpts and earlier messages. Agent runs keep the original folder and collection IDs and recheck their cloud locks before each model request. The web form keeps a newly selected result when an earlier submission finishes, and the hand-off controls fit on a narrow screen.
- [ ] The example of section 1.3 as a whole, and the number of questions in ten real tasks (section 10), were not tried.
- [ ] The list in section 13 goes on until 10 Jan 2027, and counts for phase 2.

## Teams audit hardening

- 28 Dec 2026: added reference link to `projects-first-agent-skills` in `README.md`, hardened Teams engine concurrency/security/recovery (`agents::cancel` team guard, per-turn folder/cloud revalidation, `refs/eomara/{team}/team` rollback on concurrent card drop, SQL `rev` checked and raised in one statement on team change/start, lock-guarded branch digest check, exact `card_n` binding in `report::task`, bounded raw malformed reviewer output in coverage), and fixed cross-client regressions across CLI (sanitized delete prompt), TUI (`?since=` polling and paused-team needs count), Web/PWA (`<NeedsYou />` on `CodeHub`, 500 ms `y`/`n` approval cooldown, calmer streaming status line), and VS Code (dirty-buffer 3-way prompt right before Take, subfolder team matching).
- 29 Dec 2026, review of PR 62: `main` was merged. Repaired: two changes of a team at the same moment could both count, the terminal board did not show live words of an open task, and VS Code did not notice a file that was changed while the preview of Take was open. Each engine fix has a test that fails without it.
- 29 Dec 2026, rest of that review: a test holds the exact task number of a finding (`card_n`) while another task is added. An answer of a reviewer in the wrong form (`coverage.raw`) is shown in the report of the web app, in `eomara team report` and on the board of the terminal app.
- [ ] VS Code shows no reports of teams, so it does not show `coverage.raw` either.

## Local macOS releases and manual Windows workflow

- 29 Dec 2026: switched `.github/workflows/installers.yml` to a manual (`workflow_dispatch`) Windows-only workflow and added `scripts/release-mac.sh` to build, verify, tag, and publish the macOS installer (`EomaraAI-macOS-arm64.dmg`) and VS Code extension (`EomaraAI-VSCode.vsix`) locally. Both merge checksums into `SHA256SUMS.txt`. Updated `docs/STATUS.md`, `ARCHITECTURE.md`, and the `release` skill.
- [ ] Not yet exercised end-to-end against a new version tag on GitHub (Windows manual trigger will be run from the GitHub UI after merge).
