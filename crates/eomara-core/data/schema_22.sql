-- Multi-step Plans (missions), crash-safe restart recovery, and event-driven Plan triggers (Phases 2-4).
CREATE TABLE missions (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name TEXT NOT NULL DEFAULT '',
  goal TEXT NOT NULL,
  state TEXT NOT NULL CHECK(state IN ('planning','ready','running','paused','finished','stopped','failed')),
  why TEXT NOT NULL DEFAULT '',
  why_code TEXT NOT NULL DEFAULT '',
  options TEXT NOT NULL DEFAULT '{}',
  rev INTEGER NOT NULL DEFAULT 1,
  folder TEXT NOT NULL DEFAULT '',
  worktree TEXT,
  branch TEXT,
  base TEXT NOT NULL DEFAULT '',
  start_tree TEXT NOT NULL DEFAULT '',
  tokens_used INTEGER NOT NULL DEFAULT 0,
  tokens_most INTEGER NOT NULL DEFAULT 200000,
  ends_at TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX missions_user_updated ON missions(user_id, updated_at DESC);

CREATE TABLE mission_nodes (
  id TEXT PRIMARY KEY,
  mission_id TEXT NOT NULL REFERENCES missions(id) ON DELETE CASCADE,
  n INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK(kind IN ('passages','agent','review')),
  role TEXT NOT NULL DEFAULT '',
  title TEXT NOT NULL,
  detail TEXT NOT NULL DEFAULT '',
  model TEXT NOT NULL DEFAULT '',
  effort TEXT,
  state TEXT NOT NULL CHECK(state IN ('todo','working','asking','stuck','done','dropped')),
  why TEXT NOT NULL DEFAULT '',
  why_code TEXT NOT NULL DEFAULT '',
  fixes INTEGER NOT NULL DEFAULT 0,
  tainted INTEGER NOT NULL DEFAULT 0,
  sources TEXT NOT NULL DEFAULT '{}',
  output TEXT NOT NULL DEFAULT '',
  cut INTEGER NOT NULL DEFAULT 0,
  start_tree TEXT NOT NULL DEFAULT '',
  result_tree TEXT NOT NULL DEFAULT '',
  run_id TEXT,
  review_id TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE(mission_id, n),
  UNIQUE(mission_id, id)
);
CREATE INDEX mission_nodes_mission ON mission_nodes(mission_id, n);

CREATE TABLE mission_needs (
  mission_id TEXT NOT NULL,
  node_id TEXT NOT NULL,
  needs_id TEXT NOT NULL,
  PRIMARY KEY(node_id, needs_id),
  FOREIGN KEY(mission_id, node_id) REFERENCES mission_nodes(mission_id, id) ON DELETE CASCADE,
  FOREIGN KEY(mission_id, needs_id) REFERENCES mission_nodes(mission_id, id) ON DELETE CASCADE
);

CREATE TABLE mission_events (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  mission_id TEXT NOT NULL REFERENCES missions(id) ON DELETE CASCADE,
  node_id TEXT,
  kind TEXT NOT NULL,
  text TEXT NOT NULL,
  time TEXT NOT NULL
);
CREATE INDEX mission_events_mission ON mission_events(mission_id, id DESC);

CREATE TABLE mission_triggers (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  source TEXT NOT NULL CHECK(source IN ('schedule','git_commit','github_pr')),
  options TEXT NOT NULL DEFAULT '{}',
  plan TEXT NOT NULL,
  last_mark TEXT NOT NULL DEFAULT '',
  last_fired_at TEXT,
  pause_seconds INTEGER NOT NULL DEFAULT 300,
  tokens_day INTEGER NOT NULL DEFAULT 200000,
  enabled INTEGER NOT NULL DEFAULT 1,
  last_mission_id TEXT,
  last_error TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX mission_triggers_user ON mission_triggers(user_id, enabled);

ALTER TABLE runs ADD COLUMN node_id TEXT;
CREATE INDEX runs_node ON runs(node_id);

ALTER TABLE reviews ADD COLUMN node_id TEXT;
CREATE INDEX reviews_node ON reviews(node_id);
