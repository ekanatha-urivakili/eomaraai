---
paths:
  - "crates/eomara-core/src/pilot/**/*.rs"
  - "crates/eomara-core/src/ears.rs"
  - "crates/eomara-daemon/src/{pilot,listen}.rs"
---

# Pilot

- `rules.rs` decides from what the engine saw, never from what a model says.
- Sending, deleting, buying, accepting, installing, Enter and paste always need a press. A spoken yes is not enough.
- Password managers, password fields and Eomara AI itself stay closed, always. Terminals, code editors and system settings are closed unless the owner switched on Full Control, and then each step that changes something there needs a press.
- A shortcut asks unless `harmless` in `rules.rs` lists it. Treat cmd and ctrl alike, because they are the same key outside macOS.
- Try changes with the practice computer (`practice.rs`), not with the apps of the owner.
- No agent, model or menu may switch Pilot on.
- A new verdict in `rules.rs` needs unit tests for what is allowed, what asks and what is refused.
- Read `docs/KNOWLEDGE_AND_PILOT.md` before a change of the design.
