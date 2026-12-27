-- Saved Carousel Studio templates owned by each user, editable and auto-saved from Chat or Carousel Studio.
CREATE TABLE studio_templates(
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  source TEXT NOT NULL DEFAULT '',
  format TEXT NOT NULL DEFAULT 'portrait',
  config TEXT NOT NULL DEFAULT '{}',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE(user_id, name)
);
CREATE INDEX studio_templates_user ON studio_templates(user_id, updated_at DESC);
