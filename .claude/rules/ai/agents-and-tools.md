---
paths:
  - "crates/eomara-core/src/{agents,tools,steer,notes,fetch,schedules,symbols,work,repo,github,review}.rs"
  - "crates/eomara-core/src/teams/**/*.rs"
---

# Agents, tools and teams

- A limit is enforced in Rust. A sentence in a prompt is not a limit.
- An approval belongs to one step and to a digest of its exact arguments. When the arguments or the plan change, ask again.
- Words that ask the person come from the engine, not from the model.
- The folder permission is read again for every call, because it can end or be taken back during a run.
- A run that read text from outside is tainted, and then every mode asks for changes and commands. A new way to bring in text must set this.
- Commands are a program and its arguments. Never build a shell string.
- Commit, push and pull request each wait for the person in every mode, Auto and Turbo included.
- Helper agents only read, and cannot ask other agents.
- A new tool needs: checked arguments, a place in the table of modes (`ARCHITECTURE.md` 9.3), limits on output and time, an entry in `run_steps`, and tests for the refusal as well as the success.
