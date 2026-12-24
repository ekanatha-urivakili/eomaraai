# Architecture Document — Local AI Agent

**Version:** 1.0
**Status:** Draft for implementation
**Scope:** A single-user, locally hosted AI agent. Go backend, React + Vite + TypeScript frontend, local model inference, local-only persistence.

---

## 1. Overview

### 1.1 Purpose

The system is a desktop-class AI agent that runs entirely on the user's machine. It provides a chat interface backed by a locally hosted language model, gives that model access to a bounded set of local tools (filesystem read, shell, HTTP fetch, retrieval over the user's documents), and persists conversations, tool traces, and vector embeddings locally.

No request leaves the device unless the user explicitly invokes a tool that performs network access. There is no cloud dependency in the default configuration.

### 1.2 Design goals

| Goal | Consequence |
|---|---|
| Fully offline by default | Model runtime, storage, and embeddings are all local; network egress is opt-in per tool |
| Single binary deployment | Go backend embeds the compiled frontend assets via `embed.FS` |
| Deterministic, auditable agent behaviour | Every model turn and tool call is recorded as an append-only event log |
| Responsiveness under long generations | Token streaming over WebSocket, cancellable mid-stream |
| Safe tool execution | Capability-granted tools, sandboxed filesystem roots, human approval for destructive actions |
| Extensibility | Tools and model providers behind interfaces, registered at startup |

### 1.3 Non-goals

Multi-user authentication, horizontal scaling, remote/cloud model providers as a primary path, and mobile clients are explicitly out of scope for v1. The architecture does not preclude them, but no component assumes them.

### 1.4 Glossary

- **Turn** — one user message plus everything the agent does in response, until it yields control back to the user.
- **Step** — a single model invocation within a turn. A turn may contain many steps if tool calls occur.
- **Tool call** — a structured request from the model to execute a named tool with JSON arguments.
- **Session** — an ordered collection of turns, persisted, resumable.

---

## 2. High-Level Architecture

```mermaid
flowchart LR
    subgraph Client["Browser / WebView"]
        UI[React + Vite + TS SPA]
        Store[Client State<br/>TanStack Query + Zustand]
        UI <--> Store
    end

    subgraph Backend["Go Backend (single process)"]
        HTTP[HTTP/WS Server<br/>chi router]
        API[API Layer<br/>REST handlers + WS hub]
        AGENT[Agent Orchestrator]
        PROMPT[Prompt Assembler]
        TOOLS[Tool Registry & Executor]
        RETR[Retrieval Service]
        MODEL[Model Gateway]
        STORE[Repository Layer]
        EVENTS[Event Bus]
        CFG[Config & Secrets]
    end

    subgraph Local["Local Runtime"]
        LLM[(LLM Runtime<br/>Ollama / llama.cpp)]
        EMB[(Embedding Model)]
        FS[(Filesystem<br/>workspace root)]
    end

    subgraph Persist["Persistence"]
        SQL[(SQLite<br/>WAL mode)]
        VEC[(Vector Index<br/>sqlite-vec / HNSW file)]
        BLOB[(Artifact Store<br/>content-addressed files)]
    end

    Store <-->|REST + WebSocket| HTTP
    HTTP --> API
    API --> AGENT
    AGENT --> PROMPT
    AGENT --> TOOLS
    AGENT --> RETR
    AGENT --> MODEL
    AGENT --> STORE
    AGENT --> EVENTS
    EVENTS --> API
    MODEL <-->|HTTP / streaming| LLM
    RETR --> EMB
    RETR --> VEC
    TOOLS --> FS
    STORE --> SQL
    STORE --> BLOB
    CFG --> AGENT
    CFG --> MODEL
```

### 2.1 Process model

A single Go process hosts the HTTP server, WebSocket hub, agent orchestrator, and all services. Concurrency is managed with `context.Context` propagation and a bounded worker pool for tool execution.

