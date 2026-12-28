---
paths:
  - "**/*.md"
  - "docs/architecture/source/**"
---

# Documents

- Write short, plain sentences. Say what is true now, and what was not tried.
- Each fact has one home, and other files link to it:
  - `ARCHITECTURE.md`: modules, flows, tables and limits as built
  - `SECURITY.md`: boundaries and known limits
  - `docs/STATUS.md`: what works, what is missing, how to release
  - `PROGRESS.md`: decisions and the log of steps, for resuming work
  - `README.md`: what a new user needs
- `local_ai_coding_mcp_agent_architecture_rust_edition.md` is history. Do not update it.
- Pages in `docs/architecture/*.html` are generated. Edit `source/`, run `node scripts/architecture.mjs`, and check with `--check`.
- Screenshots and recordings show made-up data only.
