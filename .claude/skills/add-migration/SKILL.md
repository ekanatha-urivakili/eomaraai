---
name: add-migration
description: Change the SQLite schema with a new migration. Use when a table, column or index is added, changed or removed.
argument-hint: "[what changes]"
---

# Add a migration

1. Find the last entry of `MIGRATIONS` in `crates/eomara-core/src/db.rs`. Fetch `origin/main` first: another branch may have taken the next number.
2. Write `crates/eomara-core/data/schema_N.sql` with the next number, and add its `include_str!` as the last entry. Never change, reorder or remove an earlier one.
3. Mind that:
   - It runs once in a transaction, on a database with real rows. A new `NOT NULL` column needs a default.
   - Foreign keys are on. Dropping or rebuilding a table can cascade into its children.
   - A table with data of a person has `user_id` or a parent that has it, with `ON DELETE CASCADE`.
   - Columns in `WHERE` and `ORDER BY` of common queries need an index.
4. Test the way from the version before, with rows in it. The API tests only start with an empty database, so they do not show this. In a unit test in `db.rs`, run the earlier entries of `MIGRATIONS` on a connection in memory, set `user_version`, insert rows, call `Db::prepare`, and check the rows.
5. See whether export, import and deleting an account must know the new data.
6. Add the table to `ARCHITECTURE.md` 10.2.
7. Run the skill `check`.

There is no way back: an older app does not know the new schema. Say so in the pull request when that matters.