- **HTTP server** — `net/http` with `chi` for routing. Serves the embedded SPA at `/` and the API under `/api/v1`.
- **WebSocket hub** — one goroutine per connection, one shared hub managing subscription channels keyed by session ID. Fan-out of agent events to all subscribed clients for a session.
- **Agent orchestrator** — one goroutine per active turn. Turns for the same session are serialized via a per-session mutex; turns for different sessions run concurrently.
- **Tool executor** — bounded worker pool (default 4) so a runaway agent cannot exhaust file descriptors or CPU.
- **Model gateway** — wraps an HTTP client pointed at the local inference server, with streaming response parsing.

### 2.2 Technology choices

| Layer | Choice | Rationale |
|---|---|---|
| Backend language | Go 1.22+ | Static binary, strong concurrency primitives, low memory footprint for a desktop app |
| Router | `chi` | Idiomatic `net/http`, middleware-friendly, no framework lock-in |
| Database | SQLite (WAL) via `modernc.org/sqlite` | Zero-config, CGO-free build, sufficient for single-user write volume |
| Vector search | `sqlite-vec` extension, with brute-force cosine fallback | Keeps index co-located with metadata; fallback removes extension dependency |
| Inference | Ollama HTTP API, abstracted behind `ModelProvider` | Mature local runtime with streaming; abstraction preserves llama.cpp swap |
| Frontend | React 18 + Vite + TypeScript | Fast HMR, typed API contracts, minimal runtime |
| Server state | TanStack Query | Cache invalidation for session lists without hand-rolled state |
| Client state | Zustand | Small slices for streaming buffer and UI flags |
| Styling | Tailwind CSS | Consistent design tokens, no runtime CSS-in-JS cost |
| Testing | `go test` + httptest, Vitest + Testing Library, Playwright | Unit at service boundaries, E2E on the chat loop |

---

## 3. System Components

### 3.1 Frontend (React + Vite + TypeScript)

**Responsibilities:** render the conversation, stream tokens, surface tool activity and approval prompts, manage sessions and settings, handle reconnection.

**Structure**

```
web/
├── src/
│   ├── main.tsx
│   ├── App.tsx
│   ├── api/
│   │   ├── client.ts          # fetch wrapper, error normalization
│   │   ├── types.ts           # generated from OpenAPI
│   │   └── ws.ts              # WebSocket client with backoff + replay
│   ├── features/
│   │   ├── chat/
│   │   │   ├── ChatView.tsx
│   │   │   ├── MessageList.tsx
│   │   │   ├── Composer.tsx
│   │   │   ├── ToolCallCard.tsx
│   │   │   └── useChatStream.ts
│   │   ├── sessions/
│   │   ├── documents/
│   │   └── settings/
│   ├── components/            # design system primitives
│   ├── stores/                # zustand slices
│   └── lib/                   # markdown, syntax highlight, formatting
└── vite.config.ts
```

**Key concerns**

- **Streaming buffer** — incoming token deltas are appended to a per-message buffer in a Zustand slice, batched with `requestAnimationFrame` to avoid a render per token.
- **Typed contracts** — TypeScript types generated from the backend's OpenAPI spec (`openapi-typescript`), run as a build step; CI fails on drift.
- **Reconnection** — the WebSocket client tracks the last received event sequence number per session and sends it on reconnect so the server can replay the gap from the event log.
- **Optimistic UI** — user messages render immediately with a `pending` status reconciled by the server-assigned ID.
- **Markdown rendering** — sanitized with `rehype-sanitize`; code blocks highlighted lazily to keep the initial bundle small.

### 3.2 API Layer

**Responsibilities:** transport concerns only — routing, request decoding, validation, auth (loopback token), error envelope mapping, and streaming handoff. No business logic.

Handlers decode into typed request structs, validate, call exactly one service method, and encode the response. Errors are mapped centrally: domain errors implement a `CodedError` interface carrying an HTTP status and a stable machine-readable code.

Middleware chain, outermost to innermost: request ID → structured logging → panic recovery → CORS (localhost origins only) → auth → rate limit → body size limit.

### 3.3 Agent Orchestrator

The core of the system. Owns the turn lifecycle.

**Turn algorithm**

