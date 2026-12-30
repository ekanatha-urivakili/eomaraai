# Status, 26 December 2026

## Start

```bash
./start.sh
```

Then open <http://localhost:5310/app/>. The first account that you create is the administrator. Data is in `~/.local/share/eomara`. The app was called EminentAI until December 2026: the first start moves the data of that time from `~/.local/share/eminent`, and you stay signed in in the browser. If you put the earlier desktop app into Applications, quit it and move it to the bin. The earlier app on port 5210 is separate and was not touched.

For the command line, use `./target/release/eomara --help`.

**Claude, OpenAI and Gemini:** All tools, Models and keys, or put `ANTHROPIC_API_KEY=`, `OPENAI_API_KEY=` or `GEMINI_API_KEY=` in `~/.local/share/eomara/keys.env`. Cloud models appear in the model menu. A project folder is locked to local models until you change that in Space.

**Chats of the earlier app:** there, open All tools, Your data, Export all chats. Here, open All tools, Your data, Import chats, and choose that file. Pictures are not in the file. The same file twice adds nothing.

**Chats of the first EminentAiAgent:** the first command only counts what it would bring over, and `--apply` stores it. The old database is only read.

```bash
./target/release/eomara import-first /path/to/eminentai.db --images /path/to/Generated_images
```

**Is everything all right?** This looks at every part and says what to do about a problem. It changes nothing.

```bash
./target/release/eomara doctor
```

**Buffer:** All tools, Tool servers, Connect. Then open a picture in a chat and press Post with Buffer.

**Tool servers (MCP):** All tools, Tool servers.

1. Search the list under “Connect an app” and press Connect. The window shows the address before anything is contacted. Most services then open their own sign-in page. Some need an access token, or an app that you register with them. The window says which, and links to their page about it.
2. Look at the tools. Each one follows the server, or gets its own choice: Allow, Ask or Block.
3. Press “Save and switch on”. Without another choice, agents ask before each call.

“Add” takes any other server: a web address, or a program on this computer, with or without secrets. “Look in other apps on this computer” lists the servers that Claude Desktop, Claude Code, VS Code, Cursor, Windsurf or Gemini CLI already use, as suggestions. Servers from before this version ask until you have looked at their tools once and saved.

**Search by meaning** needs a small embedding model, and none is installed yet. This downloads one from Ollama (some hundred megabytes), and the engine finds it by itself:

```bash
ollama pull embeddinggemma
```

**Mail** stays in the app, under All tools, Mail. Mailpit in Docker also catches it, at <http://localhost:5326>. Nothing reaches a real mailbox. `sh scripts/mail.sh off` stops it, and this starts it:

```bash
sh scripts/mail.sh on
```

To send mail to your real address instead, put these lines in `~/.local/share/eomara/keys.env` and restart:

```
EOMARA_SMTP_URL=smtps://user:password@smtp.example.com
EOMARA_MAIL_FROM=Eomara AI <you@example.com>
```

**Desktop app:** `sh apps/desktop/build.sh` builds it, and this opens it. It uses the engine that runs, or starts its own. Control, Option and E show and hide its window from anywhere. Settings, App has other keys, the start at login, the icon in the menu bar and where downloads go. The app takes a change within a few seconds.

```bash
open "apps/desktop/src-tauri/target/release/bundle/macos/Eomara AI.app"
```

