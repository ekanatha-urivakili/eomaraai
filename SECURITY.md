# Security

## What is protected

Chats, files, API keys, project folders, and the ability to run commands on this Mac.

## Boundaries

| Boundary | Control |
|---|---|
| Browser to daemon | Binds to 127.0.0.1. Host and Origin allow-lists stop DNS rebinding and cross-site requests. Session cookie is HttpOnly and SameSite=Strict |
| Accounts | A new installation opens without a sign-in at its own computer, and nowhere else. A lock with a password, or with a passkey alone, ends that. Argon2id passwords, hashed session tokens, limited sign-in attempts, authenticator codes. A passkey is bound to the name of the address, such as `localhost`, and always asks for the face, the fingerprint or the code of the device |
| New accounts | Everyone who reaches the sign-in page can make one, without a token. From another device it is never the administrator, never gets the data or the profile of someone who is here already, and one address can make ten in 15 minutes |
| The profile without a lock | Opened only for a request that comes from this computer, names this computer and carries no header of a proxy, and never for a page of another website. A page that shows one profile cannot write into another one that was opened since (`X-Eomara-User`) |
| Pairing codes | Made only at this computer, after the password or a passkey when there is a lock. Eight characters, five minutes, one use, and only the last one works |
| Sensitive changes | Keys of providers, tool servers, the mailbox, the second step, the email address and deleting the account need the password or a passkey within the last ten minutes. A profile without a lock has nothing to ask for, so there they work only at this computer. A paired phone can chat, but it cannot change these. One exception: right after pairing it may add its own passkey, for ten minutes and only when the account has no password. A pairing code does not count as a password (`User::recent` in `auth.rs`) |
| Agent to files | One allowed folder for each run. Paths are resolved before use, so `..` and symlinks cannot leave it. `.env`, keys and `.ssh` are refused |
| Time of a folder | A permission can end, after 1 hour to 30 days. The engine compares the time before every call of a tool, so an agent that is running stops, also over MCP. A command gets no more time than the folder has left |
| Connection to GitHub | Only the administrator, and only at this computer. It always ends, after 30 days at most, and no later than the token itself. Then the stored key is erased. A token is stored encrypted. The sign-in of `gh` is not stored, but asked for each time. Git gets the key through its environment, never on a command line, in an address or in the settings of the repository. The key goes only to `api.github.com` and `github.com`, and a repository with its own git settings for the connection is refused |
| Agent to git and GitHub | A commit, a push and a pull request each wait for you, in every mode, with the exact files, commits and text. The plan is made again after you agree, and must be the same. With these tools agents cannot change or push the main branch, force a push, merge, approve or comment. Hooks of the repository do not run. The commands `git` and `gh` ask in every mode too, also in Auto and Turbo |
| Review to GitHub | Only a person sends findings, after a question, once, as plain comments and never as an approval |
| Agent to shell | Asks every time. Program and arguments, no shell string. Clean environment, time limit, whole process group ended on stop. On macOS a sandbox lets it write only in the project and temporary folders, hides `.ssh`, `.aws`, the keychain and the data of this app, and blocks the network unless the request asks for it. The address of the engine itself stays closed even then, because a profile without a lock would let the command in |
| Accepted edits | In this mode an agent may change files without asking, but only in the folder of the task. Commands and web requests still ask. So do changes to files that start programs, such as `package.json`, git hooks and CI files, and every change after the run has read text from outside |
| Separate copies | A git worktree next to the data of the app. Files that git ignores are not in it. Nothing comes back until you take the changes |
| Terminal, file editor, installing the extension and the command line | Only for the administrator, and only from this computer, never through the network or a tunnel. The terminal runs what you type with the sandbox of agents on macOS |
| Planned tasks | Work like tasks that you start: the same folder permission, and every question waits for you |
| Downloading models | Only the administrator, only names of the Ollama library or Hugging Face, and never models that run in a cloud |
| Agent to web | Only the role for it, or a task for which you ticked it, can ask at all. Asks every time. Private and local addresses are refused, also after a redirect |
| MCP servers | Off until you switch them on, and nothing is started or contacted before you press a button. You decide for each server, and for each tool if you want: allow, ask or block. The rule is read again for every call, in Rust. Tool descriptions and results count as untrusted |
| MCP servers that are programs | They run with your rights, so they are added, changed and switched on only at this computer, for every account, also with the password. From another device they can be tested, switched off and removed |
| MCP tools that change | A permission holds for the tool as you saw it: its name, description, arguments and hints, kept as a digest. A new or changed tool asks until you have looked at it. Another address or program switches the server off and forgets its permissions and secrets |
| MCP servers found in other apps | Only the administrator, only at this computer, and only after a press of the button. The app reads their settings files and shows name, address and the names of secrets, never the values. Nothing is taken over by itself |
| Sign-in to MCP servers | OAuth 2.1 with PKCE. Several sign-ins can wait at the same time, at most ten for each person. Each belongs to the person who started it, works once and ends after ten minutes. A server on the internet cannot name addresses inside this Mac or your network. The access is stored encrypted, belongs to one address, and is dropped when that address changes. For a service that does not let apps register themselves, you can enter the client ID and secret of your own app. The secret is stored the same way |
| Helper agents | Another agent can ask them, but they get only the tools that read, in the same folder, with a step limit. They cannot ask others. The plan and the check of a large task come from such helpers. Their words count as untrusted, and they approve nothing: your mode decides what waits for you |
| Blocked websites | A list for each person, at most 200 names, with their subdomains. The engine refuses them before an agent can ask |
| Devices that are signed in | Settings, Account lists them and signs out each one alone. A device has a random id. The token and its hash are never shown |
| Shared chats | Settings, Privacy lists every link that works, and stops it |
| Banners of the system | Off until you switch them on, for each device. They show titles, and never the text of an answer |
| Model to page | Markdown is rendered without raw HTML. Diagrams are drawn in a sandboxed frame without a session or a network |
| Posting to Buffer | Only the person can post: no model and no agent reaches it. The sign-in uses OAuth with PKCE, with the same limits for sign-ins that wait as for MCP servers, and the grant is stored encrypted. Each post goes to a channel that the grant holds, and pictures go only to the upload service of Buffer |
| Mail | Only to the address of an account of this app. A mail server needs an encrypted connection, unless it is on this Mac. Reading the mailbox asks for the password |
| Desktop app | A window around the web app without access to the system. Its shortcut only shows and hides the window. Other websites open in your browser. The engine writes the choices for it to `desktop.json`, only for the administrator, and the app only reads them. It starts at login only when you switched that on. With “Ask where to save”, a download waits in the cache of the app and is deleted when you cancel |
| Updates of the desktop app | The engine asks `api.github.com` every six hours for the newest version, and sends nothing about you or this computer besides the name `EomaraAI`. The owner can switch that off. Nothing is downloaded before the owner presses the button at this computer. Only a file of this repository with a higher version is taken, over https, and only when its size and SHA-256 are those that GitHub gives for it. On a Mac, the desktop app then checks that the signature is whole, and that name and version are the expected ones. It waits for running work. When a step fails, the old version stays. Agents, models and Pilot have no way to start an update |
| VS Code extension | Talks to 127.0.0.1 with the token file `cli.token`, which only you can read. It asks before the engine may read or change a folder, and leaves files with secrets out of the chat. A change that waits is shown as a diff, and is written only by the engine after you approve it |
| Desktop app, menu bar, small window and frame | **Stop Pilot** and **Turn off Pilot** go to 127.0.0.1 with the same `cli.token`. The menu has nothing that switches Pilot on. The app asks the engine a few times a second what Pilot does, to draw the frame. The frame lets clicks through, and its page is part of the app: names from other apps reach it as text only. The small window shows a page of the engine. Neither page has a way to call the app. A transparent window needs the option `macos-private-api` of Tauri, so this app could not be offered in the App Store |
| Memory | Kept on this computer, for each person alone. Seen, changed and deleted under More, Memory. Text that looks like a password, a key or a personal number is refused, also in a list from another app. Cloud models get none of it until you switch that on. Temporary chats neither read nor write it |
| Collections of documents | Belong to one person. A cloud model gets passages only when the collection and every folder in it allow it, and known forms of secrets are taken out first. A folder whose time is over is left out of the search at once. Passages reach a model only as marked data. Files with secrets are never read |
| Collections over MCP | `eomara mcp-serve --knowledge` offers the search in one collection, and no files. The other app may send the passages to its own model, and the lock for cloud models does not reach there |
| Pilot to the apps of this computer | Off until the owner switches it on at this computer, and requests are taken only there. The rules are in Rust and use what the engine saw, never what a model says. Terminals, code editors, password managers and system settings are never looked at or used. When the words of the person are “open VS Code” and nothing more, the app is started without a look into it, and without a question unless the owner chose **Ask first** for opening. A model cannot do that. This app is not even opened, and password fields stay closed. Other apps that the person names open the same way, and nothing in them is looked at. Before Pilot uses a new app, it asks. A model that opens a new app wants to use it, so that asks too. A public website opens without a question only when the person said exactly its address or asked for a web search. An address that a model chose needs a press, or a yes when the person said the name of the website. Addresses of this computer and its network, with ports or with passwords are refused. Sending, deleting, buying, accepting, installing, Enter, paste and similar steps always need a press, and the engine refuses a spoken yes for them. Each answer belongs to one exact step, and the engine looks again before it acts. Words during a task are taken only at this computer, and never answer a question. Menus, double clicks, right clicks and dragging follow the same rules |
| Pictures of windows for Pilot | Off by default, with a choice of its own for cloud models. One picture of one window, only in an app that you allowed and that says nothing about itself. It is held in memory, never stored. A step at a place in it is a guess, so each one shows the place and needs a press. The picture is shown only at this computer, and a phone says so in its question. The window comes to the front before the picture, and when another app is in front afterwards, the picture is thrown away. The picture is compared again before the click, and when it changed, nothing happens. Secrets that the window shows are in the picture: they cannot be taken out of it |
| Instructions and notes for Pilot | Only words of the owner, given at this computer. What Pilot read or a model said never gets there. Known forms of secrets are refused. They change no rule. A cloud model gets them when you allowed it for Pilot |
| Speech | Turned into text on this computer. `whisper-server` stays loaded for five minutes after the last words, listens only on 127.0.0.1 at a random port and path, and ends with the engine. `eomara pilot listen` uses the microphone only until Ctrl-C. No recording is kept |
| Screen text to a cloud | A switch of its own, off by default. Known forms of secrets are taken out first |
| Diagram editor | The drawing surface of draw.io in a frame without an origin, a session or a network. It gives back a file, and the engine accepts only a draw.io file in place of a diagram that is in the message |
| Files that you attach | Read in Rust with limits on size, parts and time. A PDF is drawn without running anything in it, and links in a file are never opened. The text counts as untrusted. Pages that are pictures go to the model of the chat, and to a local one when that cannot see, never to another cloud |
| Cloud models | Used only when a `provider/model` name is chosen, and blocked for folders that are locked to local models |

