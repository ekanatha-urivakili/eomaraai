# Gemini provider design for Eomara Teams

**Status** Proposed implementation companion to the [Teams architecture](docs/MULTI_AGENT_ARCHITECTURE.md). The Teams document owns workflow, persistence, routes, permissions, acceptance and client behavior. This design specifies how Gemini participates in shared planning, implementation and review.

## 1. High-level design

A board can use Gemini for any supported task or review profile after the owner selects a provider-qualified model and the project allows that provider. One eomarad daemon owns the board, worktrees, snapshots and approvals. The desktop shell, CLI/TUI, VS Code and web/PWA see the same execution state. A worker using Gemini receives only the prompt and context assembled by the existing daemon. Repository access and tool execution stay with Rust.

```mermaid
flowchart LR
  Clients["Desktop / CLI / TUI / VS Code / Web / PWA"] --> API["Teams API"]
  API --> Coordinator["Teams scheduler and review service"]
  Coordinator --> State["SQLite / attempt and review records"]
  Coordinator --> Git["Pinned snapshots and managed worktrees"]
  Coordinator --> Agent["agents.rs / restricted review profile"]
  Agent --> Guard["Folder policy / prompt guard / admission"]
  Guard --> LLM["llm.rs"]
  LLM --> Ollama["Ollama / existing local lane"]
  LLM --> Gemini["Gemini / existing OpenAI-compatible adapter"]
  LLM --> Other["Other explicitly selected providers"]
  Agent --> Evidence["Evidence validator"]
  Evidence --> State
```

| Responsibility | Existing seam | Proposed integration |
|---|---|---|
| Model and credential setup | `llm.rs` provider/model discovery, provider settings and environment values | Resolve `gemini/<model>` on the daemon. Show effective model and destination before Start, with a link to Settings when setup is incomplete |
| Gemini transport | `llm.rs` Gemini OpenAI-compatible base URL, `/chat/completions`, model listing and streaming decoder | Reuse the adapter. Track provider capabilities and stable failure categories centrally |
| Review and implementation | `agents.rs`, `review.rs`, `guard.rs` | Restricted review runner, team-linked attempt IDs, bounded context, schema validation and evidence checks |
| Scheduling | `Llm::take_lane` and existing run registry | Shared host reservations and provider request budget. Local work stays within the existing lane |
| Reports and client API | `server.rs`, Teams API, `packages/ui`, CLI/TUI, VS Code API client | Common board/report state. One preview, revision and approval contract on all surfaces |

Provider identity is frozen on each attempt and recorded on its findings. An installed key or default profile cannot convert a team to cloud. Check cloud policy using `llm::is_cloud`, which also detects Ollama cloud tags. Treat local-inference scheduling and data destination as separate concerns. Changing the approved model or destination requires a revised plan. A user can choose a local model after a Gemini setup failure and see the resulting queue behavior.

## 2. Low-level design

### G-LLD-1 Approve the model and dispatch parallel reviews

```mermaid
sequenceDiagram
  autonumber
  actor U as Owner
  participant C as Client
  participant T as Teams API
  participant L as Llm catalogue
  participant Q as Scheduler
  participant D as SQLite
  U->>C: Review changes and choose Gemini
  C->>T: Request review plan and readiness
  T->>L: Resolve model, destination and known capabilities
  T-->>C: Snapshot, review passes, concurrency, budget and destination
  U->>C: Start review
  C->>T: Start with expected revision and request key
  T->>D: Persist selected model, policy and pinned review batch
  par Architecture pass
    Q->>D: Claim attempt and admit provider request
  and Code pass
    Q->>D: Claim attempt and admit provider request
  and QA pass
    Q->>D: Claim attempt and admit provider request
  end
  D-->>Q: Claim only while budget and provider slots are available
```

Readiness reports missing key, missing or unsupported model, blocked cloud access, endpoint problems and low budget as distinct reasons. A custom Gemini endpoint uses the daemon’s existing provider configuration and URL policy. Display its host before consent. When the destination changes, pause the affected attempt and request a revised choice. Keep keys, authorization headers and credential-bearing URL details out of responses, events, reports and logs.

### G-LLD-2 Stream, account and retry

```mermaid
sequenceDiagram
  autonumber
  participant W as Team worker
  participant P as Policy and budget
  participant L as Gemini adapter in llm.rs
  participant G as Gemini endpoint
  participant D as SQLite
  W->>W: Build bounded payload with guard and pinned scope
  W->>P: Authorize physical send and reserve tokens
  P->>D: Check current policy, deadline and usage atomically
  alt Admitted
    W->>L: Forward frozen model and guarded request
    L->>G: POST chat completions
    G-->>L: Stream, usage or typed error
    L->>D: Settle measured usage or record uncertainty
    alt Retryable and deadline allows
      L-->>W: Schedule retry after backoff and release request slot
    else Terminal or successful
      L-->>W: Return result and usage state
    end
  else Blocked
    P-->>W: Pause with permission or budget reason
  end
```