1. Acquire the per-session mutex; append `turn.started` to the event log.
2. Load session history, the active system prompt, and available tool definitions.
3. Assemble the prompt (see 3.4).
4. Call the model gateway with streaming enabled; forward `token` events to the event bus as they arrive.
5. If the model response contains tool calls: validate each against its JSON schema, check the capability grant, and either execute or emit `tool.approval_required` and block on a decision.
6. Append `tool.result` events; append the tool results to the working message list; increment the step counter; loop to step 4.
7. When the model yields a final text answer or the step budget is exhausted, append `turn.completed` and release the mutex.

**Guards**

- Step budget per turn (default 12) prevents unbounded tool loops.
- Wall-clock deadline per turn (default 10 minutes), enforced via `context.WithTimeout`.
- Token budget per turn computed from the model's context window minus reserved completion space; history is truncated by dropping oldest complete turns first.
- Cancellation is cooperative: client `cancel` message cancels the turn context, which propagates to the in-flight model stream and any running tool.

### 3.4 Prompt Assembler

Builds the message array sent to the model. Deterministic given its inputs, which makes behaviour reproducible and testable.

Assembly order:

1. **System prompt** — role, behavioural rules, output conventions. Stored as a versioned template.
2. **Environment block** — current date, OS, workspace root path, available tool names.
3. **Retrieved context** — top-k document chunks from the retrieval service, wrapped in delimiters with source citations.
4. **Conversation history** — oldest-first, truncated to budget.
5. **Current user message.**

Tool definitions are passed separately in the request's `tools` field rather than embedded in the prompt, so the model runtime can apply its native tool-calling format.

### 3.5 Model Gateway

Abstracts the inference runtime.

```go
type ModelProvider interface {
    Chat(ctx context.Context, req ChatRequest) (<-chan ChatEvent, error)
    Embed(ctx context.Context, texts []string) ([][]float32, error)
    Models(ctx context.Context) ([]ModelInfo, error)
    Health(ctx context.Context) error
}
```

`ChatEvent` is a discriminated union: `Delta`, `ToolCallDelta`, `Usage`, `Done`, `Error`. The gateway normalizes provider-specific streaming formats into this union so the orchestrator is provider-agnostic.

Implemented providers:

- **Ollama** — `POST /api/chat` with `stream: true`, NDJSON parsing. Default.
- **llama.cpp server** — OpenAI-compatible `/v1/chat/completions` with SSE parsing.
- **Echo** — a deterministic stub used in tests and for UI development without a model.

The gateway owns retry policy (no retry after first token has been emitted), connection pooling, and a circuit breaker that trips after 3 consecutive failures and half-opens after 30 seconds.

### 3.6 Tool Registry and Executor

**Registry.** Tools register at startup with a name, description, JSON Schema for arguments, a capability requirement, and a handler function. Descriptions are model-facing prompt content, so they are written deliberately and kept short.

```go
type Tool struct {
    Name         string
    Description  string
    Schema       json.RawMessage
    Capability   Capability   // FSRoot, Shell, Network, None
    Handler      func(ctx context.Context, args json.RawMessage) (ToolResult, error)
    RequiresApproval bool
}
```

**v1 tool set**

| Tool | Capability | Approval | Behaviour |
|---|---|---|---|
| `read_file` | FS (read) | no | Read a file under the workspace root; rejects path traversal after `filepath.Clean` + prefix check on the resolved absolute path |
| `write_file` | FS (write) | yes | Write a file under the workspace root; creates parent dirs; records a backup of the prior content |
| `list_dir` | FS (read) | no | Directory listing with sizes and mtimes |
| `search_files` | FS (read) | no | Ripgrep-style content search, capped at 200 matches |
| `run_shell` | Shell | yes | Execute a command with a timeout, a working directory pinned to the workspace root, and captured stdout/stderr; refuses commands on a denylist |
| `http_fetch` | Network | yes | GET/POST to a user-approved host allowlist; strips credentials; 30s timeout; 2 MB response cap |
| `search_documents` | None | no | Vector search over ingested documents, returns chunks with source metadata |

**Executor.** Validates arguments against the schema, enforces the capability grant, runs the handler in the worker pool with its own timeout, and truncates oversized outputs (default 32 KB) before they enter the context. Every invocation writes a `tool.invoked` and `tool.result` event, including duration and truncated byte count.

