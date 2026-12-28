---
name: check
description: Run the checks of this repository that fit the changed files, and report the results. Use before saying that work is done, before a commit or a pull request, or when asked to run tests, lints or CI checks locally.
argument-hint: "[all]"
---

# Check the change

1. List what changed: `git status --short` and `git diff --stat origin/main...HEAD`.
2. Run the rows that match. With `all`, run every row except the last.

| Changed | Run |
|---|---|
| `crates/`, `Cargo.*` | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` |
| `packages/ui/` | In `packages/ui`: `npm test`, `npm run build` |
| A page or a flow, or the API that it uses | In `packages/ui`: `npm run e2e`. One test: `npm run e2e -- -g "part of its name"` |
| `apps/vscode/` | In `apps/vscode`: `npm test` |
| `apps/desktop/src-tauri/` | There: `cargo test` |
| `docs/architecture/source/` | `node scripts/architecture.mjs --check` |
| `.claude/hooks/`, `.claude/settings.json` | `python3 .claude/hooks/test_hooks.py` |
| `.agents/`, `.claude/skills/`, `requirements/`, `scripts/` | `python3 scripts/sync_skills.py --check`, `python3 -m unittest discover -s scripts/tests -v`, `python3 scripts/check_requirements.py` |
| A prompt | The skill `change-prompt` |
| The desktop app or its installers | `apps/desktop/build.sh`, which takes long. Ask first |

## When a tool is missing

- Rust from Homebrew: `export PATH="/opt/homebrew/opt/rustup/bin:$PATH"`
- Node through fnm: `eval "$(fnm env --shell bash)"`. It must be 22.12 or newer.
- No `node_modules`: `npm ci --ignore-scripts`

## Report

Name each check with its result. For a failure, show the lines that matter, and run it on `origin/main` before calling it an old problem. Say what was not run and why. A user-facing change also has to be used in a browser: skill `try-app`.