## OWASP Top 10 for Agentic Applications (2026)

| Risk | What this app does |
|---|---|
| ASI01 Goal hijack | Untrusted text is wrapped. When a window holds text that reads like orders, every step of Pilot asks from then on. Changes and commands always ask. After a run has read outside text, allowed tools of MCP servers ask too |
| ASI02 Tool misuse | Fewest tools for each role, checked arguments, approval bound to a digest of the exact action |
| ASI03 Identity and privilege abuse | Folder permission is read again for every call, so taking it back, or the end of its time, stops a running agent |
| ASI04 Supply chain | `Cargo.lock` and `package-lock.json`, npm scripts off, MCP servers need trust, and a changed MCP tool asks again |
| ASI05 Unexpected code execution | No shell strings, approval for each command, sandbox, time limit |
| ASI06 Memory and context poisoning | Only words of the person become a memory, never those of a model, a file or a page. A learned fact must be in the message that it came from, and goes when that message is deleted. Memories and parts of earlier chats are marked as untrusted, and the reply says which chats were used. Agents get neither |
| ASI07 Communication between agents | Agents do not talk to each other |
| ASI08 Cascading failures | Step, time and output limits. The same call three times ends the run |
| ASI09 Misplaced trust | The exact change is shown before approval, and AI output is labelled. Statements that are not in the sources are marked. The words in a question of Pilot come from the engine, not from the model |
| ASI10 Rogue agents | Stop button, audit log, checkpoints with undo |