### 3.7 Retrieval Service

Handles document ingestion and semantic retrieval.

**Ingestion pipeline**

1. Accept a file path or uploaded blob.
2. Extract text by content type — plain text, Markdown, PDF (via a pure-Go extractor), and source code.
3. Chunk with a recursive splitter: target 800 tokens, 120-token overlap, split on paragraph then sentence then character boundaries.
4. Embed chunks in batches of 16 through the embedding provider.
5. Persist chunks, embeddings, and source metadata in a single transaction.

**Query path.** Embed the query, run top-20 vector search, rerank by a blend of cosine similarity and recency, return top-6 above a similarity floor (default 0.25). Chunks below the floor are dropped rather than padded in, which keeps the context clean.

Ingestion runs asynchronously with progress reported over the event bus (`ingest.progress`), so large documents don't block the chat UI.

### 3.8 Persistence Layer

A repository interface per aggregate (`Sessions`, `Messages`, `Events`, `Documents`, `Settings`), each backed by SQLite. Services never build SQL. Transactions are exposed via a `WithTx` helper so multi-table writes are atomic.

See section 5 for schema.

### 3.9 Event Bus

An in-process pub/sub keyed by session ID. Publishers are the orchestrator, tool executor, and ingestion service. Subscribers are WebSocket connections.

Every published event is also appended to the persistent event log before fan-out, giving durability and replay. Fan-out is non-blocking: a slow subscriber's buffer is bounded and, on overflow, the connection is closed and the client reconnects with a replay request.

### 3.10 Configuration and Secrets

Configuration comes from a TOML file at the platform config directory (`~/.config/local-agent/config.toml` on Linux/macOS, `%APPDATA%` on Windows), overridable by `LOCAL_AGENT_*` environment variables and a small set of CLI flags. Precedence: flags > env > file > defaults.

Secrets — the loopback API token, any tool credentials — live in the OS keychain via `zalando/go-keyring`, with an encrypted-file fallback using a key derived from the machine identity. Secrets are never written to the config file or logs.

---

## 4. Data Flow

### 4.1 Chat turn lifecycle

```mermaid
sequenceDiagram
    participant U as User
    participant C as React Client
    participant A as API
    participant O as Orchestrator
    participant M as Model Gateway
    participant T as Tool Executor
    participant D as SQLite
    participant E as Event Bus

    U->>C: types message, submits
    C->>C: optimistic render (pending)
    C->>A: POST /sessions/{id}/messages
    A->>D: insert message
    A->>O: StartTurn(sessionID, messageID)
    A-->>C: 202 {turn_id}
    O->>E: turn.started
    E-->>C: WS turn.started
    O->>M: Chat(prompt, tools, stream)
    loop streaming
        M-->>O: Delta
        O->>E: token
        E-->>C: WS token (batched)
    end
    M-->>O: ToolCall
    O->>E: tool.invoked
    E-->>C: WS tool.invoked
    O->>T: Execute(tool, args)
    T-->>O: result
    O->>D: persist tool event
    O->>E: tool.result
    O->>M: Chat(history + tool result)
    M-->>O: Delta … Done
    O->>D: persist assistant message
    O->>E: turn.completed
    E-->>C: WS turn.completed
```

The HTTP POST returns immediately with a turn ID; all progress arrives over the WebSocket. This keeps the HTTP layer free of long-lived connections and makes cancellation a separate, explicit operation.

### 4.2 Streaming and backpressure

Token deltas are coalesced server-side into frames of up to 32 tokens or 50 ms, whichever comes first, before hitting the socket. This cuts frame count by roughly an order of magnitude without perceptible latency change. The client applies the inverse: it appends batches to the buffer and repaints on animation frame.

If the client falls behind by more than 256 queued frames, the hub drops the connection rather than buffering unboundedly; the client reconnects and replays from its last sequence number.

### 4.3 Tool approval flow

