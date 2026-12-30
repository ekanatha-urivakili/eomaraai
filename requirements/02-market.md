# Market & Reference Analysis

Checked 28 December 2026.

## Alternatives compared
| Product | Strengths | Limitations for Eomara AI users | Reference |
|---|---|---|---|
| Claude iOS / Web App | Calm dark/light surfaces, serif greeting, 4-tab bottom bar (`Chat`, `Projects`, `Code`, `Artifacts`), slide-over drawer with Pinned/Recents, grouped Settings sheet with `(i)` popover | Cloud-only, proprietary, subscription billing, data leaves user's machine | [claude.ai](https://claude.ai) (2026-12-28) |
| ChatGPT Mobile / Web App | Fast voice/composer bar, project folders, drawer search | Cloud-only, no local Ollama/daemon ownership, no local sandboxed coding agent | [chatgpt.com](https://chatgpt.com) (2026-12-28) |
| Open WebUI | Self-hosted, Ollama support, PWA installable | Dense admin-style sidebar, lacks dedicated mobile 4-tab `Code` and `Artifacts` hubs and grouped iOS-style Settings sheet | [docs.openwebui.com](https://docs.openwebui.com) (2026-12-28) |

## Positioning & Gaps Closed
- **Local-first parity**: Eomara AI delivers the visual polish and ergonomic 4-tab mobile PWA navigation of leading commercial AI apps while keeping models, files, memory, and coding agents 100% local by default.
- **No vendor lock-in or billing clutter**: Commercial "Billing / Pro plan" controls are replaced with local-first `Models & keys` and `Usage` summaries.
- **Unified creator & coder workspace**: Combining `Code` (local host + agent/team sessions) and `Artifacts` (docs, carousels, diagrams, media) as first-class tabs eliminates burying core Eomara AI features under a generic `More` menu.

# Hand-off: alternatives

This part is short, because the feature connects parts of this app and competes with nothing outside it. Other products were not compared.

| Alternative today | Why it is not enough |
|---|---|
| Copy and paste | Loses the mark for untrusted text, and the lock for cloud models |
| Go on with a task | Works between agent tasks in the same folder only |
| A team of agents | For one coding goal in one repository. It takes no answer of a chat and no review |

# Plans (Phases 2-4): alternatives

This part is short because Plans orchestrate existing local Eomara AI engines without adding a new external product category.

| Alternative today | Why it is not enough |
|---|---|
| Single agent run with `workflow` | One role and one check; cannot chain `passages`, multiple specialized roles, and isolated `review` steps with kept-tree retry |
| Teams (`teams/`) | Requires a git repository, allows only one open team per repo, and only schedules coding cards |
| Phase 1 hand-off | Requires the person to start every step manually and does not support crash recovery or event triggers |
| External orchestrator over MCP (`examples/langgraph`) | Read/search/review only; `eomara mcp-serve` cannot start agent runs or manage approvals |

# Pilot Particle Live Screen: alternatives

This part is short because the feature upgrades Eomara AI's existing local Pilot interface rather than introducing a new external product category.

| Alternative today | Why it is not enough |
|---|---|
| Classic Pilot form page (`/app/pilot`) | Dense card layout with settings, FAQ table, and step lists; hard to glance at across the desk while speaking hands-free |
| Plain compact Pilot box (`/app/pilot/small`) | Text-only status line with no ambient visual distinction between listening, thinking, working, speaking, and waiting for approval |
| Cloud voice-orb assistants (e.g. ChatGPT Voice, Gemini Live) | Cloud-only, cannot operate local desktop apps with deterministic Rust approval rules, and require sending audio off-device |

# Pilot Full Control & Live Action Visibility: alternatives

This part is short because it extends Eomara AI's existing local Pilot rules and desktop/web overlays rather than introducing a new product category.

| Alternative today | Why it is not enough |
|---|---|
| Default Pilot safety mode | Hard-blocks VS Code, Terminal, System Settings, and common shortcuts (`space`, `cmd+l`, `cmd+t`, function keys), preventing owners from automating dev and OS workflows |
| Current Tauri highlight frame only | Only renders when an element has accessibility bounds, skips `open_app`, `press_key`, `menu`, and `type_here`, and disappears after 350 ms |
| Unrestricted desktop automation agents | Lack hard-coded self-approval protection, password-manager/field blocks, and deterministic Rust click-to-approve rails for destructive actions |
