# Claude Code in this repository

What everyone who works on Eomara AI with Claude Code shares. `CLAUDE.md` and `AGENTS.md` at the root are always loaded, and the files here add detail only when it is needed.

This folder is about developing the app. The skills and agent roles inside the app are something else: see `SKILLS.md`.

## First day

1. Install Rust, Node 22.12 or newer, Python 3 (for the hooks) and, for real answers, Ollama. `CONTRIBUTING.md` has the details.
2. Start `claude` in the root of the repository, and trust the folder.
3. Run `/check all` to see that your computer can build and test everything.
4. Run `/try-app` to use the app with throw-away data. Never develop against `~/.local/share/eomara`.
5. Read `ARCHITECTURE.md` 1 to 3, then `SECURITY.md`.

## Folders

```text
.claude/
  settings.json     permissions, hooks and no AI attribution, for everyone
  rules/            conventions, loaded when a matching file is read or edited
    engine/         Rust, database, HTTP API
    ai/             models and prompts, agents and tools, MCP, Pilot
    clients/        web app, VS Code extension, desktop app
    quality/        tests, documents
  skills/           procedures, started with /name or by Claude when they fit
  agents/           reviewers with their own context that only read
  hooks/            scripts that enforce rules, and their tests
```

## Skills

Canonical skills live in `.agents/skills/` and are mirrored to `.claude/skills/` with `python3 scripts/sync_skills.py` (checked by `python3 scripts/sync_skills.py --check`). Always edit `.agents/skills/` and re-sync.

### Eomara AI repository workflows (12 skills)

| Command | Use it to |
|---|---|
| `/projects-first` | Start any request: pick the procedure that fits. A hook reminds Claude of it on every prompt |
| `/check` | Run the checks that fit the change |
| `/try-app` | Use the app in a browser with throw-away data |
| `/vsix` | Delete old `.vsix` files, build one for the latest tag, install it in VS Code |
| `/fix-bug` | Reproduce, test, then fix |
| `/add-migration` | Change the database schema |
| `/add-api-route` | Add an endpoint, with its clients and tests |
| `/add-catalog-entry` | Add a slash command or an agent role to the app |
| `/change-prompt` | Compare real answers before and after |
| `/pr-review 53` | Review a pull request. It posts only after you have seen the text |
| `/open-pr` | Commit and open a pull request. Only you can start it |
| `/release` | Raise the version and publish. Only you can start it |

### Projects First Agent Skills (24 skills)

- **Always-on guardrails & grounding**: `/agent-grounding`, `/agent-guardrails`, `/req-clarify`, `/agent-self-review`
- **Requirements, compliance, ISO & OWASP (pre-gate)**: `/req-start`, `/req-discovery`, `/req-market-research`, `/req-business`, `/req-compliance`, `/req-standards`, `/req-integrations`, `/req-domain-pack`, `/req-logic-and-ai`, `/req-risk`, `/req-security`, `/req-quality`, `/req-product`, `/req-review`, `/req-confirm`
- **Engineering & review (post-gate)**: `/dev-code-reuse`, `/dev-bugfix`, `/dev-testing`, `/dev-e2e-playwright`, `/req-pr-review`

## Agents

Ask for one by name, for example “let security-reviewer look at this branch”: `engine-reviewer`, `security-reviewer`, `web-reviewer`, `docs-checker`.

## What is enforced

Rules and skills are advice that Claude follows. These hold by themselves:

| What | Where |
|---|---|
| No reading of keys and databases of the real app, `.env`, `*.pem`, `*.key` or `secrets/`, and no edits in its data folder | `permissions.deny` |
| Push, tag, pull request, review, merge and release ask first | `permissions.ask` |
| No edits of migrations on `main`, generated architecture pages or `EminentAiAgent-New` | `hooks/guard_files.py` |
| Only a person confirms requirements: no edits of `requirements/confirmation.json`, and no run of `scripts/confirm_requirements.py` | `permissions.deny`, `hooks/guard_files.py`, `hooks/guard_commands.py` |
| No AI attribution in commits and pull requests, and a question before another Git identity | `attribution`, `hooks/guard_commands.py` |
| Every prompt carries a reminder to start from `projects-first`. Claude gets the reminder for certain, but following it is still advice | `hooks/projects_first.py` |
| Rust files are formatted after each edit | `hooks/format_rust.py` |

Scope: Claude Code applies the `permissions.deny` read and edit rules to its built-in file tools and to shell operations it recognizes, such as `cat` on a path. A program started from a shell, for example a script or `python`, reads and writes files under the sandbox of the shell, not under these rules. Connected tools (MCP servers) have their own access. The review agents `security-reviewer` and `docs-checker` have no shell, so they get the diff from the caller; `engine-reviewer` and `web-reviewer` keep `Bash` to run tests and builds, under the normal permissions of the session. If the team needs isolation at the level of the operating system, set up and verify the sandbox separately.

They have limits. File hooks see the Edit and Write tools, not a script that writes a file. Command hooks read the text of a command, not what a program does later. The requirements checker compares the files with the recorded confirmation. It cannot verify the identity of the reviewer. A hook that cannot start, for example without `python3`, shows an error and does not block. Review the diff as always.

## Your own settings

`.claude/settings.local.json` and `CLAUDE.local.md` are for you alone, and Git ignores them. Things for all your projects belong in `~/.claude/`.

## Change this folder

- A pull request, like code. Everyone gets the result.
- Something that Claude got wrong twice: a line in the rule for those files. Something that needs steps: a skill. Something that may never happen: a hook or a `deny` rule, with a test in `hooks/test_hooks.py`.
- Do not repeat what `AGENTS.md`, `ARCHITECTURE.md` or the code already say. Link to it.
- Keep a rule under about 40 lines, and remove lines that no longer help.
- Never put a key, a token, a private address or a path of one computer here.

Written for the formats in the [Claude Code documentation](https://code.claude.com/docs/en/claude-directory) of December 2026.
