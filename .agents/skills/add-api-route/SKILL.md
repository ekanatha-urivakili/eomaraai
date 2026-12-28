---
name: add-api-route
description: Add or change an HTTP endpoint of the engine, from the handler to its clients, tests and documents. Use for new API routes, changed replies or new request fields.
argument-hint: "[method and path, and what it does]"
---

# Add an API route

1. Look at a neighbour in the same module, and follow its form. Handlers take `State`, `User` and `http::Body`, and return `err::R<…>`.
2. Decide who may call it, and write that down before the code: any signed-in person, only the administrator, only at this computer, or only after a recent sign-in. `SECURITY.md` has the table.
3. Write the handler in the module of its feature, and add it to `router` in `server.rs`.
   - Check every field, with limits on length and number.
   - Filter by `user_id`, and return `gone(…)` for a row of someone else.
   - Do not hold the database lock across an `.await`.
4. Test it in `crates/eomara-core/tests`: it works, bad input is a 400, without a sign-in it is a 401, and another person gets a 404. Add it to `one_account_never_sees_another`.
5. Web app: type in `src/api/types.ts`, sample in `src/api/samples.json`, call through `api()`.
6. Look whether the VS Code extension, the desktop app or `crates/eomara-daemon` use the same address.
7. Update `ARCHITECTURE.md` 6.4, and `SECURITY.md` when a boundary changed.
8. Run the skill `check`.
