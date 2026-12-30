<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="packages/ui/public/icons/logo-dark.svg">
    <img src="packages/ui/public/icons/logo-light.svg" alt="Eomara AI" width="420">
  </picture>
</p>

<h1 align="center">Eomara AI</h1>

<p align="center">
  <b>Your own AI for chat, code, documents and the apps of your computer. On your computer.</b><br>
  Local models by default, with <a href="https://ollama.com">Ollama</a>. Claude, OpenAI and Gemini when you choose them.<br>
  One Rust program with SQLite inside. No Docker, no database server, no account with us.<br>
  Free and open source.
</p>

<p align="center">
  <a href="#download"><img src="https://img.shields.io/badge/Download_for_Mac-Apple_silicon-111827?style=for-the-badge&logo=apple&logoColor=white" alt="Download for Mac with Apple silicon"></a>
  <a href="#download"><img src="https://img.shields.io/badge/Download_for_Windows-10_and_11-2563eb?style=for-the-badge" alt="Download for Windows 10 and 11"></a>
  <a href="#pwa"><img src="https://img.shields.io/badge/iPhone_and_iPad-Install_from_Safari-7c3aed?style=for-the-badge&logo=safari&logoColor=white" alt="Install on iPhone and iPad from Safari"></a>
</p>

<p align="center">
  <img src="docs/assets/hero.jpg" alt="Eomara AI in three places: a chat with a diagram on the web, Pilot waiting for an answer before it sends a mail, and the app on a phone" width="100%">
</p>

<p align="center">
  <a href="#features"><b>What you can do</b></a> ·
  <a href="#download"><b>Download</b></a> ·
  <a href="#pilot"><b>Pilot and voice</b></a> ·
  <a href="#agents"><b>Agents</b></a> ·
  <a href="#knowledge"><b>Knowledge</b></a> ·
  <a href="#pwa"><b>iPhone and iPad</b></a> ·
  <a href="#apps"><b>Every app</b></a> ·
  <a href="#quickstart"><b>Get started</b></a> ·
  <a href="#architecture"><b>Architecture</b></a> ·
  <a href="#security"><b>Security</b></a> ·
  <a href="#documentation"><b>Documents</b></a> ·
  <a href="CHANGELOG.md"><b>Changelog</b></a>
</p>

<p align="center">
  <a href="https://github.com/ekanatha-urivakili/eomaraai/releases/latest"><img alt="Version" src="https://img.shields.io/github/v/release/ekanatha-urivakili/eomaraai?label=version&color=2563eb"></a>
  <img alt="macOS 13 or newer" src="https://img.shields.io/badge/macOS-13%2B-black">
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4">
  <a href="docs/PHONE.md"><img alt="PWA for iOS and desktop" src="https://img.shields.io/badge/PWA-iOS%20%26%20Desktop-2563eb"></a>
  <a href="Cargo.toml"><img alt="Rust edition 2024" src="https://img.shields.io/badge/Rust-Edition%202024-orange"></a>
  <a href="packages/ui/package.json"><img alt="React 19" src="https://img.shields.io/badge/React-19-61dafb"></a>
  <a href="docs/STATUS.md"><img alt="MCP client and server" src="https://img.shields.io/badge/MCP-Client%20%26%20Server-7c3aed"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue"></a>
</p>

## What is Eomara AI?

A chat in one browser tab, a coding agent in another, a search over your documents somewhere else, and each one sends your words to its own cloud.

**Eomara AI puts them in one app that runs on your computer.**

Ask a question and get an answer with diagrams. Give an agent a folder and look at each change before it is written. Put your PDFs into a collection and get answers that name their source. Say “Open Notes and write a shopping list”, and it is done. Then pick up your phone and go on there.

One small engine, `eomarad`, does the work. The web app, the PWA, the desktop app, VS Code, the command line and the terminal app all talk to it, so your chats and tasks are the same in each.

<table>
<tr>
<td width="25%" valign="top">

