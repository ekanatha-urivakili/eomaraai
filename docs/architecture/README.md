# The design in diagrams

The same design in words, with the reasons, is in [ARCHITECTURE.md](../../ARCHITECTURE.md).

| Page | What it shows |
|---|---|
| [hld.html](hld.html) | The high-level design on one page. The explanation of each number is on the right |
| [lld-01-engine.html](lld-01-engine.html) | Start, checks of a request, stop, the lane for models, notifications |
| [lld-02-account.html](lld-02-account.html) | Register, sign in, passkeys, second step, devices, deleting an account |
| [lld-03-chat.html](lld-03-chat.html) | Chats, files, sharing, memory, documents, voice |
| [lld-04-knowledge-pilot.html](lld-04-knowledge-pilot.html) | Answers from documents, and Pilot |
| [lld-05-agents.html](lld-05-agents.html) | Folders, agents, reviews, git and GitHub, planned tasks, tool servers |
| [lld-06-create-data.html](lld-06-create-data.html) | Models, pictures, posts, jobs, mail, settings, import and export |
| [lld-07-phone-desktop.html](lld-07-phone-desktop.html) | The installed web app, the way in from a phone, the desktop app |
| [lld-08-command-line.html](lld-08-command-line.html) | The command line and the terminal app |
| [lld-09-vscode-other-apps.html](lld-09-vscode-other-apps.html) | VS Code, and other AI apps through MCP |

GitHub shows HTML files as text. Clone the repository and open `index.html` in a browser. It lists every use case with the apps that have it. The pages use the viewer of draw.io that the web app brings along. Before the first build of the web app that file is not there, and then the viewer comes from `viewer.diagrams.net`.

**To edit a page** choose File, Open in draw.io, and take the `.html` file. Each use case is a page of its own there.

**To change them for good** edit the short texts in `source/`, because the pages are made from them, and then run:

```bash
node scripts/architecture.mjs
```

`node scripts/architecture.mjs --check` says whether the pages still fit the texts. A step is one line, such as `web > chat: Question`, and an answer is `chat >> web: Words`. The numbers come by themselves.
