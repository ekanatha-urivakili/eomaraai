# Language Performance Comparison & Rust Architecture Document

> **History.** This was the design before the Rust edition was built. [ARCHITECTURE.md](ARCHITECTURE.md) describes the app as it is, and its [section 14](ARCHITECTURE.md#14-decisions-and-differences-from-the-design) says what became different. The figures in part 1 were not measured in this project.

## Part 1: Language Performance Comparison (Rust vs. Go vs. Node.js vs. Python)

Ranked by raw execution speed and memory efficiency, the order is **Rust > Go > Node.js > Python**.

| Dimension | Rust | Go | Node.js (TypeScript) | Python |
|---|---|---|---|---|
| **Raw CPU & Parsing Speed** | Fastest (C/C++ parity, zero GC) | Very fast (~1.2–2× slower than Rust; low-pause GC) | Moderate (V8 JIT fast for JS, weak for heavy CPU) | Slowest natively (relies on C/Rust extensions) |
| **Idle Memory Footprint** | Lowest (~15–45 MB incl. Tauri v2 shell) | Very low (~20–40 MB backend; +browser/WebView) | High (~300–900 MB with Electron + V8) | Moderate–High (~80–250 MB+) |
| **CLI Cold Start** | Instant (<10 ms) | Instant (~10–25 ms) | Noticeable (~80–200 ms) | Slow (~100–300 ms+) |
| **Desktop App Packaging** | **Best-in-class** via Tauri v2 (~15–22 MB binary) | Good via Wails (WebView) or embedded browser SPA | Heavy via Electron (~100–200 MB installer) | Poor for polished cross-platform native desktop |
| **Coding & AST Tooling** | Native `tree-sitter`, `ripgrep` crates, `gix` (Git) | Requires CGO for `tree-sitter`; slower C-bridge | Good JS/TS tooling; native addons complicate builds | Strong AI libs, weaker native IDE/CLI distribution |
| **MCP Ecosystem** | Official `rmcp` SDK (v3.x, `stdio` + Streamable HTTP) | Official/community Go SDKs (maturing) | Official TS SDK (most widely used for MCP servers) | Official Python SDK (dominant in AI prototyping) |
| **Development Velocity** | Steepest learning curve; slower compile cycles | Fast builds, simple concurrency, high team velocity | Fast iteration; shares language with React & VS Code | Fastest prototyping; weak packaging for end users |

### The Practical Bottleneck Caveat
When running an AI agent, **90%+ of wall-clock latency is LLM inference** (GPU/NPU token generation or network RTT), not your orchestration language. Go and Rust will feel virtually identical while streaming tokens from Ollama or a cloud API.

### Why Rust Pulls Ahead for This Roadmap
* **RAM headroom for local LLMs:** Local quantized models compete directly with your app for system RAM. A Tauri v2 (Rust) desktop app idles around ~40 MB, whereas an Electron/Node.js shell easily burns 500–900 MB.
* **Native code intelligence without FFI pain:** For coding and code reviews, Rust lets you embed `ripgrep`'s actual search crates (`grep-searcher`, `ignore`), `tree-sitter` for multi-language AST symbol parsing, and `gix` (pure-Rust Git) directly in-process with zero CGO cross-compilation headaches.
* **One core across four surfaces:** A single Cargo workspace compiles into a background daemon, a zero-latency CLI/TUI, a cross-platform Tauri v2 desktop app, and a sidecar binary for a thin TypeScript VS Code extension.
* **When Go still wins:** If shipping speed and low cognitive overhead matter most right now—and you are happy using Wails or a browser-hosted SPA—Go remains an excellent choice.

---

## Part 2: Architecture Document — Local AI Coding & MCP Agent (Rust Edition)

**Version:** 2.0 (Rust Multi-Surface Edition)  
**Status:** Draft for Implementation  
**Scope:** Local-first AI coding, code review, and general-purpose agent powered by a shared **Rust core + local daemon**, serving **macOS / Windows / Linux Desktop apps (Tauri v2 + React/Vite/TS)**, a **VS Code Extension**, and an **interactive CLI/TUI**, with full **Model Context Protocol (MCP)** client and server support.

---

### 1. Overview

#### 1.1 Architectural Evolution from the Go v1 Design

The Go v1 architecture models a single-process localhost web server embedding a React SPA for browser-based chat and document RAG. Supporting **desktop apps, a VS Code extension, a terminal CLI, automated code reviews, and external MCP apps simultaneously** introduces three new requirements that drive a shift in topology:

1. **Multi-client concurrency on shared state:** A user may start a code review in VS Code, inspect diffs in the Desktop app, and run a follow-up patch from the CLI against the same session without corrupting SQLite or spawning duplicate MCP servers.
2. **Codebase-native intelligence:** Plain text chunking is insufficient for code reviews; the agent needs AST-aware symbol indexing (`tree-sitter`), Git diff/blame awareness, and safe rollback checkpoints.
3. **External app connectivity via MCP:** The agent must act as an **MCP Host/Client** (connecting to GitHub, Jira, Postgres, Playwright, Linear, Slack, etc.) and optionally as an **MCP Server** (exposing its workspace index and review tools to other IDEs/agents).

#### 1.2 Design Goals

| Goal | Architectural Consequence |
|---|---|
| **Offline & Private by Default** | Local inference (Ollama / `llama.cpp`), local persistence, zero telemetry; cloud models and network MCP servers are explicit opt-in |
| **Shared Daemon, Thin Clients** | One `eomarad` Rust daemon owns sessions, SQLite/vector indices, and MCP connections; Desktop, VS Code, and CLI are thin clients |
| **Shared UI Across Desktop & VS Code** | A single React + Vite + TypeScript UI component library renders inside both the Tauri v2 WebView and the VS Code Webview panel |
| **Minimal Memory Overhead** | Tauri v2 (~40 MB idle RAM) + native Rust daemon preserves maximum RAM/VRAM for local LLMs |
| **Deterministic, Safe Code Editing** | All edits run through structured diffs, human approval gates, and automatic Git/snapshot rollback checkpoints |
| **First-Class MCP Interoperability** | Built on the official Rust MCP SDK (`rmcp`), supporting both `stdio` child processes and Streamable HTTP transports |
| **Zero Contract Drift** | Rust structs generate TypeScript types (`ts-rs` / `tauri-specta`) automatically in CI |

#### 1.3 Glossary (Extensions to v1)

* **Workspace** — A registered Git repository or local folder with its own AST index, symbol graph, `AGENTS.md` project rules, and isolated approval policy.
* **Checkpoint** — A lightweight pre-edit snapshot (Git tree object or content-addressed backup) created automatically before the agent writes files or applies patches, enabling one-click undo.
* **Review Run** — A structured multi-pass code review over a Git diff (staged changes, branch diff, or commit range) emitting typed findings (`severity`, `file`, `line_range`, `category`, `suggested_patch`).
* **MCP Connector** — A configured external MCP server (local `stdio` command or remote Streamable HTTP endpoint) whose tools, resources, and prompts are dynamically mounted into the agent's tool registry.

---

### 2. High-Level Architecture

```mermaid
flowchart TB
    subgraph Clients["Client Surfaces (Shared Protocol & Shared React UI)"]
        DESKTOP["Desktop App (macOS / Win / Linux)<br/>Tauri v2 + React/Vite/TS"]
        VSCODE["VS Code Extension<br/>TS Host + Inline Comments + Shared React Webview"]
        CLI["CLI & TUI<br/>clap + ratatui (Interactive & Headless CI)"]
    end

    subgraph Daemon["eomarad — Local Rust Daemon (Tokio Async Runtime)"]
        IPC["Transport Layer<br/>Unix Socket / Named Pipe + Loopback HTTP/WS (axum)"]
        BUS["Durable Event Bus<br/>SQLite Event Log + tokio::broadcast"]
        ORCH["Agent Orchestrator<br/>Turn Loop, Sub-agents, Context Budget"]
        CODE["Coding & Review Engine<br/>tree-sitter AST, gix Git, ripgrep, Patch/Checkpoint"]
        TOOLS["Native Tool Registry & Sandbox<br/>Capability Guards + Approval Gate"]
        MCP["MCP Hub (rmcp)<br/>MCP Client Pool + Optional MCP Server"]
        RETR["Hybrid Retrieval Engine<br/>AST Code Chunker + Doc Ingest + Reranker"]
        MODEL["Model Gateway<br/>Ollama / llama.cpp / OpenAI / Anthropic / Gemini"]
    end

    subgraph Persist["Local Storage (Dual-Engine)"]
        SQL[("SQLite (WAL + FTS5)<br/>Sessions, Events, Reviews, Approvals")]
        VEC[("Vector Store<br/>sqlite-vec (Default) / Embedded LanceDB (Scale)")]
        BLOB[("Artifact & Checkpoint Store<br/>Content-Addressed Files")]
    end

    subgraph External["Local Runtime & External Apps"]
        LLM[("Local LLM Runtime<br/>Ollama / llama-server")]
        REPO[("User Workspaces<br/>Git Repos & Filesystem")]
        APPS["External MCP Servers<br/>GitHub, Postgres, Linear, Browser, Custom"]
    end

    DESKTOP <-->|"Tauri IPC / UDS + WS"| IPC
    VSCODE <-->|"UDS / Named Pipe + WS"| IPC
    CLI <-->|"UDS / Named Pipe + WS"| IPC

    IPC <--> BUS
    IPC --> ORCH
    ORCH --> CODE
    ORCH --> TOOLS
    ORCH --> MCP
    ORCH --> RETR
    ORCH --> MODEL
    ORCH --> BUS

    CODE --> REPO
    TOOLS --> REPO
    MCP <-->|"stdio / Streamable HTTP"| APPS
    MODEL <-->|"HTTP SSE / NDJSON"| LLM

    ORCH --> SQL
    BUS --> SQL
    RETR --> SQL
    RETR --> VEC
    CODE --> BLOB
    TOOLS --> BLOB
```

#### 2.1 Process & Deployment Modes

Using a **Library-First Cargo Workspace** gives you two clean operating modes without duplicating business logic:

1. **Daemon Mode (Default for Multi-Surface):** `eomarad` runs as a lightweight user-level background process (auto-started on demand by Desktop, VS Code, or CLI if not running; idle-shuts down optionally). It binds a **Unix Domain Socket** (`~/.local/share/eomara/eomarad.sock` on macOS/Linux) or **Windows Named Pipe** (`\\.\pipe\eomarad`) plus an authenticated `127.0.0.1` HTTP/WS port for WebViews.
2. **Embedded / Standalone CLI Mode:** For headless CI code reviews (e.g., `eomara review --diff origin/main...HEAD --standalone`), the CLI instantiates `eomara-core` directly in-process with zero daemon lifecycle overhead.

#### 2.2 Technology Stack & Compatible UI / Database Choices

| Layer | Choice | Rationale |
|---|---|---|
| **Core Language & Async** | Rust (Edition 2024) + `tokio` | Zero-GC performance, compile-time thread safety, single native binaries across OSes |
| **HTTP / WS / IPC Server** | `axum` + `tower` + `tokio-tungstenite` | Ergonomic typed extractors, middleware ecosystem, native UDS & loopback support |
| **Desktop Shell** | **Tauri v2** | Uses OS WebView (WebKit/WebView2/WebKitGTK); ~15–22 MB bundles, ~40 MB idle RAM, built-in updater, tray icon, and `Channel` streaming |
| **Web / Desktop / Webview UI** | **React 19 + Vite + TypeScript** | Reuses your existing frontend stack; structured as a shared monorepo package (`packages/ui`) consumed by both Tauri and VS Code Webview |
| **UI State & Code Rendering** | Zustand + TanStack Query + Tailwind CSS v4 + Shiki / Monaco Diff | Frame-batched token streaming, crisp syntax highlighting, side-by-side code review diffs |
| **Type Safety (Rust ↔ TS)** | `ts-rs` (or `tauri-specta`) | Auto-generates TypeScript interfaces directly from Rust `#[derive(Serialize, TS)]` structs—eliminates OpenAPI YAML drift |
| **CLI & Terminal UI** | `clap` v4 + `ratatui` + `crossterm` | Instant-start CLI commands plus rich interactive TUI for terminal coding, diff approvals, and live token streaming |
| **VS Code Extension** | TypeScript (`vscode` API) | Thin native host for inline `CommentController` review threads, `CodeAction` quick-fixes, diff editors, and sidebar Webview |
| **Primary Database (Relational + FTS)** | **SQLite (WAL mode)** via `sqlx` (bundled SQLite + FTS5) | Compile-time SQL verification, single-file durability, sub-millisecond WAL writes, built-in BM25 full-text search |
| **Vector Database (Semantic Search)** | **Default:** `sqlite-vec` <br/>**Scale Option:** Embedded **LanceDB** (`lancedb` crate) | Start with zero-dependency single-file `sqlite-vec` alongside FTS5. Swap the `VectorStore` trait to embedded LanceDB (disk-backed Arrow/IVF-PQ, zero-copy) when indexing massive monorepos (>100k chunks) |
| **Code Intelligence** | `tree-sitter` + `grep-searcher` + `ignore` + `gix` + `similar` | Native-speed AST parsing, `.gitignore`-aware search, pure-Rust Git diff/blame, unified patch generation |
| **MCP Integration** | **`rmcp`** (Official Rust MCP SDK, v3.x) | Full MCP Client & Server support (`stdio` + Streamable HTTP, JSON Schema via `schemars`, OAuth & elicitation) |
| **Secrets Management** | `keyring` crate | Native macOS Keychain, Windows Credential Manager, and Linux Secret Service |
| **Observability** | `tracing` + `tracing-subscriber` + optional `opentelemetry` | Structured async span logging across turns, tool calls, and MCP requests |

---

### 3. System Components

#### 3.1 Shared Frontend (`packages/ui`) & Multi-Surface Clients

Instead of building two separate UIs for Desktop and VS Code, factor the React + Vite + TypeScript frontend into a shared workspace package with an injected **Transport Adapter**:

```typescript
export interface AgentTransport {
  request<T>(method: string, path: string, body?: unknown): Promise<T>;
  subscribe(sessionId: string, afterSeq: number, onEvent: (ev: AgentEvent) => void): () => void;
  openFileInEditor?(path: string, line?: number): void;
  applyPatchNative?(patch: FilePatch): Promise<void>;
}
```

* **Tauri v2 Desktop App (`apps/desktop`):** Implements `AgentTransport` via Tauri IPC commands + **Tauri v2 `Channel`** (true low-latency token streaming without buffering) or direct loopback WebSocket to `eomarad`. Adds OS-native features: system tray quick-prompt, global hotkey, native folder picker, drag-and-drop files, and multi-window diff inspector.
* **VS Code Extension (`apps/vscode`):**
  * **Extension Host (TypeScript):** Connects to `eomarad` over Unix Socket / Named Pipe (auto-spawning the bundled sidecar if not running).
  * **Native IDE Integration:** Registers a `vscode.CommentController` so AI code review findings appear as **native inline review comments** with one-click *"Apply Suggested Fix"* and *"Ask Agent Follow-up"* buttons, plus `DiagnosticCollection` squiggles and active editor context injection (current file, cursor selection, open tabs, compiler diagnostics).
  * **Sidebar Chat:** Mounts the exact same React `@eomara/ui` bundle inside a VS Code Webview, bridging messages via `vscode.postMessage`.
* **CLI & TUI (`apps/cli`):**
  * Interactive TUI (`eomara`) built with `ratatui` following The Elm Architecture (TEA): split-pane chat + streaming diff preview + approval modal (`[a]pprove / [d]eny / [s]ession-allow`).
  * Non-interactive scripting mode for workflows and CI:
    * `eomara review --staged` (pre-commit AI review)
    * `eomara review --base main --format sarif` (GitHub/GitLab CI security & quality gate)
    * `eomara ask "explain auth middleware" --file src/auth.rs`
    * `eomara mcp list | add | test`

#### 3.2 Agent Orchestrator (`crates/eomara-core`)

Retains the deterministic, auditable turn loop from the Go v1 design (per-session serialization, step budgets, cooperative cancellation, token budgeting), upgraded with coding-agent primitives:

1. **Context & Prompt Assembler:**
   * Layered assembly: System prompt → Workspace `AGENTS.md` / `.eomara/rules.md` → Active IDE context (open file, selection, diagnostics) → Repo map (top-level `tree-sitter` symbols) → Hybrid-retrieved code/doc chunks → Compacted conversation history → User turn.
   * **Context Compaction:** When history nears 75% of the model's context window, older tool outputs are pruned first, followed by an optional background summarization pass instead of blunt hard-truncation.
2. **Scoped Sub-Agents (Read-Only Parallelism):**
   * Supports spawning bounded read-only sub-agents (e.g., *Security Reviewer*, *Performance Reviewer*, *Codebase Explorer*) with isolated context windows and `ReadOnly` capability grants, merging their structured JSON outputs back into the parent turn.
3. **Cancellation & Safety Guards:**
   * Uses `tokio_util::sync::CancellationToken` hierarchies: cancelling a turn cancels the active LLM stream, kills child shell processes (process-group kill), and sends MCP `notifications/cancelled` to in-flight MCP tool calls.

#### 3.3 Coding & Code Review Engine (`crates/eomara-code`)

Purpose-built subsystems that differentiate a coding agent from a generic chat wrapper:

* **AST Symbol Indexer (`tree-sitter`):** Incrementally parses changed files (watching filesystem events via `notify`) into functions, structs/classes, traits/interfaces, and imports. Chunks code at **syntactic boundaries** (whole functions/methods + doc comments + enclosing type signature) rather than arbitrary token splits.
* **Fast Workspace Search:** Embeds `ignore` + `grep-searcher` (the engine behind `ripgrep`) directly in Rust—respecting `.gitignore`, skipping binaries, and returning ranked matches in milliseconds without shelling out.
* **Structured Code Review Pipeline:**
  1. Computes diff via `gix` (staged, unstaged, commit range, or PR patch).
  2. Resolves surrounding AST definitions and call-site references for every modified symbol (preventing hallucinated reviews caused by missing context).
  3. Runs configurable review passes (Correctness, Security/OWASP, Concurrency, Style/Conventions) against the model using structured JSON output.
  4. Validates line numbers against the actual diff hunks (dropping hallucinated line references) and persists findings into SQLite so Desktop, VS Code, and CLI render identical review threads.
* **Safe Patch Engine & Checkpoints:**
  * Supports targeted search-and-replace hunks and unified diffs rather than rewriting entire files.
  * Before mutating any workspace file, hashes and records a **Checkpoint** (`checkpoints` table + artifact store). Users can revert an entire agent turn atomically with `eomara undo` or a single click in the UI.

#### 3.4 MCP Hub (`crates/eomara-mcp`)

Built on the official **`rmcp`** Rust SDK:

* **MCP Client Pool (Connecting to External Apps):**
  * Configured via `~/.config/eomara/mcp.json` (compatible with standard `mcpServers` JSON format) plus workspace-scoped `.eomara/mcp.json` (which always requires explicit user trust approval before first launch).
  * Supports **Stdio transport** (spawning local servers like `npx`, `uvx`, or compiled binaries as managed child processes with scrubbed environment variables) and **Streamable HTTP transport** (remote/SaaS MCP servers with OAuth 2.1 + PKCE token storage in the OS keychain).
  * **Tool Namespacing & Discovery:** Discovered external tools are registered in the unified tool registry as `mcp__<server_id>__<tool_name>` with their JSON Schemas cached. Supports MCP **Resources** (attachable via `@mcp://...` mentions in chat), **Prompts** (slash commands), and **Elicitation** (forwarding interactive MCP server prompts to the UI).
  * **Per-Tool Policy:** Read-only MCP tools (annotated `readOnlyHint: true`) can be auto-approved per server; mutating/destructive MCP tools default to requiring human approval.
* **MCP Server Mode (`eomara mcp-serve`):**
  * Exposes `eomarad`'s own codebase search, AST symbol lookup, and code review runner over `stdio` or Streamable HTTP so external tools (Claude Desktop, Cursor, Zed, CI scripts) can call into your agent.

#### 3.5 Model Gateway (`crates/eomara-models`)

Provider-agnostic async trait returning a unified `Pin<Box<dyn Stream<Item = Result<ChatEvent>>>>`:

* **Local First (Default):**
  * **Ollama** (`/api/chat` NDJSON streaming + tool calling + embeddings).
  * **llama.cpp / vLLM / LM Studio** (OpenAI-compatible `/v1/chat/completions` SSE).
  * **Optional In-Process Runtime (v2 feature flag):** `mistral.rs` or `llama-cpp-2` compiled behind a Cargo feature flag for zero-setup embedded small models (e.g., local embeddings via `fastembed-rs` using ONNX Runtime, removing even the Ollama dependency for embeddings).
* **Optional Cloud Providers (Opt-in per Workspace/Session):** Anthropic, OpenAI, and Google Gemini adapters, clearly badged in the UI with a visual privacy indicator (`LOCAL` vs. `CLOUD`) and workspace-level data-egress locks (e.g., *"Block cloud models for this repo"*).
* **Reliability:** Token-level circuit breaker, no mid-stream retries after first emitted delta, and automatic JSON tool-call repair pass for smaller local models that emit minor syntax errors.

#### 3.6 Native Tool Registry & Sandbox (`crates/eomara-tools`)

Extends the v1 tool set for engineering workflows:

| Tool | Capability | Default Approval | Behaviour |
|---|---|---|---|
| `read_file` | FS (read) | No | Reads file range (`start_line..end_line`) with line numbers; canonicalized path check rejects escapes/symlinks outside workspace |
| `list_dir` / `repo_map` | FS (read) | No | Directory tree + `tree-sitter` symbol outline |
| `grep_search` | FS (read) | No | In-process `ripgrep` search with glob/file-type filters |
| `edit_file` | FS (write) | Yes (session-rememberable) | Applies targeted search/replace or unified diff; creates automatic Checkpoint first; verifies syntax via `tree-sitter` |
| `git_status` / `git_diff` / `git_log` | Git (read) | No | Native `gix` inspection of working tree, branches, and history |
| `run_command` | Shell | Yes (allowlist/denylist) | PTY/pipe execution pinned to workspace root, bounded timeout, process-group cancellation, scrubbed env |
| `search_codebase` | Retrieval | No | Hybrid FTS5 + vector search over AST chunks & docs |
| `mcp__<server>__<tool>` | MCP | Policy-driven | Proxied through `eomara-mcp` with payload size caps & approval gate |

---

### 4. Key Data Flows

#### 4.1 Multi-Client Coding Turn & MCP Tool Approval

```mermaid
sequenceDiagram
    participant IDE as VS Code / Desktop / CLI
    participant D as eomarad (IPC/WS)
    participant O as Orchestrator
    participant M as Model Gateway
    participant C as Code Engine
    participant MCP as MCP Hub (rmcp)
    participant DB as SQLite (WAL)

    IDE->>D: POST /sessions/{id}/messages (with active file & diff context)
    D->>DB: Insert user message
    D->>O: start_turn(session_id)
    D-->>IDE: 202 {turn_id}
    O->>DB: Append event (turn.started) & broadcast
    O->>M: stream_chat(assembled_prompt, native_tools + mcp_tools)
    loop Token Streaming
        M-->>O: TokenDelta
        O-->>D: Coalesced frame (<=32 tokens / 40ms)
        D-->>IDE: WS / Tauri Channel token event
    end
    M-->>O: ToolCall("mcp__github__create_review_comment" or "edit_file")
    O->>DB: Append tool.approval_required (with unified diff / payload preview)
    D-->>IDE: Render Approval Card (visible on ALL subscribed clients)
    IDE->>D: POST /approvals/{req_id} {decision: "approve"}
    alt Native Code Edit
        O->>C: Create Checkpoint -> Apply Patch -> Verify AST
        C-->>O: ToolResult (diff applied, checkpoint_id)
    else External MCP Tool
        O->>MCP: call_tool("github", "create_review_comment", args)
        MCP-->>O: CallToolResult (truncated to budget)
    end
    O->>DB: Persist tool_invocation & event
    O->>M: Continue turn with ToolResult
    M-->>O: Final answer + usage
    O->>DB: Persist assistant message + turn.completed
    D-->>IDE: WS turn.completed
```

#### 4.2 Automated Code Review Flow

1. Client triggers `POST /workspaces/{id}/reviews` (e.g., `mode: "staged"` or `base_ref: "main"`).
2. `eomara-code` computes changed files and hunks via `gix`, extracts affected AST definitions and callers via `tree-sitter`, and checks workspace `.eomara/rules.md`.
3. Orchestrator runs targeted review prompts (optionally parallelizing Security vs. Logic passes via read-only sub-agents).
4. Findings are validated against real diff line offsets, deduplicated, stored in `code_reviews` and `review_comments`, and streamed live to Desktop (side-by-side diff viewer), VS Code (native inline comment threads), or CLI (annotated terminal output / SARIF JSON).

---

### 5. Storage & Database Architecture

#### 5.1 Dual-Engine Strategy: SQLite + Vector Store

All transactional state lives in a single **SQLite database in WAL mode** (`~/.local/share/eomara/eomara.db`) managed via `sqlx` (one serialized writer pool + concurrent reader pool, `busy_timeout = 5000ms`).

For semantic search (codebase AST chunks + ingested docs), hide the vector backend behind a `VectorStore` Rust trait with two supported local implementations:

1. **Default — `sqlite-vec` + SQLite FTS5 (Zero extra storage engines):**
   * Stores embeddings in a `vec0` virtual table and lexical tokens in an `FTS5` virtual table inside the exact same `eomara.db` transaction boundary.
   * Combines results using **Reciprocal Rank Fusion (RRF)**—critical for code search where exact identifier matches (`calculateTaxRate`) matter just as much as semantic similarity.
   * Ideal up to ~100k chunks (~30–50 medium repositories).
2. **Scale Backend — Embedded `lancedb` (Drop-in Rust crate):**
   * Zero-copy, disk-backed Apache Arrow + IVF-PQ vector index stored under `~/.local/share/eomara/vectors.lance/`.
   * Recommended if you index very large monorepos or tens of thousands of documents, keeping RAM usage tiny while delivering millisecond ANN search.

#### 5.2 On-Disk Layout

```text
~/.local/share/eomara/               # Platform data dir (directories crate)
├── eomara.db                        # SQLite (WAL + FTS5 + sqlite-vec)
├── eomara.db-wal
├── eomarad.sock                     # Unix Domain Socket (Linux/macOS)
├── daemon.json                       # {pid, port, version} for client discovery
├── vectors.lance/                    # Optional embedded LanceDB store
├── artifacts/<sha256>                # Oversized tool outputs & uploads (>32 KB)
├── checkpoints/<checkpoint_id>/      # Pre-edit file snapshots for instant undo
└── logs/eomara-YYYY-MM-DD.jsonl
```

#### 5.3 Core Schema Extensions (Building on v1)

In addition to `sessions`, `messages`, `events`, `documents`, `chunks`, `tool_invocations`, `system_prompts`, and `settings` from the Go v1 schema, add coding, review, checkpoint, and MCP tables:

```sql
CREATE TABLE workspaces (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    root_path       TEXT NOT NULL UNIQUE,
    default_branch  TEXT,
    cloud_allowed   INTEGER NOT NULL DEFAULT 0, -- 0 = strict local-only lock
    last_indexed_at INTEGER,
    created_at      INTEGER NOT NULL
);

CREATE TABLE code_chunks (
    id              TEXT PRIMARY KEY,
    workspace_id    TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    file_path       TEXT NOT NULL,
    file_hash       TEXT NOT NULL,
    language        TEXT NOT NULL,
    symbol_name     TEXT,                        -- e.g., "AuthService::verify_token"
    symbol_kind     TEXT,                        -- function|struct|trait|class|method
    start_line      INTEGER NOT NULL,
    end_line        INTEGER NOT NULL,
    content         TEXT NOT NULL,
    updated_at      INTEGER NOT NULL
);
CREATE INDEX idx_code_chunks_ws_file ON code_chunks(workspace_id, file_path);

-- Hybrid lexical index for exact symbol/identifier search
CREATE VIRTUAL TABLE code_chunks_fts USING fts5(
    symbol_name, file_path, content,
    content='code_chunks', content_rowid='rowid'
);

CREATE TABLE checkpoints (
    id              TEXT PRIMARY KEY,
    workspace_id    TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    session_id      TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    turn_id         TEXT NOT NULL,
    manifest_json   TEXT NOT NULL,               -- [{path, before_sha256, after_sha256, existed}]
    reverted_at     INTEGER,
    created_at      INTEGER NOT NULL
);

CREATE TABLE code_reviews (
    id              TEXT PRIMARY KEY,
    workspace_id    TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    session_id      TEXT REFERENCES sessions(id) ON DELETE SET NULL,
    mode            TEXT NOT NULL,               -- staged|unstaged|branch_diff|commit_range
    base_ref        TEXT,
    head_ref        TEXT,
    summary         TEXT,
    status          TEXT NOT NULL,               -- running|completed|failed
    created_at      INTEGER NOT NULL
);

CREATE TABLE review_comments (
    id              TEXT PRIMARY KEY,
    review_id       TEXT NOT NULL REFERENCES code_reviews(id) ON DELETE CASCADE,
    file_path       TEXT NOT NULL,
    start_line      INTEGER NOT NULL,
    end_line        INTEGER NOT NULL,
    severity        TEXT NOT NULL CHECK (severity IN ('critical','high','medium','low','nit')),
    category        TEXT NOT NULL,               -- security|bug|performance|maintainability
    body            TEXT NOT NULL,
    suggested_patch TEXT,                        -- nullable unified diff / replacement
    status          TEXT NOT NULL DEFAULT 'open' -- open|applied|dismissed
);

CREATE TABLE mcp_servers (
    id              TEXT PRIMARY KEY,
    workspace_id    TEXT REFERENCES workspaces(id) ON DELETE CASCADE, -- NULL = global
    name            TEXT NOT NULL,
    transport       TEXT NOT NULL CHECK (transport IN ('stdio','streamable_http')),
    config_json     TEXT NOT NULL,               -- command/args or endpoint URL (no secrets!)
    trust_status    TEXT NOT NULL DEFAULT 'untrusted', -- untrusted|trusted|disabled
    tool_policy     TEXT NOT NULL DEFAULT 'ask', -- ask|allow_readonly|allow_all
    updated_at      INTEGER NOT NULL
);
```

---

### 6. IPC, API & Client Contract

#### 6.1 Transport & Authentication

* **Native CLI & VS Code Host:** Connect directly to `eomarad.sock` (mode `0600`, user-only permissions) on macOS/Linux or a current-user-ACL Named Pipe on Windows—fast, zero port conflicts, immune to browser cross-origin attacks.
* **Desktop WebView & Loopback Clients:** Connect via Tauri IPC commands + Tauri `Channel` (zero HTTP overhead inside Desktop) or authenticated `http://127.0.0.1:<port>/api/v1` + `/ws` using a 256-bit bearer token stored in the OS keychain.
* **Event Replay:** Every event carries a monotonic per-session `seq` stored in SQLite; reconnecting clients send `resume(session_id, after_seq)` to fill missed deltas cleanly.

#### 6.2 Core Endpoints (Additions to v1)

Retains `/sessions`, `/messages`, `/approvals`, `/documents`, `/models`, `/tools`, `/settings`, and `/ws` from the v1 API, and adds:

| Method | Path | Purpose |
|---|---|---|
| `GET/POST` | `/workspaces` | Register/list repos, trigger incremental AST re-indexing |
| `POST` | `/workspaces/{id}/reviews` | Start a structured Git diff code review; streams findings via WS |
| `GET` | `/reviews/{id}` | Retrieve review summary and typed inline `review_comments` |
| `POST` | `/reviews/{id}/comments/{cid}/apply` | Apply a review's `suggested_patch` safely with automatic Checkpoint |
| `GET/POST` | `/sessions/{id}/checkpoints/{cp_id}/revert` | Atomically roll back a turn's file edits |
| `GET/POST/DELETE` | `/mcp/servers` | Register, trust, enable/disable, or health-check external MCP servers |
| `GET` | `/mcp/servers/{id}/capabilities` | Inspect live discovered MCP tools, resources, and prompts |

---

### 7. Security & Cross-Cutting Concerns

* **Filesystem Capability Sandboxing:** Use `cap-std` (capability-based filesystem handles opened at the workspace root) or strict `dunce::canonicalize` + prefix verification so symlink traversal cannot escape the workspace. Block reading sensitive paths (`.env`, `~/.ssh`, `~/.aws`) unless explicitly allowlisted by the user.
* **Shell Execution Hardening:** Spawn commands via `Command::new(program).args(args)` wherever possible rather than raw `sh -c`, scrub inherited secrets from the child environment, enforce hard timeouts, and kill entire process groups on cancellation.
* **MCP Supply-Chain & Prompt Injection Defense:**
  * Workspace-defined `.eomara/mcp.json` files are **never auto-executed**—the daemon marks them `untrusted` until the user explicitly approves the exact command/URL in the UI.
  * All external MCP tool outputs and retrieved documents are wrapped in strict XML/delimiter tags and treated as untrusted data; consequential native or MCP tools remain gated behind human approval.
  * Credentials for remote MCP servers (OAuth tokens, API keys) live exclusively in the OS keychain (`keyring`), never in `mcp.json` or SQLite.
* **Workspace Cloud Lock:** Setting `cloud_allowed = 0` on a workspace hard-blocks the Model Gateway at the Rust type/policy boundary from routing any prompt or code snippet from that repo to a remote LLM provider.
* **Testing Strategy:**
  * **Unit (`cargo test`):** AST chunker, patch applier/rollback, path sandbox escape attempts, RRF hybrid ranker, prompt token budgeting.
  * **Integration:** Orchestrator driven by a deterministic `MockModelProvider` + in-process mock `rmcp` server asserting exact event logs and approval state transitions.
  * **Contract:** `cargo test export_bindings` fails CI if generated TypeScript bindings in `packages/protocol` drift from committed code.
  * **E2E:** Playwright against the Vite UI + Tauri WebDriver tests + headless CLI `eomara review` golden-file tests.

---

### 8. Packaging & Cross-Platform Distribution

#### 8.1 Cargo + Node Monorepo Layout

```text
eomara-ai/
├── Cargo.toml                     # Cargo workspace root
├── crates/
│   ├── eomara-protocol/          # Shared DTOs, Events, Errors + ts-rs bindings
│   ├── eomara-core/              # Orchestrator, Prompt Assembler, Context Budget
│   ├── eomara-code/              # tree-sitter AST, gix Git, ripgrep, Reviews, Checkpoints
│   ├── eomara-models/            # Ollama, llama.cpp, OpenAI, Anthropic, Gemini traits
│   ├── eomara-mcp/               # rmcp Client Pool, Server mode, OAuth/policy bridge
│   ├── eomara-tools/             # Native FS, Shell, Search tools + sandbox
│   ├── eomara-storage/           # sqlx SQLite (WAL+FTS5), sqlite-vec / LanceDB trait
│   └── eomara-daemon/            # `eomarad` binary (axum + UDS/Named Pipe + WS hub)
├── apps/
│   ├── cli/                       # `eomara` binary (clap + ratatui TUI)
│   ├── desktop/                   # Tauri v2 app (src-tauri/ wrapping eomara-core/daemon)
│   └── vscode/                    # VS Code Extension (TypeScript host + Webview)
├── packages/
│   ├── protocol/                  # Auto-generated TS types from crates/eomara-protocol
│   └── ui/                        # Shared React 19 + Vite + TS UI (Desktop & VS Code)
└── docs/
    └── architecture-rust.md
```

#### 8.2 Distribution Artifacts

* **Desktop Apps (Tauri v2 Updater enabled):**
  * **macOS:** Universal `.dmg` (Apple Silicon `aarch64` + Intel `x86_64`), code-signed and notarized; Homebrew Cask.
  * **Windows:** `.msi` and NSIS `.exe` installer (x64 & arm64), Authenticode signed; `winget` manifest.
  * **Linux:** `.AppImage`, `.deb`, and `.rpm` (x64 & arm64).
* **CLI + Daemon:** Single archive or package manager install (`brew install eomara`, `cargo binstall eomara`, `winget`, `scoop`), bundling `eomara` and `eomarad`.
* **VS Code Extension:** Published as platform-specific `.vsix` bundles on VS Code Marketplace & Open VSX (each bundling the matching tiny `eomarad` sidecar or attaching to an already-installed system `eomarad`).

---

### 9. Key Rust Interfaces (Core Traits)

```rust
use async_trait::async_trait;
use futures_core::Stream;
use std::pin::Pin;
use tokio_util::sync::CancellationToken;

/// Provider-agnostic LLM streaming interface
#[async_trait]
pub trait ModelProvider: Send + Sync {
    async fn chat_stream(
        &self,
        req: ChatRequest,
        cancel: CancellationToken,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<ChatEvent, ModelError>> + Send>>, ModelError>;

    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, ModelError>;
    async fn list_models(&self) -> Result<Vec<ModelInfo>, ModelError>;
    fn is_local(&self) -> bool;
}

/// Unified tool abstraction covering both native tools and external MCP tools
#[async_trait]
pub trait Tool: Send + Sync {
    fn definition(&self) -> ToolDefinition; // name, description, JSON Schema, origin (Native|Mcp)
    fn required_capability(&self) -> Capability;
    fn requires_approval(&self, args: &serde_json::Value, policy: &Policy) -> bool;

    async fn execute(
        &self,
        ctx: ToolContext,
        args: serde_json::Value,
    ) -> Result<ToolOutput, ToolError>;
}

/// Swappable local vector backend (sqlite-vec default, embedded LanceDB for large repos)
#[async_trait]
pub trait VectorStore: Send + Sync {
    async fn upsert(&self, namespace: &str, records: Vec<VectorRecord>) -> Result<(), StorageError>;
    async fn delete_by_file(&self, workspace_id: &str, file_path: &str) -> Result<(), StorageError>;
    async fn search(
        &self,
        namespace: &str,
        query_vec: &[f32],
        top_k: usize,
        filter: Option<MetadataFilter>,
    ) -> Result<Vec<ScoredHit>, StorageError>;
}

/// Structured Code Review runner
#[async_trait]
pub trait CodeReviewer: Send + Sync {
    async fn review_diff(
        &self,
        workspace_id: &str,
        target: DiffTarget, // Staged | Unstaged | Range { base, head }
        cancel: CancellationToken,
    ) -> Result<CodeReviewReport, ReviewError>;
}
```

---

### 10. Practical Migration Path (If Starting from Go)

You do not have to throw away your existing React + Vite + TypeScript frontend. Because both architectures keep the React UI decoupled behind a typed client contract, you can move your React code into `packages/ui`, scaffold the Rust Cargo workspace (`eomara-protocol` + `eomara-storage` + `eomara-daemon`), and build incrementally in four vertical slices:

1. **Slice 1:** CLI + Ollama chat + SQLite WAL.
2. **Slice 2:** Tauri v2 Desktop app wrapping your existing React UI.
3. **Slice 3:** `rmcp` MCP client hub + `tree-sitter`/`gix` code reviews.
4. **Slice 4:** Thin VS Code extension connecting to `eomarad`.