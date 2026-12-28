---
name: add-catalog-entry
description: Add or change a slash command or an agent role inside the Eomara AI product. Use for the skills and roles that users of the app see, not for Claude Code skills in .claude.
argument-hint: "[command or role, and what it does]"
---

# Add a slash command or an agent role

Read `SKILLS.md` first. Both are data that `crates/eomara-core/src/catalog.rs` reads when it is compiled.

## Slash command: `crates/eomara-core/data/skills.json`

- Fields: `id`, `name`, `hint`, `input`, `guidance`, and `open` when general knowledge is allowed. Copy a similar entry.
- The guidance says what the reply must contain, and what to do when something is missing.
- Add an example to `packages/ui/src/features/guideData.ts`.

## Agent role: `crates/eomara-core/data/roles.json`

- `kind` decides the tools: `read`, `write`, `repo` or `web` (`ARCHITECTURE.md` 9.2). Choose the weakest that does the job.
- `step_budget` is between 1 and 50.
- A prompt cannot give a permission, so do not write one that says it does.
- Update the table and the number of roles in `ARCHITECTURE.md` 9.2.

## Then

Try it with a real model through the skill `change-prompt`, look at the menu with `try-app`, and run `check`.
