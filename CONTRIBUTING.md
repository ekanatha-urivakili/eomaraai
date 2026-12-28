# Contributing to Eomara AI

Thank you for your interest in contributing to **Eomara AI**. Whether you are fixing a bug, improving documentation, testing on Windows/Linux, or proposing a new feature, contributions are welcome.

By participating in this project, you agree to abide by the [Code of Conduct](CODE_OF_CONDUCT.md).

## Ways to Contribute

- **Report bugs** using the [bug report template](.github/ISSUE_TEMPLATE/bug_report.yml).
- **Suggest features** or discuss design ideas using the [feature request template](.github/ISSUE_TEMPLATE/feature_request.yml) or GitHub Discussions.
- **Improve documentation** (`README.md`, `ARCHITECTURE.md`, `docs/`).
- **Submit code** — bug fixes, tests, accessibility improvements, cross-platform fixes, and new features.

Before starting work on a large feature or architectural change, please open an issue first to align on scope and approach.

## Prerequisites

- **Rust** (Edition 2024, via [rustup](https://rustup.rs/))
- **Node.js >= 22.12** (for the React web app and PWA in `packages/ui`)
- **Ollama** (optional for unit/API/E2E tests, required for testing real local model behavior)
- **macOS** (Apple Silicon recommended), **Windows 10/11**, or **Linux**

## Local Setup

```bash
git clone https://github.com/<your-username>/eomaraai.git
cd eomaraai
git remote add upstream https://github.com/ekanatha-urivakili/eomaraai.git
```

To run the app locally:

```bash
./start.sh
```

> **Important:** Never run tests or experiments against your real data in `~/.local/share/eomara` (or `%LOCALAPPDATA%\EomaraAI\data` on Windows). Always isolate with a temporary `EOMARA_DATA` directory and a different `EOMARA_PORT`.

## Project Layout

| Path | Description |
|---|---|
| `crates/eomara-core` | Storage (SQLite), models, prompts, agents, tools, reviews, MCP, HTTP API |
| `crates/eomara-daemon` | `eomarad` server binary and `eomara` CLI / TUI |
| `packages/ui` | React 19 + Vite web app, PWA, service worker, Vitest & Playwright E2E |
| `apps/vscode` | VS Code extension |
| `apps/desktop` | Tauri desktop app wrapper and installers |
| `docs/` | Feature guides, design docs, status matrix, and architecture diagrams |
| `.agents/skills` | Skills for coding agents. Edit them here only: `python3 scripts/sync_skills.py` copies them to `.claude/skills` |
| `requirements/`, `policies/`, `domains/` | Requirement files, and the policy and domain references they use |

See [AGENTS.md](AGENTS.md) and [ARCHITECTURE.md](ARCHITECTURE.md) for detailed architecture and engineering invariants.

## Engineering Rules

Please keep these core principles in mind when submitting changes:

- **Errors:** Return `ApiError` or `anyhow`-style errors. Avoid `unwrap()` / `expect()` on input, network, file, or model data (fine in tests, constants, and locks).
- **Safety (`unsafe`):** Avoid `unsafe` except where strictly required (ending a process group or setting the environment before threads start).
- **Database:** Keep SQLite work synchronous and short. Never hold the connection lock across an `.await`. Always filter user data queries by `user_id` (return `404`, not `403`, for another user's row).
- **Migrations:** Add a new step to `MIGRATIONS` for schema changes. Never edit existing migrations.
- **Cross-platform:** The engine must compile and pass tests on Windows too. Guard `std::os::unix` with `#[cfg(unix)]` and route paths through `tools::real`.
- **Untrusted input:** Model output, files, web pages, and tool results are untrusted and must enter prompts through `guard::wrap_untrusted`.
- **Tool limits & cloud routing:** Enforce tool limits in Rust (`tools.rs`, `agents.rs`), never only in prompts. Only a model explicitly named `provider/model` (or a selected Ollama cloud tag) leaves the machine.
- **Ollama caching:** Never send `num_ctx` to Ollama (it reloads the model), and keep the system preamble free of dates and user names so prompt caching is preserved.
- **Context limits:** Report overflow with the `context` event instead of truncating silently.
- **Dependencies:** Avoid adding unnecessary dependencies. If you add one, explain why in your commit message and PR description.
- **Docs:** Update `ARCHITECTURE.md` in the same PR when a module, flow, table, or limit changes.

## Running Checks & Tests

Run the relevant checks before opening a pull request:

```bash
# Rust formatting, Clippy, unit & API integration tests (no cloud keys needed)
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Web UI unit tests & production build (Node >= 22.12)
cd packages/ui
npm ci --ignore-scripts
npm test
npm run build

# End-to-end tests in Chrome (isolated temp data & fake model)
npm run e2e

# Skills, requirement files and hooks (Python 3, from the root of the repository)
cd ../..
python3 scripts/sync_skills.py --check
python3 -m unittest discover -s scripts/tests -v
python3 scripts/check_requirements.py
python3 .claude/hooks/test_hooks.py
```

### The `requirements` check on GitHub

Watch the [Projects First setup walkthrough](docs/assets/projects-first-skills-setup.mp4) with the [downloadable English captions](docs/assets/projects-first-skills-setup.vtt). The test counts in the video reflect the original recording.

Put a new feature on a `feat/` branch. A pull request from such a branch that changes anything besides documents, skills, policies and scripts also runs `python3 scripts/check_requirements.py --gate`. That fails until the maintainer has confirmed the files in `requirements/`. If it is red for that reason only, say so in the pull request: a contributor cannot repair it, and must not write `requirements/confirmation.json`. Fixes, chores and documents, on branches with other names, do not need it.

The confirmation records the exact requirements checked, including additional Markdown files numbered `01` through `06`. Adding, removing or editing a checked file requires the maintainer to confirm again. The gate checks file contents and the recorded reviewer name. The maintainer verifies who approved the requirements when reviewing the pull request.

### Testing Guidelines

- **Every bug fix should include a test** that fails without the fix.
- Tests must **never call real cloud APIs** and must require **no API keys**.
- API tests in `crates/eomara-core/tests` run the real router against a temporary database with fake model servers.
- **Prompt changes** should also be tested manually against a real Ollama model, because fake model servers cannot catch regressions in model output quality.
- For UI or behavior changes, verify the feature in a real browser.

## Pull Request Workflow

1. Create a focused branch from `main`:
   ```bash
   git checkout -b feat/short-description
   # or: fix/short-description, docs/short-description
   ```
2. Keep pull requests focused on a single concern so they are easy to review.
3. Use clear commit messages (e.g., `feat: ...`, `fix: ...`, `docs: ...`, `test: ...`, `refactor: ...`).
4. Push your branch to your fork and open a Pull Request against `main`.
5. Fill out the PR template checklist, including how you tested your change.

## Security Issues

Please **do not** report security vulnerabilities in public GitHub issues. See [SECURITY.md](SECURITY.md) for the security model and how to report vulnerabilities responsibly via GitHub's private security advisory reporting or by contacting the maintainer directly.

## License

By contributing to Eomara AI, you agree that your contributions will be licensed under the [MIT License](LICENSE).
