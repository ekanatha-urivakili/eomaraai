-- Project pinning, icon, and linked workspace/repository metadata for the PWA redesign.
ALTER TABLE projects ADD COLUMN pinned_at TEXT;
ALTER TABLE projects ADD COLUMN icon TEXT NOT NULL DEFAULT '';
ALTER TABLE projects ADD COLUMN repo_url TEXT NOT NULL DEFAULT '';
ALTER TABLE projects ADD COLUMN folder_id TEXT REFERENCES folders(id) ON DELETE SET NULL;
CREATE INDEX projects_user_pin ON projects(user_id, pinned_at DESC, updated_at DESC);
