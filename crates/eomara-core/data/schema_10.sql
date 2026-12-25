-- Brand kits and saved carousel projects for Create Studio & Carousel Studio.
CREATE TABLE studio_brand_kits(
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name TEXT NOT NULL COLLATE NOCASE,
  is_default INTEGER NOT NULL DEFAULT 0,
  config TEXT NOT NULL DEFAULT '{}',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE(user_id, name)
);
CREATE INDEX studio_brand_kits_user ON studio_brand_kits(user_id, updated_at DESC);

CREATE TABLE studio_carousels(
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  brand_kit_id TEXT REFERENCES studio_brand_kits(id) ON DELETE SET NULL,
  title TEXT NOT NULL,
  format TEXT NOT NULL DEFAULT 'portrait',
  theme_id TEXT NOT NULL DEFAULT 'editorial',
  raw_text TEXT NOT NULL DEFAULT '',
  density TEXT NOT NULL DEFAULT 'balanced',
  slides TEXT NOT NULL DEFAULT '[]',
  caption TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX studio_carousels_user ON studio_carousels(user_id, updated_at DESC);
