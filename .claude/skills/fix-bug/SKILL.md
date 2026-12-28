---
name: fix-bug
description: Fix a bug in Eomara AI with a test that fails first. Use when something is broken, wrong, crashes or regressed, or when an issue describes a defect.
argument-hint: "[what is wrong, or an issue number]"
---

# Fix a bug

The report: $ARGUMENTS

1. **Reproduce it** with throw-away data: a test, or the skill `try-app`. If you cannot, say what you tried and ask for what is missing.
2. **Find the cause**, not the place where it shows. `ARCHITECTURE.md` 3.2 names the module of each area, and 13.2 says what should happen when a part fails. `OBSERVABILITY.md` says where to look.
3. **Write the test and see it fail** for the right reason:
   - Logic: a unit test beside the code
   - An address, a chat or an agent: `crates/eomara-core/tests`
   - Web logic: a `*.test.ts` file
   - Something only a browser shows: `packages/ui/e2e`
4. **Make the smallest fix.** Then look for the same mistake in similar places, and fix those or name them.
5. If it touched sign-in, tools, MCP, uploads or anything that leaves the machine, ask the agent `security-reviewer` to look at the diff.
6. Run the skill `check`.

Report the cause in one or two sentences, the test that failed before, and what you did not try.
