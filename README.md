<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="packages/ui/public/icons/logo-dark.svg">
  <img src="packages/ui/public/icons/logo-light.svg" alt="Eomara AI Agent" width="420">
</picture>

# Eomara AI

**Local-first AI chat, autonomous coding agents, code review, and creative studio — powered by a single Rust daemon.**

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-Edition%202024-orange.svg)](Cargo.toml)
[![React](https://img.shields.io/badge/React-19-61dafb.svg)](packages/ui/package.json)
[![PWA Ready](https://img.shields.io/badge/PWA-iOS%20%26%20Desktop-2563eb.svg)](docs/PHONE.md)
[![MCP](https://img.shields.io/badge/MCP-Client%20%26%20Server-7c3aed.svg)](docs/STATUS.md)

</div>

---

- **Local model by default.** Chats use [Ollama](https://ollama.com) by default. Explicitly choosing or configuring a cloud model sends the prompt off-device. This includes Claude, OpenAI, Gemini and Ollama models tagged `-cloud` or `:cloud`. Saving a key leaves the default model selection unchanged.
- **One program to run.** The engine is a single Rust binary with SQLite inside. No Docker, no database server. [Installers for Mac and Windows](#-download) are ready.
- **Workspace controls.** Folder grants and the chosen agent mode govern edits and approvals. Ordinary agent edits have undo checkpoints. macOS agent commands use the OS command sandbox. See [SECURITY.md](SECURITY.md).

<p align="center">
  <img src="docs/assets/web-agents.gif" alt="A coding agent in Eomara AI works on a project folder" width="820" />
</p>

Eomara AI runs as one fast, self-contained Rust binary (`eomarad`) backed by SQLite, serving the React web app and installable PWA. The Tauri desktop app, VS Code extension, CLI and terminal UI connect to the engine. The CLI also exposes a separate MCP server over stdio.

Eomara AI is built using [Projects First Agent Skills](https://github.com/ekanatha-urivakili/projects-first-agent-skills) for structured requirements, guardrails, and engineering workflows.

## Table of contents

- [Download](#-download)
- [Highlights](#-highlights)
- [Feature showcase](#-feature-showcase)
- [Mobile PWA](#-mobile-pwa--ios-floating-bottom-nav-bar)
- [Quickstart](#-quickstart)
- [Architecture](#-architecture)
  - [High-level design](#high-level-design)
  - [Low-level design](#low-level-design)
  - [Repository layout](#repository-layout)
- [Security](#-security-by-design)
- [Development and testing](#-development--testing)
- [Documentation](#-documentation)
- [Contributing](#-contributing)
- [Code of conduct](#-code-of-conduct)
- [Open-source projects](#-open-source-projects--libraries)
- [License](#-license)

## 📥 Download

The feature descriptions below follow the source on `main`. The installer links point to the latest published release. Check the release notes for the features in that build.

| Your computer | Installer |
|---|---|
| **Mac** with Apple silicon (M1 or newer), macOS 13 or newer | [**EomaraAI-macOS-arm64.dmg**](https://github.com/ekanatha-urivakili/eomaraai/releases/latest/download/EomaraAI-macOS-arm64.dmg) |
| **Windows** 10 or 11, 64-bit Intel or AMD | [**EomaraAI-Windows-x64-setup.exe**](https://github.com/ekanatha-urivakili/eomaraai/releases/latest/download/EomaraAI-Windows-x64-setup.exe) |

[All releases](https://github.com/ekanatha-urivakili/eomaraai/releases) · [Checksums (SHA-256)](https://github.com/ekanatha-urivakili/eomaraai/releases/latest/download/SHA256SUMS.txt). There is no installer for Macs with Intel, Windows on ARM or Linux. Build from source there, as in [Quickstart](#-quickstart).

The engine, the web app and the VS Code extension are inside. Models are not: install [Ollama](https://ollama.com), then download a model in the app under All tools, Models and keys.

> **Your computer will warn you before the first start.** The installers are not signed by a known publisher, and the Mac app is not notarized by Apple, because both need paid accounts. So macOS and Windows cannot check who made the file. Go on only with a file from the links above, and compare its checksum first if you want to be sure.

**Install on a Mac**

1. Open the `.dmg` and drag **Eomara AI** onto **Applications**.
2. Open Eomara AI. macOS blocks it, and says that it could not be checked for malicious software. Close that message, and do not move the app to the bin.
3. Open **System Settings → Privacy & Security**, scroll down, and press **Open Anyway**. Then confirm. macOS asks only once for each version.

**Install on Windows**

1. Open the setup file. If SmartScreen shows a warning, press **More info**, then **Run anyway**. Your browser may also ask whether to keep the file.
2. Follow the setup. It installs for your account only. If the WebView2 runtime of Microsoft is missing, it downloads that.
3. Commands that you approve for an agent have no sandbox on Windows. See [SECURITY.md](SECURITY.md).

**Updates:** the desktop app looks for a newer version every six hours, and shows a line with **Install and restart**. Nothing is installed before you press it. For supported installations, the updater verifies the download size and SHA-256 digest from GitHub release metadata and waits for active work before the desktop app installs the update and restarts. **Settings → Updates** has the same button, **Look now**, and a switch for the search. The update also renews the VS Code extension in each editor that has it, and the command `eomara`, which points into the app. No marketplace is involved. Version 1.0.2 and earlier have no updater: install the newest `.dmg` or setup over them once, and later versions come by themselves. On a Mac, give Pilot its permissions again after an update: its page names them. Take Eomara AI out of each list and add it again.

**Compare the checksum:** the result must be the same as the line for this file in `SHA256SUMS.txt`.

```bash
shasum -a 256 ~/Downloads/EomaraAI-macOS-arm64.dmg
```

```powershell
Get-FileHash "$HOME\Downloads\EomaraAI-Windows-x64-setup.exe"
```

## ✨ Highlights

- **Local-First by Default** — Runs on Ollama + SQLite with zero external infrastructure. The local inference lane (`Llm::take_lane`) limits concurrent heavyweight work across chats, agents, reviews, and local image jobs.
- **Autonomous Coding Agents** — Role-scoped agents with step limits, tree-sitter symbol awareness (Rust, TypeScript, JavaScript, Python, Go), exact diffs that wait for your approval (or are applied at once in the modes **Accept edits**, **Auto** and **Turbo**), macOS `sandbox-exec` command sandboxing, and one-click Undo checkpoints.
- **Five Ways to Work** — **Ask first**, **Accept edits**, **Plan first**, **Auto** (autonomous edits + safe sandboxed commands), and **Turbo** (fastest direct autonomous execution). Tasks run side by side, in a separate git worktree if you like, on a schedule, in VS Code, or from the CLI.
- **Effort You Choose** — Low, Medium, High, Extra or Max for each chat, task and kind of work, from one menu beside the model. Each model gets the nearest level that it has, and every answer says which one it used.
- **Plan, Work, Check** — For a large task, one agent plans, one works, and a third checks the changes before you get the result.
- **Hand On a Result** — Below an answer, a finished task or a review, press **Continue with an agent**. Nothing is copied by hand, the agent asks before every change, and text from a locked folder or collection stays away from cloud models.
- **Teams of Agents** — Give a goal to several agents. A plan that you can change, a board that says what each one does, tests and a second look at every change, and one result that you take into your folder. In every app, with local or cloud models.
- **Settings in One Place** — Usage, look, effort, notifications, privacy, wellbeing, code and the desktop app, with a search over all of them.
- **Architecture Documents** — Ask for the architecture of a system and get HLD, LLD with numbered sequence diagrams, data model, APIs and detailed phases, in a live preview beside the chat. Save it as **Markdown** or **PDF**, and change any diagram with the drawing surface of **draw.io**.
- **Memory You Control** — Facts you tell it (`/remember`) and matching parts of earlier chats help in new ones. Everything is listed, editable and local, and cloud models get none of it unless you say so.
- **Knowledge: Answers from Your Documents** — Put PDFs, Word files, texts and folders into a collection, and get answers with numbered sources. The chat pipeline checks cited sentences against their passages. Strict collections report insufficient evidence when retrieval finds nothing useful and no applicable attachment is available. Only matching passages are sent, which saves most of the tokens. LangGraph and other agents can search a collection over MCP.
- **Voice Control with Pilot: Say It, and It Is Done** — Say or type “Open Notes, write a shopping list and save it”, and Pilot operates the apps of your computer through the accessibility interface. Off by default, with a switch in the sidebar, a practice computer, permission before it works in an app, and a press of a button before anything that sends, deletes, buys or accepts.
- **Models for Each Kind of Work** — Download Ollama models in the app, and choose one each for coding, code review, thinking and architecture.
- **Line-Pinned AI Code Review** — Reviews git diffs against real changed lines, applies verified fixes with undo checkpoints, and exports SARIF.
- **Create Studio** — Local image generation, style transfer, remixing, looping GIFs, short videos, readable text cards, and **Carousel Studio** for Instagram slides (with optional Buffer publishing).
- **MCP Client & Server** — Connect external Model Context Protocol servers (a searchable catalog of common apps, OAuth 2.1 + PKCE sign-in, your own local or web servers, and allow, ask or block for each tool) or expose Eomara AI's own workspace tools to other editors via `eomara mcp-serve`.
- **iOS-Style Mobile PWA** — Installable on iPhone/iPad and Mac Dock with an **iOS floating Liquid Glass bottom navigation bar** that shrinks smoothly on scroll, respects safe areas, hides cleanly for the virtual keyboard, and opens offline without caching private data.
- **Hardened Security** — Passkeys (WebAuthn: Touch ID, Face ID, Windows Hello, security keys), an optional lock, TOTP 2FA + recovery codes, per-user row isolation, prompt-injection fencing (`guard::wrap_untrusted`), SSRF-pinned `web_fetch`, secret redaction in diffs/URLs/logs, and optional macOS Keychain secret storage.

---

## 🎬 Feature Showcase

### 📹 Shareable Demo Videos (By App)

Ready-to-share H.264 MP4 walkthroughs with branded intro/outro cards for X, LinkedIn, Reddit, and Reels/Shorts:

| App Surface | Themes Shown | Format | Video |
|---|---|---|---|
| **Web App** (Chat, Effort, Agents, Teams, Knowledge, Code Review, Create) | Light, Sepia, Dark, Midnight | Landscape (`1180×740`) | [▶ Watch Web App demo](docs/assets/social-web-app.mp4) |
| **Desktop App** (macOS & Windows Tauri wrapper) | Light, Sepia, Dark, Midnight | Landscape (`1120×740`) | [▶ Watch Desktop App demo](docs/assets/social-desktop-app.mp4) |
| **Mobile PWA** (iOS floating nav + Pilot remote approvals) | Light, Sepia, Dark, Midnight | Portrait (`590×1278`) | [▶ Watch Mobile PWA demo](docs/assets/social-mobile-pwa.mp4) |
| **VS Code Extension** (Inline chat, Auto/Workflow, live fix) | Dark+, Light+ | Landscape (`1080×700`) | [▶ Watch VS Code demo](docs/assets/social-vscode-extension.mp4) |
| **CLI & Terminal TUI** (`eomara ask`, `eomara chat`) | Dark, Light | Landscape (`980×660`) | [▶ Watch CLI & TUI demo](docs/assets/social-cli-tui.mp4) |
| **Pilot Voice Control** (Spoken conversation with sound) | Light, Dark | Landscape (with audio) | [▶ Watch Voice Control demo](docs/assets/voice-control.mp4) |

### 💬 AI Chat, Streaming, Thinking & Live Diagrams (Web — Light, Dark & Midnight)
Stream answers with collapsible reasoning traces, syntax-highlighted code blocks, live Mermaid & draw.io architecture diagrams, branching/regeneration, document & image attachments, voice dictation, and semantic search. Delete any single message for good, yours or a reply, even while an answer is being written.

<p align="center">
  <img src="docs/assets/web-chat.gif" alt="Eomara AI Web Chat, Thinking and Mermaid Diagrams in Light, Dark and Midnight themes" width="820" />
</p>

<p align="center"><b><a href="docs/assets/social-web-app.mp4">▶ Watch the full Web App video</a></b></p>

### 🎚 Effort: How Much Work Goes into an Answer (every app)
Open the menu beside the message box, choose a model, and choose its effort. A quick question needs little, a hard one deserves more time.

<p align="center">
  <img src="docs/assets/web-effort.gif" alt="Choosing a model and its effort in Eomara AI, and the answer with its thinking" width="820" />
</p>

| Kind of model | What the levels do |
|---|---|
| Claude, OpenAI and Gemini models with such a setting | The level goes to the model. Only the levels that it has are shown |
| Local models that can only think or not think, such as `qwen3.5` | **High** lets it think first. **Low** and **Medium** do not |
| Local models that know words for it | The word goes to the model |
| All others | The app asks for a brief or a thorough answer |

Agents also get fewer or more steps. When nobody chooses, the setting for the kind of work counts, then the general one, then what the model does by itself. A higher level takes longer: in one test here, `qwen3.5:4b` answered in 7 seconds at Low, and in 117 seconds at High.

| App | Where |
|---|---|
| Web app, desktop app, PWA | The menu beside the message box. **Answer again** offers the next level. Defaults: **Settings → Models & keys** |
| VS Code | The dropdown beside the model, or **Eomara AI: Choose the Effort** |
| Command line | `--effort high` with `ask`, `review`, `chat` and `design`, and `eomara effort high` for the default |
| Terminal app | `/effort high`, `/effort auto`, and `/think` for High on and off |

### 🤝 Agents That Work With You (web app, desktop app, command line)
An agent can ask you when a goal can mean different things, and shows its plan while it works. Write to it at any time, or say why when you refuse an action, and it takes that into account. It can suggest a note about the project, which later tasks use only after you keep it. Set a limit for tokens with **Stop after** or `eomara ask --max-tokens`. When it ends, the engine lists what was really changed and run, whatever the model says.

### 🧭 Plan, Work, Check: Large Tasks in Three Stages (every app)
One agent reads the folder and makes a plan. The agent that you chose does the work. When it changed files, a third agent reads them and lists what is wrong, and the second one corrects it. You see each stage, the plan and the check. The helpers can only read, and your approvals stay as you set them. It takes about three times as long, so keep it for large tasks.

<p align="center">
  <img src="docs/assets/web-workflow.gif" alt="A task in Eomara AI that is planned, done and checked by three agents" width="820" />
</p>

Tick **Plan, work, check** in Agents, choose it from the effort menu of a chat, switch it on in the **`+`** menu of VS Code, or use `eomara ask --workflow "…"` and `/workflow …` in the terminal.

### 👥 Teams: Several Agents on One Goal (every app)
Write what you want. A model splits it into tasks, and you change the plan or write the tasks yourself. Each agent works in its own copy of the project. The engine runs your tests, a second agent reads each change, and only good work is put together. Your folder stays as it is until you take the result, or make a branch with one commit for each task.

<p align="center">
  <img src="docs/assets/web-team.gif" alt="A team of agents in Eomara AI: a goal, the plan, the board, the result point by point, and a branch with one commit for each task" width="820" />
</p>

| App | Where |
|---|---|
| Web app, desktop app, PWA | **Agents → Team**. Questions of agents come first, and a notification opens them |
| VS Code | **Eomara AI: Give a Team a Goal**, the list in the sidebar, and the status bar |
| Command line | `eomara team "…"`, `eomara team watch`, `eomara team take`, `eomara team branch` |
| Terminal app | `/team Add vouchers to the shop`, and `/team` for the board |

It needs a git repository. Tasks with a local model run one after the other, because one model fills the memory of a normal Mac. With a cloud model three run at once. A team uses clearly more tokens than one agent, so keep it for work with several parts. With a small local model, one agent with **Plan, work, check** was faster and more reliable in our first tests, so use a large model for teams, or write the tasks yourself. A team never commits, pushes or opens a pull request by itself.

### 📚 Knowledge: Grounded Answers from Your Documents (Web, Desktop, PWA, CLI, VS Code & MCP)
Group PDFs, Office files, folders, and notes into a collection under **All tools → Knowledge**, then pick it with the book button beside any chat. Hybrid keyword + semantic search finds the relevant passages, cites each statement with clickable `[1]` badges that open the exact passage, marks unsupported claims, and abstains without calling a model when nothing fits. Expose any collection to external agents (including LangGraph) via `eomara mcp-serve --knowledge NAME`.

<p align="center">
  <img src="docs/assets/web-knowledge.gif" alt="Eomara AI Knowledge: grounded answers with numbered sources and abstention in Light, Sepia and Dark themes" width="820" />
</p>

### 🎙️ Voice Control: Operate Your Computer by Voice or Text with Pilot
Say “Open Notes”, and it opens. Speech is turned into text on your computer, and simple requests need no model. Pilot reads what apps tell a screen reader, and works one step at a time under rules that the Rust engine enforces. It takes no pictures of your windows unless you allow that.

<p align="center">
  <img src="docs/assets/web-voice.gif" alt="A spoken conversation with Eomara AI Pilot: open Notes, write a note and save it, and a mail that is not sent without a press of the button" width="820" />
</p>

<p align="center"><b><a href="docs/assets/voice-control.mp4">▶ Watch the demo with sound</a></b></p>

**Start in four steps**

1. Get voice input once, about 0.2 GB, then start the app:

   ```bash
   bash scripts/engines.sh voice
   ```

   ```bash
   ./start.sh
   ```

2. On the same computer, open **[localhost:5310/app/pilot](http://localhost:5310/app/pilot)** (**Pilot** in the sidebar, or **All tools → Pilot**) and press **Practise first**. Its apps are pretend, so nothing real happens, and it cannot open VS Code, Chrome or a real website.
3. Press the round **microphone** button and say “Open Notes”. It opens at once. Then say “Press Save”. Now it asks whether it may use Notes: answer with “yes”. Switch on **Keep listening** to go on talking without pressing again.
4. For your real apps, switch **Practice computer** off. Opening apps and websites works at once. For pressing and writing in them, a Mac has to allow the app that runs Eomara AI under **System Settings → Privacy & Security → Accessibility**, and from macOS 26 on also under **Screen & System Audio Recording**. Pilot takes no pictures unless you switch that on. Then start Eomara AI again.

| You say | What happens |
|---|---|
| “Open Notes”, “Press Save”, “Scroll down” | Done at once, without a model |
| “Open VS Code”, “Open settings” | Opens it for you, and does nothing in it |
| “Open example.org in Chrome” | Opens the website at once. Without a browser it takes your usual one |
| “Search Google for red kettles” | Opens the results in your browser |
| “Type buy milk” | Writes where the cursor is |
| “Open Notes, write a shopping list and save it” | A model works it out step by step. A larger one, such as `gemma4:12b`, does this better |
| “What does this window say?” | A model reads the window and answers aloud |
| “No, make it about coffee” while it works | Changes the task before the next step. Typing works too |
| “Show me where Save is” | Points at it, and presses nothing |
| “Remember that I like short notes” | Keeps it for later requests |
| “Yes”, “No”, “Stop” | Answers its question, or ends the task. With **Keep listening** it hears “stop” while it works |

**Switch it on or off, and choose what it asks:**

| | |
|---|---|
| Web and desktop app | The switch beside **Pilot** in the sidebar, or **Settings → Voice & Pilot**. While it works, a bar on every page has **Stop Pilot** |
| Command line | `eomara pilot on`, `off`, `stop`, `listen` (talk to it), `tell` (say more while it works), and in `eomara chat` `/pilot on`, `off`, `stop`, `tell` |
| Desktop app | **Ctrl+Alt+P** opens a small Pilot window on top of your apps. A frame shows what it is about to use. **Stop Pilot** and **Turn off Pilot** are in the menu bar |
| On a Mac | It waits while you use the mouse or keyboard. Esc twice stops it |
| Apps and websites that you name | **Settings → Voice & Pilot → Opening apps and websites**: **Without asking** or **Ask first**. In the terminal: `eomara pilot set opening ask`, or `free` |
| Your way of working | **Settings → Voice & Pilot**: instructions, notes that it remembers, pace, the frame, and pictures of windows (off at first) for apps that tell screen readers nothing |

Sending, deleting, buying and accepting always need a press of the button, because anybody in the room can say “yes”. Pilot can open terminals, code editors, password managers and settings when you say so, but never looks into them or works in them. A phone that is signed in can answer the questions and stop Pilot.

The demo is a recording of the practice computer in Chrome. The voices are made by the system, the real Whisper heard the requests, and the steps of the model were prepared. On a Mac, opening real apps and websites was tried. Working **inside** real apps was tried on Linux, and **not yet on macOS or Windows**. The [guide](docs/KNOWLEDGE_AND_PILOT_GUIDE.md#control-your-computer-by-voice) has all steps, and what to do when something does not work.

<p align="center">
  <img src="docs/assets/web-pilot.gif" alt="Eomara AI Pilot operating apps step by step with approvals and safety rules in Light, Dark and Midnight themes" width="820" />
</p>

### ⚙️ Settings, Usage and Wellbeing (Web, Desktop & PWA)
Press the gear at the foot of the sidebar, or <kbd>⌘</kbd> <kbd>,</kbd>. On a phone: **☰**, then the gear.

<p align="center">
  <img src="docs/assets/web-settings.gif" alt="The account menu and the settings of Eomara AI in Light, Sepia, Dark and Midnight themes" width="820" />
</p>

- **Account** — where you are signed in, and a button that signs out one device
- **Usage** — messages, tokens and tasks by model and effort, counted on this computer
- **Appearance** — themes, colours for code, fonts, width of a chat, contrast and motion
- **Models & keys** — one for chats, and one each for coding, reviews, thinking and design
- **Capabilities** — voice, and websites that no agent may open
- **Notifications** — what you hear about, banners of the system, and sound
- **Privacy** — shared chats in one list, your data, and memory from another AI app
- **Wellbeing** — reminders for a break, quiet hours, and a report that only you can see
- **Code** — how much of the thinking and the steps you see, and what a new task begins with
- **App** — start at login, the icon in the menu bar, the shortcut, where downloads go, and staying awake while an agent works

### 🤖 Autonomous Coding Agents with Auto, Turbo & Diff Approvals (Web — Light, Midnight & Dark)
Grant explicit read or read/write access to specific project folders in Space. Run in **Ask**, **Accept edits**, **Plan**, **Auto**, or **Turbo** mode — with macOS `sandbox-exec` command sandboxing and one-click Undo checkpoints.

<p align="center">
  <img src="docs/assets/web-agents.gif" alt="Autonomous coding agents in Eomara AI with Auto and Turbo modes in Light, Midnight and Dark themes" width="820" />
</p>

### 🔍 AI Code Review & One-Click Fix (Web — Light, Sepia & Dark)
Review uncommitted changes or branch diffs with findings pinned strictly to real diff lines. Apply suggested fixes in one click and roll back anytime from the checkpoint list.

<p align="center">
  <img src="docs/assets/web-code-review.gif" alt="Code review in Eomara AI in Light, Sepia and Dark themes" width="820" />
</p>

### 🐙 GitHub for a Time You Choose (Web)
Connect GitHub and open a repository for 1 hour to 30 days; the key is erased when the time is over. Agents learn the working style, write unit, integration and Playwright tests, and commit, push and open pull requests, each after your approval. Review pull requests with the model you pick, and send the findings you agree with. The licence of a repository is explained when you open it.

### 🎨 Create Studio & Carousel Studio (Web — Light, Sepia, Dark & Midnight)
Generate pictures, style transfers, remixes, looping GIFs, and portrait videos locally — or draft, theme, edit, and export 1080×1350 slide decks in Carousel Studio.

<p align="center">
  <img src="docs/assets/web-create.gif" alt="Eomara AI Create Studio and Carousel Studio in Light, Sepia, Dark and Midnight themes" width="820" />
</p>

### 🔌 Space, MCP Tool Servers, Models & Themes (Web — Light, Sepia, Dark & Midnight)
Manage project folders and documents in **Space**, connect **MCP Tool Servers**, configure local & cloud models, and customize appearance across Light, Dark, Midnight, Sepia, and High-Contrast themes.

<p align="center">
  <img src="docs/assets/web-space-mcp.gif" alt="Eomara AI Space, MCP Tool Servers and Themes in Light, Sepia, Dark and Midnight" width="820" />
</p>

### 🖥 Desktop App (macOS & Windows — Light, Sepia, Dark & Midnight)
Native Tauri desktop wrapper around `eomarad` with the full local-first chat, autonomous agents (**Auto** & **Turbo**), code review, and creative studio experience. **Settings → App** has what a browser cannot do: start at login, an icon in the menu bar, a shortcut that opens the app from anywhere, a question where to save each download, and a computer that stays awake while an agent works.

<p align="center">
  <img src="docs/assets/desktop-app.gif" alt="Eomara AI Desktop App in Light, Sepia, Dark and Midnight themes" width="820" />
</p>

<p align="center"><b><a href="docs/assets/social-desktop-app.mp4">▶ Watch the Desktop App video</a></b></p>

### 🧩 VS Code Extension (Light+ & Dark+)
A quiet sidebar inside VS Code, with one message box and three dropdowns, for the mode, the model and the effort:
- **Mode dropdown** — **Chat** (changes nothing), **Ask first**, **Accept edits**, **Plan**, **Auto** (autonomous edits + safe sandboxed commands), and **Turbo** (fewest stops), each with one line that says what it may do
- **Model dropdown** — models on this computer, and cloud models (`anthropic/`, `openai/`, `gemini/`) under a heading that says your code is sent there
- **Effort dropdown** — the levels of the chosen model, or as set in the app
- **`+` menu** — upload files or images, mention a workspace file, send the open file along, choose a **Knowledge** collection (**Answer from your documents**, with inline numbered sources and warnings), and **Plan, work, check** for a large task. Drag-and-drop, paste and `@` work too (secret files like `.env` and `*.pem` are blocked)
- **Copy or delete each message** — a deleted message is gone for good, and the rest of the chat stays
- **Documents and memory** — `/design-doc` writes an architecture document that opens as a Markdown file or is saved as PDF, and `/remember` keeps a fact for later
- **Inline Code Review** — line-pinned findings, Problems panel diagnostics, one-click suggested fix, and side-by-side proposed diffs

VS Code gives no sidebar access to the microphone, so voice dictation works in the web app and the PWA, not here.

<p align="center">
  <img src="docs/assets/vscode-extension.gif" alt="Eomara AI VS Code Extension in Dark+ and Light+ themes" width="820" />
</p>

<p align="center"><b><a href="docs/assets/social-vscode-extension.mp4">▶ Watch the VS Code Extension video</a></b></p>

### ⌨️ CLI & Interactive Terminal TUI (Dark & Light)
Everything the VS Code extension does — autonomous coding (`--mode auto` / `--mode turbo`), interactive TUI (`eomara chat` with `/auto`, `/turbo`, `/workflow`, `/team`, `/effort`, `/knowledge`, `/pilot`, `/attach`, `/review`, `/model`), AI code review (`eomara review`), undo checkpoints (`eomara undo`), and MCP serving (`eomara mcp-serve`) — right from your terminal.

<p align="center">
  <img src="docs/assets/cli-tui.gif" alt="Eomara AI CLI Setup and Interactive TUI in Dark and Light themes" width="820" />
</p>

<p align="center"><b><a href="docs/assets/social-cli-tui.mp4">▶ Watch the CLI &amp; TUI video</a></b></p>

---

## 📱 Mobile PWA & iOS Floating Bottom Nav Bar

Eomara AI ships as a full Progressive Web App designed for iPhone and iPad. On mobile viewports (`<= 860px`), navigation switches to an **iOS floating Liquid Glass bottom navigation bar** (`Chat`, `Projects`, `Code`, `Artifacts`). Everything else is in the menu behind **☰**, with **All tools** at its end. The bar has translucent `backdrop-filter` blur, safe-area insets down to the real edge of the screen, scroll-aware compact scaling (while maintaining >= 44pt tap targets), and automatic hiding when the iOS keyboard opens.

<p align="center">
  <img src="docs/assets/pwa-ios-nav.gif" alt="Eomara AI Mobile PWA with iOS Floating Bottom Navigation Bar in Light, Sepia, Dark and Midnight themes" width="340" />
</p>

<p align="center"><b><a href="docs/assets/social-mobile-pwa.mp4">▶ Watch the Mobile PWA video (vertical format)</a></b></p>

- **Your phone as the safety switch**: when Pilot works at the Mac, its questions show up on the phone too. Answer them there, or switch Pilot off.
- **What stays at the computer**: connecting GitHub, the VS Code extension and command line, the terminal, and requests to Pilot work only at `http://localhost:5310/app/` on the computer itself. At any other address, those pages show a link that leads there.

- **Install on Mac**: Open `http://localhost:5310/app/` in Safari (`File → Add to Dock`) or Chrome (address-bar install icon).
- **Install on iPhone (Home Wi-Fi)**: Run `bash scripts/https.sh` to create a local, host-constrained CA certificate, AirDrop `ca.crt` to your iPhone, and add to Home Screen.
- **Access Anywhere**: Use `bash scripts/tunnel.sh https://chat.example.com` (Cloudflare Tunnel + Cloudflare Access) or `tailscale serve --bg 5310`. See [docs/PHONE.md](docs/PHONE.md) for step-by-step instructions.

---

## 🚀 Quickstart

### Prerequisites
- **macOS** (Apple Silicon recommended), or Windows 10/11 for the desktop app. Commands of agents have a sandbox only on macOS
- **[Rust](https://rustup.rs/)** (Edition 2024)
- **Node.js >= 22.12** (for building the React web app)
- **[Ollama](https://ollama.com)** running locally with at least one model (e.g., `ollama pull qwen3.5:4b`)

### Start Everything in One Command

```bash
git clone https://github.com/ekanatha-urivakili/eomaraai.git
cd eomaraai
./start.sh
```

Open **[http://localhost:5310/app/](http://localhost:5310/app/)** — it opens without a sign-in on this computer. Under **All tools → Security** you can add your email address, a lock with Touch ID, Windows Hello or a password, and pair a phone. Remote browsers need a session. The default data directory is `~/.local/share/eomara` on macOS and Linux or `%LOCALAPPDATA%\EomaraAI\data` on Windows. `EOMARA_DATA` overrides it.

### CLI Setup & Usage

Install the `eomara` command on your `PATH` and optionally authorize the current project folder in one command:

```bash
bash scripts/setup-cli.sh --folder . --write
```

Or run `eomara setup` directly if you already built the binary:

```bash
./target/release/eomara setup --folder . --write
export PATH="$HOME/.local/bin:$PATH"   # add to ~/.zshrc or ~/.bashrc
```

Once set up (with `./start.sh` or `eomara serve` running), use the CLI for chat, agents, teams and review workflows:

```bash
# Interactive Terminal TUI (chat, /auto, /turbo, /workflow, /team, /effort, /knowledge, /pilot, /attach, /review, /model, /mode)
eomara chat

# Run the coding agent autonomously (Auto or Turbo mode)
eomara ask --agent engineer --mode auto "Add unit tests for auth.rs and run cargo test"
eomara ask --agent engineer --mode turbo "Fix clippy warnings across the workspace"

# A large task: one agent plans, one works, one checks
eomara ask --agent engineer --mode auto --effort high --workflow "Add discounts to the invoices, with tests"

# How much work goes into answers, and what was used
eomara effort high                  # low, medium, high, extra or max, and --reset
eomara usage --days 7
eomara update                       # is there a newer version? It installs nothing

# Plan-only mode (read-only, no edits)
eomara ask --agent engineer --mode plan "Refactor the database layer"

# Review uncommitted, staged, or branch git changes
eomara review
eomara review --staged
eomara review --base main --strict

# Roll back the last agent edit
eomara undo --list
eomara undo

# Manage project folders and models
eomara folder add /path/to/project --write
eomara models
eomara models off gemma4:12b        # keep it on the disk, use it nowhere
eomara models free                  # take models out of memory now

# Architecture document as Markdown or PDF, and what the app remembers
eomara design "an e-commerce platform" --save design.md
eomara memory list
eomara memory import facts.md       # a list from another AI app

# Answers from your own documents, and the apps of this computer
eomara knowledge create Handbook
eomara knowledge add Handbook ./handbook.pdf
eomara knowledge ask Handbook "When do refunds arrive?"
eomara pilot on --practice          # a pretend computer, to try it out
eomara pilot do "Open Notes and write Buy milk"
eomara pilot set opening ask        # ask before apps and websites open. free: without asking
eomara pilot listen                 # talk to it, until Ctrl-C

# Several agents on one goal
eomara team "Customers can pay with a voucher"
eomara team watch                   # the board, until the team has finished
eomara team take                    # put the result into the folder, without a commit
eomara team branch                  # or a branch with one commit for each task

# MCP tool servers and diagnostics
eomara mcp list
eomara doctor
```

### Additional Interfaces

| Interface | Command |
|---|---|
| **CLI Setup** | `bash scripts/setup-cli.sh --folder . --write` |
| **Terminal TUI** | `eomara chat` |
| **Health Diagnostics** | `eomara doctor` |
| **CLI Code Review** | `eomara review` |
| **MCP Server (for other editors)** | `eomara mcp-serve --folder /path/to/project` |
| **Your documents for LangGraph and other AI apps** | `eomara mcp-serve --knowledge Handbook` |
| **Desktop App (Tauri)** | `sh apps/desktop/build.sh && open "apps/desktop/src-tauri/target/release/bundle/macos/Eomara AI.app"` |
| **VS Code Extension** | `code --install-extension apps/vscode/eomara.vsix`, or `EomaraAI-VSCode.vsix` of a [release](https://github.com/ekanatha-urivakili/eomaraai/releases/latest) |
| **Installers (`.dmg` on a Mac, setup `.exe` on Windows)** | [Download](#-download), or build them with `sh apps/desktop/build.sh` |
| **Architecture document** | `eomara design "a booking system" --save design.pdf` |
| **Folder for two hours** | `eomara folder add --hours 2 .` |
| **Agent in the Terminal (Auto / Turbo / Plan)** | `eomara ask --agent engineer --mode auto "Add a dark theme"` |
| **Large task: plan, work, check** | `eomara ask --effort high --workflow "Add a dark theme"` |
| **Local Picture & Voice Engines (Whisper)** | `bash scripts/engines.sh`, or only voice with `bash scripts/engines.sh voice` |

---

## 🏗 Architecture

### High-level design

```mermaid
flowchart LR
    subgraph Clients["Clients"]
        Web["Web App & iOS PWA\n(React 19 + Service Worker)"]
        TUI["Terminal TUI\n(eomara chat)"]
        Desktop["Desktop App\n(Tauri)"]
        VSCode["VS Code Extension"]
    end

    subgraph Daemon["eomarad (Single Rust Binary)"]
        API["Axum HTTP / SSE / TLS\nAuth, Passkeys, Rate Limits"]
        Agents["Agents & Code Review\nDiff Approvals, Undo, Symbols"]
        Know["Knowledge\nSearch, Grade, Answer, Check"]
        Pilot["Pilot\nRules, Views, Approvals"]
        Guard["Security Guard\nUntrusted Fencing, SSRF, Secret Filter"]
        Routing["Model routing and effort"]
        Lane["Llm::take_lane\nSingle-Lane Scheduler"]
        DB[("SQLite\nUser-Scoped Storage")]
    end

    subgraph Providers["Models & Tools"]
        Ollama["Ollama (Default Local)"]
        Cloud["Claude / OpenAI / Gemini\n(Explicit provider/model)"]
        OllamaCloud["Ollama cloud models"]
        Media["Local Image, Video & Whisper"]
        MCP["MCP Tool Servers\n(stdio / HTTP + OAuth 2.1)"]
        Apps["Apps of this Computer\n(Accessibility interface)"]
    end

    Clients --> API
    API --> Guard --> Agents
    API --> Routing
    Agents --> Routing
    Routing --> Lane
    API --> DB
    Lane --> Ollama
    Routing -.->|"selected cloud tag"| Ollama
    Ollama -.-> OllamaCloud
    Routing -.->|"selected provider/model"| Cloud
    Lane --> Media
    Agents --> MCP
    API --> Know --> Routing
    API --> Pilot --> Routing
    Pilot --> Apps
```

The [system and deployment views](ARCHITECTURE.md#2-high-level-design) cover process ownership, LAN and tunnel access, and the numbered end-to-end request sequence. The [draw.io views](docs/architecture/README.md) cover individual use cases across clients.

### Low-level design

```mermaid
sequenceDiagram
  autonumber
  actor U as User
  participant C as Browser or desktop client
  participant E as Rust engine
  participant D as SQLite
  participant O as Local Ollama
  U->>C: Send a message in a saved chat
  C->>E: POST /api/branches/{id}/generations
  E->>D: Save user message
  E-->>C: 202 and events URL
  C->>E: Subscribe to generation events
  E->>O: Generate under the local inference lane
  O-->>E: Response fragments
  E-->>C: Stream tokens and progress
  E->>D: Save the completed response
  E-->>C: Send done event
```

The [numbered sequence index](ARCHITECTURE.md#numbered-sequence-diagrams) covers chat reconnect and cancellation, engine lifecycle, passkey enrollment, Knowledge, agent approval, plan-work-check, teams, review, MCP, Pilot, and updates.

### Repository Layout

```text
├── crates/
│   ├── eomara-core/      # Storage (SQLite), models, prompts, agents, tools, reviews, MCP, HTTP API
│   └── eomara-daemon/    # `eomarad` server binary & `eomara` CLI / TUI / doctor / mcp-serve
├── packages/
│   └── ui/                # React 19 + Vite web app, iOS-style PWA, Service Worker, Vitest & Playwright E2E
├── apps/
│   ├── desktop/           # Tauri window around `eomarad`, and the installers for macOS and Windows
│   └── vscode/            # VS Code extension (agent, inline review comments, fixes, embedded app)
├── examples/              # A LangGraph agent that searches a Knowledge collection over MCP
├── scripts/               # Local HTTPS (`https.sh`), Cloudflare Tunnel (`tunnel.sh`), engines (`engines.sh`)
└── docs/                  # Status (`STATUS.md`), iPhone setup (`PHONE.md`), feature GIFs (`assets/`)
```

---

## 🔒 Security by Design

- **Explicit cloud routing.** A selected or configured cloud model may send prompts off-device, including through Ollama cloud tags. Automatic fallback is restricted to enabled local Ollama models and returns `503` if none are available.
- **Untrusted input.** Prompt assembly uses `guard::wrap_untrusted` to delimit content such as attachments, web text and tool results. Rust enforces tool permissions and approvals.
- **Live Permission Enforcement**: Agent folder access (`read`/`write`, `cloud_allowed`) is re-verified from SQLite before planning and again after any approval wait. Sensitive paths (`~/.ssh`, `~/Library/**`, `.env*`, credentials, keys) are blocked from folder grants and stripped from `git_diff`.
- **Sandboxed Execution**: On macOS, agent commands run inside `sandbox-exec`, with no network access by default and clean process-group teardown. They ask first, except in **Auto** and **Turbo**: there, sandboxed commands without network run without a question, until the run has read text from outside. On Windows and Linux, agent commands require approval because the macOS sandbox is unavailable.
- **Profile isolation.** Resource handlers scope access to the authenticated user, including child resources resolved through an owned parent. Missing and foreign resources return `404`.
- **No Private Data in Service Worker**: The PWA service worker caches only static app shell assets, never `/api/` responses.

See [SECURITY.md](SECURITY.md) for the full threat model and known limitations.

---

## 🛠 Development & Testing

> **Important:** Never run tests against `~/.local/share/eomara`. Always isolate with `EOMARA_DATA` and a separate `EOMARA_PORT`.

```bash
# Rust formatting, lints, unit & API integration tests (no cloud keys needed)
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Web unit tests & production build (Node >= 22.12)
cd packages/ui
npm ci --ignore-scripts
npm test
npm run build

# Full Chrome E2E suite (desktop + 390x844 phone viewports, isolated temp data & fake model)
npm run e2e
```

---

## 📚 Documentation

- [ARCHITECTURE.md](ARCHITECTURE.md) — Implemented Rust architecture, HLD, and indexed low-level sequences
- [CHANGELOG.md](CHANGELOG.md) — Notable changes and release history
- [docs/STATUS.md](docs/STATUS.md) — Detailed feature matrix, setup recipes, and known limits
- [docs/KNOWLEDGE_AND_PILOT_GUIDE.md](docs/KNOWLEDGE_AND_PILOT_GUIDE.md) — How to use Knowledge and Pilot, with questions and answers
- [docs/architecture/](docs/architecture/README.md) — Draw.io system and use-case diagrams
- [docs/KNOWLEDGE_AND_PILOT.md](docs/KNOWLEDGE_AND_PILOT.md) — Their design: HLD, LLD with sequence diagrams, choices and threats
- [docs/PHONE.md](docs/PHONE.md) — Running Eomara AI on iPhone over local HTTPS, Cloudflare Tunnel, or Tailscale
- [SECURITY.md](SECURITY.md) — Security model, threat boundaries, and hardening details
- [OBSERVABILITY.md](OBSERVABILITY.md) — OpenTelemetry tracing and local diagnostics
- [AGENTS.md](AGENTS.md) — Engineering conventions and architectural invariants

---

## 🤝 Contributing

Contributions are welcome — bug fixes, tests, documentation, cross-platform fixes (Windows/Linux), and new features.

1. **Read the guide:** See [CONTRIBUTING.md](CONTRIBUTING.md) for local setup, coding rules, and testing requirements, and [AGENTS.md](AGENTS.md) for core architectural invariants.
2. **Start with an issue:** For bug reports or feature proposals, use the [issue templates](https://github.com/ekanatha-urivakili/eomaraai/issues/new/choose). For larger changes, open an issue first to discuss scope.
3. **Fork, branch, and test:**
   ```bash
   git checkout -b feat/short-description
   cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
   cd packages/ui && npm test && npm run build
   ```
   Never run tests against `~/.local/share/eomara` — always isolate with `EOMARA_DATA` and a separate `EOMARA_PORT`.
4. **Open a pull request:** Keep PRs focused, include a test for bug fixes, and fill out the [PR checklist](.github/PULL_REQUEST_TEMPLATE.md).

**Reporting security issues:** Please **do not** open a public issue for security vulnerabilities. Report them privately via [GitHub Security Advisories](https://github.com/ekanatha-urivakili/eomaraai/security/advisories/new) and review [SECURITY.md](SECURITY.md) for the threat model and boundaries.

---

## 📜 Code of Conduct

This project follows the [Contributor Covenant Code of Conduct](CODE_OF_CONDUCT.md) (v2.1). By participating in issues, pull requests, or discussions, you agree to uphold a welcoming, respectful, and harassment-free environment.

---

## 🙏 Open-Source Projects & Libraries

Eomara AI builds on outstanding open-source software:

- **[Ollama](https://ollama.com)** — Local LLM inference and model management
- **[whisper.cpp](https://github.com/ggml-org/whisper.cpp)** — Fast local speech-to-text powering voice dictation in the Web App and PWA (`/api/voice/transcriptions`)
- **[Axum](https://github.com/tokio-rs/axum) & [Tokio](https://tokio.rs)** — High-performance async Rust HTTP/SSE server
- **[SQLite](https://www.sqlite.org/) (`rusqlite`)** — Embedded single-file local database
- **[text-splitter](https://crates.io/crates/text-splitter)** — Cuts documents at headings, paragraphs and sentences for Knowledge
- **[xa11y](https://crates.io/crates/xa11y)** — One interface to the accessibility trees of macOS, Windows and Linux for Pilot
- **[Tree-sitter](https://tree-sitter.github.io/tree-sitter/)** — AST symbol parsing for Rust, TypeScript, JavaScript, Python, and Go
- **[Model Context Protocol (`rmcp`)](https://modelcontextprotocol.io)** — Standard tool-server client & server protocol
- **[Ratatui](https://ratatui.rs) & [Crossterm](https://github.com/crossterm-rs/crossterm)** — Interactive terminal UI (`eomara chat`)
- **[React 19](https://react.dev) & [Vite](https://vite.dev)** — Web App and iOS/Desktop PWA frontend
- **[Tauri](https://tauri.app)** — Native macOS and Windows desktop app wrapper
- **[Mermaid](https://mermaid.js.org)** — Live architecture and sequence diagram rendering
- **[Playwright](https://playwright.dev) & [Vitest](https://vitest.dev)** — End-to-end browser and unit testing
- **[Projects First Agent Skills](https://github.com/ekanatha-urivakili/projects-first-agent-skills)** — Structured requirements, guardrails, and engineering agent skills used to build Eomara AI

---

## 📄 License

Licensed under the [MIT License](LICENSE).