1. Orchestrator determines the tool requires approval and emits `tool.approval_required` with a request ID and a human-readable preview of the action.
2. Orchestrator blocks on a channel keyed by that request ID, with the turn deadline as an upper bound.
3. Client renders an approval card; user selects approve, approve-and-remember-for-session, or deny.
4. `POST /sessions/{id}/approvals/{request_id}` with the decision resolves the channel.
5. On deny, the tool result returned to the model is a structured refusal, so the model can adapt rather than retry blindly.

### 4.4 Document ingestion flow

1. `POST /documents` with a path or multipart upload.
2. API validates, records a `pending` document row, returns `202` with a document ID.
3. Ingestion worker extracts, chunks, embeds, and persists, emitting `ingest.progress` after each stage.
4. On failure the document row moves to `failed` with an error message; partial chunks are rolled back.
5. Retrieval excludes non-`ready` documents.

### 4.5 Startup sequence

1. Parse config; fail fast with a clear message on invalid values.
2. Open SQLite, run migrations, enable WAL, set `busy_timeout`.
3. Probe the configured model provider; if unreachable, start anyway in a degraded state and surface a banner in the UI rather than refusing to boot.
4. Register tools; validate that each path-scoped tool's root exists or can be created.
5. Start the HTTP server on a loopback port; write the port and token to a runtime file so companion tooling can discover it.
6. Open the browser to the app unless `--no-open` is set.

### 4.6 Reconnection and replay

Each event carries a monotonically increasing `seq` scoped to its session. On reconnect the client sends `{"type":"resume","session_id":..., "after_seq":N}`. The server reads events with `seq > N` from the log, replays them in order, then attaches the live subscription. If the gap exceeds 2,000 events, the server instead instructs a full session refetch, which the client satisfies through the REST history endpoint.

---

## 5. Storage

### 5.1 Layout

```
~/.local/share/local-agent/          # platform data dir
├── agent.db                        # SQLite database
├── agent.db-wal
├── artifacts/
│   └── <sha256>/<filename>         # content-addressed uploads and tool outputs
├── models/                         # optional local model cache metadata
└── logs/
    └── agent-YYYY-MM-DD.log
```

The workspace root — the filesystem area tools may touch — is a separate, user-configured directory, deliberately outside the data directory so that clearing app data never deletes user work.

### 5.2 Schema

```sql
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
PRAGMA synchronous = NORMAL;

CREATE TABLE sessions (
    id            TEXT PRIMARY KEY,
    title         TEXT NOT NULL DEFAULT '',
    model         TEXT NOT NULL,
    system_prompt_id TEXT REFERENCES system_prompts(id),
    created_at    INTEGER NOT NULL,
    updated_at    INTEGER NOT NULL,
    archived_at   INTEGER
);

CREATE TABLE messages (
    id          TEXT PRIMARY KEY,
    session_id  TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    role        TEXT NOT NULL CHECK (role IN ('system','user','assistant','tool')),
    content     TEXT NOT NULL,
    tool_calls  TEXT,                 -- JSON array, nullable
    tool_call_id TEXT,                -- for role='tool'
    token_count INTEGER,
    status      TEXT NOT NULL DEFAULT 'complete',  -- pending|streaming|complete|error
    created_at  INTEGER NOT NULL
);
CREATE INDEX idx_messages_session ON messages(session_id, created_at);

CREATE TABLE events (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,  -- doubles as seq
    session_id  TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    turn_id     TEXT NOT NULL,
    type        TEXT NOT NULL,
    payload     TEXT NOT NULL,        -- JSON
    created_at  INTEGER NOT NULL
);
CREATE INDEX idx_events_session ON events(session_id, id);

CREATE TABLE documents (
    id           TEXT PRIMARY KEY,
    path         TEXT,
    title        TEXT NOT NULL,
    mime         TEXT NOT NULL,
    size_bytes   INTEGER NOT NULL,
    content_hash TEXT NOT NULL,
    status       TEXT NOT NULL,       -- pending|processing|ready|failed
    error        TEXT,
    created_at   INTEGER NOT NULL
);
CREATE UNIQUE INDEX idx_documents_hash ON documents(content_hash);

CREATE TABLE chunks (
    id          TEXT PRIMARY KEY,
    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    ordinal     INTEGER NOT NULL,
    content     TEXT NOT NULL,
    token_count INTEGER NOT NULL,
    embedding   BLOB NOT NULL         -- float32 little-endian, 768 dims
);
CREATE INDEX idx_chunks_document ON chunks(document_id, ordinal);

CREATE TABLE tool_invocations (
    id          TEXT PRIMARY KEY,
    session_id  TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    turn_id     TEXT NOT NULL,
    tool_name   TEXT NOT NULL,
    arguments   TEXT NOT NULL,
    result      TEXT,
    status      TEXT NOT NULL,        -- approved|denied|ok|error|timeout
    duration_ms INTEGER,
    created_at  INTEGER NOT NULL
);

CREATE TABLE system_prompts (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    content    TEXT NOT NULL,
    version    INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE settings (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
```

