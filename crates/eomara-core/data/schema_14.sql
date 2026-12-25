-- Teams of agents. A card is one task of a team, and each of its tries is a run with its card_id.
-- The trees are states of the project in git. Every state in use has a name under refs/eomara/, or git would delete it.
CREATE TABLE teams(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  folder TEXT NOT NULL, repo TEXT NOT NULL,
  kind TEXT NOT NULL CHECK(kind IN ('pair','bug','review','feature','own')), name TEXT NOT NULL, goal TEXT NOT NULL,
  state TEXT NOT NULL CHECK(state IN ('planning','failed','ready','running','paused','finished','stopped','taken')),
  why TEXT, why_code TEXT, options TEXT NOT NULL DEFAULT '{}', rev INTEGER NOT NULL DEFAULT 1, round INTEGER NOT NULL DEFAULT 1,
  base TEXT, start_tree TEXT, team_tree TEXT, taken_tree TEXT, worktree TEXT,
  tokens_used INTEGER NOT NULL DEFAULT 0, tokens_most INTEGER, ends_at TEXT, taken_at TEXT, told_at TEXT,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE INDEX teams_user ON teams(user_id, updated_at DESC);
-- One team at a time works on a repository, also through two folders of it. A review only reads.
CREATE UNIQUE INDEX teams_one ON teams(repo) WHERE kind <> 'review' AND state IN ('running','paused');
-- n is the number that the person sees and does not change. position is the order. round is empty for Later.
CREATE TABLE cards(id TEXT PRIMARY KEY, team_id TEXT NOT NULL REFERENCES teams(id) ON DELETE CASCADE,
  n INTEGER NOT NULL, position INTEGER NOT NULL, title TEXT NOT NULL, detail TEXT NOT NULL DEFAULT '', role TEXT NOT NULL,
  model TEXT, effort TEXT, paths TEXT NOT NULL DEFAULT '[]', points TEXT NOT NULL DEFAULT '[]', round INTEGER,
  state TEXT NOT NULL CHECK(state IN ('proposed','later','todo','working','checking','review','stuck','done','dropped')),
  why TEXT, why_code TEXT, run_id TEXT, tries INTEGER NOT NULL DEFAULT 0, fixes INTEGER NOT NULL DEFAULT 0,
  conflicts INTEGER NOT NULL DEFAULT 0, passed INTEGER NOT NULL DEFAULT 0, remark TEXT,
  worktree TEXT, start_tree TEXT, result_tree TEXT, joined_tree TEXT, files TEXT NOT NULL DEFAULT '[]',
  checks TEXT NOT NULL DEFAULT '[]', note TEXT, tainted INTEGER NOT NULL DEFAULT 0, accepted INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL, UNIQUE(team_id, id), UNIQUE(team_id, n));
CREATE INDEX cards_team ON cards(team_id, position);
CREATE TABLE card_needs(team_id TEXT NOT NULL, card_id TEXT NOT NULL, needs_id TEXT NOT NULL CHECK(needs_id <> card_id),
  PRIMARY KEY(card_id, needs_id),
  FOREIGN KEY(team_id, card_id) REFERENCES cards(team_id, id) ON DELETE CASCADE,
  FOREIGN KEY(team_id, needs_id) REFERENCES cards(team_id, id) ON DELETE CASCADE);
CREATE TABLE team_events(id INTEGER PRIMARY KEY, team_id TEXT NOT NULL REFERENCES teams(id) ON DELETE CASCADE,
  card_id TEXT, kind TEXT NOT NULL, text TEXT NOT NULL, time TEXT NOT NULL);
CREATE INDEX team_events_team ON team_events(team_id, id);
-- from_card is empty for a note of the person.
CREATE TABLE card_notes(id INTEGER PRIMARY KEY, team_id TEXT NOT NULL, to_card TEXT NOT NULL, from_card TEXT,
  text TEXT NOT NULL, read_at TEXT, time TEXT NOT NULL,
  FOREIGN KEY(team_id, to_card) REFERENCES cards(team_id, id) ON DELETE CASCADE,
  FOREIGN KEY(team_id, from_card) REFERENCES cards(team_id, id) ON DELETE CASCADE);
CREATE INDEX card_notes_to ON card_notes(to_card, id);
-- What a round was, after it ended. outcomes: its tasks, and how each one ended.
CREATE TABLE team_rounds(team_id TEXT NOT NULL REFERENCES teams(id) ON DELETE CASCADE, round INTEGER NOT NULL,
  goal TEXT NOT NULL, outcomes TEXT NOT NULL DEFAULT '[]', tokens_used INTEGER NOT NULL DEFAULT 0, team_tree TEXT,
  ended_at TEXT NOT NULL, PRIMARY KEY(team_id, round));
ALTER TABLE runs ADD COLUMN card_id TEXT;
-- Why it stopped, in a word for the engine.
ALTER TABLE runs ADD COLUMN halt_code TEXT;
CREATE INDEX runs_card ON runs(card_id);
