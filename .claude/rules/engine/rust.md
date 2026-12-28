---
paths:
  - "crates/**/*.rs"
  - "apps/desktop/src-tauri/**/*.rs"
---

# Rust

- Start a module with `//!` lines that say what it is for. `ARCHITECTURE.md` 3.2 lists every module: add a new one there.
- Return `err::R<T>`. Use `bad` for 400, `gone` for 404, `internal` for 500, and `ApiError::new(status, …).code("…")` when a client must tell cases apart.
- The text of an error is a sentence for the person. Details go to the log, never into the reply.
- No `unwrap` or `expect` that input, network, file or model data can reach.
- Windows must compile: `std::os::unix` only behind `#[cfg(unix)]`, and links are followed with `tools::real`.
- Rules that decide something, such as `pilot/rules.rs` and `teams/rules.rs`, stay free of database, clock and model, so that unit tests can try many cases.
- Log one snake_case event with fields. Never log prompts, replies, file contents, tool arguments, keys or cookies (`OBSERVABILITY.md`).
- `apps/desktop/src-tauri` is a workspace of its own. The commands at the root do not check it: run `cargo test` there too.
