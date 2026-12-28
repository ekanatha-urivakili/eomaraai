---
paths:
  - "crates/eomara-core/src/db.rs"
  - "crates/eomara-core/data/schema_*.sql"
---

# Database

- SQLite with one connection behind a lock. Keep work short and synchronous, and never hold the lock across an `.await`.
- A schema change is a new `schema_N.sql` and a new last entry in `MIGRATIONS`. The skill `add-migration` has the steps.
- A migration runs once, inside a transaction, on databases with real chats. It must keep existing rows.
- Each table with data of a person can be reached from `user_id`, directly or through its parent, and has a foreign key that cascades.
- Ids come from `db::new_id` (UUID version 7), and times from `db::now`.
- Use parameters for values. Never build SQL from text of a request.
