# Eomara AI architecture

| | |
|---|---|
| Describes | The Rust edition in this repository, as implemented on the main branch |
| For | Anyone who changes the engine or one of the apps, or reviews them |
| Companion documents | Installation and usage in [README.md](README.md), verification and known limits in [docs/STATUS.md](docs/STATUS.md) |
| When this and the code differ | The code is right. Correct this document in the same pull request |

Eomara AI is a local-first AI chat and coding agent. One Rust program, `eomarad`, holds the data, talks to the models and runs the agents. The web app, the desktop app, VS Code and the command line are clients of it.

This document replaces two earlier ones: the plan of the Go app, which had this file name before, and the [design for the Rust edition](local_ai_coding_mcp_agent_architecture_rust_edition.md). [Section 14](#14-decisions-and-differences-from-the-design) says what was built differently from that design, and why.

## Table of contents

1. [Overview](#1-overview)
   - [1.1 Goals and what follows from them](#11-goals-and-what-follows-from-them)
   - [1.2 Words used here](#12-words-used-here)
2. [High-level design](#2-high-level-design)
   - [2.1 System](#21-system)
   - [2.2 Processes and ports](#22-processes-and-ports)
   - [2.3 High-level request sequence](#23-high-level-request-sequence)
   - [2.4 Technology](#24-technology)
3. [Code layout](#3-code-layout)
   - [3.1 Repository](#31-repository)
   - [3.2 Modules of the engine](#32-modules-of-the-engine)
4. [Life of the engine](#4-life-of-the-engine)
5. [Clients](#5-clients)
6. [HTTP API](#6-http-api)
   - [6.1 The way of a request](#61-the-way-of-a-request)
   - [6.2 Who a request belongs to](#62-who-a-request-belongs-to)
   - [6.3 Conventions](#63-conventions)
   - [6.4 Addresses](#64-addresses)
   - [6.5 Events of an answer](#65-events-of-an-answer)
7. [Models](#7-models)
   - [7.1 One interface, four providers](#71-one-interface-four-providers)
   - [7.2 The lane and the turn](#72-the-lane-and-the-turn)
   - [7.3 Prompts and the context](#73-prompts-and-the-context)
   - [7.4 Effort](#74-effort)
8. [Chat, memory and documents](#8-chat-memory-and-documents)
   - [8.1 A chat turn](#81-a-chat-turn)
   - [8.2 Memory](#82-memory)
   - [8.3 Files](#83-files)
   - [8.4 Knowledge](#84-knowledge)
   - [8.5 Diagrams and architecture documents](#85-diagrams-and-architecture-documents)
   - [8.6 Pictures, video and speech](#86-pictures-video-and-speech)
9. [Agents](#9-agents)
   - [9.1 A run](#91-a-run)
   - [9.2 Roles and tools](#92-roles-and-tools)
   - [9.3 Modes and approvals](#93-modes-and-approvals)
   - [9.4 Large tasks: plan, work, check](#94-large-tasks-plan-work-check)
   - [9.5 Teams](#95-teams)
   - [9.6 Code review](#96-code-review)
   - [9.7 Tool servers (MCP)](#97-tool-servers-mcp)
   - [9.8 Pilot](#98-pilot)
   - [9.9 Working with the person](#99-working-with-the-person)
10. [Data](#10-data)
    - [10.1 Rules for the database](#101-rules-for-the-database)
    - [10.2 Tables](#102-tables)
    - [10.3 Files on disk](#103-files-on-disk)
11. [Security](#11-security)
12. [Configuration and settings](#12-configuration-and-settings)
    - [12.1 Environment](#121-environment)
    - [12.2 Settings of a person](#122-settings-of-a-person)
13. [Operation, tests and releases](#13-operation-tests-and-releases)
    - [13.1 Watching the engine](#131-watching-the-engine)
    - [13.2 When something fails](#132-when-something-fails)
    - [13.3 Tests](#133-tests)
    - [13.4 Builds and releases](#134-builds-and-releases)
14. [Decisions and differences from the design](#14-decisions-and-differences-from-the-design)
    - [14.1 Why Rust](#141-why-rust)
    - [14.2 Design and reality](#142-design-and-reality)
    - [14.3 Not built](#143-not-built)
15. [Where to read on](#15-where-to-read-on)

### Numbered sequence diagrams

- [HLD-01 Client, engine, storage and model](#hld-01-client-engine-storage-and-model)
- [LLD-01 Start, recover and stop the engine](#lld-01-start-recover-and-stop-the-engine)
- [LLD-02 Pair a device and enroll a passkey](#lld-02-pair-a-device-and-enroll-a-passkey)
- [LLD-03 Persist, stream, reconnect and cancel a chat](#lld-03-persist-stream-reconnect-and-cancel-a-chat)
- [LLD-04 Retrieve and check a grounded chat answer](#lld-04-retrieve-and-check-a-grounded-chat-answer)
- [LLD-05 Approve and execute an agent action](#lld-05-approve-and-execute-an-agent-action)
- [LLD-06 Plan, work and check](#lld-06-plan-work-and-check)
- [LLD-07 Plan, run, check and hand off a team result](#lld-07-plan-run-check-and-hand-off-a-team-result)
- [LLD-08 Review, apply or post a finding](#lld-08-review-apply-or-post-a-finding)
- [LLD-09 Authorize and invoke an MCP tool](#lld-09-authorize-and-invoke-an-mcp-tool)
- [LLD-10 Authorize and execute a Pilot action](#lld-10-authorize-and-execute-a-pilot-action)
- [LLD-11 Check and install a desktop update](#lld-11-check-and-install-a-desktop-update)
- [LLD-12 Ask, correct and remember in an agent run](#lld-12-ask-correct-and-remember-in-an-agent-run)

## 1. Overview

### 1.1 Goals and what follows from them

| Goal | What follows |
|---|---|
| Private by default | Ollama on this computer is the default. Cloud inference requires an explicit model selection or an explicitly configured default. This includes Ollama models with cloud tags. A saved key never changes model selection |
| Shared engine state | Saved chats, agent runs, folder grants and account settings live in the engine. Clients keep UI state and device preferences |
| Works in 16 GB of memory | One local model works at a time. Chats, agents, reviews and pictures take turns in one lane |
| User-controlled actions | Folder grants, modes and tool policies determine which actions may proceed. Each approval covers one exact action |
| Nothing is cut silently | When something does not fit the context, the engine reports it and the app shows it |
| Little to install and update | One daemon and embedded SQLite. Test mail and the tunnel have optional Docker setups |
| Desktop support | Installer CI builds and tests on macOS and Windows. Command sandboxing differs by platform |

### 1.2 Words used here

| Word | Meaning |
|---|---|
| Engine | The program `eomarad`, or `eomara serve`, which is the same code |
| Lane | The permit for one answer of a local model. There is one |
| Turn | The permit of an agent task for the local model, from its start until it ends or waits for the person |
| Run | One task of one agent, with its steps |
| Role | A prompt, a kind of tools and a step limit, such as `engineer` or `code-reviewer` |
| Folder | A project folder that the person allowed, with read or write access, a lock for cloud models and perhaps an end |
| Checkpoint | A file as it was before an agent changed it. It is the base of undo |
| Copy | A git worktree of a project, in which an agent or a team works |
| Tainted | A run that has read text from outside, such as a web page or the result of a tool server. More things ask from then on |
| Collection | Documents of a person that answers can come from (Knowledge) |

## 2. High-level design

### 2.1 System

```mermaid
flowchart TB
  subgraph clients [Clients]
    WEB["Web app and PWA<br/>packages/ui"]
    DESK["Desktop app<br/>apps/desktop, Tauri"]
    VS["VS Code extension<br/>apps/vscode"]
    CLI["Command line and terminal app<br/>eomara"]
  end
  OTHER["Other AI app or editor"]
  subgraph engine ["Engine: eomarad"]
    GUARD["Request guard<br/>host, origin, limits, sign-in"]
    CHAT["Chat, memory, files, Knowledge"]
    AG["Agents, teams, reviews"]
    PILOT["Pilot"]
    MEDIA["Pictures, video, speech"]
    TOOLS["Tools and folder rules"]
    LLM["Model gateway<br/>lane, turn, effort"]
  end
  DB[("SQLite<br/>eomara.db")]
  OL["Ollama"]
  CLOUD["Claude, OpenAI, Gemini"]
  PROJ[("Project folders<br/>and git copies")]
  MCPS["Tool servers (MCP)"]
  APPS["Apps of this computer"]
  ENG["sd-server and whisper"]

  WEB & DESK & VS & CLI -->|"HTTP and SSE"| GUARD
  OTHER -->|"MCP over stdio"| CLI
  GUARD --> CHAT & AG & PILOT & MEDIA
  CHAT & AG & PILOT & MEDIA --> LLM
  AG --> TOOLS --> PROJ
  AG -->|"stdio or HTTP"| MCPS
  PILOT -->|"accessibility interface"| APPS
  MEDIA --> ENG
  LLM --> OL
  OL -.->|"selected Ollama cloud tag"| OC["Ollama cloud"]
  LLM -.->|"selected provider/model"| CLOUD
  engine --> DB
```

See the [draw.io architecture and use-case diagrams](docs/architecture/README.md) for additional views.

### 2.2 Processes and ports

```mermaid
flowchart LR
  subgraph mac [This computer]
    E["eomarad<br/>127.0.0.1:5310"]
    O["Ollama<br/>127.0.0.1:11434"]
    S["sd-server<br/>loopback, EOMARA_PORT + 2 by default"]
    W["whisper<br/>for a job, or five minutes for Pilot"]
    D["Desktop app<br/>starts the engine if none runs"]
    M["Mailpit in Docker, optional<br/>5325 and 5326"]
    T["cloudflared in Docker, optional"]
  end
  P["Phone at home"] -->|"https, port 5343, only if switched on"| E
  R["Phone away from home"] -->|"Cloudflare Tunnel, only if set up"| T --> E
  D --> E
  E --> O & S & W & M
```

- The engine listens on `127.0.0.1` only. A second listener with TLS for the home network opens when `EOMARA_LAN_URL` is set and the listener can load its certificates (`lan.rs`). If that part fails, the app on this computer still works.
- The desktop app uses an engine that runs already. Otherwise it starts its own and holds one end of a pipe (`EOMARA_OWNED`). When the pipe closes, also after a crash, that engine stops.
- `eomara review --standalone` needs no running engine. It starts one in memory, on a free port, and nothing is stored.

### 2.3 High-level request sequence

#### HLD-01 Client, engine, storage and model

```mermaid
sequenceDiagram
  autonumber
  actor U as User
  participant C as Eomara client
  participant E as Rust engine
  participant D as SQLite
  participant O as Ollama
  participant P as Cloud provider
  U->>C: Ask a question in a saved chat
  C->>E: Start generation over HTTP
  E->>E: Check request and resolve profile and model
  E->>D: Store the user message
  E-->>C: Generation ID and events URL
  C->>E: Subscribe to server-sent events
  alt Local Ollama model
    E->>O: Generate through the local model lane
    O-->>E: Stream response
  else Ollama cloud-tagged model
    E->>O: Generate through Ollama, which forwards upstream
    O-->>E: Relay response
  else Claude, OpenAI or Gemini
    E->>P: Generate with chosen provider model
    P-->>E: Stream response
  end
  E-->>C: Progress and response fragments
  E->>D: Persist the response when eligible
  E-->>C: Terminal event
```

The [low-level chat sequence](#lld-03-persist-stream-reconnect-and-cancel-a-chat) shows replay, cancellation, and persistence. The [deployment view](#22-processes-and-ports) shows how local, LAN, and tunnel clients reach the same engine.

### 2.4 Technology

| Layer | Choice | Reason |
|---|---|---|
| Engine | Rust 2024, Tokio, Axum | One program without a runtime to install. Streams and cancellation are simple |
| Database | SQLite through `rusqlite` (bundled), WAL, FTS5 | One file, no server. Search by words is built in |
| Search by meaning | An embedding model in Ollama, vectors as blobs, compared in Rust | `sqlite-vec` would need `unsafe` to load. The number of pieces is limited, so comparing all of them is fast enough |
| Code | `tree-sitter` for Rust, TypeScript, JavaScript, Python and Go, `ignore`, `similar`, and the program `git` | Symbols, search that respects `.gitignore`, and diffs. `git` itself behaves as people know it |
| Tool servers | `rmcp`, the official Rust SDK for MCP | Local programs and Streamable HTTP |
| Apps of the computer | `xa11y` | One interface to the accessibility trees of macOS, Windows and Linux |
| Secrets | `aes-gcm`, `argon2`, `ring`, and the macOS keychain as a choice | Sealed keys, hashed passwords, passkeys |
| Web app | React 19 and React DOM, built with TypeScript and Vite. The diagram frame uses a bundled draw.io renderer | Small, and few packages to watch. State is a store of a few lines (`state/store.ts`) |
| Desktop app | Tauri 2 | Uses the web view of the system, and has the installers |
| Command line | `clap`, `ratatui` | One program for scripts and for the terminal app |

## 3. Code layout

### 3.1 Repository

```text
crates/
  eomara-core/        the engine as a library: storage, models, agents, tools, HTTP API
    data/             schema_N.sql, and roles, skills, teams, review passes and connectors as data
    tests/            API tests with the real router, a temporary database and fake model servers
  eomara-daemon/      two programs: eomarad (engine) and eomara (command line, terminal app, MCP server)
packages/ui/          web app, PWA and service worker, unit tests and browser tests (e2e/)
apps/
  desktop/            Tauri window, installers, updates. A Cargo workspace of its own
  vscode/             VS Code extension
examples/langgraph/   an agent outside the engine that searches a collection over MCP
scripts/              https, tunnel, mail, engines for pictures and speech, diagrams, recordings
docs/                 status, guides and the designs of single parts
```

### 3.2 Modules of the engine

All files are in `crates/eomara-core/src`. The first lines of each file say what it is for.

| Area | Modules | Task |
|---|---|---|
| Frame | `app.rs`, `server.rs`, `http.rs`, `err.rs`, `db.rs`, `logs.rs`, `trace.rs` | Shared state, routes and checks, errors, storage, logs, traces |
| Accounts | `auth.rs`, `passkeys.rs`, `keys.rs`, `access.rs`, `waiting.rs` | Profiles, sessions, passkeys, sealed secrets, permissions that end, OAuth sign-ins under way |
| Models | `llm.rs`, `models.rs`, `effort.rs`, `prompt.rs`, `guard.rs`, `meaning.rs` | Providers, local models, effort, prompts, marks for untrusted text, search by meaning |
| Chat | `chat.rs`, `data.rs`, `memory.rs`, `catalog.rs`, `prefs.rs`, `web_context.rs` | Answers and message trees, lists, memory, skills and roles, settings, web & social link context, short video keyframes |
| Documents | `docs.rs`, `reader.rs`, `pages.rs`, `look.rs`, `pdf.rs`, `design.rs`, `diagrams.rs` | Reading files, scanned pages, the style of a file, writing PDF, architecture documents, changed diagrams |
| Knowledge | `knowledge.rs`, `grounded.rs` | Collections, search, answers with sources |
| Agents | `agents.rs`, `handoff.rs`, `steer.rs`, `notes.rs`, `tools.rs`, `compact.rs`, `symbols.rs`, `style.rs`, `license.rs`, `fetch.rs`, `schedules.rs`, `awake.rs` | Runs, questions, plan and limits of a run, results that a person gives to an agent, notes about a project, tools and the sandbox, shorter output, symbols, working style, licences, web pages, planned tasks |
| Git | `work.rs`, `repo.rs`, `github.rs`, `review.rs` | Changes and copies, commits of agents, the connection to GitHub, code review |
| Teams | `teams/` | `rules.rs` decides, `drive.rs` acts, `join.rs` puts copies together, `check.rs` checks. Also `plan.rs`, `planner.rs`, `ready.rs`, `report.rs`, `shared.rs`, `live.rs`, `ending.rs` |
| Plans | `missions/` | Multi-step Plans (`mod.rs`, `plan.rs`, `drive.rs`, `triggers.rs`) reusing `teams/rules.rs` and `handoff.rs`, with crash-safe restart recovery (`schema_22.sql`) and event triggers |
| Tool servers | `mcp.rs`, `mcp_auth.rs`, `mcp_client.rs`, `mcp_found.rs` | Client, sign-in, elicitation and sampling callbacks, suggestions from other apps |
| Pilot | `pilot/`, `ears.rs` | `rules.rs` decides, `desk.rs` looks and acts, `practice.rs` pretends, `said.rs` finds names, `live.rs` keeps the task that runs. Speech |
| Create | `media.rs`, `gifs.rs`, `carousel.rs`, `buffer.rs` | Pictures, video, dictation, carousels, posts to Buffer |
| Other | `jobs.rs`, `mail.rs`, `host.rs`, `lan.rs`, `updates.rs`, `import.rs`, `import_first.rs`, `earlier_name.rs` | Job search, mail, things that work only at this computer, home network, updates, imports, the earlier name of the app |

In `crates/eomara-daemon/src`, `serve.rs` starts and stops the engine, `main.rs` has the commands, `tui.rs` and `board.rs` are the terminal app, and `mcp_serve.rs` is the MCP server. `team.rs`, `knowledge.rs`, `pilot.rs`, `listen.rs`, `design.rs` and `doctor.rs` hold one command each.

## 4. Life of the engine

#### LLD-01 Start, recover and stop the engine

```mermaid
sequenceDiagram
  autonumber
  participant P as Daemon process
  participant F as Local data directory
  participant A as App and SQLite
  participant C as Background tasks
  P->>F: Migrate old data if needed and load keys.env before runtime
  P->>P: Bind loopback or fail if unavailable
  P->>A: Start app and open SQLite with migrations
  A->>F: Load or create local credentials
  A->>A: Recover interrupted work and clean expired state
  P->>C: Start jobs, schedules and update clocks
  P->>P: Probe Ollama and try configured LAN TLS
  Note over P: Serve loopback even if LAN TLS fails
  P->>A: On Ctrl-C, Unix SIGTERM or owner pipe EOF, begin shutdown
  A->>A: Cancel generations and runs and stop speech
  Note over P,A: Five-second forced-exit timer after cancellation and speech stop
```

Interrupted agent runs are halted. Running teams pause and return working cards to the queue. Teams that were planning are marked failed. Scheduled tasks require the engine to be running.

## 5. Clients

| Client | How it talks to the engine | What it adds |
|---|---|---|
| Web app (`packages/ui`) | `fetch` and `EventSource`, session cookie or the open profile of this computer | All features. Served by the engine at `/app/` |
| PWA | The same page, installed | A service worker keeps the files of the app, and never anything from `/api/` |
| Desktop app (`apps/desktop`) | Loads the same page. For the menu it uses the token file | Starts the engine, icon in the menu bar, shortcut, small window and frame for Pilot, start at login, updates. The page has no access to Tauri |
| VS Code (`apps/vscode`) | HTTP with the token file `cli.token` | Agent with diffs, review comments at the lines, fixes, chat, team, and the whole app in an editor tab |
| Command line (`eomara`) | HTTP with the token file | Scripts, SARIF for reviews, `doctor`, health and settings |
| Terminal app (`eomara chat`) | The same | Chat, agents, the board of a team |
| MCP server (`eomara mcp-serve`) | JSON-RPC on standard input and output, then HTTP to the engine | Offers one folder (search, reading, review) or one collection to another app. Nothing in it changes a file |

The web app is split by task: `api/` talks to the engine, `state/` holds the stores, `features/` has the pages (`ChatView`, `Projects`, `CodeHub`, `ArtifactsHub`, `Settings`, and secondary tools), `shell/` the 4-tab bottom bar (`Chat`, `Projects`, `Code`, `Artifacts`), slide-over navigation drawer, and desktop sidebar with the logo, **More** (History, Scheduled, Plugins, Knowledge, Pilot, All tools), projects and chats without dates, `markdown/` the text of answers and diagrams, `lib/` the rules without a page.

[![Phone, the same app in one column](docs/assets/phones.jpg)](docs/assets/pwa-phone.mp4)

## 6. HTTP API

### 6.1 The way of a request

```mermaid
flowchart TB
  R["Request"] --> H{"Is the name in Host known?"}
  H -->|"no"| X1["421"]
  H -->|"yes"| O{"Does it change something, and comes from another website?"}
  O -->|"yes"| X2["403"]
  O -->|"no"| L{"Remote auth or registration limit reached?"}
  L -->|"yes"| X3["429"]
  L -->|"no"| U{"Who is it?"}
  U -->|"nobody, or another profile"| X4["401"]
  U -->|"a person"| Q["Authenticated handler checks resource ownership"]
  Q -->|"row of somebody else"| X5["404"]
  Q --> A["Answer, with security headers"]
```

The checks are in `server.rs` (`guard`, `check`) and `auth.rs` (`User`). The authentication branch applies to authenticated routes. Public health, sign-in and shared-resource endpoints have their own handlers. The guard also sets the headers: a content security policy, `nosniff`, no referrer, and `no-store` for the API. Diagrams are drawn at `/app/diagrams/` with a policy of their own: a sandbox without an origin, a session or a network.

### 6.2 Who a request belongs to

| Proof | Used by | Gives |
|---|---|---|
| `Authorization: Bearer` with the content of `cli.token` | Command line, VS Code, desktop menu | The open profile of this computer, or the one named in `X-Eomara-Email` |
| Session cookie, HttpOnly and SameSite=Strict, 30 days, Secure over HTTPS | Browser, phone | The person of the session |
| Nothing | A page on this computer, when the open profile has no lock | That profile. Never through the network, a tunnel or a proxy |

`X-Eomara-User` names the profile for which a page was drawn. If another one was opened since, the answer is 401 with the code `other_profile`, so nothing is written into the wrong profile. Sensitive changes use `User::recent`. For a locked profile with a browser session this checks for recent authentication within ten minutes. An unlocked profile needs a local request. The local CLI token has machine-owner authority. `User::here` gates local-only actions. The design of profiles and locks is in [docs/OPTIONAL_AUTH_ARCHITECTURE.md](docs/OPTIONAL_AUTH_ARCHITECTURE.md).

#### LLD-02 Pair a device and enroll a passkey

A newly paired remote session for a passwordless profile can enroll one bootstrap passkey within ten minutes. Migration 17 marks existing sessions ineligible for bootstrap. The bootstrap passkey grants sign-in, with restricted reauthentication privileges. See [auth.rs](crates/eomara-core/src/auth.rs) and [passkeys.rs](crates/eomara-core/src/passkeys.rs).

```mermaid
sequenceDiagram
  autonumber
  actor H as Local owner
  participant A as Auth and WebAuthn
  participant D as SQLite
  actor F as Phone
  H->>A: POST /api/auth/pair
  A->>A: Require local owner and applicable recent authentication
  A->>D: Replace pairing code with a five-minute code hash
  A-->>H: Pairing code
  F->>A: POST /api/auth/pair/redeem
  A->>D: Atomically consume unexpired code
  A-->>F: Session cookie without recent reauthentication
  opt Eligible paired phone with a passwordless profile
    F->>A: POST /api/auth/passkeys/options
    A-->>F: WebAuthn challenge for this host
    F->>A: POST /api/auth/passkeys with the credential
    A->>A: Recheck eligibility and validate the credential
    A->>D: Consume bootstrap and store passkey in one transaction
    A-->>F: 201 Created
  end
```

### 6.3 Conventions

- Errors are JSON with a sentence for the person in `error`. Some also have a `code` for the client, such as `cloud_locked`, `read_only` or `reauth`.
- Long work answers with `202` and goes on in the engine. Closing the page does not stop it.
- A generation request can use the `Idempotency-Key` header. Reusing a stored key for the same request body returns the original generation response. A different body with the same key returns `409`.
- Changes to a chat name the revision that the client saw, so that two windows do not overwrite each other.
- A body may have 32 MiB, and an import of chats 256 MiB.

### 6.4 Addresses

This is a map, not a full list. All routes are in one place, `router` in `server.rs`.

| Area | Addresses |
|---|---|
| Health | `/livez`, `/readyz`, `/api/health` |
| Accounts | `/api/auth/*`, `/api/profiles`, `/api/account` |
| Chats | `/api/conversations`, `/api/branches/{id}/generations`, `/api/generations/{id}/events`, `/api/chat/generations` (temporary), `/api/search`, `/api/shares` |
| Projects and files | `/api/projects` (with pinning, icon, `repo_url`, and `folder_id` link), `/api/files`, `/api/uploads`. `/api/artifacts` lists the newest 50 documents, diagrams and media of replies, decks and files. `q` searches titles and texts of all of them, and `kind` takes one of `doc`, `diagram`, `media`, `deck`, `file` |
| Code overview | `/api/code/overview`: this computer, the folders that are open to agents, and recent sessions. Folders whose time is over, runs of Pilot and the single runs of a team are left out |
| Models | `/api/models`, `/api/models/local`, `/api/models/pulls`, `/api/models/free`, `/api/providers` |
| Memory and Knowledge | `/api/memories`, `/api/knowledge` |
| Agents | `/api/agents`, `/api/agent/runs` (with `from` it begins with a result), `/api/agent/runs/{id}/approvals/{step}`, `/api/agent/runs/{id}/say`, `/api/checkpoints`, `/api/schedules` |
| Folders and changes | `/api/workspace`, `/api/workspace/folders`, `/api/workspace/folders/{id}/notes`, `/api/workspace/notes/{id}`, `/api/changes`, `/api/github` |
| Teams | `/api/teams`, `/api/teams/{id}/cards`, `/api/teams/{id}/take`, `/api/teams/{id}/branch`, `/api/teams/{id}/reviews`, `/api/teams/{id}/reviews/{batch}/diff`, `/api/needs-you` |
| Reviews | `/api/reviews`, `/api/reviews/{id}/sarif`, `/api/reviews/{id}/findings/{fid}/apply` |
| Tool servers | `/api/plugins`, `/api/plugins/{id}/tools`, `/api/plugins/{id}/sign-in`, `/api/connectors/catalog` |
| Pilot | `/api/pilot`, `/api/pilot/tasks` |
| Create | `/api/images/generations`, `/api/gifs/generations`, `/api/videos/generations`, `/api/videos/compose`, `/api/voice/transcriptions`, `/api/studio/carousels`, `/api/studio/templates`, `/api/buffer`, `/api/documents/pdf` |
| Person | `/api/settings`, `/api/notifications`, `/api/usage/report`, `/api/logs`, `/api/export`, `/api/import/chats`, `/api/inbox`, `/api/jobs` |
| This computer | `/api/host`, `/api/host/desktop`, `/api/updates` |

### 6.5 Events of an answer

`GET /api/generations/{id}/events` is a stream of server-sent events. Each event has a stream cursor in its SSE ID. A client that comes back names the last one in `Last-Event-ID` and gets newer events while the generation is retained. A missing or unusable cursor starts with a `snapshot`. The in-memory stream is removed after a 600-second delay following completion and any memory-learning step. After eviction or restart, reload the saved conversation for persisted messages.

| Event | Says |
|---|---|
| `snapshot` | The answer so far |
| `progress` | What happens before or beside the text: queued, loading, reading a page, searching, the part of a document |
| `context` | What did not fit or was added: shortened files, dropped or recalled messages, memories, pages, videos and links that nobody could read, and a web search that brought nothing |
| `sources` | The passages from a collection, and after the answer the result of the check |
| `document` | The answer is a document, so the app opens it at the side |
| `thinking`, `token` | Parts of the thoughts and of the answer, about thirty times a second |
| `done`, `cancelled`, `error` | The outcome. The payload includes `saved.message_id` and the revision when a message was persisted, and an error message on failure |

## 7. Models

### 7.1 One interface, four providers

`llm.rs` is the only module that talks to language models. A plain name, such as `qwen3.5:4b`, routes to Ollama. Direct cloud providers use `anthropic/<id>`, `openai/<id>` or `gemini/<id>`. The engine tries the requested model or the configured default (`EOMARA_MODEL`). An unavailable default can fall back only to an enabled local Ollama model. An unavailable explicit selection returns an error.

| Provider | Interface | Note |
|---|---|---|
| Ollama | `/api/chat` | The default. `num_ctx` is never sent, because it reloads the model |
| Claude | Messages | Blocks of an answer go back unchanged while tools are used |
| OpenAI, Gemini | Chat Completions | Google offers this interface for Gemini. Another server with it can be named as the address of OpenAI |

- Models of Ollama that run on its servers (`-cloud`, `:cloud`) count as cloud models too.
- Folder grants are local-model only by default. Agent inference and tool use recheck the live folder grant.
- A key and its address belong together. When the address changes, the key has to be entered again, and an address must be https or on this computer.
- `models.rs` suggests models that fit the memory of the computer, and one each for coding, reviews, thinking and design. A large model leaves the memory two minutes after its last answer.

### 7.2 The lane and the turn

This computer has memory for one local model at a time. Two permits keep order:

```mermaid
flowchart LR
  subgraph local [Work with a local model]
    A1["Agent task 1"]
    A2["Agent task 2"]
    CH["Chat"]
    RV["Review"]
    PI["Picture or video"]
  end
  A1 & A2 --> TURN["Turn<br/>one agent task, from start to end"]
  TURN --> LANE["Lane<br/>one answer at a time"]
  CH & RV & PI --> LANE
  LANE --> M["Ollama or sd-server"]
  CL["Work with a cloud model"] -->|"no lane"| API["Provider"]
```

- **The lane** (`Llm::take_lane`) is held for one answer. A chat can therefore go between two steps of an agent. A picture first takes the chat model out of memory.
- **The turn** (`Llm::take_turn`) keeps two agent tasks from alternating. When they did, Ollama read both prompts again at each change, and the work took more than three times as long. A task gives its turn back while it waits for the person.
- Local agent inference takes the turn before the lane. Lightweight Ollama embeddings bypass the lane. Text-to-speech playback is on the device.

### 7.3 Prompts and the context

`prompt.rs` builds what a model reads. The preamble is always the same, without a date or a name, so that Ollama and Claude can reuse what they have read. What belongs to one question, such as the guidance of a slash command, files and memories, goes with the newest message.

The engine asks Ollama how much context the loaded model has, and keeps about a quarter for the answer. Then it fills the rest in this order:

1. The newest message.
2. Files of the chat, up to two thirds of what is left. A long file is cut into passages, and those that fit the question best go in.
3. The newest earlier messages that still fit.
4. Passages from older messages that match the question.

Matches are found by words (BM25) and, if Ollama has an embedding model, also by meaning. `prompt::fit` reports everything that was shortened or left out, and the engine sends that as the `context` event. Agents drop the oldest results of tools first, and a note says so.

The prompt boundary for untrusted inputs such as files, tool results and web text is `guard::wrap_untrusted`. Tool and authorization checks still run in Rust.

### 7.4 Effort

A person picks one of five levels: Low, Medium, High, Extra (`xhigh` in the API) and Max. `effort.rs` decides which one a model gets.

[![Choosing a model and its effort](docs/assets/web-effort.jpg)](docs/assets/web-effort.mp4)

```mermaid
flowchart LR
  APPS["Any app"] -->|"effort"| CH["effort::chosen<br/>request, then kind of work, then general setting"]
  SET[("Settings of the person")] --> CH
  CH --> NE["nearest<br/>the same level, else the next lower, else the lowest"]
  NE -->|"output_config.effort"| CL["Claude"]
  NE -->|"reasoning_effort"| OA["OpenAI, Gemini"]
  NE -->|"think: true, false or a word"| OL["Ollama"]
  NE -->|"a sentence in the request"| NO["Models without a setting"]
```

| `effort_by` of a model | Levels | What is sent |
|---|---|---|
| `model` | Those that the model has. Claude and Ollama say it in their list of models. For OpenAI and Gemini the name decides | The level itself |
| `thinking` | Low, Medium, High | Thinking on or off for Ollama. A number of tokens for older Claude models |
| `guidance` | Low, Medium, High | Low asks for a brief answer, High for a thorough one |

- Agents also get other step limits: half at Low, one and a half times at High, twice at Extra, three times at Max, with the cap defined in `effort.rs`.
- Without a choice nothing is sent, and the model does what it usually does.
- When OpenAI or Gemini refuses a level, the engine tries the next lower one, and in the end none.
- The level that was used is stored with each message, run, review and planned task.
- Reviews use the level only with cloud models. A local model answers in a fixed form there.

## 8. Chat, memory and documents

### 8.1 A chat turn

#### LLD-03 Persist, stream, reconnect and cancel a chat

```mermaid
sequenceDiagram
  autonumber
  participant C as Client
  participant S as chat.rs
  participant D as SQLite
  participant L as Model gateway
  C->>S: POST /api/branches/{id}/generations
  S->>D: Resolve branch and persist user message
  S->>S: Start background generation
  S-->>C: 202 with generation and events URL
  C->>S: GET /api/generations/{id}/events
  S-->>C: Snapshot, then progress and content events
  S->>L: Prepare context and generate, taking the lane for local inference
  L-->>S: Response fragments
  opt Connection drops
    C->>S: Subscribe again with Last-Event-ID
    S-->>C: Replay newer events or send a snapshot
  end
  opt User stops the generation
    C->>S: POST /api/generations/{id}/cancel
    S->>S: Signal cancellation
  end
  opt Nonempty answer and original chat and question still exist
    S->>D: Attempt to persist complete or partial answer
  end
  S-->>C: done, cancelled or error, with saved message details if present
```

Messages form a tree. Editing a question or asking for another answer adds a sibling, and `leaf` of the chat names the end of the path that is shown. Nothing is overwritten. A fork copies a path into a new chat.

A temporary chat sends its history from the page on each request. Its generation is kept in memory for streaming, and it creates no saved chat messages or memory recalls.

### 8.2 Memory

`memory.rs` keeps short facts about the person, at most 200, and finds parts of earlier chats that fit a question. Facts come only from what the person wrote, never from a model, a file or a page. Text that looks like a password, a key or a personal number is refused. There are three switches: facts, earlier chats, and use with cloud models, which is off at first. Agents get no memories. What they may know about a project is kept apart, as notes of its folder ([9.9](#99-working-with-the-person)).

### 8.3 Files

`docs.rs` reads PDF, Word, Excel, PowerPoint, OpenDocument, EPUB, RTF, HTML and text in a thread that may fail without harm, with limits on size and parts. A page that is only a picture is drawn (`pages.rs`) and read by a model that can see (`reader.rs`). The text is stored, so that happens once. `look.rs` measures colours, fonts and sizes, so that new pages can have the style of a file.

A request for the whole text of a file is answered by the engine itself, without a model. Other requests for a whole file that is longer than the context run part by part.

### 8.4 Knowledge

Chats generate answers from selected collections using `grounded.rs`. Agents and MCP clients can search collections through `knowledge.rs`. The grounding checks shown here apply to the chat path.

```mermaid
stateDiagram-v2
  [*] --> Search
  Search --> Grade
  Grade --> Rewrite: weak, first time
  Rewrite --> Search
  Grade --> Abstain: nothing, strict
  Grade --> Answer: found, or not strict
  Answer --> Check
  Check --> [*]
  Abstain --> [*]
```

- Documents are cut at headings and sentences into pieces of about 1,000 characters.
- If retrieval still finds no usable source for a strict collection and the request has no applicable attachments, the engine writes the refusal itself. A model can be used earlier to rewrite the search query.
- After the answer, Rust compares each sentence with the passage that it cites. What is not covered is marked. The check compares words and numbers, and does not understand meaning.
- A cloud model gets passages only when the collection and each folder in it allow that.
- The answers keep that lock (`Origin` in `handoff.rs`). A chat with such an answer before the question is refused with `cloud_locked` for a cloud model, also when the chat does not use the collection any more, and other chats do not remind a cloud model of it. A chat that is not stored sends `sources` or `run` with each answer, because the engine has no copy of it.

The full design, with threats and choices, is in [docs/KNOWLEDGE_AND_PILOT.md](docs/KNOWLEDGE_AND_PILOT.md).

#### LLD-04 Retrieve and check a grounded chat answer

```mermaid
sequenceDiagram
  autonumber
  participant C as chat.rs
  participant G as grounded.rs
  participant K as knowledge.rs
  participant M as Model gateway
  C->>K: Recheck collection and folder permissions for cloud inference
  C->>G: Prepare evidence for the question
  G->>K: Search collection and rank passages
  K-->>G: Candidate passages
  opt Weak matches or a short follow-up
    G->>M: Try one search-query rewrite
    G->>K: Search again if a rewrite is available
  end
  alt Strict collection, insufficient evidence and no applicable attachments
    G-->>C: Return refusal and source status
  else Answer using the applicable evidence and grounding instructions
    G-->>C: Return selected evidence, instructions and source status
    C->>M: Generate with bounded, fenced passages
    M-->>C: Answer with citations
    C->>G: Check sentence support against cited passages
    G-->>C: Return citation check for the sources event
  end
```

### 8.5 Diagrams and architecture documents

`/architecture` and `/diagram` let the model write Mermaid. The page sends the text to a frame at `/app/diagrams/`, which draws it with the code of draw.io and returns an SVG and a `.drawio` file. The page shows the SVG as an image, so nothing in it can run. A diagram that the person changed in the editor is stored inside the message (`diagrams.rs`).

`/design-doc` and `eomara design` write a long architecture document (`design.rs`). A small model loses the thread in one long answer. So it first makes a short plan, and then writes one part at a time. `pdf.rs` turns Markdown into PDF.

### 8.6 Pictures, video and speech

`media.rs` starts `sd-server` for one job and ends it afterwards, because its models and the chat model do not fit into memory together. The answer is a stream of JSON lines with the progress. `EOMARA_IMAGE_URL` names a picture server of the person's own. It never gets videos or GIFs. A video has 1 to 30 seconds and is made of up to six clips of 5 seconds, of which the last can be shorter. For more than one clip, or when the chat has words before the request, the chat model first plans one look and what happens in each clip. When it cannot, the words of the person are used alone, and the log says so. Each clip gets the last frame of the one before it (`init_image`). Wan 2.1 VACE takes that as a reference for the look and not as its first frame, so a cut can be seen. `ffmpeg` joins the frames into MP4, or WebM without H.264. Without VACE or `ffmpeg`, a video has at most 5 seconds.

`/api/videos/compose` adds a sound, captions or both to a saved video of the person and keeps the result as a new one. Captions are plain lines, LRC, SRT or WebVTT, and become part of the picture. LRC cues follow timestamp order and end at the next cue or the end of the video. A line can have several times, and lines at the same time stand below each other. Times are never shown as words: when no cue fits into the video, the request is refused. The length comes from `ffprobe`, and without it from `ffmpeg`, which reads the file to its end. The video keeps its length. `ffmpeg` runs once at a time for everyone, for at most two minutes.

Dictation runs with whisper on this computer. For Pilot the speech model stays loaded for five minutes after the last words (`ears.rs`). Answers are read aloud with the voices of the device.

Carousel Studio (`carousel.rs`, `features/studio`) writes 2 to 15 slides with a model from a topic or notes, or fits pasted text into slides. It stores text, saved editable templates (`studio_templates`, auto-saved and AI-refinable from Chat or Studio), and settings of slides, and the page draws them. Studio debounces edits per template and saves them in order. AI refinement checks for edits made while the model was working. A new template never replaces one with the same name: it gets a number, such as “Sunset (2)”. One person can keep 100. Chat saves templates only in regular conversations, and only when the message asks to keep the look of a picture, video or link. It changes one when the first line of the message names it, asks for a name when several could be meant, and leaves templates of other kinds, such as for an email, to the model. `CarouselStudio.tsx` holds the state, and the panels Write, Design, Brand and Drafts, the slide editor and the small previews (`Thumb.tsx`) are files of their own. Slides that a person changed are replaced only after a question, and a failed or stopped run changes nothing. Deleting a saved template is final. Built-in themes are only hidden, through the preference `hidden_themes`, and one always stays. Downloads are made in the page: a ZIP with a PNG per slide and `post.txt`, a PDF, one PNG, or the text. Drafts do not keep photos.

History (`features/History.tsx`, `lib/history.ts`, `/app/history`) lists the active and archived chats of the signed-in person from `/api/conversations`, by day, and filters them in the page by title, state, project and time. `/app/archive` opens it with the archived ones.

Only a person can post to Buffer. No model and no agent reaches it.

## 9. Agents

### 9.1 A run

```mermaid
stateDiagram-v2
  [*] --> thinking
  thinking --> waiting: another task has the local model
  waiting --> thinking
  thinking --> awaiting_approval: the action asks
  thinking --> executing: the action may go on
  awaiting_approval --> executing: yes
  awaiting_approval --> thinking: no
  awaiting_approval --> halted: no answer
  executing --> thinking: result
  thinking --> done: an answer without a tool
  thinking --> halted: steps or tokens used up, a loop, or stopped
  done --> [*]
  halted --> [*]
```

One step, from the wish of the model to the result (`steps` and `act` in `agents.rs`):

#### LLD-05 Approve and execute an agent action

```mermaid
sequenceDiagram
  autonumber
  participant M as Model
  participant A as agents.rs
  participant T as tools.rs
  participant D as SQLite
  actor U as Person
  M->>A: Propose a tool and arguments
  A->>D: Load applicable folder permissions
  A->>T: Validate and plan the action
  opt Approval required by engine policy
    A->>D: Record pending step and action digest
    A-->>U: Show the engine-generated description and any diff
    U->>A: POST approval decision for run, step and digest
    Note over A: Denial skips execution. Timeout halts the run.
  end
  A->>D: Recheck live folder and applicable tool permissions
  alt Approval satisfied and action still permitted
    A->>T: Revalidate file contents for edits and execute
    T->>D: Record an undo checkpoint for ordinary agent edits
    T-->>A: Tool result
    A->>D: Record outcome
    A-->>M: Return result fenced as untrusted
  else Action refused
    A-->>M: Report refusal when the run can continue
  end
```

Limits of a run:

| Limit | Value |
|---|---|
| Runs of one person at once, without those of teams | 4 |
| Steps | 15 to 40 by role, changed by effort |
| Tokens | What the person sets, from 5,000 to 50,000,000. None unless it is set |
| Questions of the agent | 3 |
| Time for an answer of the person | 30 minutes, for a team 24 hours. Then an approval ends the run, and a question lets it go on |
| The same call again | The third time ends the run. After a change, reading or testing again is allowed. Tools for git are not counted |
| A command | 120 seconds unless the call asks for more, 600 at most, and never longer than the folder is open |
| Helpers | Up to 3 questions at once, 8 steps each, only reading. A helper cannot ask others |

A run can go on from an earlier one. It can also work in a copy of its own (`work.rs`), and then nothing reaches the folder until the person takes the changes.

**A run can begin with a result** (`handoff.rs`). `from` in `POST /api/agent/runs` names a chat answer, a finished run or a finished review by its kind and id, and the engine loads the text. Results of Pilot, of teams and of tasks in a team are refused.

| Part | Rule |
|---|---|
| Goal | Only from the person. The text is wrapped as untrusted, and the run is tainted from the start, so every change and command asks in every mode |
| Size | At most a quarter of the context of the model, and 16,000 bytes. The step `hand_off` shows the text and how much was left out |
| Origin | The folders and collections that the text came from. Chat answers keep inherited locks from their branch and recalled chats in `messages.sources.origin`, apart from their own citations. `runs.origin` records the IDs of the run's folder and collection, inherits earlier results, and gains the folder IDs of retrieved passages. Deleting a source keeps its recorded ID unavailable, even when a new folder uses the same path |
| Cloud models | The engine checks the current locks at launch and just before every agent or workflow-helper model request. An origin that disallows cloud use, has expired or was deleted stops the request with `cloud_locked`. The same check holds when a run goes on from an earlier one |

**Multi-step Plans** (`missions/`, tables in `schema_22.sql`, UI at `/app/plans`, CLI `eomara plan`) chain up to 12 `passages`, `agent`, and `review` steps using `teams/rules.rs` without ever holding the LLM turn or lane permit. Plans share one isolated git copy (`teams/join.rs`), keep pre-step git trees (`start_tree`) and pre-execution tool action logs (`run_steps` with `result IS NULL`) for crash-safe restart recovery (`missions::after_a_restart`, **Again** / **Leave out**), support up to 2 automatic review correction retries, and support saved human-accepted Plan triggers (`mission_triggers`: schedule, git commit ref polling ignoring Eomara-made commits, and GitHub PR polling) bounded by engine-side quiet hours (`prefs::is_quiet`), cooldowns, and daily token caps.

Plan edits save the metadata, revision, and replacement steps in one transaction. Start checks the reviewed revision when it changes the Plan state. If preparing a step's git copy fails, the step records the reason and the Plan pauses when it has no further work it can start.

The web editor uses the revision it opened and lets a person revise an AI proposal or replace a failed draft before Start. Paused Plans keep their step identities and execution history. The scheduler reserves part of the remaining token budget for each active model step and counts recorded agent and review usage against it. Model requests cap output using an estimate of input tokens. When a provider reports usage, the engine records those counts. Delegating work to another agent within a Plan uses a separate step with its own reservation. Cloud review requests check current locks for the shared copy and its inherited sources before the review and before each model request.

### 9.2 Roles and tools

The 13 roles are data in `data/roles.json`. The kind of a role decides its tools:

| Kind | Tools | Roles |
|---|---|---|
| `read` | `list_files`, `read_file`, `search_text`, `search_codebase`, `repo_map`, `find_symbol`, `git_status`, `git_diff` | `code-reviewer`, `security-auditor`, `debugger`, `architect`, `explorer`, `sql-reviewer`, `devops-reviewer` |
| `write` | The same, and `edit_file`, `write_file`, `run_command`, `working_style` | `engineer`, `test-writer`, `refactorer`, `doc-writer` |
| `repo` | The same as `write`, and commits, pushes and pull requests | `github-engineer` |
| `web` | The tools of `read`, and `web_fetch`. Without a folder only `web_fetch` | `researcher` |

A task can also get `ask_agents` when it has a folder, `web_fetch` when the person allows it, `search_knowledge` for a chosen collection, and the tools of tool servers. A task without a team also gets `update_plan` (not in Plan first), `remember` when it has a folder, and `ask_person` when the client can show a question. These three touch no file and no other computer, so they need no approval.

Paths are resolved in Rust before use, so `..` and links cannot leave the folder. Files with secrets, such as `.env` and keys, are refused. Commands have no shell: a program and its arguments. On macOS they run in `sandbox-exec`, which lets them write only in the project and temporary folders, hides keys and the data of the app, and blocks the network unless the call asks for it. The sandbox denies access to the engine port even when network access was requested. Windows and Linux have no such fence, so each command asks there.

### 9.3 Modes and approvals

| Action | Ask first | Accept edits | Plan first | Auto | Turbo |
|---|---|---|---|---|---|
| Read in the folder | goes on | goes on | goes on | goes on | goes on |
| Change a file | asks | goes on | not possible | goes on | goes on |
| Change a file that starts programs, such as a git hook or a CI file | asks | asks | not possible | asks | goes on |
| Change a file that names packages | asks | asks | not possible | asks | goes on, with a notice |
| Command in the sandbox, without network | asks | asks | not possible | goes on | goes on |
| Command with network, without a sandbox, or `git` and `gh` | asks | asks | not possible | asks | asks |
| Web page | asks | asks | asks | asks | asks |
| Commit, push, pull request | asks | asks | not possible | asks | asks |
| Tool of a tool server | by its rule | by its rule | by its rule | by its rule | by its rule |

When a run is tainted, the modes no longer skip a question: changes and commands ask in each mode, and so do tools of tool servers that were allowed.

An approval belongs to one step and to a digest of its arguments. The words that the person reads come from the engine, not from the model. For a commit, the plan is made again after the yes and must be the same.

### 9.4 Large tasks: plan, work, check

[![A task that is planned, done and checked](docs/assets/web-workflow.jpg)](docs/assets/web-workflow.mp4)

#### LLD-06 Plan, work and check

```mermaid
sequenceDiagram
  autonumber
  actor P as Person
  participant W as Working agent
  participant A as architect, only reads
  participant C as code-reviewer, only reads
  P->>W: Task with workflow: true
  Note over W: stage planning
  W->>A: The task
  A-->>W: Plan, marked as untrusted
  Note over W: stage working
  W->>W: Read, change, run, with the approvals of the mode
  Note over W: stage checking, when files changed
  W->>C: The task, the changed files and the answer
  C-->>W: PASS, or a list of problems, marked as untrusted
  opt Problems
    W->>W: Correct them
  end
  W-->>P: Answer, with the plan and the check among the steps
```

The workflow runs one check and can do a correction pass. A helper failure is recorded in its step. A task that stops before the checking stage skips that stage.

### 9.5 Teams

A team works on one goal with several tasks. The person sees a board, and gets one result.

#### LLD-07 Plan, run, check and hand off a team result

```mermaid
sequenceDiagram
  autonumber
  actor U as Person
  participant A as Team API
  participant D as drive.rs
  participant R as rules.rs
  participant W as Agent in task worktree
  participant C as check.rs
  participant J as Git worktrees and result snapshot
  U->>A: POST /api/teams with goal, folder and options
  A-->>U: Proposed board, or planning status
  U->>A: Review plan and POST /api/teams/{id}/start
  A->>D: Start or resume scheduler
  D->>J: Set up or reuse team worktree and base
  loop While cards can progress and budgets permit
    D->>R: Choose moves from board state and available capacity
    R-->>D: Moves to start, check or finish cards
    D->>W: Start runnable task as a normal agent run
    W-->>D: Run outcome and worktree changes
    D->>C: Run configured tests and optional second-agent review
    alt Correction requested within retry budget
      C-->>D: Record feedback and queue another attempt
    else Human decision required
      C-->>D: Record card for review
      A-->>U: Surface it on the board or in Needs you
    else Ready to integrate
      D->>J: Join task changes, rolling back an unsuccessful join
    end
  end
  U->>A: Preview accumulated changes or branch plan
  alt Take changes
    U->>A: POST take with the reviewed result digest
    A->>J: Verify digest and folder access, then apply changes
  else Create a branch
    U->>A: POST branch with the reviewed branch plan
    A->>J: Create a local branch with commits for integrated tasks
  end
```

- Rules in Rust choose the next task, not a model. `rules.rs` has no database and no clock, so its tests try hundreds of made-up boards.
- Local tasks run one after the other. With a cloud model three run at once at first, and six at most.
- Copies are git worktrees. Each state is a git tree with a name under `refs/eomara/`, so that `git gc` keeps it. It is on no branch.
- When two changes do not fit together, the join is rolled back as a whole.
- Limits for tokens and time pause the team. There are at most 12 open tasks, and one team at work for each repository.
- Agents may leave each other three short notes for each task. A note is untrusted data.
- A review of a team or folder has 12 passes (`data/passes.json`). A finding without the exact words of a line is dropped and counted.

Use `GET /api/teams/ready` for diagnostics before starting. The engine checks repository, model and folder readiness. The board records approvals, blocked checks, retries and conflicts. See the [team design](docs/MULTI_AGENT_ARCHITECTURE.md) and the implementation in [teams/](crates/eomara-core/src/teams).

### 9.6 Code review

#### LLD-08 Review, apply or post a finding

```mermaid
sequenceDiagram
  autonumber
  actor U as Person
  participant R as review.rs
  participant G as Git or authorized PR diff
  participant M as Model gateway
  participant D as SQLite
  U->>R: POST /api/reviews with folder and revision scope
  R->>G: Read the selected diff
  R-->>U: Return review ID
  R->>M: Review fenced diff hunks with relevant code context
  M-->>R: Structured candidate findings
  R->>R: Retry malformed output once and validate finding locations
  R->>D: Persist findings, skips and summary
  U->>R: Read findings or export SARIF
  opt Apply a supported suggestion
    U->>R: POST apply for the finding
    R->>R: Check write access and exact source match
    R->>D: Record undo checkpoint and applied state around file edit
  end
  opt Post a completed PR review
    U->>R: POST /api/reviews/{id}/post
    R->>G: Post open findings as comments for the reviewed head
  end
```

A suggested change must match the file before it can be applied. When the model breaks the form, it is asked once more. After that, the summary says that this part was not reviewed. Findings go to GitHub only as plain comments, and only when a person sends them.

### 9.7 Tool servers (MCP)

**As a client** (`mcp.rs`, `mcp_client.rs`), agents use tools, resources and prompts of other programs, over standard input and output or Streamable HTTP. A server is off until the person switches it on. Each tool can be allowed, asked or blocked, and the rule is read again for each call. A permission holds for a tool as the person saw it: when its description or arguments change, it asks again. An agent gets at most 40 tools of one server. Sign-in uses OAuth 2.1 with PKCE (`mcp_auth.rs`). The list of known apps is `data/connectors.json`. During an agent run, a server can also ask the person a structured form question (`elicitation/create`, form mode only, validated against its schema and checked for secrets, at most 5 per run when the client can show questions) and ask to use the run's model (`sampling/createMessage`, always waiting for approval, fenced as untrusted data, using the run's own model and local lane, with no tools and counting against the run's token budget, at most 5 per run).

**As a server** (`eomara mcp-serve`), the engine offers search, reading and review of one folder, or the search in one collection. [examples/langgraph](examples/langgraph/README.md) uses that.

#### LLD-09 Authorize and invoke an MCP tool

```mermaid
sequenceDiagram
  autonumber
  participant A as Agent runtime
  participant D as MCP permission store
  actor U as Person
  participant S as Enabled MCP server
  A->>S: Discover tools from the configured server
  A->>D: Evaluate live policy and tool definition digest
  alt Blocked or server disabled
    D-->>A: Refuse the call
  else Potentially permitted
    opt Approval required by policy or taint
      A-->>U: Show proposed call and arguments
      U->>A: Decide the pending step
    end
    opt Approval satisfied
      A->>D: Recheck rule before calling
      alt Still permitted
        A->>S: Invoke over stdio or Streamable HTTP
        S-->>A: Untrusted tool result
        A->>A: Fence result for the model and mark the run tainted
      else Now blocked
        D-->>A: Refuse the call
      end
    end
  end
```

### 9.8 Pilot

Pilot operates the apps of this computer from typed or spoken words. The model wishes for one action at a time. `pilot/mod.rs` finds out what the action really is, `rules.rs` says no, ask or go on, and the engine looks again right before it acts.

Three pages show the same Pilot: the page with all settings (`/app/pilot`), the live screen (`/app/pilot/live`) and the small window of the desktop app (`/app/pilot/small`, 400×520, at least 320×420). They share `usePilotSession.ts`, which has the task, the microphone and the voice. `lib/pilotMode.ts` turns their state into one mode with a word and a colour, and `ParticleAgent.tsx` draws it with a canvas, or as a still picture when motion is reduced. The live and the small page have no frame of the app around them, but `PilotBar` runs there too, because it alone asks the engine whether Pilot was switched off elsewhere. Live and the small page release the microphone and pause the canvas when hidden. Listening resumes only when the user starts it again. Switching Pilot off replaces the canvas with a still picture.

#### LLD-10 Authorize and execute a Pilot action

```mermaid
sequenceDiagram
  autonumber
  actor U as Local owner
  participant P as Pilot
  participant V as Accessibility or practice driver
  participant M as Model
  participant R as pilot/rules.rs
  U->>P: Start a task with typed or transcribed words
  P->>V: Observe current app and visible elements
  P->>M: Provide goal and the permitted view
  M-->>P: Propose an action
  P->>R: Evaluate the resolved action and actual target
  alt Blocked
    R-->>P: Refuse the action
  else Allowed or requires confirmation
    opt Confirmation required
      P-->>U: Show actual action and target
      U->>P: Decide, with a button for higher-risk actions
    end
    opt Permission granted
      P->>V: Check that the target still matches
      alt Target still valid
        P->>V: Perform the action
      else Target changed
        V-->>P: Report change and re-observe
      end
    end
  end
```

- It is off until the owner switches it on at this computer, and takes requests only there. Any signed-in device of the owner can stop it.
- Password managers and Eomara AI itself are never looked at or used. Terminals, code editors and system settings are closed too, unless the owner switches on **Full Control** at this computer. Then each step that changes something there needs a press (`rules::with_care`).
- Sending, deleting, buying and similar steps always need a press. A spoken yes does not count there.
- A practice computer (`practice.rs`) has pretend apps. Tests and first tries use it.

All rules in their order are in [docs/KNOWLEDGE_AND_PILOT.md](docs/KNOWLEDGE_AND_PILOT.md#the-rules-in-the-order-in-which-they-are-applied).

### 9.9 Working with the person

An agent that guesses does the wrong thing neatly. So the person can be asked, can correct, and can see what really happened. `steer.rs` has the rules, `notes.rs` the notes about a project, and `agents.rs` applies both. All of this is for a task of one agent. A team has a board, notes and limits of its own (9.5).

| What | How it works | Limit |
|---|---|---|
| Question of the agent | `ask_person` shows a question with up to four answers, and the person can write another. Without an answer, or when the person leaves it to the agent, the run goes on and the agent is told to say what it assumed | 3 for each run, 30 minutes each |
| Correction | A no can have a reason. The agent reads it and is told to do it in that way | 2,000 characters |
| Words while it works | `POST /api/agent/runs/{id}/say`. The agent reads them before its next step. Words that came too late stay visible with a note that nobody read them | 10 waiting, 2,000 characters each |
| Plan | `update_plan` keeps the steps of the agent in `runs.plan`, and the person sees them. An answer while steps are open is sent back once, with the list | 12 steps |
| Notes about the project | `remember` only suggests a note. Later tasks in the folder read it after the person kept it. The limit and each write are checked in one transaction | 30 kept and 10 waiting for each folder, 300 characters each |
| Limit for tokens | The person sets it at the start, and a task that goes on takes it over with a new count. Tokens of helpers count too. When only one more answer fits, the agent is told to finish | 5,000 to 50,000,000. None unless it is set |
| Record | When a run ends, the engine lists the changed files, commits, pushes, pull requests, commands and how they ended, refused actions and open steps. It reads them from `run_steps`, not from the answer of the model | |

A question needs a client that can show it, so a client asks for it with `questions: true`. The web app does, also in the desktop window, and so do the extension for VS Code, `eomara chat`, and `eomara ask` in a terminal. Planned tasks, `eomara ask` without a terminal, and Pilot do not, and their agents decide by themselves.

Every one of these apps answers with the same route and takes a reason with a no. When the engine refuses the words, for example because they contain a key, the question stays open. They differ in this:

| App | Question | Reason of a no | While nobody looks |
|---|---|---|---|
| Web and desktop (`Together.tsx`) | Buttons and a field | A field below the action. While there is text in it, nothing can be approved | A message to the phone or the desktop, if that is on |
| VS Code (`agent.ts`, `page.ts`) | Buttons and a field in the side bar. An answer counts only for the step that the page showed | The same | A number on the icon |
| `eomara chat` (`tui.rs`) | The words or the number of an answer, then Return. Esc leaves it to the agent. What was being written before comes back afterwards | `n`, then the words and Return. Esc goes back | A line on the board of a team |
| `eomara ask` (`main.rs`) | The words or the number. An empty line leaves it to the agent | Asked after the no | |

The record is shown below the answer in all of them, also when a task was stopped. Words while the agent works, the plan as a list and suggested notes are only in the web app. `eomara ask` names suggested notes at the end.

#### LLD-12 Ask, correct and remember in an agent run

```mermaid
sequenceDiagram
  autonumber
  actor U as Person
  participant A as agents.rs
  participant S as steer.rs
  participant N as notes.rs
  participant D as SQLite
  participant M as Model
  A->>N: Notes that the person kept for this folder
  N->>D: Read kept notes only
  A->>M: Goal, and the notes fenced as untrusted
  M->>A: ask_person with a question and answers
  A->>S: Check the form and count the questions
  A-->>U: Show the question and give the turn of the model back
  alt Answer
    U->>A: POST approval for the step, with text
    A-->>M: The words of the person
  else No answer, or the agent shall decide
    A-->>M: Choose the safest way and say what was assumed
  end
  U->>A: POST say, while the agent works
  A->>D: Record the words as a step
  A-->>M: The words, before the next step
  M->>A: remember with a note
  alt Text from outside is in the run
    A-->>M: Refused
  else
    A->>N: Check for secrets and for the same note
    N->>D: Store as a suggestion, kept = 0
    A-->>U: Show Keep and Delete
  end
  M->>A: Final answer
  A->>S: Build the record from the steps
  A-->>U: Answer, and what the engine recorded
```

## 10. Data

### 10.1 Rules for the database

- One connection behind a lock, in WAL mode for the disk database (`db.rs`). Queries are short and synchronous, and the lock is never held across an `.await`.
- The schema grows in steps, `data/schema_1.sql` and so on. `PRAGMA user_version` counts them, and each runs once in a transaction. A step that was released is never changed.
- User-owned API resources are scoped to the authenticated user. Child resources can be reached after checking ownership of their parent. Foreign and missing resources return `404`.
- Foreign keys cascade where the schema declares them. SQLite uses `secure_delete` for deleted records. WAL files and backups have their own lifecycle.
- Ids are UUIDs of version 7, so they sort by time.

### 10.2 Tables

The most important tables and how they belong together:

```mermaid
erDiagram
  users ||--o{ sessions : has
  users ||--o{ conversations : owns
  users ||--o{ folders : allows
  users ||--o{ knowledge : collects
  users ||--o{ plugins : adds
  users ||--o{ teams : starts
  users ||--o{ runs : starts
  projects ||--o{ conversations : groups
  conversations ||--o{ messages : contains
  messages ||--o{ messages : "parent of"
  knowledge ||--o{ knowledge_sources : contains
  knowledge_sources ||--o{ knowledge_pieces : "cut into"
  folders ||--o{ reviews : "reviewed in"
  folders ||--o{ checkpoints : "undo for"
  folders ||--o{ folder_notes : "known about"
  reviews ||--o{ findings : has
  runs ||--o{ run_steps : has
  plugins ||--o{ plugin_tools : "permission for"
  teams ||--o{ cards : has
  cards ||--o{ runs : "tried by"
```

| Area | Tables |
|---|---|
| Accounts | `users`, `sessions`, `passkeys`, `recovery_codes`, `reset_codes`, `pairing_codes`, `machine_state` |
| Chats | `projects`, `conversations`, `messages`, `messages_fts`, `shares`, `idempotency`, `memories` |
| Files | `files`, `uploads`, `vectors` |
| Knowledge | `knowledge`, `knowledge_sources`, `knowledge_folders`, `knowledge_pieces`, `knowledge_fts` |
| Agents | `folders`, `folder_notes`, `runs`, `run_steps`, `checkpoints`, `schedules`, `reviews`, `findings`, `github` |
| Plans | `missions`, `mission_nodes`, `mission_needs`, `mission_events`, `mission_triggers`. Plan reviews track per-attempt usage in `reviews.tokens_used` from `schema_23.sql`. |
| Teams | `teams`, `cards`, `card_needs`, `card_notes`, `team_events`, `team_rounds`, `review_batches`, `review_passes`, `review_findings` (`side` in `schema_24.sql`) |
| Tool servers | `plugins`, `plugin_tools` |
| Create, jobs and mail | `studio_carousels`, `studio_brand_kits`, `studio_templates`, `job_state`, `job_listings`, `job_runs`, `mails` |
| Engine | `providers`, `local_models`, `notifications`, `audit` |

### 10.3 Files on disk

The default data folder is `~/.local/share/eomara` on macOS and Linux, and `%LOCALAPPDATA%\EomaraAI\data` on Windows when that environment variable is present. `EOMARA_DATA` overrides it. Access also depends on OS permissions.

| Name | Content |
|---|---|
| `eomara.db`, `-wal`, `-shm` | The database |
| `secret.key` | The key that seals stored secrets. On a Mac it can be in the keychain instead |
| `cli.token` | The proof of the command line, VS Code and the desktop app |
| `keys.env` | Settings and provider keys as `NAME=value`, written by the person |
| `desktop.json` | Choices for the desktop app, which reads them before anybody signs in |
| `tls/` | Certificates for the home network |
| `updates/` | A new version of the desktop app that was downloaded |
| `engine.log` | Output of an engine that the desktop app started |

Copies of projects are beside it, in a folder with `-worktrees` at the end of the name, because the sandbox closes the data folder to commands. Repositories from GitHub go to `~/Eomara projects`. The engines for pictures and speech, with their models, are in `~/Library/Application Support/Eomara AI`.

Chats and memories are not encrypted by the app. Use FileVault or BitLocker.

## 11. Security

[SECURITY.md](SECURITY.md) has every boundary, the OWASP lists and the known limits. Read it before you change sign-in, tools, MCP, uploads or anything that leaves the computer. These are the lines that the design rests on:

```mermaid
flowchart TB
  subgraph trusted [Decides]
    P["Person"]
    E["Rules in Rust"]
  end
  subgraph untrusted [Only data]
    M["Output of models"]
    F["Files and repositories"]
    W["Web pages"]
    T["Tool servers"]
    S["Text on the screen"]
  end
  F & W & T & S -->|"untrusted prompt content"| M
  M -->|"wishes for an action"| E
  E -->|"asks"| P
  P -->|"yes to one exact action"| E
  E --> X["Folder, command, network, app"]
```

| Principle | Where |
|---|---|
| The engine validates proposed actions | `agents.rs`, `tools.rs`, `pilot/rules.rs`, `teams/rules.rs` |
| Untrusted text is marked, and taints a run when it comes from outside | `guard.rs`, `runs.tainted` |
| Permissions are read again for each call, and after each wait | `tools::again`, `mcp::rule` |
| Private and local addresses are refused, also behind a redirect | `fetch.rs` |
| What a model wants to be known later needs the person first | `notes.rs`, `folder_notes.kept` |
| Known secret patterns are filtered where redaction is applied | `guard.rs` |
| Stored secrets are sealed, and never go back to a page | `keys.rs` |
| Owner things work only at this computer: terminal, editor, Pilot, programs as tool servers | `User::here`, `host.rs` |

`unsafe` is allowed in two places only: to end a process group, and to set the environment before any thread starts.

## 12. Configuration and settings

### 12.1 Environment

The engine reads these from the environment or from `keys.env`. The environment wins. All of them are optional.

| Name | Meaning | Without it |
|---|---|---|
| `EOMARA_PORT` | Port on this computer | `5310` |
| `EOMARA_DATA` | Data folder. Tests must set it | See [10.3](#103-files-on-disk) |
| `EOMARA_WEB` | Folder of the built web app | Looks beside the executable, then in the repository build directory |
| `OLLAMA_URL`, `EOMARA_MODEL` | Address of Ollama, default model | `http://127.0.0.1:11434`, `qwen3.5:4b` |
| `ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `GEMINI_API_KEY` | Keys of providers | Keys stored in the app |
| `ANTHROPIC_BASE_URL`, `OPENAI_BASE_URL`, `GEMINI_BASE_URL` | Their addresses, used with a key from the environment | The addresses of the providers |
| `EOMARA_HOSTS` | Further names under which the app may be opened | None |
| `EOMARA_LAN_URL`, `EOMARA_LAN_BIND` | https in the home network, set by `scripts/https.sh` | Off |
| `EOMARA_TUNNEL_URL` | Address of a Cloudflare Tunnel, set by `scripts/tunnel.sh` | Off |
| `EOMARA_ENGINE`, `EOMARA_WHISPER`, `EOMARA_FFMPEG`, `EOMARA_IMAGE_URL` | Engines for pictures and speech, the program that joins clips, or a picture server of your own | `~/Library/Application Support/Eomara AI`, and on Windows `%LOCALAPPDATA%\EomaraAI\engine`. A folder at an earlier place stays in use. `whisper-cli` and `ffmpeg` are found on the path |
| `EOMARA_REPOS`, `EOMARA_GH` | Where repositories go, and the program `gh` | `~/Eomara projects`, found on the path |
| `EOMARA_SMTP_URL`, `EOMARA_MAIL_FROM`, `EOMARA_MAILBOX_URL` | Mail server, sender, page of a mail catcher | Mail stays in the app |
| `EOMARA_OTLP_URL` | Collector for traces | No traces |
| `EOMARA_LOG` | Level of the log on standard output | `info` |
| `EOMARA_UPDATES_URL` | `off` never looks for a new version | Looks every six hours |

`EOMARA_BUFFER_URL`, `EOMARA_GITHUB_URL` and `EOMARA_REED_URL` name stand-ins for tests. The desktop app sets `EOMARA_OWNED` and `EOMARA_REPLACEABLE`.

### 12.2 Settings of a person

[![The settings](docs/assets/web-settings.jpg)](docs/assets/web-settings.mp4)

| Part | Where it is kept | What obeys it |
|---|---|---|
| Look, transcript, keyboard | Settings of the person in SQLite, so that all devices share them | The web app |
| Effort and models for each kind of work | The same | `effort.rs`, `models.rs`, agents, reviews |
| Blocked websites, what may notify, branch prefix | The same, checked in `prefs.rs` before they are saved | The engine |
| Banners and sound | This device | The web app and its service worker |
| Breaks and quiet hours | Settings of the person | The web app. It reminds and never locks |
| Desktop app | `desktop.json` | The desktop app, and `awake.rs`, which keeps the computer awake |

## 13. Operation, tests and releases

### 13.1 Watching the engine

`/livez` says that it runs, `/readyz` that the database answers, and `eomara doctor` looks at every part and says what to do. Logs record event names and diagnostic fields. See [OBSERVABILITY.md](OBSERVABILITY.md) for retention and tracing controls. The newest 500 are under More, Logs. The table `audit` records who did what, and `run_steps` each call of a tool. Traces for OpenTelemetry are off until a collector is named. More is in [OBSERVABILITY.md](OBSERVABILITY.md).

### 13.2 When something fails

| What fails | What happens |
|---|---|
| Ollama does not answer | Chats say so. No cloud model takes over |
| The page closes or the connection breaks | A generation continues in the engine. Reconnect while its events are retained or reload saved chat messages |
| The model breaks a form | One more try, then the result says what is missing |
| The model says that it did something, and did not | The record of the engine below the answer shows what was changed and run |
| Nobody answers a question of an agent | After 30 minutes the agent chooses the safest way and is told to say what it assumed |
| The limit for tokens is reached | The run is `halted`. Its changes stay, and the person can go on from it |
| The engine stops during a run | The run is `halted`. Its steps and checkpoints are there |
| The engine stops during a team | A running team is paused, with working cards returned to the queue. A team interrupted while planning is marked failed and can be planned again |
| A cloud provider has too much to do | A team leaves it alone for a while, then goes on |
| No embedding model | Search by words alone |
| A tool server does not answer | The agent hears which one is missing, and works without it |
| A file changed while the person decided | The change is refused, and the agent reads the file again |

### 13.3 Tests

| Kind | Where | Command |
|---|---|---|
| Unit tests of the engine | Beside the code | `cargo test --workspace` |
| API tests | `crates/eomara-core/tests`: the real router, a temporary database, fake model servers | The same |
| Format and lints | | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` |
| Web app | `packages/ui/src/**/*.test.ts(x)` | `npm test` and `npm run build` in `packages/ui` |
| Whole app in Chrome | `packages/ui/e2e`, with its own data and a fake model | `npm run e2e` in `packages/ui` |
| VS Code | `apps/vscode/test`, in a real VS Code with its own profile | `npm test` in `apps/vscode` |
| Installers | Local Mac build (`scripts/release-mac.sh`); GitHub manual workflow builds, installs and starts Windows | `scripts/release-mac.sh`, `.github/workflows/installers.yml` |

No test calls a real cloud or needs a key. A changed prompt is also tried with a real model of Ollama, because a fake one cannot show a wrong answer.

### 13.4 Builds and releases

`./start.sh` builds what changed and starts the engine. `apps/desktop/build.sh` puts the engine, the web app and the VS Code extension into one app, and makes a `.dmg` for Macs with Apple silicon or a setup `.exe` for Windows.

#### LLD-11 Check and install a desktop update

```mermaid
sequenceDiagram
  autonumber
  actor U as Desktop owner
  participant E as Engine updater
  participant G as GitHub Releases
  participant T as Tauri desktop app
  E->>G: Check shortly after startup and every six hours when enabled
  G-->>E: Version and matching installer metadata, if available
  E-->>U: Show newer version and available install action or release link
  opt Install and restart on a replaceable installation
    U->>E: POST /api/updates/install
    E->>G: Download the expected release asset
    E->>E: Verify size and SHA-256 digest
    alt Verification failed
      E-->>U: Report failure
    else Verified
      E->>E: Wait for active work before handoff
      E->>T: Publish verified installer handoff in updates/ready.json
      T->>T: Prepare replacement and restart after install
    end
  end
```

After an update the engine starts again from the new app, and `host::renew_extensions` puts the extension inside it into each editor (VS Code, Insiders, Cursor, VSCodium) whose installed extension is older. Only an engine that the installed desktop app started does this, and an editor without the extension is left alone. The extension has the version of the app, and a test in `host.rs` and the tag check of the workflow hold them together. When a window still runs an older extension, the extension itself compares its version with `/api/health` and offers to update and reload. The command `eomara` is a link (on Windows a small `.cmd`) to the program inside the app, so it is renewed with it, and it is not installed from a disk image. No marketplace is involved.

`scripts/release-mac.sh` builds, tests, tags, and publishes the macOS installer (`EomaraAI-macOS-arm64.dmg`) and `EomaraAI-VSCode.vsix` locally. The manually triggered [installer workflow](.github/workflows/installers.yml) builds, exercises, and publishes the Windows installer (`EomaraAI-Windows-x64-setup.exe`) on demand. Both merge checksums into `SHA256SUMS.txt` for manual downloads. The in-app updater verifies the specific asset using the digest in GitHub release metadata. The installers are unsigned by a known publisher. See [release instructions](docs/STATUS.md).

## 14. Decisions and differences from the design

### 14.1 Why Rust

The app before this one had a backend in Go, with PostgreSQL, Redis and several containers. In a chat, both languages mostly wait for the same model, so speed was not the main reason. These were:

- One program that starts fast and leaves the memory to the model.
- `tree-sitter`, the official MCP SDK, SQLite and Tauri are all at hand in one language.
- The compiler finds data races in an engine where chats, agents and teams work beside each other.

The price is slower builds and a language that takes longer to learn. The design has a table that compares Rust, Go, Node.js and Python. Its numbers were not measured in this project.

### 14.2 Design and reality

| Part | Design | Built | Reason |
|---|---|---|---|
| Crates | Eight, one for each area | Two, with modules | Less code between the parts |
| Way to the engine | Unix socket or named pipe, WebSocket, Tauri IPC | HTTP on `127.0.0.1`, server-sent events, a token file | One way for all clients, on each system. A browser can use it too |
| Database access | `sqlx` with a pool | `rusqlite`, one connection behind a lock | Queries are short, so a pool gains nothing |
| Vectors | `sqlite-vec`, LanceDB for large amounts | Blobs in SQLite, compared in Rust | No `unsafe`, no second store |
| Git and search | `gix`, `grep-searcher` | The program `git`, `ignore` with regular expressions | Behaves like the git of the person |
| Events | A log of events in SQLite for each session | Events of an answer in memory, results in the database | Enough to come back to an answer that is being written |
| Types for the web app | Generated from Rust | Written by hand in `api/types.ts`, and checked against samples | One build step less |
| Web app | Tailwind, Zustand, TanStack Query, Monaco | React only, own CSS and store | Fewer packages |
| VS Code | The shared React app in the side bar | Small pages of its own, and the whole app in an editor tab | A side bar needs less |
| Command line | A crate of its own in `apps/cli` | In `eomara-daemon` | It shares the code that starts the engine |
| Tool servers | `mcp.json`, also in a project | Added in the app or by command, stored in the database. Files of other apps are only suggestions | Nothing in a project can start a program |
| Secrets | Only in the keychain of the system | Sealed in SQLite. Their key is a file, or in the keychain on a Mac | Works without questions of the system, and on each system |
| Provider interface | Traits for models, tools, vectors and reviews | Plain functions and `match` | There is one implementation of each |

### 14.3 Not built

- A model inside the engine, without Ollama.
- Installers for Linux, for Macs with Intel and for Windows on ARM, and installers signed by a known publisher.
- The extension on a marketplace, and packages for Homebrew or winget.
- An app for phones and tablets. Its [design](docs/MOBILE_APP_ARCHITECTURE.md) is written, and the PWA works today.

[docs/STATUS.md](docs/STATUS.md) has the complete list and the known limits.

## 15. Where to read on

| Document | About | State |
|---|---|---|
| [README.md](README.md) | What the app can do, installation, first steps | Current |
| [docs/STATUS.md](docs/STATUS.md) | What works, how it was tried, what is missing | Current |
| [AGENTS.md](AGENTS.md) | Rules for code, models and tests | Current |
| [SECURITY.md](SECURITY.md) | Boundaries, threats, known limits | Current |
| [OBSERVABILITY.md](OBSERVABILITY.md) | Logs, traces, where to look first | Current |
| [SKILLS.md](SKILLS.md) | How to add a slash command or a role | Current |
| [docs/architecture](docs/architecture/README.md) | Diagrams for each use case | Current |
| [docs/KNOWLEDGE_AND_PILOT.md](docs/KNOWLEDGE_AND_PILOT.md) | Design of Knowledge and Pilot | Built |
| [docs/MULTI_AGENT_ARCHITECTURE.md](docs/MULTI_AGENT_ARCHITECTURE.md) | Design of teams | Built. [PROGRESS.md](PROGRESS.md) says what became simpler |
| [docs/OPTIONAL_AUTH_ARCHITECTURE.md](docs/OPTIONAL_AUTH_ARCHITECTURE.md) | Profiles, locks, passkeys, pairing | Built. It lists the differences |
| [docs/CREATE_AND_CAROUSEL_STUDIO_ARCHITECTURE.md](docs/CREATE_AND_CAROUSEL_STUDIO_ARCHITECTURE.md) | Design of the studio for carousels | Written before it was built |
| [docs/PHONE.md](docs/PHONE.md) | The app on a phone, at home and away | Current |
| [docs/MOBILE_APP_ARCHITECTURE.md](docs/MOBILE_APP_ARCHITECTURE.md) | An app for phones and tablets | Proposed |
| [Design for the Rust edition](local_ai_coding_mcp_agent_architecture_rust_edition.md) | The target from which this app was built | History |
| [Plan of the Go app](https://github.com/ekanatha-urivakili/eomaraai/blob/3968a6b/ARCHITECTURE.md) | What this file was before | History |
