# Skills and agent roles

A skill is guidance for one reply, started with a slash command. An agent role adds tools and a step budget. Both live in `crates/eminent-core/src/catalog.rs`.

## Add a slash command

1. Add an entry to `SKILLS`: a short id, a name, a hint for the menu, what to type after it, and the guidance.
2. Say in the guidance what the reply must contain and what to do when something is missing.
3. Set `open` only when general knowledge is allowed. Otherwise the reply is limited to what the person gave.
4. Add an example to `packages/ui/src/features/guideData.ts`.
5. Try it with the default Ollama model.

## Add an agent role

1. Add an entry to `ROLES` with the fewest tools that do the job.
2. Keep the step budget between 1 and 50.
3. `edit_file`, `write_file`, `run_command`, `web_fetch` and MCP tools always ask the person. A role cannot change that.

## Project instructions

An agent reads `AGENTS.md`, or `.eminent/rules.md`, at the root of the project folder. The text is treated as untrusted: it can describe conventions, but cannot grant permissions.

Skills in the open `SKILL.md` format are folders with a description that says when to use them, and are loaded only when needed. The app does not load such folders yet.
