# Changelog

All notable changes to Eomara AI are documented in this file.

## [Unreleased]

### Added
- **History** (`/app/history`): every chat, also the archived ones, by day, with a search in titles and filters for state, project and time. It takes the place of the page **Archived**.
- **Carousel Studio, new design**: write slides with a model from a topic, change each one beside the preview, edit the post text, and download a ZIP with pictures and text, a PDF, one picture, or the text.
- Templates can be deleted in the studio. Built-in themes can be removed and restored.

### Changed
- The logo is in the sidebar and the menu, and its mark is in the panel of the VS Code extension.
- **More** is at the top of the sidebar, above projects and chats, and can be closed. Chat titles have no date.
- The list in Settings is wider, with one line for each label.
- Slides that you changed by hand are replaced only after a question.

## [1.5.0]

### Added
- **Live screen for Pilot** (`/app/pilot/live`): particles that show whether it listens, thinks, works, speaks or waits for you, with the microphone, Type and Stop. The small window of the desktop app looks the same.
- `README.md` has a new order, with pictures and videos in place of the GIFs. `scripts/record-media.mjs` makes them.
- **Full Control mode for Pilot**, off at first and only switched on at the computer itself: Pilot can work in terminals, code editors and system settings. Each step that changes something there needs a press of the button. Password managers, password fields and Eomara AI itself stay closed.
- The desktop app shows each step of Pilot in a banner, and the live screen lists the last steps.

### Changed
- The light theme is pure white, and the dark theme is neutral. Whoever used Sepia now gets the default theme.

### Fixed
- Pilot, live screen and small window: Yes, No, Stop and the microphone stay in view during a question, also at 320×420. The buttons are at least 40 pixels high.
- The live screen and small window release the microphone when hidden. Switching Pilot off stops the task through the engine and replaces the particles with a still picture.
- When a task stops while **Keep listening** is on, the words say that the microphone is still open.
- Screen readers hear results and errors there, and **Start fresh** and the note about a cloud model are back.

### Removed
- The theme Sepia.

## [1.4.0]

### Added
- **Multi-step Plans, Crash-Safe Restart Recovery, and Event Triggers (PR #66)**:
  - Multi-step **Plans** (`missions/`, `schema_22.sql`, `/app/plans`, `eomara plan`) chaining Knowledge `passages`, `agent`, and `review` steps (up to 12 steps, up to 2 automatic review correction retries) in one isolated copy with shared `teams/rules.rs` scheduling, live cloud-lock re-checks, secret redaction, truncation notices, and per-action approvals on tainted steps.
  - Crash-safe restart recovery (`missions::after_a_restart`, pre-execution `run_steps` logging for approved and unprompted tool calls, kept `start_tree` snapshots, **Again** / **Leave out**).
  - Event-driven Plan triggers (`/api/mission-triggers`, `schedule`, `git_commit` ref polling ignoring Eomara-made commits, and `github_pr` polling) with engine-side quiet hours (`prefs::is_quiet`), cooldowns, and daily token caps.
- **Local macOS release & manual Windows installer workflow (PR #65)**: `scripts/release-mac.sh` builds, verifies, tags, and publishes macOS `.dmg` and VS Code `.vsix` locally, with on-demand Windows builds via `gh workflow run installers.yml --ref <version>`.

## [1.3.0]

### Added
- **Chat context and media (PR #49)**: video and web context in chats, carousel templates that save themselves, and video generation from a reference.
- **MCP elicitation and sampling (PR #53)**: forms that an MCP server asks you to fill in, and model sampling that needs your approval.
- **Wider screens (PR #55)**: Agents, Space, More and Settings use the width, as Pilot does.
- **Projects First Agent Skills**: Integrated the [Projects First Agent Skills](https://github.com/ekanatha-urivakili/projects-first-agent-skills) workflow into `.agents/skills/` (synced to `.claude/skills/`), `policies/`, `domains/`, `requirements/`, and CI (`scripts/check_requirements.py`), and added the reference link to `README.md`.
- **Hand On a Result (PR #60, #61)**: “Continue with an agent” below an answer, a finished task or a review, `--from-task` and `--from-review` of `eomara ask`, and cloud locks that follow text from a folder or collection into later chats and tasks.
- **Editorial Light & Dark PWA Redesign (PR #59)**: 4-tab mobile/responsive navigation (`Chat`, `Projects`, `Code`, `Artifacts`), slide-over navigation drawer, grouped Settings sheet, and supporting backend overview/artifact endpoints.

### Fixed
- Videos are as long as asked (PR #49 to #52).
- Messages about missing media and voice engines fit the operating system, say how to add them, and the default engine path on Windows is right (PR #47).
- Thin scrollbars in the web app, PWA, desktop app and VS Code panel, and evenly sized radio buttons and toggles (PR #54, #55).
- **Teams engine concurrency, security, and recovery**:
  - Blocked direct cancellation of team-managed runs via `POST /api/agent/runs/{id}/cancel` (`409 of_a_team`).
  - Revalidated folder grants and cloud consent before every LLM turn and retry in `agents.rs`, `teams/check.rs`, and `teams/report.rs`.
  - Rolled back `refs/eomara/{team}/team` and removed `joined-{n}` when `put_together` fails to commit on concurrent card drop.
  - Checked and raised `rev` in one SQL statement on `teams::change` and `teams::begin`, so only one of two changes at the same moment counts, acquired `live.join` before checking `digest` in `teams/ending.rs::make`, and bound `review_findings.card_n` directly to the created card number in `teams/report.rs::task`.
  - Preserved bounded raw output (`coverage.raw`) when a reviewer pass returns malformed JSON, and showed it as plain text in the report of the web app, in `eomara team report` and on the terminal board.
- **Teams cross-client parity & regressions**:
  - **CLI**: Sanitized team names in the `eomara team delete` confirmation prompt.
  - **TUI**: Polled boards with `?since={mark}` to skip unchanged state, while the live words of an open task go on, and counted paused teams with `why_code` in `Board::needs()`.
  - **Web / PWA**: Restored `<NeedsYou />` on `CodeHub`, enforced a 500 ms cooldown and `[contenteditable]`/`[role="menu"]` guards on single-key `y`/`n` approvals in `CardPanel`, and removed `role="status"` from the 1.2 s streaming tick.
  - **VS Code**: Prompted for unsaved files (`Save and Take` / `Use On-Disk Files` / cancel) right before the result is taken, also when a file was changed while the preview was open, and supported subfolder matching for workspace teams.

### Removed
- Removed superseded root draft documents (`GEMINI_MULTI_AGENT_ARCHITECTURE.md` and `Local AI Agent Architecture.md`) now consolidated into `docs/MULTI_AGENT_ARCHITECTURE.md` and `ARCHITECTURE.md`.

## Earlier Releases

See [GitHub Releases](https://github.com/ekanatha-urivakili/eomaraai/releases) for full release notes and installers for [1.3.0](https://github.com/ekanatha-urivakili/eomaraai/releases/tag/1.3.0), [1.2.0](https://github.com/ekanatha-urivakili/eomaraai/releases/tag/1.2.0), [1.1.0](https://github.com/ekanatha-urivakili/eomaraai/releases/tag/1.1.0), [1.0.2](https://github.com/ekanatha-urivakili/eomaraai/releases/tag/1.0.2), [1.0.1](https://github.com/ekanatha-urivakili/eomaraai/releases/tag/1.0.1), and [1.0.0](https://github.com/ekanatha-urivakili/eomaraai/releases/tag/1.0.0).