### 5.3 Vector search

Default path uses `sqlite-vec` with a `vec0` virtual table mirroring `chunks.embedding`, giving exact or approximate KNN inside the same transaction boundary. When the extension is unavailable, the retrieval service falls back to loading candidate embeddings for the workspace into memory and computing cosine similarity in Go — acceptable up to roughly 100k chunks, which is far beyond the expected single-user corpus.

The embedding model and dimension are recorded in `settings`; a mismatch on startup triggers a re-embed prompt rather than silently mixing incompatible vectors.

### 5.4 Write strategy

- Single writer connection with `busy_timeout` of 5 s; a read pool of up to 8 connections. WAL allows concurrent reads during writes.
- Streaming assistant messages are buffered in memory and written once at `turn.completed`, with periodic checkpoint writes every 2 s for crash resilience. A `streaming` status row is marked `error` on unclean startup recovery.
- Tool outputs larger than 32 KB go to the artifact store and are referenced by hash in the event payload, keeping rows small.

### 5.5 Migrations and retention

Migrations are numbered SQL files embedded in the binary, applied in a transaction with the current version recorded in `schema_migrations`. Forward-only; no down migrations.

Retention defaults: events older than 90 days are pruned on startup, tool artifacts unreferenced by any surviving event are garbage-collected weekly, and archived sessions are exempt from message pruning. All thresholds are configurable.

---

## 6. API Endpoints

Base path `/api/v1`. All requests carry `Authorization: Bearer <loopback-token>` unless the server was started with auth disabled for local development. JSON in, JSON out, `snake_case` fields, RFC 3339 timestamps.

Error envelope:

```json
{ "error": { "code": "tool_denied", "message": "User denied permission to run the command.", "request_id": "req_01H..." } }
```

### 6.1 Sessions

| Method | Path | Purpose |
|---|---|---|
| `GET` | `/sessions` | List sessions; query params `archived`, `limit`, `cursor` |
| `POST` | `/sessions` | Create a session; body `{title?, model?, system_prompt_id?}` |
| `GET` | `/sessions/{id}` | Session metadata with message count and last activity |
| `PATCH` | `/sessions/{id}` | Rename, change model, archive |
| `DELETE` | `/sessions/{id}` | Hard delete with cascade |
| `GET` | `/sessions/{id}/messages` | Paginated history; `before`, `limit` |

### 6.2 Chat

| Method | Path | Purpose |
|---|---|---|
| `POST` | `/sessions/{id}/messages` | Submit a user message and start a turn; returns `202 {turn_id}` |
| `POST` | `/sessions/{id}/turns/{turn_id}/cancel` | Cancel an in-flight turn |
| `POST` | `/sessions/{id}/approvals/{request_id}` | Resolve a tool approval; body `{decision: "approve"\|"deny", remember_for_session: bool}` |
| `GET` | `/sessions/{id}/turns/{turn_id}` | Turn status and accumulated events (fallback for non-streaming clients) |

### 6.3 Streaming

| Protocol | Path | Purpose |
|---|---|---|
| WebSocket | `/ws` | Bidirectional event stream; first frame is a `hello` with server capabilities |
| SSE | `/sessions/{id}/stream` | Read-only fallback for environments that block WebSocket |

**WebSocket client frames**

