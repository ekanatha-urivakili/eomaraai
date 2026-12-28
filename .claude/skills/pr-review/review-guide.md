# What to look for

## Severity

| Label | Meaning |
|---|---|
| **Blocker** | Must not be merged: data of a person lost or shown to somebody else, a boundary of `SECURITY.md` broken, a changed old migration, a crash or wrong result in normal use |
| **Important** | Should be repaired before the merge: wrong in a case that will happen, breaks Windows or another client, a bug fix without a test that fails without it |
| **Nit** | Small, and the author may leave it. At most five in a review |
| **Question** | Something that you could not settle from the code |

Choose by what happens to the person who uses the app, not by how sure or how clever the finding is.

## By area

The rules in `.claude/rules/` and the lists in `.claude/agents/` have the details. Read those that fit the changed files, from `main`.

| Changed | Read | Ask first |
|---|---|---|
| `crates/**/*.rs` | `rules/engine/rust.md`, `agents/engine-reviewer.md` | Is the database lock held across an `.await`? Can input reach a panic? Does it work on Windows? |
| `schema_*.sql`, `db.rs` | `rules/engine/database.md` | Is it a new step? Does it work on a database with rows? |
| `server.rs`, handlers | `rules/engine/http-api.md` | Who may call it? Does another person get a 404? Do all clients know the new reply? |
| `llm`, `prompt`, `guard`, `data/*.json` | `rules/ai/models-and-prompts.md` | Is outside text wrapped? Can something local reach a cloud? Was a real model tried? |
| `agents`, `tools`, `teams`, `github` | `rules/ai/agents-and-tools.md` | Is what runs exactly what was approved? Is the limit in Rust? |
| `mcp*` | `rules/ai/mcp.md` | What can a hostile server do with it? |
| `pilot/` | `rules/ai/pilot.md` | Does it decide from what the engine saw? |
| `packages/ui` | `rules/clients/web.md`, `agents/web-reviewer.md` | Can a late reply overwrite newer state? Does it work at 390 px and with the keyboard? |
| `apps/vscode`, `apps/desktop` | `rules/clients/` | Can a page or a token reach more than before? |
| Sign-in, secrets, uploads, network, updates | `SECURITY.md`, `agents/security-reviewer.md` | What does an attacker send, and what do they get? |
| `Cargo.toml`, `package.json`, lock files | `AGENTS.md` | Is the reason given? Do the lock files hold only what belongs to it? |
| `.github/workflows` | `rules/clients/desktop.md` | Are actions pinned, and permissions small? |
| `.claude/` | `.claude/README.md` | Does it allow more than before, or run something new on every computer? |

## For every pull request

- **Tests**: would they fail if the change were wrong? Do they avoid clouds, keys and real data?
- **Design**: does it belong here, and is it no more general than the problem needs?
- **Documents**: is something in `ARCHITECTURE.md`, `SECURITY.md` or `docs/STATUS.md` no longer true?
- **The template**: do the ticked boxes fit what the pull request shows? A changed prompt needs a try with a real model, and a changed page a try in a browser.
- **Authorship**: `CLAUDE.md` allows no AI attribution in commits, code or text.

## Do not report

- What formatting, clippy, `tsc` or a failing check already says. Name the failing check once
- Taste, names and other ways to do the same, when a rule does not decide it
- Problems that were there before, except in the one line at the end
- “Could be a problem” without a case in which it is one
- Generated files: `docs/architecture/*.html` and lock files, apart from unexpected packages
- A rule that the code breaks on purpose and explains
