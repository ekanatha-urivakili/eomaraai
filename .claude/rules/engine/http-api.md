---
paths:
  - "crates/eomara-core/src/server.rs"
  - "crates/eomara-core/src/http.rs"
  - "crates/eomara-core/src/auth.rs"
  - "crates/eomara-core/tests/**/*.rs"
---

# HTTP API

- All routes are in `router` in `server.rs`. Handlers live in the module of their feature.
- Take `User` for the signed-in person, and filter every query by `user_id`. The row of someone else is a 404, not a 403. 403 is for things that a person may never do, such as the settings of the administrator.
- Sensitive changes need a recent password or passkey (`User::recent`). Things of this computer work only at this computer (`host.rs`). See the table in `SECURITY.md`.
- Long work answers 202 and goes on in the engine. Closing the page does not stop it.
- An address or a reply is used by the web app, the VS Code extension, the desktop app and the command line. Look for users in all four before you change one.
- A new kind of data gets a case in `one_account_never_sees_another` in `tests/api.rs`.