```json
{"type":"subscribe","session_id":"s_123","after_seq":0}
{"type":"resume","session_id":"s_123","after_seq":842}
{"type":"cancel","session_id":"s_123","turn_id":"t_456"}
{"type":"ping"}
```

**WebSocket server frames**

```json
{"type":"token","session_id":"s_123","seq":843,"turn_id":"t_456","delta":"The file"}
{"type":"tool.invoked","session_id":"s_123","seq":844,"tool_call_id":"c_1","tool_name":"read_file","arguments":{"path":"main.go"}}
{"type":"tool.approval_required","session_id":"s_123","seq":845,"request_id":"a_9","tool_name":"run_shell","preview":"rm -rf ./build"}
{"type":"turn.completed","session_id":"s_123","seq":850,"turn_id":"t_456","usage":{"prompt_tokens":1820,"completion_tokens":412}}
{"type":"error","session_id":"s_123","seq":851,"code":"model_unavailable","message":"..."}
```

### 6.4 Documents

| Method | Path | Purpose |
|---|---|---|
| `GET` | `/documents` | List with status filter |
| `POST` | `/documents` | Ingest by path or multipart upload; returns `202 {document_id}` |
| `GET` | `/documents/{id}` | Metadata, chunk count, error if failed |
| `DELETE` | `/documents/{id}` | Remove document and its chunks |
| `POST` | `/documents/search` | Direct retrieval query; body `{query, top_k}` — useful for debugging retrieval quality |
| `POST` | `/documents/reindex` | Re-embed everything after a model change |

### 6.5 Models and tools

| Method | Path | Purpose |
|---|---|---|
| `GET` | `/models` | List models available from the provider, with context window sizes |
| `GET` | `/tools` | List registered tools with schemas and capability requirements |
| `GET` | `/health` | Liveness plus dependency status for model provider and database |

### 6.6 Settings

| Method | Path | Purpose |
|---|---|---|
| `GET` | `/settings` | Current effective configuration, secrets redacted |
| `PATCH` | `/settings` | Update mutable keys; validated against a schema per key |
| `GET` | `/settings/system-prompts` | List prompt templates and versions |
| `POST` | `/settings/system-prompts` | Create a new prompt version |

### 6.7 Conventions

- **Pagination** — cursor-based, opaque base64 cursor encoding the last sort key. `limit` defaults to 50, capped at 200.
- **Idempotency** — `POST /sessions/{id}/messages` accepts an `Idempotency-Key` header; duplicates within 10 minutes return the original turn ID.
- **Rate limiting** — token bucket at 60 requests/minute per token on mutation endpoints; reads are unthrottled.
- **Versioning** — path versioning (`/v1`). Additive changes are non-breaking; removals require `/v2`.

---

## 7. Cross-Cutting Concerns

### 7.1 Security

- Server binds to `127.0.0.1` only. Binding to `0.0.0.0` requires an explicit flag and prints a warning.
- A random 256-bit token is generated at first run, stored in the keychain, and required on every API call. The SPA receives it via a same-origin bootstrap endpoint gated on a loopback-only check.
- All filesystem tools resolve paths through a single `safePath` function: clean, make absolute, evaluate symlinks, then verify the result is prefixed by the workspace root. Symlink escapes are rejected, not followed.
- Shell commands run with the workspace root as working directory, a fixed environment allowlist, and no shell interpolation of model-supplied strings beyond the command itself being passed as an argument array where possible.
- Model output is never interpreted as HTML. Markdown rendering sanitizes aggressively; links are `rel="noopener noreferrer"` with a host indicator.
- The prompt injection surface is acknowledged rather than solved: retrieved document content is delimited and the system prompt instructs the model to treat it as data, but the real mitigation is that consequential tools require human approval.

### 7.2 Observability

- Structured JSON logs via `log/slog` with request ID, session ID, turn ID, and duration on every entry.
- Per-turn timing broken into prompt assembly, model latency to first token, total generation, and tool time — emitted as a `turn.completed` summary and logged.
- No prompt or message content in logs at default verbosity; a debug flag enables it with an explicit warning.
- Optional OpenTelemetry trace export to a local collector, off by default.

### 7.3 Failure modes

