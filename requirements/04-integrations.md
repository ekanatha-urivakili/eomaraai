# Integration Requirements

Checked 28 December 2026. Reference baseline: `policies/company-apis.md` and `docs/STATUS.md`.

## Supplier & Local Integration Status
| Integration | Purpose in PWA Redesign | Policy / Constraint | Status |
|---|---|---|---|
| Local Eomara Daemon HTTP/SSE API | Serves chats, projects, pins, coding sessions, artifacts, host status, and settings over `127.0.0.1` / LAN HTTPS | Same-origin session cookie (`HttpOnly`, `SameSite=Strict`), `user_id` isolation | Active |
| Local Ollama Engine | Default local LLM inference for Chat, Projects, Code, and Artifacts | Never send `num_ctx`; local lane sharing via `Llm::take_lane` | Active |
| Optional Cloud Providers (OpenAI, Anthropic, Gemini) | User-supplied API keys only; never used unless user picks `provider/model` | User-owned keys; never auto-escalate local chats ([OpenAI Policy](https://openai.com/policies/usage-policies/), checked 2026-12-28) | Active (opt-in) |
| MCP Tool Servers / Plugins | Surfaced via `+` composer popover, Drawer `More -> Plugins`, and Settings `Plugins` | Off by default; per-tool Allow/Ask/Block enforced in Rust | Active |
| Browser Web APIs (Camera/File picker, Speech/MediaRecorder, Service Worker) | `+` popover attachments (`Camera`, `Photos`, `Files`), voice dictation, offline PWA shell | Require explicit user gesture; no private data cached in Service Worker | Active |

## Integration Requirements
- [IR-1] Must: Serve all new PWA navigation data (pinned items, project workspace metadata, Code devices/sessions, and Artifacts index) through the existing local daemon HTTP API without adding external cloud dependencies (source: docs/STATUS.md and AGENTS.md, trace: BR-3, BR-4)
- [IR-2] Must: Ensure cloud model providers are never invoked by the redesigned Chat, Code, or Artifacts composers unless the user explicitly selects a `provider/model` name (source: AGENTS.md Rules for models, trace: BR-5)
- [IR-3] Should: Surface connected MCP servers and plugins in the composer `+` menu, navigation drawer, and Settings without bypassing existing per-tool approval rules (source: SECURITY.md MCP boundaries, trace: BR-2, BR-5)

## Hand-off
No new supplier. Local models through Ollama and optional cloud models are used as they are today.

- [IR-4] Must: Work through the local daemon alone, without a new outside service, download or dependency (source: AGENTS.md, trace: BR-7)

## Plans (Phases 2-4)
No new third-party service or Rust crate dependency is required. Plans reuse local Ollama, optional user-configured cloud providers, local `git`, and existing GitHub API integration (when already enabled by the user).

- [IR-5] Must: Reuse the existing local daemon HTTP API, SQLite database, `git` worktree helpers, and LLM turn/lane scheduler without adding external services or new Cargo dependencies (source: AGENTS.md and docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md section 6, trace: BR-9, BR-10)
- [IR-6] Must: Poll GitHub pull requests for PR triggers only when the user's existing GitHub connection is active and within normal rate limits, without installing git hooks or exposing inbound webhooks (source: docs/AGENTIC_ORCHESTRATOR_ARCHITECTURE.md LLD-06, trace: BR-11, BR-12)

## Pilot Particle Live Screen
No new supplier, backend endpoint, or runtime package dependency is required.

- [IR-7] Must: Drive the live particle screen and desktop floating Pilot window exclusively from existing local daemon endpoints (`/api/pilot`, `/api/pilot/tasks`, `/api/agent/runs`, `/api/voice/transcriptions`) and standard browser Canvas 2D and Web Audio APIs without adding external services or new runtime dependencies (source: AGENTS.md and IR-1, trace: BR-13, BR-14)

## Pilot Full Control & Live Action Visibility
No new third-party service or Rust/npm dependency is required.

- [IR-8] Must: Extend the existing local `/api/pilot` settings and `?brief=1&marks=1` polling contract between `eomarad`, the Tauri desktop app, and the web UI without adding external services or new crate/package dependencies (source: AGENTS.md, IR-1, trace: BR-16, BR-17)
