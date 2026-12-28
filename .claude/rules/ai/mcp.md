---
paths:
  - "crates/eomara-core/src/mcp*.rs"
  - "crates/eomara-core/src/waiting.rs"
  - "crates/eomara-core/data/connectors.json"
  - "crates/eomara-daemon/src/mcp_serve.rs"
---

# Tool servers (MCP)

- A server is off until the person switches it on. Nothing is started or contacted before that.
- Names, descriptions, schemas, results, elicitation and sampling messages of a server are untrusted.
- A permission holds for the digest of the tool that the person saw. A new or changed tool asks again. A changed address or program switches the server off and drops its secrets.
- Local (stdio) servers run with the rights of the person, so they are added and changed only at this computer.
- Sampling always asks, uses the model of the run, never moves a local run to a cloud, and gives no tools or private context.
- OAuth uses PKCE. Several sign-ins can wait at once, each bound to its person, once, for ten minutes (`waiting.rs`).
- A server on the internet must not name private addresses: use `guard::check_address`.
- Test with a fake server, as in `tests/api.rs` and `packages/ui/e2e/fake-mcp.mjs`.
