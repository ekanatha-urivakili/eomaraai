-- Collections of documents that a chat or an agent answers from. Everything goes with its owner, its file or its folder.
CREATE TABLE knowledge(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, name TEXT NOT NULL COLLATE NOCASE,
  strict INTEGER NOT NULL DEFAULT 1, cloud_allowed INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, UNIQUE(user_id, name));
-- One document. path is the place in the folder, when it comes from one. hash tells whether it changed.
CREATE TABLE knowledge_sources(id TEXT PRIMARY KEY, knowledge_id TEXT NOT NULL REFERENCES knowledge(id) ON DELETE CASCADE,
  file_id TEXT REFERENCES files(id) ON DELETE CASCADE, folder_id TEXT REFERENCES folders(id) ON DELETE CASCADE, path TEXT,
  name TEXT NOT NULL, hash TEXT NOT NULL, chars INTEGER NOT NULL, cut INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL);
CREATE INDEX knowledge_sources_of ON knowledge_sources(knowledge_id, folder_id, path);
CREATE INDEX knowledge_sources_file ON knowledge_sources(file_id);
CREATE INDEX knowledge_sources_folder ON knowledge_sources(folder_id);
-- What is searched. embedder names the model that made the vector.
CREATE TABLE knowledge_pieces(id INTEGER PRIMARY KEY, source_id TEXT NOT NULL REFERENCES knowledge_sources(id) ON DELETE CASCADE,
  place TEXT NOT NULL DEFAULT '', heading TEXT NOT NULL DEFAULT '', text TEXT NOT NULL, vector BLOB, embedder TEXT);
CREATE INDEX knowledge_pieces_of ON knowledge_pieces(source_id);
CREATE VIRTUAL TABLE knowledge_fts USING fts5(heading, text, content='knowledge_pieces', content_rowid='id', tokenize='porter unicode61 remove_diacritics 2');
CREATE TRIGGER knowledge_ai AFTER INSERT ON knowledge_pieces BEGIN INSERT INTO knowledge_fts(rowid, heading, text) VALUES (new.id, new.heading, new.text); END;
CREATE TRIGGER knowledge_ad AFTER DELETE ON knowledge_pieces BEGIN INSERT INTO knowledge_fts(knowledge_fts, rowid, heading, text) VALUES ('delete', old.id, old.heading, old.text); END;
-- The collection of a chat, and what an answer was written from.
ALTER TABLE conversations ADD COLUMN knowledge_id TEXT REFERENCES knowledge(id) ON DELETE SET NULL;
ALTER TABLE messages ADD COLUMN sources TEXT;
ALTER TABLE runs ADD COLUMN knowledge_id TEXT REFERENCES knowledge(id) ON DELETE SET NULL;
-- About how many tokens of tool results were not sent to the model.
ALTER TABLE runs ADD COLUMN saved_tokens INTEGER NOT NULL DEFAULT 0;
