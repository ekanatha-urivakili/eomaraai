-- What a task means to do and how many tokens it may use, and what is kept about a project for the tasks after it.
ALTER TABLE runs ADD COLUMN plan TEXT;
ALTER TABLE runs ADD COLUMN token_limit INTEGER;
-- kept=0 is a suggestion of an agent, which no other task reads until the person keeps it.
CREATE TABLE folder_notes(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, folder_id TEXT NOT NULL REFERENCES folders(id) ON DELETE CASCADE,
  text TEXT NOT NULL, run_id TEXT REFERENCES runs(id) ON DELETE SET NULL, kept INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE INDEX folder_notes_folder ON folder_notes(folder_id, kept);
CREATE INDEX folder_notes_run ON folder_notes(run_id);
