-- How much work a model put into an answer, and what a person chose for a task.
ALTER TABLE messages ADD COLUMN effort TEXT;
ALTER TABLE runs ADD COLUMN effort TEXT;
ALTER TABLE schedules ADD COLUMN effort TEXT;
ALTER TABLE reviews ADD COLUMN effort TEXT;
-- A run that makes a plan first and lets another agent check the result: whether it is one, and where it is.
ALTER TABLE runs ADD COLUMN workflow INTEGER NOT NULL DEFAULT 0;
ALTER TABLE runs ADD COLUMN stage TEXT;
-- Where a person is signed in. The id is random, because the hash of the token stays in the engine.
ALTER TABLE sessions ADD COLUMN id TEXT;
ALTER TABLE sessions ADD COLUMN device TEXT;
ALTER TABLE sessions ADD COLUMN seen_at TEXT;
UPDATE sessions SET id=lower(hex(randomblob(16)));
CREATE UNIQUE INDEX sessions_id ON sessions(id);