**🏠 Local first**<br>
Chats use Ollama on your computer. A saved key alone never moves a chat to a cloud: you choose the model.

</td>
<td width="25%" valign="top">

**📦 One program**<br>
A Rust binary with SQLite inside. Installers for [Mac and Windows](#download).

</td>
<td width="25%" valign="top">

**✋ You decide**<br>
Agents see only the folders you open. Edits can be undone, and Pilot asks before it sends, deletes or buys.

</td>
<td width="25%" valign="top">

**🖥 Every app**<br>
Web, PWA, desktop, VS Code, command line and terminal, on [one engine](#apps).

</td>
</tr>
</table>

> **Know what leaves your computer.** A cloud model gets your prompt. That means Claude, OpenAI, Gemini, and also Ollama models tagged `-cloud` or `:cloud`. [Security](#security) has the details.

---

<a name="features"></a>

# What you can do

Each picture leads to its part below, and each part has a video. All of them show the real app with made-up data and prepared answers.

<table>
<tr>
<td width="50%" valign="top">
<a href="#chat"><img src="docs/assets/web-chat.jpg" alt="A chat with a diagram"></a><br>
<b><a href="#chat">💬 Chat</a></b><br>
Answers with their thinking, code, and live diagrams that you can edit.
</td>
<td width="50%" valign="top">
<a href="#pilot"><img src="docs/assets/web-pilot.jpg" alt="Pilot asks before it presses Send"></a><br>
<b><a href="#pilot">🎙️ Pilot and voice</a></b><br>
Say or type what to do, and it operates your apps, one step at a time.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="#agents"><img src="docs/assets/web-agents.jpg" alt="An agent works on a project"></a><br>
<b><a href="#agents">🤖 Coding agents</a></b><br>
One agent on one folder, with changes that you see and can undo.
</td>
<td width="50%" valign="top">
<a href="#teams"><img src="docs/assets/web-team.jpg" alt="The board of a team"></a><br>
<b><a href="#teams">👥 Teams</a></b><br>
Several agents on one goal, with a board, tests and a second look.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="#workflow"><img src="docs/assets/web-workflow.jpg" alt="A task in three stages"></a><br>
<b><a href="#workflow">🧭 Plan, work, check</a></b><br>
For large tasks: one plans, one works, one checks.
</td>
<td width="50%" valign="top">
<a href="#review"><img src="docs/assets/web-code-review.jpg" alt="A finding with its fix"></a><br>
<b><a href="#review">🔍 Code review</a></b><br>
Findings at real changed lines, with fixes that can be undone.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="#knowledge"><img src="docs/assets/web-knowledge.jpg" alt="An answer with sources"></a><br>
<b><a href="#knowledge">📚 Knowledge</a></b><br>
Answers from your own documents, with numbered sources.
</td>
<td width="50%" valign="top">
<a href="#effort"><img src="docs/assets/web-effort.jpg" alt="The menu for model and effort"></a><br>
<b><a href="#effort">🎚 Effort</a></b><br>
Choose how much work goes into an answer.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="#create"><img src="docs/assets/web-create.jpg" alt="Create Studio"></a><br>
<b><a href="#create">🎨 Create Studio</a></b><br>
Pictures, GIFs, short videos and carousels, made locally.
</td>
<td width="50%" valign="top">
<a href="#tools"><img src="docs/assets/web-space-mcp.jpg" alt="Tool servers"></a><br>
<b><a href="#tools">🔌 Space and tool servers</a></b><br>
Folders, documents, and other apps over MCP.
</td>
</tr>
</table>

Also inside: **architecture documents** with HLD, LLD, data model and phases, saved as Markdown or PDF. **Memory** that you can read, change and delete. **Handing on** an answer, a task or a review to an agent. **Plans** with several steps, and tasks on a schedule.

---

<a name="download"></a>

# Download

This page follows the source on `main`. The installer links point to the latest published release. Check the release notes for the features in that build.

| Your computer | Installer |
|---|---|
| **Mac** with Apple silicon (M1 or newer), macOS 13 or newer | [**EomaraAI-macOS-arm64.dmg**](https://github.com/ekanatha-urivakili/eomaraai/releases/latest/download/EomaraAI-macOS-arm64.dmg) |
| **Windows** 10 or 11, 64-bit Intel or AMD | [**EomaraAI-Windows-x64-setup.exe**](https://github.com/ekanatha-urivakili/eomaraai/releases/latest/download/EomaraAI-Windows-x64-setup.exe) |

[All releases](https://github.com/ekanatha-urivakili/eomaraai/releases) · [Checksums (SHA-256)](https://github.com/ekanatha-urivakili/eomaraai/releases/latest/download/SHA256SUMS.txt). There is no installer for Macs with Intel, Windows on ARM or Linux. Build from source there, as in [Quickstart](#quickstart).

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

---

<a name="chat"></a>

# 💬 Chat

Answers stream in with their thinking folded away, highlighted code, and live Mermaid and draw.io diagrams. Branch a chat, answer again, attach documents and pictures, dictate, and search by meaning. Delete any single message for good, yours or a reply, even while an answer is being written.

<p align="center">
  <a href="docs/assets/web-chat.mp4"><img src="docs/assets/web-chat.jpg" alt="A chat about how a request travels, with a diagram" width="100%"></a><br>
  <sub><a href="docs/assets/web-chat.mp4">▶ Watch the video</a></sub>
</p>

- **Architecture documents.** Ask for the architecture of a system and get HLD, LLD with numbered sequence diagrams, data model, APIs and phases, in a live preview beside the chat. Save it as **Markdown** or **PDF**, and change any diagram with the drawing surface of **draw.io**.
- **Memory you control.** Facts that you tell it (`/remember`) and matching parts of earlier chats help in new ones. Everything is listed, editable and local, and cloud models get none of it unless you say so.
- **Hand on a result.** Below an answer, a finished task or a review, press **Continue with an agent**. The agent asks before every change, and text from a locked folder or collection stays away from cloud models.

<a name="effort"></a>

## 🎚 Effort: how much work goes into an answer

Open the menu beside the message box, choose a model, and choose its effort. A quick question needs little, a hard one deserves more time.

<p align="center">
  <a href="docs/assets/web-effort.mp4"><img src="docs/assets/web-effort.jpg" alt="Choosing a model and its effort, and the answer with its thinking" width="100%"></a><br>
  <sub><a href="docs/assets/web-effort.mp4">▶ Watch the video</a></sub>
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

---

<a name="pilot"></a>

# 🎙️ Pilot: operate your computer by voice or text

Say “Open Notes”, and it opens. Speech is turned into text on your computer, and simple requests need no model. Pilot reads what apps tell a screen reader, and works one step at a time under rules that the Rust engine enforces. It is off until you switch it on, and it takes no pictures of your windows unless you allow that.

<p align="center">
  <a href="docs/assets/voice-control.mp4"><img src="docs/assets/voice-control.jpg" alt="A spoken conversation with Pilot on its live screen" width="100%"></a><br>
  <sub><a href="docs/assets/voice-control.mp4">▶ Watch the video</a> with sound: open Notes, write a note, and a mail that is not sent because the answer is no</sub>
</p>

## The live screen

**Open Live screen** on the Pilot page fills the window with one field of particles. Its shape and colour, and the words below it, say what Pilot does: idle, listening, thinking, working, speaking, or waiting for you. The microphone, **Keep listening**, **Type** and **Stop** stay at the bottom, and a question always keeps **Yes** and **No** in view. With reduced motion, a calm picture takes the place of the particles.

<table>
<tr>
<td width="62%" valign="top">
<a href="docs/assets/web-pilot.mp4"><img src="docs/assets/web-pilot.jpg" alt="The live screen of Pilot, which waits for an answer before it presses Send"></a><br>
<sub><b>The live screen.</b> <a href="docs/assets/web-pilot.mp4">▶ Watch the video</a></sub>
</td>
<td width="38%" valign="top">
<a href="docs/assets/pilot-small.mp4"><img src="docs/assets/pilot-small.jpg" alt="The small Pilot window with a question"></a><br>
<sub><b>The small window</b> of the desktop app, <b>Ctrl+Alt+P</b>. <a href="docs/assets/pilot-small.mp4">▶ Watch the video</a></sub>
</td>
</tr>
</table>

## Start in four steps

1. Get voice input once, about 0.2 GB, then start the app:

   ```bash
   bash scripts/engines.sh voice
   ```

   ```bash
   ./start.sh
   ```

2. On the same computer, open **[localhost:5310/app/pilot](http://localhost:5310/app/pilot)** (**Pilot** in the sidebar, or **All tools → Pilot**) and press **Practise first**. Its apps are pretend, so nothing real happens, and it cannot open VS Code, Chrome or a real website.
3. Press the round **microphone** button and say “Open Notes”. It opens at once. Then say “Press Save”. Now it asks whether it may use Notes: answer with “yes”. The browser asks once whether the page may use the microphone. Switch on **Keep listening** to go on talking without pressing again.
4. For your real apps, switch **Practice computer** off. Opening apps and websites works at once. For pressing and writing in them, a Mac has to allow the app that runs Eomara AI under **System Settings → Privacy & Security → Accessibility**, and from macOS 26 on also under **Screen & System Audio Recording**. Pilot takes no pictures unless you switch that on. Then start Eomara AI again.

## What you can say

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

## Switch it on or off, and choose what it asks

| | |
|---|---|
| Web and desktop app | The switch beside **Pilot** in the sidebar, or **Settings → Voice & Pilot**. While it works, a bar on every page has **Stop Pilot** |
| Command line | `eomara pilot on`, `off`, `stop`, `listen` (talk to it), `tell` (say more while it works), and in `eomara chat` `/pilot on`, `off`, `stop`, `tell` |
| Desktop app | **Ctrl+Alt+P** opens a small Pilot window on top of your apps. A frame shows what it is about to use. **Stop Pilot** and **Turn off Pilot** are in the menu bar |
| On a Mac | It waits while you use the mouse or keyboard. Esc twice stops it |
| Apps and websites that you name | **Settings → Voice & Pilot → Opening apps and websites**: **Without asking** or **Ask first**. In the terminal: `eomara pilot set opening ask`, or `free` |
| Your way of working | **Settings → Voice & Pilot**: instructions, notes that it remembers, pace, the frame, and pictures of windows (off at first) for apps that tell screen readers nothing |

Sending, deleting, buying and accepting always need a press of the button, because anybody in the room can say “yes”. Pilot can open terminals, code editors, password managers and settings when you say so, but does not look into them or work in them. **Full Control mode**, which is off at first, lets it work in terminals, code editors and settings, and each step that changes something there needs a press. A phone that is signed in can answer the questions and stop Pilot.

The videos are recordings of the practice computer in Chrome. The voices are made by the system, the real Whisper heard the requests, and the steps of the model were prepared. On a Mac, opening real apps and websites was tried, and working **inside** TextEdit, Firefox and Safari, where some steps failed first and were repaired. It was also tried on Linux, and **not on Windows**. [Status](docs/STATUS.md) has the details. The [guide](docs/KNOWLEDGE_AND_PILOT_GUIDE.md#control-your-computer-by-voice) has all steps, and what to do when something does not work.

---

<a name="agents"></a>

# 🤖 Coding agents

Open a project folder for reading, or for reading and writing. An agent reads the code, makes a plan, shows each change as a diff, and runs your tests. On a Mac its commands run in the sandbox of the system. Its edits can be undone.

<p align="center">
  <a href="docs/assets/web-agents.mp4"><img src="docs/assets/web-agents.jpg" alt="A coding agent works on a project folder" width="100%"></a><br>
  <sub><a href="docs/assets/web-agents.mp4">▶ Watch the video</a></sub>
</p>

| Way of working | What it means |
|---|---|
| **Ask first** | Every change waits for you |
| **Accept edits** | Changes to files are applied, commands wait |
| **Plan first** | It reads and plans, and changes nothing |
| **Auto** | Edits and safe commands in the sandbox go on without a question |
| **Turbo** | The fewest stops |

An agent can ask you when a goal can mean different things, and shows its plan while it works. Write to it at any time, or say why when you refuse an action, and it takes that into account. It can suggest a note about the project, which later tasks use only after you keep it. Set a limit for tokens with **Stop after** or `eomara ask --max-tokens`. When it ends, the engine lists what was really changed and run, whatever the model says. Tasks run side by side, in a git worktree of their own if you like, or on a schedule.

<a name="workflow"></a>

## 🧭 Plan, work, check

One agent reads the folder and makes a plan. The agent that you chose does the work. When it changed files, a third agent reads them and lists what is wrong, and the second one corrects it. You see each stage, the plan and the check. The helpers can only read, and your approvals stay as you set them. It takes about three times as long, so keep it for large tasks.

<p align="center">
  <a href="docs/assets/web-workflow.mp4"><img src="docs/assets/web-workflow.jpg" alt="A task that is planned, done and checked by three agents" width="100%"></a><br>
  <sub><a href="docs/assets/web-workflow.mp4">▶ Watch the video</a></sub>
</p>

Tick **Plan, work, check** in Agents, choose it from the effort menu of a chat, switch it on in the **`+`** menu of VS Code, or use `eomara ask --workflow "…"` and `/workflow …` in the terminal.

<a name="teams"></a>

## 👥 Teams: several agents on one goal

Write what you want. A model splits it into tasks, and you change the plan or write the tasks yourself. Each agent works in its own copy of the project. The engine runs your tests, a second agent reads each change, and only good work is put together. Your folder stays as it is until you take the result, or make a branch with one commit for each task.

<p align="center">
  <a href="docs/assets/web-team.mp4"><img src="docs/assets/web-team.jpg" alt="A team: a goal, the plan, the board, the result, and a branch with one commit for each task" width="100%"></a><br>
  <sub><a href="docs/assets/web-team.mp4">▶ Watch the video</a></sub>
</p>

| App | Where |
|---|---|
| Web app, desktop app, PWA | **Agents → Team**. Questions of agents come first, and a notification opens them |
| VS Code | **Eomara AI: Give a Team a Goal**, the list in the sidebar, and the status bar |
| Command line | `eomara team "…"`, `eomara team watch`, `eomara team take`, `eomara team branch` |
| Terminal app | `/team Add vouchers to the shop`, and `/team` for the board |

It needs a git repository. Tasks with a local model run one after the other, because one model fills the memory of a normal Mac. With a cloud model three run at once. A team uses clearly more tokens than one agent, so keep it for work with several parts. With a small local model, one agent with **Plan, work, check** was faster and more reliable in our first tests, so use a large model for teams, or write the tasks yourself. A team never commits, pushes or opens a pull request by itself.

<a name="review"></a>

## 🔍 Code review

Review uncommitted changes or a branch. A finding is shown only when its lines really exist in the diff. Apply a fix with one click, go back at any time, and export SARIF.

<p align="center">
  <a href="docs/assets/web-code-review.mp4"><img src="docs/assets/web-code-review.jpg" alt="A finding of the code review with its fix" width="100%"></a><br>
  <sub><a href="docs/assets/web-code-review.mp4">▶ Watch the video</a></sub>
</p>

## 🐙 GitHub for a time you choose

Connect GitHub and open a repository for 1 hour to 30 days; the key is erased when the time is over. Agents learn the working style, write unit, integration and Playwright tests, and commit, push and open pull requests, each after your approval. Review pull requests with the model you pick, and send the findings you agree with. The licence of a repository is explained when you open it.

---

<a name="knowledge"></a>

# 📚 Knowledge: answers from your documents

Group PDFs, Office files, folders, and notes into a collection under **All tools → Knowledge**, then pick it with the book button beside any chat. Hybrid keyword + semantic search finds the relevant passages, cites each statement with clickable `[1]` badges that open the exact passage, marks unsupported claims, and abstains without calling a model when nothing fits. Expose any collection to external agents (including LangGraph) via `eomara mcp-serve --knowledge NAME`.

<p align="center">
  <a href="docs/assets/web-knowledge.mp4"><img src="docs/assets/web-knowledge.jpg" alt="An answer from documents, with numbered sources" width="100%"></a><br>
  <sub><a href="docs/assets/web-knowledge.mp4">▶ Watch the video</a></sub>
</p>

---

<a name="create"></a>

# 🎨 Create Studio

Make pictures, style transfers, remixes, looping GIFs and short videos on your computer, and 1080×1350 slides in **Carousel Studio**, which can publish with Buffer if you connect it.

<p align="center">
  <a href="docs/assets/web-create.mp4"><img src="docs/assets/web-create.jpg" alt="Create Studio and Carousel Studio" width="100%"></a><br>
  <sub><a href="docs/assets/web-create.mp4">▶ Watch the video</a></sub>
</p>

---

<a name="tools"></a>

# 🔌 Space, tool servers and models

Keep folders and documents in **Space**. Connect **MCP tool servers** from a catalog, with a sign-in or your own, and choose allow, ask or block for each tool. Other editors can use Eomara AI as a server with `eomara mcp-serve`. Download Ollama models in the app, and choose one each for chats, coding, reviews, thinking and design.

<p align="center">
  <a href="docs/assets/web-space-mcp.mp4"><img src="docs/assets/web-space-mcp.jpg" alt="Space and the tool servers" width="100%"></a><br>
  <sub><a href="docs/assets/web-space-mcp.mp4">▶ Watch the video</a></sub>
</p>

<a name="settings"></a>

## ⚙️ Settings, usage and wellbeing

Press the gear at the foot of the sidebar, or <kbd>⌘</kbd> <kbd>,</kbd>. On a phone: **☰**, then the gear.

<p align="center">
  <a href="docs/assets/web-settings.mp4"><img src="docs/assets/web-settings.jpg" alt="The settings, with a search over all of them" width="100%"></a><br>
  <sub><a href="docs/assets/web-settings.mp4">▶ Watch the video</a></sub>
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

---

<a name="pwa"></a>

# 📱 iPhone, iPad and the installed web app

<p align="center">
  <a href="docs/assets/pwa-phone.mp4"><img src="docs/assets/phones.jpg" alt="Four screens on a phone: a chat, Code, Artifacts, and a question of Pilot" width="100%"></a><br>
  <sub><a href="docs/assets/pwa-phone.mp4">▶ Watch the video</a></sub>
</p>

Install the web app from Safari or Chrome, with no app store. On a small screen there is a floating bar at the bottom with **Chat**, **Projects**, **Code** and **Artifacts**. Everything else is behind **☰**. The app starts offline, and never keeps your private data in its cache.

- **Your phone as the safety switch**: when Pilot works at the Mac, its questions show up on the phone too. Answer them there, or switch Pilot off.
- **What stays at the computer**: connecting GitHub, the VS Code extension and command line, the terminal, and requests to Pilot work only at `http://localhost:5310/app/` on the computer itself. At any other address, those pages show a link that leads there.
- **Install on Mac**: Open `http://localhost:5310/app/` in Safari (`File → Add to Dock`) or Chrome (address-bar install icon).
- **Install on iPhone (Home Wi-Fi)**: Run `bash scripts/https.sh` to create a local, host-constrained CA certificate, AirDrop `ca.crt` to your iPhone, and add to Home Screen.
- **Access Anywhere**: Use `bash scripts/tunnel.sh https://chat.example.com` (Cloudflare Tunnel + Cloudflare Access) or `tailscale serve --bg 5310`. See [docs/PHONE.md](docs/PHONE.md) for step-by-step instructions.

The pictures are from Chrome with the size and edges of an iPhone. The present design was not tried on a real iPhone yet.

---

<a name="apps"></a>

# 🖥 Every app

<a name="desktop"></a>

## Desktop app

The whole app in a window of its own, for macOS and Windows, with the engine inside. **Settings → App** has what a browser cannot do: start at login, an icon in the menu bar, a shortcut that opens the app from anywhere, a question where to save each download, and a computer that stays awake while an agent works. **Ctrl+Alt+P** opens the small Pilot window on top of your other apps.

<p align="center">
  <a href="docs/assets/desktop-app.mp4"><img src="docs/assets/desktop-app.jpg" alt="The desktop app with a chat, agents and settings" width="100%"></a><br>
  <sub><a href="docs/assets/desktop-app.mp4">▶ Watch the video</a></sub>
</p>

<a name="vscode"></a>

## VS Code

<p align="center">
  <a href="docs/assets/vscode-extension.mp4"><img src="docs/assets/vscode-extension.jpg" alt="The extension in the sidebar of VS Code" width="100%"></a><br>
  <sub><a href="docs/assets/vscode-extension.mp4">▶ Watch the video</a></sub>
</p>

A quiet sidebar inside VS Code, with one message box and three dropdowns, for the mode, the model and the effort:
- **Mode dropdown** — **Chat** (changes nothing), **Ask first**, **Accept edits**, **Plan**, **Auto** (autonomous edits + safe sandboxed commands), and **Turbo** (fewest stops), each with one line that says what it may do
- **Model dropdown** — models on this computer, and cloud models (`anthropic/`, `openai/`, `gemini/`) under a heading that says your code is sent there
- **Effort dropdown** — the levels of the chosen model, or as set in the app
- **`+` menu** — upload files or images, mention a workspace file, send the open file along, choose a **Knowledge** collection (**Answer from your documents**, with inline numbered sources and warnings), and **Plan, work, check** for a large task. Drag-and-drop, paste and `@` work too (secret files like `.env` and `*.pem` are blocked)
- **Copy or delete each message** — a deleted message is gone for good, and the rest of the chat stays
- **Documents and memory** — `/design-doc` writes an architecture document that opens as a Markdown file or is saved as PDF, and `/remember` keeps a fact for later
- **Inline Code Review** — line-pinned findings, Problems panel diagnostics, one-click suggested fix, and side-by-side proposed diffs

VS Code gives no sidebar access to the microphone, so voice dictation works in the web app and the PWA, not here.

<a name="cli"></a>

## Command line and terminal app

Chat, agents, teams, reviews, Knowledge and Pilot from your terminal. `eomara chat` is a full-screen app with `/auto`, `/turbo`, `/workflow`, `/team`, `/effort`, `/knowledge`, `/pilot`, `/attach`, `/review` and `/model`. The other commands fit into scripts. [Get started](#quickstart) has examples.

<p align="center">
  <a href="docs/assets/cli-tui.mp4"><img src="docs/assets/cli-tui.jpg" alt="The command line and the terminal app" width="100%"></a><br>
  <sub><a href="docs/assets/cli-tui.mp4">▶ Watch the video</a></sub>
</p>

## Videos to share

Short films with a title at the start and the end:

| App | Format |
|---|---|
| [▶ Web app](docs/assets/social-web-app.mp4) | Landscape |
| [▶ Desktop app](docs/assets/social-desktop-app.mp4) | Landscape |
| [▶ Phone](docs/assets/social-mobile-pwa.mp4) | Portrait |
| [▶ VS Code](docs/assets/social-vscode-extension.mp4) | Landscape |
| [▶ Command line and terminal](docs/assets/social-cli-tui.mp4) | Landscape |
| [▶ Pilot by voice](docs/assets/voice-control.mp4) | Landscape, with sound |

---

<a name="quickstart"></a>

# Get started

This builds Eomara AI from its source. For the finished app, see [Download](#download).

## What you need
- **macOS** (Apple Silicon recommended), or Windows 10/11 for the desktop app. Commands of agents have a sandbox only on macOS
- **[Rust](https://rustup.rs/)** (Edition 2024)
- **Node.js >= 22.12** (for building the React web app)
- **[Ollama](https://ollama.com)** running locally with at least one model (e.g., `ollama pull qwen3.5:4b`)

## Start everything with one command

```bash
git clone https://github.com/ekanatha-urivakili/eomaraai.git
cd eomaraai
./start.sh
```

Open **[http://localhost:5310/app/](http://localhost:5310/app/)** — it opens without a sign-in on this computer. Under **All tools → Security** you can add your email address, a lock with Touch ID, Windows Hello or a password, and pair a phone. Remote browsers need a session. The default data directory is `~/.local/share/eomara` on macOS and Linux or `%LOCALAPPDATA%\EomaraAI\data` on Windows. `EOMARA_DATA` overrides it.

## Command line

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

## More ways in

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
| **Installers (`.dmg` on a Mac, setup `.exe` on Windows)** | [Download](#download), or build them with `sh apps/desktop/build.sh` |
| **Architecture document** | `eomara design "a booking system" --save design.pdf` |
| **Folder for two hours** | `eomara folder add --hours 2 .` |
| **Agent in the Terminal (Auto / Turbo / Plan)** | `eomara ask --agent engineer --mode auto "Add a dark theme"` |
| **Large task: plan, work, check** | `eomara ask --effort high --workflow "Add a dark theme"` |
| **Local Picture & Voice Engines (Whisper)** | `bash scripts/engines.sh`, or only voice with `bash scripts/engines.sh voice` |

---

<a name="architecture"></a>

# Architecture

## High-level design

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

## Low-level design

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

## Repository layout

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
└── docs/                  # Status (`STATUS.md`), iPhone setup (`PHONE.md`), pictures and videos (`assets/`)
```

---

<a name="security"></a>

# Security

- **Explicit cloud routing.** A selected or configured cloud model may send prompts off-device, including through Ollama cloud tags. Automatic fallback is restricted to enabled local Ollama models and returns `503` if none are available.
- **Untrusted input.** Prompt assembly uses `guard::wrap_untrusted` to delimit content such as attachments, web text and tool results. Rust enforces tool permissions and approvals.
- **Live Permission Enforcement**: Agent folder access (`read`/`write`, `cloud_allowed`) is re-verified from SQLite before planning and again after any approval wait. Sensitive paths (`~/.ssh`, `~/Library/**`, `.env*`, credentials, keys) are blocked from folder grants and stripped from `git_diff`.
- **Sandboxed Execution**: On macOS, agent commands run inside `sandbox-exec`, with no network access by default and clean process-group teardown. They ask first, except in **Auto** and **Turbo**: there, sandboxed commands without network run without a question, until the run has read text from outside. On Windows and Linux, agent commands require approval because the macOS sandbox is unavailable.
- **Profile isolation.** Resource handlers scope access to the authenticated user, including child resources resolved through an owned parent. Missing and foreign resources return `404`.
- **No Private Data in Service Worker**: The PWA service worker caches only static app shell assets, never `/api/` responses.

See [SECURITY.md](SECURITY.md) for the full threat model and known limitations.

---

<a name="development"></a>

# Development and testing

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

The pictures and videos of this page are made with `node scripts/record-media.mjs`. Its first lines say what it needs.

---

<a name="documentation"></a>

# Documents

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

<a name="contributing"></a>

# Contributing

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

# Code of conduct

This project follows the [Contributor Covenant Code of Conduct](CODE_OF_CONDUCT.md) (v2.1). By participating in issues, pull requests, or discussions, you agree to uphold a welcoming, respectful, and harassment-free environment.

---

# Built with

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

# License

Licensed under the [MIT License](LICENSE).
