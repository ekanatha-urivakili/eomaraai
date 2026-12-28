---
paths:
  - "crates/**/tests/**"
  - "packages/ui/e2e/**"
  - "packages/ui/src/**/*.test.{ts,tsx}"
  - "apps/vscode/test/**"
---

# Tests

- A bug fix has a test that was seen failing without the fix.
- The name of a test is a sentence about behaviour, such as `one_account_never_sees_another`.
- No real cloud, no key, no real chats, mail or posts. Addresses are `example.com` or `example.test`.
- API tests use the real router with `T::new()` and the fake model in `tests/api.rs`. Queue `replies`, or a `script` when agents work side by side, and check `asked` for what the model received.
- Folders for tests come from `temp()` in `tests/api.rs`, because agents may not use AppData on Windows.
- Browser tests run in two projects, `phone` and `desktop`, share one engine, and run in parallel. Sign up a new person in each test, and use the helpers in `e2e/kit.ts`.
- Wait for something visible, never for a fixed time.
- Do not weaken or skip a test to make it pass. Say when it is wrong, and why.