| Failure | Behaviour |
|---|---|
| Model runtime unreachable at startup | Boot in degraded mode, banner in UI, health endpoint reports `degraded` |
| Model dies mid-stream | Emit `error` event, mark partial message `error`, offer retry from last complete step |
| Tool times out | Return a structured timeout result to the model; log the invocation |
| Database locked beyond timeout | Return `503` with `retry_after`; client backs off |
| Disk full during artifact write | Fail the tool call cleanly; surface a specific error rather than a generic 500 |
| WebSocket disconnect mid-turn | Turn continues server-side; client replays on reconnect |

### 7.4 Testing strategy

- **Unit** — prompt assembler, path safety, chunker, schema validation. These are the highest-risk pure functions and carry the most test weight.
- **Integration** — orchestrator against the echo model provider with scripted tool calls, asserting event sequences.
- **Contract** — OpenAPI spec validated in CI; generated TS types diffed against committed output.
- **E2E** — Playwright covering send message, stream completion, approve a tool, cancel a turn, reconnect after forced socket close.

---

## 8. Deployment

Build produces one binary with the SPA embedded:

```
vite build                → web/dist
go build -tags embed      → local-agent   (embeds web/dist via embed.FS)
```

The binary serves `web/dist` for non-API routes with SPA fallback to `index.html`, and sets immutable cache headers on hashed assets.

Release artifacts: Linux (amd64, arm64), macOS (amd64, arm64, signed and notarized), Windows (amd64, signed). Distribution as a downloadable binary plus Homebrew tap and `winget` manifest; no installer required for v1.

---

## 9. Open Questions

1. **Multi-agent / subagent delegation** — whether the orchestrator should support spawning scoped child agents. Deferred; the current turn model accommodates it but the UI and event schema would need work.
2. **Model hot-swap mid-session** — cheap to implement but risks confusing context-window accounting. Leaning toward new-session-only for v1.
3. **Artifact retention policy** — content-addressed storage grows without bound if tool outputs are large and frequent. Needs a size cap decision before release.
4. **Structured output reliability** — tool-call JSON validity varies by model. Whether to add a repair pass or rely on provider-native constrained decoding is unresolved.

---

## Appendix A — Directory Structure

```
local-agent/
├── cmd/
│   └── agent/main.go
├── internal/
│   ├── api/
│   │   ├── router.go
│   │   ├── middleware/
│   │   ├── handlers/
│   │   └── ws/
│   ├── agent/
│   │   ├── orchestrator.go
│   │   ├── prompt.go
│   │   └── budget.go
│   ├── model/
│   │   ├── provider.go
│   │   ├── ollama.go
│   │   ├── llamacpp.go
│   │   └── echo.go
│   ├── tools/
│   │   ├── registry.go
│   │   ├── executor.go
│   │   ├── fs.go
│   │   ├── shell.go
│   │   └── http.go
│   ├── retrieval/
│   │   ├── ingest.go
│   │   ├── chunk.go
│   │   └── search.go
│   ├── store/
│   │   ├── sqlite/
│   │   ├── migrations/
│   │   └── repository.go
│   ├── events/
│   ├── config/
│   └── safe/
│       └── path.go
├── web/                      # React + Vite + TS
├── docs/
│   └── architecture.md
├── Makefile
└── go.mod
```

## Appendix B — Key Interfaces

```go
// Orchestrator entry point
type Agent interface {
    StartTurn(ctx context.Context, sessionID, messageID string) (turnID string, err error)
    CancelTurn(ctx context.Context, sessionID, turnID string) error
    ResolveApproval(ctx context.Context, sessionID, requestID string, decision Decision) error
}

// Event publication — durable then fanned out
type EventBus interface {
    Publish(ctx context.Context, ev Event) error
    Subscribe(sessionID string, afterSeq int64) (<-chan Event, func(), error)
}

// Storage per aggregate
type SessionRepo interface {
    Create(ctx context.Context, s Session) error
    Get(ctx context.Context, id string) (Session, error)
    List(ctx context.Context, f SessionFilter) ([]Session, string, error)
    Update(ctx context.Context, s Session) error
    Delete(ctx context.Context, id string) error
}
```
