-- Reviews of a finished state. A batch looks at one fixed state of the project, and each pass asks one question about it.
CREATE TABLE review_batches(id TEXT PRIMARY KEY, team_id TEXT NOT NULL REFERENCES teams(id) ON DELETE CASCADE,
  source TEXT NOT NULL, base_tree TEXT NOT NULL, target_tree TEXT NOT NULL,
  preset TEXT NOT NULL CHECK(preset IN ('quick','recommended','all','custom','goal')), model TEXT NOT NULL,
  state TEXT NOT NULL CHECK(state IN ('running','finished','canceled')),
  created_at TEXT NOT NULL, ended_at TEXT);
CREATE INDEX review_batches_team ON review_batches(team_id, created_at DESC);
-- n counts the tries of a pass. coverage: which files were read and which were not. facts: sentences that need no model.
CREATE TABLE review_passes(id TEXT PRIMARY KEY, batch_id TEXT NOT NULL REFERENCES review_batches(id) ON DELETE CASCADE,
  pass TEXT NOT NULL, n INTEGER NOT NULL, chosen TEXT,
  state TEXT NOT NULL CHECK(state IN ('queued','running','clear','findings','partial','failed','skipped','canceled')),
  why TEXT, coverage TEXT NOT NULL DEFAULT '{}', points TEXT NOT NULL DEFAULT '[]', facts TEXT NOT NULL DEFAULT '[]',
  created_at TEXT NOT NULL, ended_at TEXT, UNIQUE(batch_id, pass, n));
-- same_as names a finding of another pass at the same place. card_n is the task that the person made of it.
CREATE TABLE review_findings(id TEXT PRIMARY KEY, batch_id TEXT NOT NULL REFERENCES review_batches(id) ON DELETE CASCADE,
  pass_id TEXT NOT NULL REFERENCES review_passes(id) ON DELETE CASCADE, severity TEXT NOT NULL, title TEXT NOT NULL,
  claim TEXT NOT NULL, remedy TEXT NOT NULL DEFAULT '', path TEXT NOT NULL, line INTEGER NOT NULL, quote TEXT NOT NULL,
  same_as TEXT, card_n INTEGER, created_at TEXT NOT NULL);
CREATE INDEX review_findings_batch ON review_findings(batch_id);
