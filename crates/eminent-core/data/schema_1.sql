CREATE TABLE users(id TEXT PRIMARY KEY, email TEXT NOT NULL UNIQUE COLLATE NOCASE, password_hash TEXT NOT NULL, is_admin INTEGER NOT NULL DEFAULT 0,
  totp_secret TEXT, totp_on INTEGER NOT NULL DEFAULT 0, totp_last INTEGER NOT NULL DEFAULT 0, settings TEXT NOT NULL DEFAULT '{}', created_at TEXT NOT NULL);
CREATE TABLE sessions(token_hash TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, created_at TEXT NOT NULL, expires_at TEXT NOT NULL, reauth_until TEXT NOT NULL);
CREATE TABLE recovery_codes(user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, code_hash TEXT NOT NULL, PRIMARY KEY(user_id, code_hash));
CREATE TABLE reset_codes(code_hash TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, expires_at TEXT NOT NULL);
CREATE TABLE providers(name TEXT PRIMARY KEY, key_box TEXT, base_url TEXT, updated_at TEXT NOT NULL);
CREATE TABLE projects(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', instructions TEXT NOT NULL DEFAULT '', color TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE TABLE conversations(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
  title TEXT NOT NULL, archived INTEGER NOT NULL DEFAULT 0, pinned_at TEXT, leaf TEXT, revision INTEGER NOT NULL DEFAULT 1, created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE INDEX conv_user ON conversations(user_id, updated_at DESC);
CREATE TABLE messages(id TEXT PRIMARY KEY, conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE, parent_id TEXT,
  role TEXT NOT NULL, content TEXT NOT NULL, thinking TEXT, model TEXT, status TEXT NOT NULL DEFAULT 'complete', intent TEXT, feedback INTEGER,
  output_tokens INTEGER, total_ms INTEGER, files TEXT NOT NULL DEFAULT '[]', created_at TEXT NOT NULL);
CREATE INDEX msg_conv ON messages(conversation_id, created_at);
CREATE INDEX msg_parent ON messages(parent_id);
CREATE VIRTUAL TABLE messages_fts USING fts5(content, content='messages', content_rowid='rowid', tokenize='unicode61 remove_diacritics 2');
CREATE TRIGGER msg_ai AFTER INSERT ON messages BEGIN INSERT INTO messages_fts(rowid, content) VALUES (new.rowid, new.content); END;
CREATE TRIGGER msg_ad AFTER DELETE ON messages BEGIN INSERT INTO messages_fts(messages_fts, rowid, content) VALUES ('delete', old.rowid, old.content); END;
CREATE TRIGGER msg_au AFTER UPDATE OF content ON messages BEGIN INSERT INTO messages_fts(messages_fts, rowid, content) VALUES ('delete', old.rowid, old.content); INSERT INTO messages_fts(rowid, content) VALUES (new.rowid, new.content); END;
CREATE TABLE idempotency(user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, key TEXT NOT NULL, body_hash TEXT NOT NULL, reply TEXT NOT NULL, created_at TEXT NOT NULL, PRIMARY KEY(user_id, key));
CREATE TABLE shares(conversation_id TEXT PRIMARY KEY REFERENCES conversations(id) ON DELETE CASCADE, token_hash TEXT NOT NULL UNIQUE, title TEXT NOT NULL, messages TEXT NOT NULL, created_at TEXT NOT NULL);
CREATE TABLE files(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, project_id TEXT REFERENCES projects(id) ON DELETE SET NULL, name TEXT NOT NULL, kind TEXT NOT NULL, media_type TEXT NOT NULL, bytes INTEGER NOT NULL, text TEXT NOT NULL DEFAULT '', data BLOB, created_at TEXT NOT NULL);
CREATE INDEX files_user ON files(user_id, created_at DESC);
CREATE TABLE uploads(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, media_type TEXT NOT NULL, bytes INTEGER NOT NULL, data BLOB NOT NULL, created_at TEXT NOT NULL);
CREATE TABLE notifications(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, title TEXT NOT NULL, body TEXT NOT NULL, kind TEXT NOT NULL, resource_type TEXT, resource_id TEXT, read_at TEXT, created_at TEXT NOT NULL);
CREATE TABLE plugins(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, name TEXT NOT NULL COLLATE NOCASE, transport TEXT NOT NULL, config TEXT NOT NULL DEFAULT '{}', secret_box TEXT, enabled INTEGER NOT NULL DEFAULT 0, policy_profile TEXT NOT NULL DEFAULT 'ask', created_at TEXT NOT NULL, UNIQUE(user_id, name));
CREATE TABLE folders(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, path TEXT NOT NULL, name TEXT NOT NULL, access TEXT NOT NULL, cloud_allowed INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL, UNIQUE(user_id, path));
CREATE TABLE runs(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, agent TEXT NOT NULL, model TEXT NOT NULL, folder TEXT NOT NULL DEFAULT '', goal TEXT NOT NULL, state TEXT NOT NULL, tainted INTEGER NOT NULL DEFAULT 0, final_answer TEXT, halt_reason TEXT, pending TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE TABLE run_steps(id TEXT PRIMARY KEY, run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE, seq INTEGER NOT NULL, tool TEXT NOT NULL, args TEXT NOT NULL, action_digest TEXT NOT NULL, decision TEXT NOT NULL, result TEXT, created_at TEXT NOT NULL);
CREATE INDEX steps_run ON run_steps(run_id, seq);
CREATE TABLE checkpoints(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, run_id TEXT, folder_id TEXT NOT NULL REFERENCES folders(id) ON DELETE CASCADE, path TEXT NOT NULL, before BLOB, after_hash TEXT NOT NULL, note TEXT NOT NULL, undone_at TEXT, created_at TEXT NOT NULL);
CREATE TABLE reviews(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, folder_id TEXT NOT NULL REFERENCES folders(id) ON DELETE CASCADE, mode TEXT NOT NULL, base TEXT NOT NULL DEFAULT '', model TEXT NOT NULL, status TEXT NOT NULL, summary TEXT NOT NULL DEFAULT '', files INTEGER NOT NULL DEFAULT 0, dropped INTEGER NOT NULL DEFAULT 0, error TEXT, created_at TEXT NOT NULL, finished_at TEXT);
CREATE TABLE findings(id TEXT PRIMARY KEY, review_id TEXT NOT NULL REFERENCES reviews(id) ON DELETE CASCADE, path TEXT NOT NULL, line INTEGER NOT NULL, end_line INTEGER NOT NULL, severity TEXT NOT NULL, category TEXT NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL, original TEXT, replacement TEXT, state TEXT NOT NULL DEFAULT 'open');
CREATE TABLE audit(id INTEGER PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, time TEXT NOT NULL, action TEXT NOT NULL, agent TEXT, decision TEXT, detail TEXT);
CREATE TABLE job_state(user_id TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE, search TEXT NOT NULL, schedule TEXT NOT NULL, cv_file TEXT, key_box TEXT, last_day TEXT);
CREATE TABLE job_listings(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, source TEXT NOT NULL, external_id TEXT NOT NULL, posting TEXT NOT NULL, state TEXT NOT NULL DEFAULT 'new', seen INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL, UNIQUE(user_id, source, external_id));
CREATE TABLE job_runs(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, day TEXT, status TEXT NOT NULL, data TEXT NOT NULL, results TEXT NOT NULL DEFAULT '[]', started_at TEXT NOT NULL, finished_at TEXT);