| Response | Behavior |
|---|---|
| 400 capability rejection | If the model cannot support a structured format, allow one budgeted text-mode repair on the same model when policy permits. Validate the complete envelope in Rust. Treat other request errors as actionable failures |
| 401 / 403 | Pause affected work with a provider settings or access action. Require a fresh readiness check |
| 429 / transient 5xx | Respect a usable provider retry hint, apply bounded backoff and jitter, and count every physical send. Reduce effective request concurrency while throttled |
| Disconnect, missing usage, incomplete stream | Settle known usage and conservatively charge uncertain reservations. Keep status partial or failed. Exit all terminal paths with capacity released |
| User stop or permission revoked | Cancel local processing, prevent new sends and record any usage that may have been incurred |

Gemini quotas depend on project, model and usage tier. The board shows the daemon’s effective allowance and provider backoff, with no promise of a particular external quota. The adapter already retries some failures and may retry a rejected reasoning-effort setting. Team admission must cover each physical send or move retry ownership into the team-aware request path. Reuse published provider guidance for supported capabilities while testing the compatibility endpoint actually used by Eomara. [Gemini rate limits](https://ai.google.dev/gemini-api/docs/rate-limits) · [OpenAI compatibility](https://ai.google.dev/gemini-api/docs/openai)

### G-LLD-3 Return review evidence or authorize an implementation tool

```mermaid
sequenceDiagram
  autonumber
  participant L as Gemini adapter
  participant A as Worker
  participant P as Rust tool policy
  participant V as Evidence validator
  actor U as Owner
  L-->>A: Review result or tool call
  alt Review result
    A->>V: Validate typed envelope and evidence against pinned tree
    V-->>U: Per-pass status, finding provenance and coverage
  else Tool call
    A->>P: Check role capabilities, scope and current permissions
    alt Permitted implementation action requiring approval
      P-->>U: Exact snapshot and action digest
      U->>P: Answer with current digest
      P-->>A: Execute through the existing guarded tool path
    else Bounded read or denied action
      P-->>A: Read result or reason for denial
    end
  end
```

Review profiles permit only bounded, validated reads. Reuse the existing adapter representation for Gemini tool-call metadata. Opaque signatures stay in the authorized attempt and are passed back only in their original turn order as required by the transport. Keep them out of reports and logs. Restart creates a new attempt, so the worker starts a fresh authorized conversation. Provider structured output is a parsing aid. Validate category, severity, scope, evidence, size and coverage in Rust, and propagate `context` when input does not fit. [Gemini structured output](https://ai.google.dev/gemini-api/docs/structured-output) · [Gemini function calling](https://ai.google.dev/gemini-api/docs/function-calling)

## 3. Delivery and verification

| Step | Implementation | Acceptance |
|---|---|---|
| G1. Adapter contract | Extend `llm.rs` with capability and typed usage/error status where needed. Preserve standalone tool-call round trips and model listing | Fake Gemini exercises normal stream, malformed stream, unknown usage and current signature regression |
| G2. Admission | Connect the shared Teams scheduler to per-physical-send consent, usage reservation, expiry and backoff. Keep reservations across retries and do not hold DB locks across awaits | Two fake workers overlap. Concurrent claims stay within budget. Revocation between attempts prevents the second send |
| G3. Review batches | Run independent profiles on one pinned revision. Validate all evidence and retain partial, failed and stale outcomes | Fake responses keyed by task show out-of-order completion. A malformed pass remains visible and stale findings cannot clear the current gate |
| G4. Client parity | Wire shared readiness and report projection into desktop and web/PWA, CLI/TUI and VS Code | Select Gemini explicitly, recover from missing key or denied cloud access, view the same report, then retry one pass. Verify no credentials in UI, local client storage or logs |
| G5. Release and rollback | Gate new work by the shared Teams flag. Keep read, stop, export and cleanup for existing sessions | Verify standalone local and Gemini UX using test doubles. Reopen a stopped board on a previous supported release only after migration compatibility is verified |

Add API regressions beside `crates/eomara-core/tests/api.rs` or in the Teams test file. Use fake endpoints and temporary data. Exercise concurrency, policy revocation, 429 delay, timeout/cancellation, 401/403, context truncation, schema rejection, a single repair and duplicate retries. Run workspace formatting, clippy and tests plus UI tests/build and browser E2E. Verify the normal VS Code and packaged desktop entry points. Try changed prompts against a real Ollama model as required by the repo. Live Gemini evaluation is separate from automated tests and requires an authorized project, explicit Gemini selection, a bounded budget and a disposable fixture.

## 4. Decisions carried forward

The earlier Gemini draft proposed its own schema, routes, concurrency, approval flow and merge queue. Those are shared design decisions in the [Teams architecture](docs/MULTI_AGENT_ARCHITECTURE.md). This companion retains the earlier draft’s useful provider, live progress, first-run and cross-client requirements. The board uses the existing Gemini transport, the common revision-based live view, and a Git candidate verified with a real apply and exact-snapshot checks. Peer notes, branch export and additional integrations follow the shared release plan.