**Installers for Mac and Windows:** the [newest release](https://github.com/ekanatha-urivakili/eomaraai/releases/latest) has the installers, with checksums, and the README says how to install them. The same script (`apps/desktop/build.sh`) makes them, with the engine, the web app and the VS Code extension inside. On a Mac the result is a `.dmg` for Macs with Apple silicon, in `apps/desktop/src-tauri/target/release/bundle/dmg`. On Windows, run it in Git Bash and take the setup `.exe` from `bundle/nsis`. macOS builds and uploads happen locally via `sh scripts/release-mac.sh`; the Windows workflow (`.github/workflows/installers.yml`) is triggered manually on demand and keeps its installer artifact for 14 days. Ollama is not inside. Install it from <https://ollama.com>, then download a model in the app under All tools, Models and keys.

**A new release:** raise the version in `Cargo.toml` (also in the `eomara-core` line of `crates/eomara-daemon/Cargo.toml`), in `apps/desktop` in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, and in `apps/vscode/package.json` (the extension has the version of the app, so that an update of the app renews it). When that is on `main`:

1. Build, verify, tag, and publish the macOS installer and VS Code extension locally:

```bash
sh scripts/release-mac.sh
```

2. Optionally, trigger the Windows-only release on demand for the same tag (use `--draft` in step 1 if you want to wait for Windows before publishing):

```bash
gh workflow run installers.yml --ref 1.4.0
```

Both `scripts/release-mac.sh` and `installers.yml` refuse a tag that does not name the version of the app or is not on `main`, never replace an already-published installer file, and merge checksums into `SHA256SUMS.txt`.

Every desktop app since 1.1.0 finds the new release by itself within six hours when its platform's installer is attached under the expected name (`EomaraAI-macOS-arm64.dmg` or `EomaraAI-Windows-x64-setup.exe`). The release also has `EomaraAI-VSCode.vsix`, for editors on a computer without the app. When it starts after an update, the app puts its extension into each editor with an older one, and the command `eomara` points into the app, so both are renewed with it.

When a Windows workflow run fails for a reason outside the code, run it again with `gh run rerun <id> --failed` or `gh workflow run installers.yml --ref <tag>`.

Neither installer is signed by a known publisher, because that needs paid accounts. So macOS and Windows warn before the first start. On a Mac, open System Settings, Privacy & Security, and press Open Anyway. On Windows, press More info, then Run anyway. Do this only with a file of a release of this repository or one that you built.

**Data on Windows** is in `%LOCALAPPDATA%\EomaraAI\data`.

**Effort:** in the menu beside the message box, choose Low, Medium, High, Extra or Max. A model shows only the levels that it has. Settings, Models & keys has the default, and one for each kind of work. In the terminal, this sets the default for all apps:

```bash
./target/release/eomara effort high
```

**A large task:** tick “Plan, work, check” in Agents. One agent plans, one works, and one checks the changes.

```bash
./target/release/eomara ask --agent engineer --mode auto --workflow "Add discounts to the invoices, with tests"
```

**Work together with an agent:** it can ask you a question, and shows its plan. Write to it while it works, or say why when you refuse an action. “Stop after” sets a limit for tokens. A note that it suggests is used by later tasks only after you press Keep. All notes of a folder are under Space, Notes.

```bash
./target/release/eomara ask --agent engineer --max-tokens 200000 "Add a greeting in the right language"
```

**Settings:** press the gear at the foot of the sidebar, or of the menu on a phone. “Find a setting” searches all of them.

**Agents like in other coding tools:** in Agents, choose Ask first, Accept edits or Plan first. A task can work in a separate git copy, and you take its changes when they are good. All tools, Project shows changes, commits, files and a terminal. More, Planned tasks starts an agent at a time of day while the app runs.

**Terminal:** this opens a chat, in which agents and reviews work too. Start it in a folder that agents may use.

```bash
./target/release/eomara chat
```

**Keychain, if you want it:** this moves the key that protects your stored keys from a file into the macOS keychain. macOS may ask you to allow it, and again after each new build, because the app is not signed with a developer account.

```bash
./target/release/eomara keychain on
```

**VS Code:** this installs the extension. Then run “Eomara AI: Review My Changes” or “Eomara AI: Open the Whole App in the Editor” from the Command Palette. In the editor tab you sign in once, as in any browser.

```bash
"/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code" --install-extension apps/vscode/eomara.vsix
```

The app can do this too: All tools, Editor and command line.

**Your own picture server:** `EOMARA_IMAGE_URL=http://127.0.0.1:1234` in `keys.env` takes pictures from an `sd-server` that you run. Prompts and photos go to that address.

**Install the web app:** in Chrome or Edge, use the install button in the address bar. In Safari, use File, Add to Dock.

**On your phone:** [PHONE.md](PHONE.md) has every step. At home, this makes a certificate that your Mac and your phone trust. macOS asks for your password. After the restart, every device on your Wi-Fi can open the sign-in page.

```bash
bash scripts/https.sh
```

Away from home, a Cloudflare Tunnel leads to the app. It needs a Cloudflare account and a domain there. Put your own address in place of the example:

```bash
bash scripts/tunnel.sh https://chat.example.com
```

Tailscale works too: `tailscale serve --bg 5310`, and its name in `EOMARA_HOSTS`. It is not on this Mac, so it was not tried.

**Picture and voice engines on another Mac:** they are on this one already. The script shows the sizes with `--help`, and checks every download against a fixed checksum. For voice dictation alone (about 140 MB, without the picture engine), pass `voice`:

```bash
bash scripts/engines.sh        # picture, video and voice engines
bash scripts/engines.sh voice  # voice dictation only
```

**Picture and voice engines on Windows and Linux:** the script is only for a Mac with Apple silicon. Put the files in place yourself and start the app again. The folder is `%LOCALAPPDATA%\EomaraAI\engine` on Windows, or the one that `EOMARA_ENGINE` names. The script has the address and the checksum of each model. Making pictures and videos there was not tried.

| For | Files in that folder |
|---|---|
| Pictures and videos | `bin/sd-server`, on Windows `bin\sd-server.exe` with the `.dll` files beside it, from [stable-diffusion.cpp](https://github.com/leejet/stable-diffusion.cpp/releases) |
| FLUX.2 klein | `models/diffusion_models/flux-2-klein-4b-Q4_0.gguf`, `models/vae/flux2-vae.safetensors`, `models/text_encoders/Qwen3-4B-Q4_K_M.gguf` |
| Z-Image Turbo | `models/diffusion_models/z_image_turbo-Q4_K.gguf`, `models/vae/ae.safetensors`, `models/text_encoders/Qwen3-4B-Q4_K_M.gguf` |
| Videos and GIFs | `models/diffusion_models/wan2.1_vace_1.3B_fp16.safetensors`, `models/text_encoders/umt5-xxl-encoder-Q4_K_S.gguf`, `models/vae_approx/taew2_1.safetensors`, `models/loras/wan_self_forcing_1.3B.safetensors`. For more than 5 seconds, and for sound and captions, also `ffmpeg` with libass, on the path or named in `EOMARA_FFMPEG` |
| Voice | `models/whisper/ggml-small-q5_1.bin`, and `whisper-cli` on the path or named in `EOMARA_WHISPER` |

**Gemma and MedGemma:** `gemma4:12b` and `medgemma2:e4b` are used when Ollama has them. All tools, Models and keys has a switch for each. Models larger than what 16 GB can hold well start switched off. A large model leaves the memory two minutes after its last answer, and “Free memory” does it at once.

```bash
./target/release/eomara models off gemma4:12b
```

**Memory:** `/remember` in a chat, or All tools, Memory. Three switches: facts about you, earlier chats, and whether cloud models get any of it (off).

**Architecture documents:** ask in a chat for an architecture with HLD, LLD and phases, or use `/design-doc`. The document opens at the side, and is saved as .md or PDF. In the terminal the diagrams of a PDF stay text, because only the app can draw them.

```bash
./target/release/eomara design "an e-commerce platform" --save design.md
```

**GitHub:** All tools, GitHub. Connect with a [fine-grained token](https://github.com/settings/personal-access-tokens/new) (Contents and Pull requests: read and write) or the sign-in of `gh`, and choose how long. Open a repository, or link a folder that you have. Then start an agent there, or review a pull request with any model.

**A folder for a limited time:** `eomara folder add --hours 2 .`, or choose the time in Space.

**In other editors:** any app that speaks MCP can use this agent's search, reading and code review of one folder, with the command `eomara mcp-serve --folder /path/to/project`, or search a Knowledge collection with `eomara mcp-serve --knowledge NAME`.

**Knowledge:** group PDFs, Office files, notes and folders under All tools, Knowledge, then answer from them with numbered sources in any chat, in VS Code, or from the command line:

```bash
./target/release/eomara knowledge create Handbook
./target/release/eomara knowledge add Handbook ./handbook.pdf
./target/release/eomara knowledge ask Handbook "When do refunds arrive?"
```

**Pilot:** operate the apps of this computer by voice or text at <http://localhost:5310/app/pilot>, or from the command line. The steps are in the [guide](KNOWLEDGE_AND_PILOT_GUIDE.md#control-your-computer-by-voice). Start with `--practice` to try it on pretend apps first:

```bash
./target/release/eomara pilot on --practice
./target/release/eomara pilot do "Open Notes and write Buy milk"
```

## What works

| Part | How it was checked |
|---|---|
| Accounts, two-step codes, password reset by a code from the Mac | Automated, browser |
| Chat: streaming, stop, answer again, alternatives, fork, edit, search, projects, archive, sharing, export, temporary chats | Automated, browser, real `qwen3.5:4b` |
| Claude, OpenAI and Gemini | Automated against stand-in servers only |
| Files: PDF, Word, text, pictures | Automated, browser |
| Agents: a step limit for each role, approval with the exact change, undo, folders | Automated, browser, real model |
| GitHub: a connection and repositories with an end, commits, pushes and pull requests of agents with approval, reviews of pull requests, comments by the person | Automated with real git over http and a stand-in for GitHub, browser, a change by the real `qwen3.5:4b`. Nothing was sent to the real GitHub, so the first connection is the real test |
| Folders with a time, on every system, also from the command line | Automated, browser |
| Working style of a project, notice about its licence, each step of an agent in words | Automated, browser, real `qwen3.5:4b` |
| Agents: plan first, accept edits, going on from an earlier task, tasks side by side, a separate git copy, files named with @ | Automated, browser |
| Agents: questions to the person, a reason with a no, words while they work, a visible plan, notes about a project, what the engine recorded | Automated, browser on a phone and on a desktop, real `qwen3.5:4b`. Questions, reasons and the record in VS Code and in `eomara chat`: automated, and driven once in a real VS Code and in a pseudo terminal, wide and narrow, with real `qwen3.5:4b` in the terminal. `eomara ask` with a question: driven in a pseudo terminal |
| Agents: a limit for tokens | Automated, browser with a fake model |
| Agents: a chat answer, a task or a review goes on to an agent, with the locks of the places that it came from. A collection in the form of the web app | Automated, browser on a phone and on a desktop with a fake model. From a review in the command line, and from an answer with a planted order in the web app: once each with real `qwen3.5:4b` |
| Project page: changes, stage, commit, files, terminal | Automated, browser |
| Planned tasks | Automated, browser. The clock was tested with set times, not by waiting for a day |
| Ollama models: download, stop, delete, suggestions for the memory of this computer, one model each for coding, reviews, thinking and design | Automated, browser, with a stand-in for Ollama. No large model was downloaded |
| Agents that ask other agents, which only read | Automated |
| Tasks of agents with a local model take turns, and say so. Chats and cloud models go on beside them | Automated |
| A team of agents on a list of tasks, with `eomara team`: each task in a copy, put together by git, taken by you as one result | Automated, and with `qwen3.5:4b` |
| Plans by a model, the tests of the project before and after each task, a second agent that reads each change, small corrections, notes to and between agents | Automated. Plan and checks also with `qwen3.5:9b` |
| Reviews of a folder or a result: 12 passes, each finding proven by the words of a line, tasks from findings | Automated |
| Teams in the web app, the PWA and the desktop window: a plan to look at, a board that says what each agent does this second, questions answered with a button or a key, the result point by point, reports | Automated, browser on a phone and a desktop. A result of `qwen3.5:9b` was looked at in it. The entry in the menu of the desktop app has only a unit test |
| Teams in VS Code and in the terminal app: list and status bar, a board with keys, questions, differences, taking the result | Automated in a real VS Code. The terminal app has unit tests and was driven once in a real terminal, wide and narrow |
| The end of a team: a branch with one commit for each task, whose words you see first, and what held the team up | Automated, browser on a phone and a desktop |
| Tokens of agents under Usage. Copies of a project go with the account | Automated |
| Symbols (Rust, TypeScript, JavaScript, Python, Go): outline, definitions and uses, warning after an edit that breaks the syntax, context for reviews | Automated |
| Commands of agents: approval each time, macOS sandbox, no network by default | Automated |
| Code review: findings on real lines only, apply, SARIF, command line | Automated, browser, real model |
| Tool servers (MCP), as a client and as a server: tools, resources, prompts | Automated, browser, with stand-in servers |
| Tool servers (MCP): form questions to the person (elicitation) and model requests after approval (sampling) | Automated with stand-in stdio servers and UI unit tests |
| Permissions for each tool: allow, ask, block, and a question again when the server changes a tool | Automated, browser, with a stand-in server, and a task with the real `qwen3.5:4b` |
| Sign-in to tool servers on the web (OAuth), also with the ID and secret of your own app | Automated, browser, with a stand-in |
| Terminal app, and code review without a running engine | Automated, and by a script with the real `qwen3.5:4b` |
| Protecting key in the macOS keychain | Automated with a stand-in. The real keychain was not touched |
| Pictures, photo changes, styles, GIFs, videos, new sets | Browser with a stand-in engine, and the engines on this Mac |
| Voice input, replies read aloud | Whisper on this Mac for input |
| Job search with rules, CV and a daily plan | Automated, browser. Reed itself was not called |
| Diagrams (Mermaid, draw.io), and changing them in the chat | Automated, browser |
| Architecture documents with preview, .md and PDF | Automated, browser, real `qwen3.5:4b`: about five minutes for one document |
| Memory: facts, earlier chats, switches | Automated, browser, real `qwen3.5:4b` |
| Knowledge: collections, search by words, numbered sources, comparison with the sources, one rewrite, “nothing found” without a model | Automated, browser, VS Code, by command, real `qwen3.5:4b`: seven questions in 1 to 8 seconds each |
| Knowledge: search by meaning | Automated with a stand-in. No model for it is on this Mac |
| Knowledge for other AI apps over MCP | By command, and with the real LangGraph 1.3 and `qwen3.5:4b` in a container |
| Pilot on the practice computer, by typing and by voice, on the page and in the terminal | Automated, browser, real `qwen3.5:4b`. Recorded speech went through the real Whisper |
| A whole spoken conversation with Pilot, with spoken answers, and “Keep listening” | Recorded in Chrome with voices of the system, the real Whisper and the practice computer. The steps of the model were prepared |
| At another address than localhost, a link leads to the pages that work only at the computer | Automated, browser |
| Pilot with real apps on Linux (X11) | By hand in a container. `qwen3.5:4b` calculated in Galculator and wrote in Mousepad. `gemma4:12b` also saved the text under a name, in one and a half to two minutes |
| Switches and settings of Pilot in the sidebar, in the settings, in the bar on every page, in the terminal and in `eomara chat` | Automated, and by hand on the practice computer |
| Pilot: new words during a task, waiting for the person, Esc twice, instructions, notes, menus, double and right click, drag, “show me where” | Automated on the practice computer. By hand with `gemma4:12b`: a request changed from tea to coffee, and a note saved through the menu. A real menu of TextEdit works (View > Zoom In). In Safari, with the hands of the owner: Pilot waited while the mouse moved, and Esc twice ended the task. Waiting and Esc exist only on a Mac |
| Pilot: pictures of windows | Automated, and `gemma4:12b` found and pressed a button in the picture of the practice app. In a real window of a small test app it pressed the drawn button once. In other tries the window of another app lay on it, so that app was in the picture, and the click was refused or missed. Now the window comes to the front first, and a picture with another app in front is thrown away. Tried again with a window laid over it before each step: the right button was pressed twice out of two |
| Pilot hears you while it works, and the speech model stays loaded | Automated in the browser. On this Mac 0.36 seconds for a phrase, where it was 0.74 |
| `eomara pilot listen` | Its cutting into phrases was tried with spoken files and the real Whisper. **Not tried** with a real microphone |
| Pilot in the desktop app: menu bar, small window, frame | The real app opened the small window on top of the others, and put the frame in the right place and took it away again. Nobody pressed the menu or the shortcut yet |
| Pilot: live screen and small page | Automated, browser at 320 to 1280 pixels, light and dark, on the practice computer. A film with voices of the system and the real Whisper. **Not tried** with a person at a real microphone, and the new size of the small window was not opened in the real desktop app |
| Pilot opens real apps and websites on macOS | By hand: “Open VS Code” and “Open argos.co.uk in browser on Chrome”, on the page in Chrome. Needs no permission |
| Pilot works inside real apps on macOS | Tried by hand on macOS 27 with `qwen3.5:4b`, in TextEdit, Firefox and Safari. **Worked:** reading a window, typing at the cursor, cmd S, a menu entry, a double click on a tab. **Failed, and is repaired:** pressing a tab of Firefox did nothing and was called done, a step that the person refused was called done, a key was refused after the person had allowed it, and “search this website” opened an invented address. The repairs have automated tests on the practice computer. Tried again in Safari: switching tabs works, and “this website” is looked at first. **Then failed there, and is repaired:** text was written into the search of Wikipedia without the cursor, so Enter did nothing, and Pilot did not wait for the next page. Tried again after that: “Search this website for Ada Lovelace” opened the article, by one request and with `qwen3.5:4b` |
| Pilot on Windows | **Not tried.** The engine for Windows is only compiled and tested by GitHub |
| Shorter output of commands for agents | Automated |
| Effort for chats, agents, reviews, planned tasks and each kind of work, in every app | Automated, browser, VS Code, real `qwen3.5:4b` at Low (7 seconds) and High (117 seconds). Claude, OpenAI and Gemini only against stand-in servers |
| Plan, work, check | Automated, browser, VS Code, real `qwen3.5:4b`: one task went through all stages in 37 seconds and was right. In another, at Low, the model repeated itself and was stopped before the check |
| Settings in parts, usage, signed-in devices, shared chats, quiet hours, breaks, code themes, single keys | Automated, browser at the width of a desktop and of a phone |
| Blocked websites, memory from a list | Automated, browser |
| Banners of the system, sound | Automated for when they appear. A real banner was not looked at |
| Models that are switched off, or taken out of memory | Automated, browser, by command, with a stand-in for Ollama |
| Passkeys: sign in, the second step, a new account without a password, the lock, and to confirm a change | Automated, Chrome with a virtual passkey device. The keys of Windows Hello (RS256) are checked with a made-up key. Not with a real Touch ID, Face ID or Windows Hello |
| No sign-in at the own computer, profiles by email address, the lock, pairing a phone | Automated, browser at the width of a desktop and of a phone. Not with a real phone |
| Carousel Studio: slides from a topic or own text, themes removed and restored, drafts, ZIP, PDF, PNG and text | Automated, browser with a fake model, real `qwen3.5:4b` for a brief before the new design. Google Trends and X were not called |
| History: all chats, with search and filters | Automated, browser at the width of a desktop and of a phone |
| Saved templates of Carousel Studio, from the studio and from a chat | Automated, browser with a fake model |
| Links in a message and web search in a chat. What was not read is named below the answer | Automated without the internet, browser, real `qwen3.5:4b` with a page of Wikipedia, a link that cannot be read and a search |
| Scanned pages, more kinds of files, the style of a file, and a file as a template for slides | Automated with stand-ins, browser, real `qwen3.5:4b` with a PDF of 11 pages that are pictures: about 3.5 minutes the first time, 11 seconds after that. No cloud model was tried |
| Hints for the form of an answer to code, design and photo questions | Automated, real `qwen3.5:4b` |
| Web addresses with a key, a card number, a phone number or an email address are refused before an agent asks for them | Automated |
| List of 44 apps and servers to connect | Automated, browser, with a stand-in. The addresses and sign-in methods come from the documentation of each vendor, read on 24 Dec 2026. Nobody signed in to a real one, so the first connection is the real test |
| Tool servers of other apps on this computer, as suggestions | Automated, browser, with made-up settings files on a Mac. The places for Windows were not tried |
| Mailpit: test mail, new password, digest | The real Mailpit in Docker, browser |
| Import of chats, pictures and documents from the first EminentAiAgent | Automated and by command, with a made-up database |
| Health check, `eomara doctor` | By command on this Mac |
| Https at home for a phone | The script, the certificate and the app on this Mac, with a stand-in for the keychain. On a real iPhone the app loads over the home Wi-Fi |
| Cloudflare Tunnel | The script with a made-up token, and that a container reaches the app. It was never connected to Cloudflare |
| Installer for the engines | Checksums compared with the publisher's for nine of eleven files, a wrong download is refused, and files that are here are kept. No file was downloaded |
| Own picture server | Automated with a stand-in |
| Sign-in from other devices: a limit for each address. Everyone can make an account, without a token, and never as the administrator | Automated, browser |
| Import of chats from the earlier app | Automated, browser, with made-up chats |
| Mail in the app, digests of the job search, SMTP | Automated with a stand-in mail server |
| Posting to Buffer | Automated, browser, with a stand-in. The real Buffer was not called, so the first connection is the real test |
| Search by meaning in code and in long attached files | Automated with a stand-in embedding model |
| VS Code extension: agent with modes, changes as a diff, review comments, fixes, chat, delete a message, dropdowns for mode, model and files, and the whole app in an editor tab | Automated in VS Code 1.151 with a separate profile. The test saw the tab and its title, not every page in it. Its microphone button cannot record: VS Code refuses the microphone to every side bar, and the button says so |
| Traces for OpenTelemetry, off by default | Automated and with real runs, with a stand-in collector |
| Pictures of readable text: checklists, notes, lists | Automated, browser, real `qwen3.5:4b` |
| Desktop app: starts the engine, loads the app, ends with it | By hand on this Mac. The window itself was not looked at, and its shortcut was not pressed, because both need your permission |
| Desktop app: start at login, icon in the menu bar, keys, question where to save | Its rules are automated, and it builds. Nobody pressed them in the real window yet |
| Updates of the desktop app | Automated with a stand-in for GitHub: search, download, checksum, a wrong file, the old app stays when the new one is not right. On a Mac, the real app updated itself in the Applications folder from a made-up release and opened again. Nobody has updated from a real release yet. The setup for Windows is tried only by GitHub |
| PWA: opens without the engine, keeps no private data | Chrome |

## What is not built

- **Installers signed by a known publisher:** they need paid accounts. Without them, macOS and Windows warn before the first start, and macOS forgets the permissions of the app with each update.
- **Set aside until there is an API key:** OpenRouter and other cloud services, cost limits for cloud models, and running on a server without Ollama.
- **An installer for Linux, for Macs with Intel, and for Windows on ARM.**
- **From the Claude and Codex apps:** plans and payments, a choice about training (there is no vendor account), tasks that run in a cloud or on another computer, and suggestions while you type in the editor.
- **The rest of MCP:** URL-mode elicitation is not enabled for security. Services that accept only apps that they have approved, such as Vercel, Square and the web server of Figma, cannot be connected and are not in the list. Canva, Zapier and PayPal are not in it either, because their documentation did not give an address that could be confirmed.

- **For GitHub:** GitHub Enterprise, other services such as GitLab, a sign-in in the browser (it needs an app that is registered at GitHub), files of Git LFS, submodules, and issues.

- **For Pilot:** live video of the screen, a word that wakes it up, waiting for the person and Esc on Windows and Linux, and requests from another device. **For Knowledge:** reading scanned pages in a folder (single files work), websites as a source, and collections that several people share.

## Different from the documents

[ARCHITECTURE.md](../ARCHITECTURE.md#142-design-and-reality) compares the [first design for the Rust edition](../local_ai_coding_mcp_agent_architecture_rust_edition.md) with what was built, part by part. The largest differences:

- `rusqlite` instead of `sqlx`, and two crates instead of eight, to keep the code small.
- The command line talks to the engine over localhost with a token file, not a Unix socket.

## Known limits

- Pilot with a 4B model handles one or two steps. Use a larger model for more. An app that tells screen readers nothing can be used only with pictures of its window, and each step then asks. Under Wayland, apps that do not answer the accessibility interface cannot be pressed.
- Voice input understands best what it expects. For Pilot it gets typical English requests as a hint.
- High effort with a small local model can take minutes. In one test `qwen3.5:4b` thought for 117 seconds about a question that it also answered right in 7.
- An answer in the side bar of VS Code cannot be given to an agent as in the web app. These chats are not stored, so the engine can neither load the answer nor know where it came from.
- Agents do not ask questions in planned tasks, in teams and in `eomara ask` without a terminal. There they decide by themselves.
- Words to an agent while it works, its plan as a list, and keeping a note that it suggests are only in the web app and the desktop app.
- A small model often guesses where it could ask. In one test `qwen3.5:4b` asked only when the goal told it to.
- The limit for tokens is looked at before each answer of the model, so a task can go a little over it. It counts tokens, not money.
- A task that stops early, for example because the model repeats itself, has no check. Look at its changes yourself, or undo them.
- The 4B model on this Mac handles small changes. In one test it explained code wrongly, and in one it claimed a change that had been refused. Read the change and the result, or use a larger model for real work.
- With 16 GB, `gemma4:12b` makes macOS move other apps out of memory while it works.
- An architecture document by a small local model is a draft. In a test it gave a date that did not match its own schedule, and other databases for the tables than in the plan. Read it before you build on it.
- Text from a scanned page comes from a model. A small one can misread a word, and it describes drawings in its own words. The fonts and sizes of a picture are estimates. A font that is not on this computer is replaced by a similar one in the slides.
- The old Word format `.doc` is not read. Save it as `.docx`.
- A PDF that the app writes has only the letters of western Europe. The app says so when others are missing, and Markdown keeps all of them. A PDF from the terminal or from VS Code has the diagrams as text.
- Pictures, chats and agents take turns, because they do not fit into 16 GB together. In tests a picture took about 22 seconds, a GIF about one minute, and a video of 5 seconds about seven minutes. A longer video takes that for each 5 seconds, so 30 seconds can take about 40 minutes. The larger model for it, Wan 2.1 VACE, was not measured, and its clips can jump a little where they meet. The rest of the app waits during that time.
- On an iPhone, only that the app loads was tried, not each feature. Safari on a Mac was not tested. Windows was tested only by GitHub, on a server without a person in front of it: the tests, the installer, and that the installed app answers.
- Windows has no sandbox for commands. An approved command there can do all that you can do, and the app says so before you approve it.
- The terminal on the Project page runs one line at a time. Programs that ask questions, such as `vim`, do not work in it.
- Commands of agents have no network on a Mac unless you allow it, so an agent cannot install Playwright or its browsers by itself. Install them once, and it can write and run the tests.
- Planned tasks run only while the engine runs, and not after the time of their folder is over.
- Multi-step Plans (`eomara plan` and `/app/plans`) chain Knowledge passages, coding agents, and code review in one isolated copy with crash-safe restart recovery and event triggers (schedule, git commits, GitHub PRs). Running Plans pause on restart and wait for explicit retry or skip.
- In the web app, open a ready or failed Plan and use **Edit Plan** to revise the goal and steps. Saving keeps a ready Plan waiting for **Start**.
- The desktop app is signed only for this Mac. To give it to others, it needs a paid Apple Developer account for signing and notarization. Passkeys may not work in its window, because Apple ties them to such an account. The password works.
- The extension is a file on this Mac. The marketplace needs a publisher account.
