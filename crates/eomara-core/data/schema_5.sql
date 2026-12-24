-- Permissions that end by themselves. Without expires_at a folder is allowed until it is removed.
ALTER TABLE folders ADD COLUMN expires_at TEXT;
ALTER TABLE folders ADD COLUMN end_told INTEGER NOT NULL DEFAULT 0;
-- The repository on GitHub that belongs to the folder, as owner/name, and what its licence asks for.
ALTER TABLE folders ADD COLUMN repo TEXT;
ALTER TABLE folders ADD COLUMN license TEXT;
ALTER TABLE folders ADD COLUMN license_note TEXT;
-- One connection to GitHub for each person. box holds an own token, sealed. With the method gh nothing is kept.
CREATE TABLE github(user_id TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE, login TEXT NOT NULL, method TEXT NOT NULL CHECK(method IN ('token','gh')),
  box TEXT, wide INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL, expires_at TEXT NOT NULL);
ALTER TABLE runs ADD COLUMN web INTEGER NOT NULL DEFAULT 0;
ALTER TABLE run_steps ADD COLUMN note TEXT;
ALTER TABLE reviews ADD COLUMN pr INTEGER;
ALTER TABLE reviews ADD COLUMN head TEXT;
ALTER TABLE reviews ADD COLUMN posted_url TEXT;
