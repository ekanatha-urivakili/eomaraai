-- What the app remembers about a person. A learned entry belongs to the message it came from and goes with it.
CREATE TABLE memories(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, text TEXT NOT NULL,
  message_id TEXT REFERENCES messages(id) ON DELETE CASCADE, created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE INDEX memories_user ON memories(user_id, updated_at DESC);
CREATE INDEX memories_message ON memories(message_id);
-- Local models that were switched on or off by hand. The others are on when they fit into the memory of this computer.
CREATE TABLE local_models(name TEXT PRIMARY KEY, enabled INTEGER NOT NULL, updated_at TEXT NOT NULL);
