# Eomara AI architecture

| | |
|---|---|
| Describes | The Rust edition in this repository, version 1.2.0, as it is built on 26 December 2026 |
| For | Anyone who changes the engine or one of the apps, or reviews them |
| Not in here | How to install and use the app ([README.md](README.md)), what was tried and how ([docs/STATUS.md](docs/STATUS.md)) |
| When this and the code differ | The code is right. Correct this document in the same pull request |

Eomara AI is a local-first AI chat and coding agent. One Rust program, `eomarad`, holds the data, talks to the models and runs the agents. The web app, the desktop app, VS Code and the command line are clients of it.

This document replaces two earlier ones: the plan of the Go app, which had this file name before, and the [design for the Rust edition](local_ai_coding_mcp_agent_architecture_rust_edition.md). [Section 14](#14-decisions-and-differences-from-the-design) says what was built differently from that design, and why.

## Contents

1. [Overview](#1-overview)
   - [1.1 Goals and what follows from them](#11-goals-and-what-follows-from-them)
   - [1.2 Words used here](#12-words-used-here)
2. [High-level design](#2-high-level-design)
   - [2.1 System](#21-system)
   - [2.2 Processes and ports](#22-processes-and-ports)
   - [2.3 Technology](#23-technology)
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

## 1. Overview

### 1.1 Goals and what follows from them

| Goal | What follows |
|---|---|
| Private by default | Ollama on this computer is the default. A cloud model is used only when its name says so, as `provider/model`. A key alone never moves a chat to a cloud |
| One truth for all apps | Chats, agents, folders and settings live in the engine. A client holds only what it shows |
| Works in 16 GB of memory | One local model works at a time. Chats, agents, reviews and pictures take turns in one lane |
| Nothing changes without the person | Limits are enforced in Rust, not in a prompt. Each approval covers one exact action |
| Nothing is cut silently | When something does not fit the context, the engine reports it and the app shows it |
| Little to install and update | One program and one SQLite file. No server for a database, no Redis, no Docker. Docker is optional, for test mail and the tunnel |
| Same on macOS and Windows | The engine compiles and passes its tests on both |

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
  LLM -.->|"only provider/model"| CLOUD
  engine --> DB
```

The same system is drawn in more detail in [docs/architecture](docs/architecture/README.md): the high-level design on one page, and a numbered sequence diagram for each use case.

### 2.2 Processes and ports

```mermaid
flowchart LR
  subgraph mac [This computer]
    E["eomarad<br/>127.0.0.1:5310"]
    O["Ollama<br/>127.0.0.1:11434"]
    S["sd-server<br/>127.0.0.1:5312, for one job"]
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

- The engine listens on `127.0.0.1` only. A second listener with TLS for the home network opens when `EOMARA_LAN_URL` is set and `scripts/https.sh` has made the certificates (`lan.rs`). If that part fails, the app on this computer still works.
- The desktop app uses an engine that runs already. Otherwise it starts its own and holds one end of a pipe (`EOMARA_OWNED`). When the pipe closes, also after a crash, that engine stops.
- `eomara review --standalone` needs no running engine. It starts one in memory, on a free port, and nothing is stored.

### 2.3 Technology

| Layer | Choice | Reason |
|---|---|---|
| Engine | Rust 2024, Tokio, Axum | One program without a runtime to install. Streams and cancellation are simple |
| Database | SQLite through `rusqlite` (bundled), WAL, FTS5 | One file, no server. Search by words is built in |
| Search by meaning | An embedding model in Ollama, vectors as blobs, compared in Rust | `sqlite-vec` would need `unsafe` to load. The number of pieces is limited, so comparing all of them is fast enough |
| Code | `tree-sitter` for Rust, TypeScript, JavaScript, Python and Go, `ignore`, `similar`, and the program `git` | Symbols, search that respects `.gitignore`, and diffs. `git` itself behaves as people know it |
| Tool servers | `rmcp`, the official Rust SDK for MCP | Local programs and Streamable HTTP |
| Apps of the computer | `xa11y` | One interface to the accessibility trees of macOS, Windows and Linux |
| Secrets | `aes-gcm`, `argon2`, `ring`, and the macOS keychain as a choice | Sealed keys, hashed passwords, passkeys |
| Web app | React 19, TypeScript, Vite. No other library at run time | Small, and few packages to watch. State is a store of a few lines (`state/store.ts`) |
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
| Chat | `chat.rs`, `data.rs`, `memory.rs`, `catalog.rs`, `prefs.rs` | Answers and message trees, lists, memory, skills and roles, settings |
| Documents | `docs.rs`, `reader.rs`, `pages.rs`, `look.rs`, `pdf.rs`, `design.rs`, `diagrams.rs` | Reading files, scanned pages, the style of a file, writing PDF, architecture documents, changed diagrams |
| Knowledge | `knowledge.rs`, `grounded.rs` | Collections, search, answers with sources |
| Agents | `agents.rs`, `tools.rs`, `compact.rs`, `symbols.rs`, `style.rs`, `license.rs`, `fetch.rs`, `schedules.rs`, `awake.rs` | Runs, tools and the sandbox, shorter output, symbols, working style, licences, web pages, planned tasks |
| Git | `work.rs`, `repo.rs`, `github.rs`, `review.rs` | Changes and copies, commits of agents, the connection to GitHub, code review |
| Teams | `teams/` | `rules.rs` decides, `drive.rs` acts, `join.rs` puts copies together, `check.rs` checks. Also `plan.rs`, `planner.rs`, `ready.rs`, `report.rs`, `shared.rs`, `live.rs`, `ending.rs` |
| Tool servers | `mcp.rs`, `mcp_auth.rs`, `mcp_found.rs` | Client, sign-in, suggestions from other apps |
| Pilot | `pilot/`, `ears.rs` | `rules.rs` decides, `desk.rs` looks and acts, `practice.rs` pretends, `said.rs` finds names, `live.rs` keeps the task that runs. Speech |
| Create | `media.rs`, `gifs.rs`, `carousel.rs`, `buffer.rs` | Pictures, video, dictation, carousels, posts to Buffer |
| Other | `jobs.rs`, `mail.rs`, `host.rs`, `lan.rs`, `updates.rs`, `import.rs`, `import_first.rs`, `earlier_name.rs` | Job search, mail, things that work only at this computer, home network, updates, imports, the earlier name of the app |

In `crates/eomara-daemon/src`, `serve.rs` starts and stops the engine, `main.rs` has the commands, `tui.rs` and `board.rs` are the terminal app, and `mcp_serve.rs` is the MCP server. `team.rs`, `knowledge.rs`, `pilot.rs`, `listen.rs`, `design.rs` and `doctor.rs` hold one command each.

## 4. Life of the engine

```mermaid
sequenceDiagram
  autonumber
  participant P as Program
  participant D as Data folder
  participant A as App
  participant C as Clocks
  P->>D: Move data of the earlier name, once
  P->>D: Read keys.env into the environment, before any thread starts
  P->>P: Take 127.0.0.1:5310, or say that it is in use
  P->>D: Open eomara.db, run new steps of the schema
  P->>D: Read or make secret.key and cli.token
  P->>A: Runs that a stop cut off become halted, reviews become failed
  P->>A: Remove what is over: sessions, pairing codes, GitHub access
  P->>C: Start the clocks for jobs, planned tasks and updates
  P->>P: Open the home network, if it is set up
  Note over P: It works
  P->>A: Ctrl-C, SIGTERM or the end of the desktop app
  A->>A: Stop answers, runs and speech. What was written is saved
  A-->>P: End, after five seconds at the latest
```

Work does not go on by itself after a restart. A run says that the engine was restarted, and a team waits until the person starts it again. Planned tasks run only while the engine runs.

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

The web app is split by task: `api/` talks to the engine, `state/` holds the stores, `features/` has the pages, `shell/` the frame and navigation, `markdown/` the text of answers and diagrams, `lib/` the rules without a page.

![Phone, the same app in one column](docs/assets/pwa-ios-nav.gif)

## 6. HTTP API

### 6.1 The way of a request

```mermaid
flowchart TB
  R["Request"] --> H{"Is the name in Host known?"}
  H -->|"no"| X1["421"]
  H -->|"yes"| O{"Does it change something, and comes from another website?"}
  O -->|"yes"| X2["403"]
  O -->|"no"| L{"Too many tries to sign in from this address?"}
  L -->|"yes"| X3["429"]
  L -->|"no"| U{"Who is it?"}
  U -->|"nobody, or another profile"| X4["401"]
  U -->|"a person"| Q["Handler: every query names the person"]
  Q -->|"row of somebody else"| X5["404"]
  Q --> A["Answer, with security headers"]
```

The checks are in `server.rs` (`guard`, `check`) and `auth.rs` (`User`). The guard also sets the headers: a content security policy, `nosniff`, no referrer, and `no-store` for the API. Diagrams are drawn at `/app/diagrams/` with a policy of their own: a sandbox without an origin, a session or a network.

### 6.2 Who a request belongs to

| Proof | Used by | Gives |
|---|---|---|
| `Authorization: Bearer` with the content of `cli.token` | Command line, VS Code, desktop menu | The open profile of this computer, or the one named in `X-Eomara-Email` |
| Cookie of a session, HttpOnly and SameSite=Strict, 30 days | Browser, phone | The person of the session |
| Nothing | A page on this computer, when the open profile has no lock | That profile. Never through the network, a tunnel or a proxy |

`X-Eomara-User` names the profile for which a page was drawn. If another one was opened since, the answer is 401 with the code `other_profile`, so nothing is written into the wrong profile. Sensitive changes need the password or a passkey within the last ten minutes (`User::recent`). Some things work only at this computer (`User::here`). The design of profiles and locks is in [docs/OPTIONAL_AUTH_ARCHITECTURE.md](docs/OPTIONAL_AUTH_ARCHITECTURE.md).

### 6.3 Conventions

- Errors are JSON with a sentence for the person in `error`. Some also have a `code` for the client, such as `cloud_locked`, `read_only` or `reauth`.
- Long work answers with `202` and goes on in the engine. Closing the page does not stop it.
- A chat message can carry a key against sending twice. The same key with the same text gives the first answer again, and with another text a `409`.
- Changes to a chat name the revision that the client saw, so that two windows do not overwrite each other.
- A body may have 32 MiB, and an import of chats 256 MiB.

### 6.4 Addresses

This is a map, not a full list. All routes are in one place, `router` in `server.rs`.

| Area | Addresses |
|---|---|
| Health | `/livez`, `/readyz`, `/api/health` |
| Accounts | `/api/auth/*`, `/api/profiles`, `/api/account` |
| Chats | `/api/conversations`, `/api/branches/{id}/generations`, `/api/generations/{id}/events`, `/api/chat/generations` (temporary), `/api/search`, `/api/shares` |
| Projects and files | `/api/projects`, `/api/files`, `/api/uploads` |
| Models | `/api/models`, `/api/models/local`, `/api/models/pulls`, `/api/models/free`, `/api/providers` |
| Memory and Knowledge | `/api/memories`, `/api/knowledge` |
| Agents | `/api/agents`, `/api/agent/runs`, `/api/agent/runs/{id}/approvals/{step}`, `/api/checkpoints`, `/api/schedules` |
| Folders and changes | `/api/workspace`, `/api/workspace/folders`, `/api/changes`, `/api/github` |
| Teams | `/api/teams`, `/api/teams/{id}/cards`, `/api/teams/{id}/take`, `/api/teams/{id}/branch`, `/api/teams/{id}/reviews`, `/api/needs-you` |
| Reviews | `/api/reviews`, `/api/reviews/{id}/sarif`, `/api/reviews/{id}/findings/{fid}/apply` |
| Tool servers | `/api/plugins`, `/api/plugins/{id}/tools`, `/api/plugins/{id}/sign-in`, `/api/connectors/catalog` |
| Pilot | `/api/pilot`, `/api/pilot/tasks` |
| Create | `/api/images/generations`, `/api/gifs/generations`, `/api/videos/generations`, `/api/voice/transcriptions`, `/api/studio/carousels`, `/api/buffer`, `/api/documents/pdf` |
| Person | `/api/settings`, `/api/notifications`, `/api/usage/report`, `/api/logs`, `/api/export`, `/api/import/chats`, `/api/inbox`, `/api/jobs` |
| This computer | `/api/host`, `/api/host/desktop`, `/api/updates` |

### 6.5 Events of an answer

`GET /api/generations/{id}/events` is a stream of server-sent events. Each event has a number. A client that comes back names the last one in `Last-Event-ID` and gets what it missed. Without a number it first gets a `snapshot` of the whole answer so far. The engine keeps the events in memory for ten minutes after the end. The finished message is in the database.

| Event | Says |
|---|---|
| `snapshot` | The answer so far |
| `progress` | What happens before or beside the text: queued, loading, reading a page, searching, the part of a document |
| `context` | What did not fit or was added: shortened files, dropped or recalled messages, memories, pages that nobody could read |
| `sources` | The passages from a collection, and after the answer the result of the check |
| `document` | The answer is a document, so the app opens it at the side |
| `thinking`, `token` | Parts of the thoughts and of the answer, about thirty times a second |
| `done`, `cancelled`, `error` | The end, with the id of the saved message |

## 7. Models

### 7.1 One interface, four providers

`llm.rs` is the only module that talks to language models. A plain name, such as `qwen3.5:4b`, is a model of Ollama. A cloud model is `anthropic/<id>`, `openai/<id>` or `gemini/<id>`.

| Provider | Interface | Note |
|---|---|---|
| Ollama | `/api/chat` | The default. `num_ctx` is never sent, because it reloads the model |
| Claude | Messages | Blocks of an answer go back unchanged while tools are used |
| OpenAI, Gemini | Chat Completions | Google offers this interface for Gemini. Another server with it can be named as the address of OpenAI |

- Models of Ollama that run on its servers (`-cloud`, `:cloud`) count as cloud models too.
- A folder is locked to local models until the person changes that. The lock is read again before each request of an agent.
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
- The turn is always taken before the lane. Text to speech, tools and git need neither.

### 7.3 Prompts and the context

`prompt.rs` builds what a model reads. The preamble is always the same, without a date or a name, so that Ollama and Claude can reuse what they have read. What belongs to one question, such as the guidance of a slash command, files and memories, goes with the newest message.

The engine asks Ollama how much context the loaded model has, and keeps about a quarter for the answer. Then it fills the rest in this order:

1. The newest message.
2. Files of the chat, up to two thirds of what is left. A long file is cut into passages, and those that fit the question best go in.
3. The newest earlier messages that still fit.
4. Passages from older messages that match the question.

Matches are found by words (BM25) and, if Ollama has an embedding model, also by meaning. `prompt::fit` reports everything that was shortened or left out, and the engine sends that as the `context` event. Agents drop the oldest results of tools first, and a note says so.

Everything that the person did not write goes through `guard::wrap_untrusted`. It puts the text into a marked block that the text itself cannot close.

### 7.4 Effort

A person picks one of five levels: Low, Medium, High, Extra (`xhigh` in the API) and Max. `effort.rs` decides which one a model gets.

![Choosing a model and its effort](docs/assets/web-effort.gif)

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

- Agents also get other step limits: half at Low, one and a half times at High, twice at Extra, three times at Max, and never more than 100, unless the role itself has more.
- Without a choice nothing is sent, and the model does what it usually does.
- When OpenAI or Gemini refuses a level, the engine tries the next lower one, and in the end none.
- The level that was used is stored with each message, run, review and planned task.
- Reviews use the level only with cloud models. A local model answers in a fixed form there.

## 8. Chat, memory and documents

### 8.1 A chat turn

```mermaid
sequenceDiagram
  autonumber
  participant U as App
  participant C as chat.rs
  participant D as SQLite
  participant P as prompt.rs
  participant L as llm.rs
  participant M as Model
  U->>C: POST /api/branches/{id}/generations
  C->>D: Save the question
  C-->>U: 202 with the address of the events
  U->>C: Follow the events
  C->>L: Take the lane, if the model is local
  C->>L: How much context does it have?
  C->>D: Collection, memories and earlier chats, as far as they are switched on
  C->>P: Fit everything into the budget
  C-->>U: context: what was left out
  C->>L: Ask
  L->>M: Stream
  M-->>L: Parts
  L-->>C: Text and thoughts
  C-->>U: thinking, token
  C->>D: Save the answer, also when it was stopped
  C-->>U: done
  C->>D: Learn lasting facts from the question, if that is on
```

Messages form a tree. Editing a question or asking for another answer adds a sibling, and `leaf` of the chat names the end of the path that is shown. Nothing is overwritten. A fork copies a path into a new chat.

A temporary chat lives in the page. Each question sends the whole chat, and nothing of it is stored, remembered or recalled.

### 8.2 Memory

`memory.rs` keeps short facts about the person, at most 200, and finds parts of earlier chats that fit a question. Facts come only from what the person wrote, never from a model, a file or a page. Text that looks like a password, a key or a personal number is refused. There are three switches: facts, earlier chats, and use with cloud models, which is off at first. Agents get no memories.

### 8.3 Files

`docs.rs` reads PDF, Word, Excel, PowerPoint, OpenDocument, EPUB, RTF, HTML and text in a thread that may fail without harm, with limits on size and parts. A page that is only a picture is drawn (`pages.rs`) and read by a model that can see (`reader.rs`). The text is stored, so that happens once. `look.rs` measures colours, fonts and sizes, so that new pages can have the style of a file.

A request for the whole text of a file is answered by the engine itself, without a model. Other requests for a whole file that is longer than the context run part by part.

### 8.4 Knowledge

A chat, an agent or another app can answer from a collection of documents. `knowledge.rs` stores and searches, `grounded.rs` decides whether the result is enough, and compares the answer with it.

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
- When a strict collection holds nothing about a question, the engine says so itself. The model is not asked, so it cannot guess.
- After the answer, Rust compares each sentence with the passage that it cites. What is not covered is marked. The check compares words and numbers, and does not understand meaning.
- A cloud model gets passages only when the collection and each folder in it allow that.

The full design, with threats and choices, is in [docs/KNOWLEDGE_AND_PILOT.md](docs/KNOWLEDGE_AND_PILOT.md).

### 8.5 Diagrams and architecture documents

`/architecture` and `/diagram` let the model write Mermaid. The page sends the text to a frame at `/app/diagrams/`, which draws it with the code of draw.io and returns an SVG and a `.drawio` file. The page shows the SVG as an image, so nothing in it can run. A diagram that the person changed in the editor is stored inside the message (`diagrams.rs`).

`/design-doc` and `eomara design` write a long architecture document (`design.rs`). A small model loses the thread in one long answer. So it first makes a short plan, and then writes one part at a time. `pdf.rs` turns Markdown into PDF.

### 8.6 Pictures, video and speech

`media.rs` starts `sd-server` for one job and ends it afterwards, because its models and the chat model do not fit into memory together. The answer is a stream of JSON lines with the progress. `EOMARA_IMAGE_URL` names a picture server of the person's own.

Dictation runs with whisper on this computer. For Pilot the speech model stays loaded for five minutes after the last words (`ears.rs`). Answers are read aloud with the voices of the device.

Carousel Studio (`carousel.rs`, `features/studio`) stores text and settings of slides, and the page draws them. Only a person can post to Buffer. No model and no agent reaches it.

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
  thinking --> halted: steps used up, a loop, or stopped
  done --> [*]
  halted --> [*]
```

One step, from the wish of the model to the result (`steps` and `act` in `agents.rs`):

```mermaid
sequenceDiagram
  autonumber
  participant M as Model
  participant A as agents.rs
  participant D as SQLite
  participant P as Person
  participant T as tools.rs
  M->>A: Call of a tool
  A->>A: Is the tool known, are the arguments valid?
  A->>D: Read the permission of the folder again
  A->>T: Work out the change, without making it
  alt the action asks
    A->>D: Store the step and a digest of the exact action
    A-->>P: The action in words of the engine, with the diff
    P->>A: Yes or no, for this step
    A->>D: Read the permission again
  end
  A->>T: Is the file still as the person saw it?
  A->>D: Store the old file as a checkpoint
  T-->>A: Do it
  A->>D: Store the result
  A-->>M: The result, marked as untrusted
```

Limits of a run:

| Limit | Value |
|---|---|
| Runs of one person at once, without those of teams | 4 |
| Steps | 15 to 40 by role, changed by effort |
| Time for an answer of the person | 30 minutes, for a team 24 hours |
| The same call again | The third time ends the run. After a change, reading or testing again is allowed. Tools for git are not counted |
| A command | 120 seconds unless the call asks for more, 600 at most, and never longer than the folder is open |
| Helpers | Up to 3 questions at once, 8 steps each, only reading. A helper cannot ask others |

A run can go on from an earlier one. It can also work in a copy of its own (`work.rs`), and then nothing reaches the folder until the person takes the changes.

### 9.2 Roles and tools

The 13 roles are data in `data/roles.json`. The kind of a role decides its tools:

| Kind | Tools | Roles |
|---|---|---|
| `read` | `list_files`, `read_file`, `search_text`, `search_codebase`, `repo_map`, `find_symbol`, `git_status`, `git_diff` | `code-reviewer`, `security-auditor`, `debugger`, `architect`, `explorer`, `sql-reviewer`, `devops-reviewer` |
| `write` | The same, and `edit_file`, `write_file`, `run_command`, `working_style` | `engineer`, `test-writer`, `refactorer`, `doc-writer` |
| `repo` | The same as `write`, and commits, pushes and pull requests | `github-engineer` |
| `web` | The tools of `read`, and `web_fetch`. Without a folder only `web_fetch` | `researcher` |

A task can also get `ask_agents` when it has a folder, `web_fetch` when the person allows it, `search_knowledge` for a chosen collection, and the tools of tool servers.

Paths are resolved in Rust before use, so `..` and links cannot leave the folder. Files with secrets, such as `.env` and keys, are refused. Commands have no shell: a program and its arguments. On macOS they run in `sandbox-exec`, which lets them write only in the project and temporary folders, hides keys and the data of the app, and blocks the network unless the call asks for it. The port of the engine stays closed even then. Windows and Linux have no such fence, so each command asks there.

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

![A task that is planned, done and checked](docs/assets/web-workflow.gif)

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

There is one check, not a loop. A helper that fails does not end the task, and the step says what went wrong. A task that stops early has no check.

### 9.5 Teams

A team works on one goal with several tasks. The person sees a board, and gets one result.

```mermaid
sequenceDiagram
  autonumber
  actor P as Person
  participant D as drive.rs
  participant R as rules.rs, no model
  participant A as Agent, in a copy
  participant C as check.rs
  participant J as join.rs, git
  P->>D: Goal
  D-->>P: Proposed tasks
  P->>D: Start
  loop until nothing is left to do
    D->>R: Which task is next?
    R-->>D: Start, check or finish
    D->>A: Task, as a normal run
    A-->>D: Its change
    D->>C: Tests of the project, then a second agent that only reads
    alt not good, up to 2 times
      C-->>A: What to correct
    else nobody can confirm it
      C-->>P: Look at it
    else good
      C-->>J: Put it into the copy of the team
    end
  end
  D-->>P: The result, point by point
  P->>J: Take it into the folder, or make a branch with one commit for each task
```

- Rules in Rust choose the next task, not a model. `rules.rs` has no database and no clock, so its tests try hundreds of made-up boards.
- Local tasks run one after the other. With a cloud model three run at once at first, and six at most.
- Copies are git worktrees. Each state is a git tree with a name under `refs/eomara/`, so that `git gc` keeps it. It is on no branch.
- When two changes do not fit together, the join is rolled back as a whole.
- Limits for tokens and time pause the team. There are at most 12 open tasks, and one team at work for each repository.
- Agents may leave each other three short notes for each task. A note is untrusted data.
- A review of a team or folder has 12 passes (`data/passes.json`). A finding without the exact words of a line is dropped and counted.

The design with all decisions is in [docs/MULTI_AGENT_ARCHITECTURE.md](docs/MULTI_AGENT_ARCHITECTURE.md).

### 9.6 Code review

```mermaid
flowchart LR
  A["Changes of a folder,<br/>staged, a branch or a pull request"] --> B["Split into files and hunks"]
  B --> C["Add definitions and uses<br/>around the change, symbols.rs"]
  C --> D["Model answers in a fixed form"]
  D --> E{"Is the line in the diff?"}
  E -->|"no"| F["Dropped and counted"]
  E -->|"yes"| G["Finding"]
  G --> H["Web app, VS Code,<br/>text, JSON or SARIF"]
  G -->|"person presses Apply"| I["Change, with undo"]
  G -->|"person presses Post"| J["Comments on GitHub"]
```

A suggested change must match the file before it can be applied. When the model breaks the form, it is asked once more. After that, the summary says that this part was not reviewed. Findings go to GitHub only as plain comments, and only when a person sends them.

### 9.7 Tool servers (MCP)

**As a client** (`mcp.rs`), agents use tools, resources and prompts of other programs, over standard input and output or Streamable HTTP. A server is off until the person switches it on. Each tool can be allowed, asked or blocked, and the rule is read again for each call. A permission holds for a tool as the person saw it: when its description or arguments change, it asks again. An agent gets at most 40 tools of one server. Sign-in uses OAuth 2.1 with PKCE (`mcp_auth.rs`). The list of known apps is `data/connectors.json`.

**As a server** (`eomara mcp-serve`), the engine offers search, reading and review of one folder, or the search in one collection. [examples/langgraph](examples/langgraph/README.md) uses that.

### 9.8 Pilot

Pilot operates the apps of this computer from typed or spoken words. The model wishes for one action at a time. `pilot/mod.rs` finds out what the action really is, `rules.rs` says no, ask or go on, and the engine looks again right before it acts.

```mermaid
flowchart LR
  W["Words of the person"] --> M["Model:<br/>one action"]
  V["View: named elements<br/>of the window in front"] --> M
  M --> R{"rules.rs"}
  R -->|"no"| M
  R -->|"ask"| P["Person"]
  P -->|"yes"| L["Look again:<br/>the same window and element?"]
  R -->|"go on"| L
  L -->|"changed"| M
  L -->|"same"| A["Act through the<br/>accessibility interface"]
  A --> V
```

- It is off until the owner switches it on at this computer, and takes requests only there. Any signed-in device of the owner can stop it.
- Terminals, code editors, password managers and system settings are never looked at or used.
- Sending, deleting, buying and similar steps always need a press. A spoken yes does not count there.
- A practice computer (`practice.rs`) has pretend apps. Tests and first tries use it.

All rules in their order are in [docs/KNOWLEDGE_AND_PILOT.md](docs/KNOWLEDGE_AND_PILOT.md#the-rules-in-the-order-in-which-they-are-applied).

## 10. Data

### 10.1 Rules for the database

- One connection behind a lock, in WAL mode (`db.rs`). Queries are short and synchronous, and the lock is never held across an `.await`.
- The schema grows in steps, `data/schema_1.sql` and so on. `PRAGMA user_version` counts them, and each runs once in a transaction. A step that was released is never changed.
- Each query for data of a person filters by `user_id`. A row of somebody else is a 404, so nobody learns that it exists.
- Rows of a person go with the account through `ON DELETE CASCADE`. `secure_delete` overwrites them in the file.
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
| Agents | `folders`, `runs`, `run_steps`, `checkpoints`, `schedules`, `reviews`, `findings`, `github` |
| Teams | `teams`, `cards`, `card_needs`, `card_notes`, `team_events`, `team_rounds`, `review_batches`, `review_passes`, `review_findings` |
| Tool servers | `plugins`, `plugin_tools` |
| Create, jobs and mail | `studio_carousels`, `studio_brand_kits`, `job_state`, `job_listings`, `job_runs`, `mails` |
| Engine | `providers`, `local_models`, `notifications`, `audit` |

### 10.3 Files on disk

The data folder is `~/.local/share/eomara`, and `%LOCALAPPDATA%\EomaraAI\data` on Windows. Only the person can open it.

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
  F & W & T & S -->|"guard::wrap_untrusted"| M
  M -->|"wishes for an action"| E
  E -->|"asks"| P
  P -->|"yes to one exact action"| E
  E --> X["Folder, command, network, app"]
```

| Principle | Where |
|---|---|
| A model wishes, the engine decides | `agents.rs`, `tools.rs`, `pilot/rules.rs`, `teams/rules.rs` |
| Untrusted text is marked, and taints a run when it comes from outside | `guard.rs`, `runs.tainted` |
| Permissions are read again for each call, and after each wait | `tools::again`, `mcp::rule` |
| Private and local addresses are refused, also behind a redirect | `fetch.rs` |
| Known forms of secrets do not leave in an address, a memory or a passage for a cloud | `guard.rs` |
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
| `EOMARA_WEB` | Folder of the built web app | Found by the engine |
| `OLLAMA_URL`, `EOMARA_MODEL` | Address of Ollama, default model | `http://127.0.0.1:11434`, `qwen3.5:4b` |
| `ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `GEMINI_API_KEY` | Keys of providers | Keys stored in the app |
| `ANTHROPIC_BASE_URL`, `OPENAI_BASE_URL`, `GEMINI_BASE_URL` | Their addresses, used with a key from the environment | The addresses of the providers |
| `EOMARA_HOSTS` | Further names under which the app may be opened | None |
| `EOMARA_LAN_URL`, `EOMARA_LAN_BIND` | https in the home network, set by `scripts/https.sh` | Off |
| `EOMARA_TUNNEL_URL` | Address of a Cloudflare Tunnel, set by `scripts/tunnel.sh` | Off |
| `EOMARA_ENGINE`, `EOMARA_WHISPER`, `EOMARA_IMAGE_URL` | Engines for pictures and speech, or a picture server of your own | The usual places |
| `EOMARA_REPOS`, `EOMARA_GH` | Where repositories go, and the program `gh` | `~/Eomara projects`, found on the path |
| `EOMARA_SMTP_URL`, `EOMARA_MAIL_FROM`, `EOMARA_MAILBOX_URL` | Mail server, sender, page of a mail catcher | Mail stays in the app |
| `EOMARA_OTLP_URL` | Collector for traces | No traces |
| `EOMARA_LOG` | Level of the log on standard output | `info` |
| `EOMARA_UPDATES_URL` | `off` never looks for a new version | Looks every six hours |

`EOMARA_BUFFER_URL`, `EOMARA_GITHUB_URL` and `EOMARA_REED_URL` name stand-ins for tests. The desktop app sets `EOMARA_OWNED` and `EOMARA_REPLACEABLE`.

### 12.2 Settings of a person

![The settings](docs/assets/web-settings.gif)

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

`/livez` says that it runs, `/readyz` that the database answers, and `eomara doctor` looks at every part and says what to do. Logs are events with a name and fields, never the text of a chat, a file or a key. The newest 500 are under More, Logs. The table `audit` records who did what, and `run_steps` each call of a tool. Traces for OpenTelemetry are off until a collector is named. More is in [OBSERVABILITY.md](OBSERVABILITY.md).

### 13.2 When something fails

| What fails | What happens |
|---|---|
| Ollama does not answer | Chats say so. No cloud model takes over |
| The page is closed or the connection breaks | The answer goes on. The client reads on from the last event |
| The model breaks a form | One more try, then the result says what is missing |
| The engine stops during a run | The run is `halted`. Its steps and checkpoints are there |
| The engine stops during a team | The copies stay, and the person starts it again |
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
| Installers | GitHub builds, installs and starts them on macOS and Windows | `.github/workflows/installers.yml` |

No test calls a real cloud or needs a key. A changed prompt is also tried with a real model of Ollama, because a fake one cannot show a wrong answer.

### 13.4 Builds and releases

`./start.sh` builds what changed and starts the engine. `apps/desktop/build.sh` puts the engine, the web app and the VS Code extension into one app, and makes a `.dmg` for Macs with Apple silicon or a setup `.exe` for Windows.

```mermaid
flowchart LR
  A["Tag on main"] --> B["Does the tag name the version of the app?"]
  B --> C["Lints and tests<br/>macOS and Windows"]
  C --> D["Build, install and start"]
  D --> E["Release with checksums"]
  E --> F["Desktop apps find it<br/>within six hours"]
  F --> G["Owner presses the button"]
  G --> H["Size and SHA-256 are checked,<br/>then the app replaces itself"]
```

The steps for a release are in [docs/STATUS.md](docs/STATUS.md).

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
- Questions of a tool server to the person, and its use of the model of this app.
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