## Secrets

Provider keys come from the environment, from `~/.local/share/eomara/keys.env`, or from More, Models and keys. Keys that you type into the app are stored encrypted (AES-GCM). The key for that is the file `secret.key` in the same folder, readable only by you, so a copy of the whole folder contains both. On a Mac, `eomara keychain on` moves that key into the keychain, and `eomara keychain off` moves it back. If the keychain does not give the key, the engine does not start, and it never makes a new one in its place. A backup then needs the keychain too. Keys are never logged, never sent back to the page and never put in a prompt.

## Known limits

- Mailpit has no password. Only this computer can open it, but every program here can read the mail in it, and that includes links for a new password.
- `scripts/https.sh` opens the sign-in page to every device on your network. It is off until you run it. Everyone there can then make an account, see below. The certificate authority can sign only for the name of this Mac. `ca.key` next to it is secret.
- A Cloudflare Tunnel puts the app on the internet, and Cloudflare can read the traffic. Protect the address with Cloudflare Access first. Its container can reach other programs on this Mac too, so whoever controls your Cloudflare account could point the tunnel at them.
- **Sign-up is open.** Whoever reaches the sign-in page through your network or a tunnel can make an account. It sees none of your data and cannot use your folders, terminal or Pilot, but it uses the models of this Mac and the provider keys that you stored, so it can cost you money. Protect a tunnel with Cloudflare Access. `EOMARA_SETUP_TOKEN` of earlier versions has no effect any more.
- Without a lock, every program and every person at this computer can open the app, also from another user account of the system. Add a lock under More, Security when others use the computer.
- A proxy of your own in front of the engine, on this computer, has to send `X-Forwarded-For` or a similar header, or keep the outside host name. Otherwise its requests look like yours, and a profile without a lock opens for them.
- On Windows and Linux there is no sandbox, so an approved command can reach the engine and open a profile without a lock.
- `CF-Connecting-IP` is trusted only for the host in `EOMARA_TUNNEL_URL`. Do not set that name without a tunnel in front.
- An approved command can still read most of your files. The sandbox uses `sandbox-exec`, which Apple calls deprecated. On Windows and Linux there is none: an approved command, and the terminal, can do all that you can do there.
- The installers are not signed by a known publisher. macOS and Windows warn about that, and cannot tell a changed file from ours. Use only files from this repository or your own build.
- An update is as trustworthy as the GitHub account that publishes it. The checksum comes from there too, so it stops a broken or exchanged download, and not somebody who can publish releases. A signing key of our own would close that gap. macOS and Windows do not warn about an update, because the app downloads it itself.
- When the time of a folder is over, its files stay on this computer. Only agents lose them. A command that was already running ends with the time, but what it did stays.
- The sign-in of `gh`, and tokens of the older kind, open every repository of the account. The app says so, and uses only those that you open, but a fine-grained token for single repositories is the real limit.
- The notice about a licence reads the file and the usual names. It is not legal advice, and it does not look at the licences of dependencies. For a new package an agent is told to say its licence, and a change to a package file always asks.
- In Auto and Turbo, commands run in the sandbox without asking. A script that such a command starts could make a commit on this computer. It cannot push, because it has no network and no key. Turbo also writes the files that name packages, and then sends you a notice to check their licences.
- Local tool servers that you add run with your rights, without the sandbox.
- The comparison of an answer with its sources looks at words and numbers. It can miss a wrong statement, and it can mark a right one.
- Pilot works with your rights in the apps that you allow, and cannot take back what an app has done. Its list of risky words is English, and an app can give a button a harmless name. The choice “Ask each step” is the safe one.
- The picture of a window is a part of the screen. Something that floats above all windows, such as a notification or a small video, can still be in it, and what lies behind shows in the few dots outside its round corners.
- Text in a picture of a window that gives orders is not noticed at all. That is one more reason why each step from a picture asks.
- Text in a window that gives orders is noticed only in known forms. Do not let Pilot work by itself where strangers can write, such as an inbox or a website.
- From macOS 26 on, reading the names in windows also needs the permission to record the screen. With it, macOS would let the engine take pictures at any time, so only the setting of Pilot keeps it from that. It is off at first.
- On a Mac, the permission for accessibility belongs to the program that runs the engine. When that is a terminal, every program in that terminal has it too. The desktop app is the narrower choice.
- A tool server says itself whether a tool only reads. The app cannot check that, so allow only tools of servers that you trust. The digest covers what a server says about a tool, not what the server does.
- The descriptions of single arguments reach the model without the mark for untrusted text, because they are part of the format for tools. A change in them makes the tool ask again.
- Agents read the resources of a server without asking when you have allowed it, or when the server is set to reading only and you have looked at its tools. When text from outside is in the run, they ask. A prompt of a server only fills in the form for agents. You read it before you start.
- Traces leave the engine only when `EOMARA_OTLP_URL` is set, and hold names, times and counts.
- The check for passwords in memories looks at known forms and at the words around them. It can miss one, so do not tell the app a password.
- Chats and memories are not encrypted on disk. Use FileVault.
- The numbers for the search by meaning are stored in the database. They can reveal roughly what a text was about.
- Plain http is safe only on this Mac. For other devices use https, as `docs/STATUS.md` describes.

## Report a problem

Tell the owner of this repository privately. Do not open a public issue with details.

Sources: [OWASP agentic list](https://genai.owasp.org/2025-12-09/owasp-top-10-for-agentic-applications-the-benchmark-for-agentic-security-in-the-age-of-autonomous-ai/), [OWASP LLM Top 10](https://genai.owasp.org/llm-top-10/)
