CREATE TABLE passkeys(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, credential TEXT NOT NULL UNIQUE, public_key TEXT NOT NULL,
  counter INTEGER NOT NULL DEFAULT 0, host TEXT NOT NULL, name TEXT NOT NULL, created_at TEXT NOT NULL, last_used_at TEXT);
CREATE INDEX passkeys_user ON passkeys(user_id);
CREATE TABLE mails(id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, sender TEXT NOT NULL, subject TEXT NOT NULL, text TEXT NOT NULL, created_at TEXT NOT NULL);
CREATE INDEX mails_user ON mails(user_id, created_at DESC);
ALTER TABLE job_state ADD COLUMN mail_digest INTEGER NOT NULL DEFAULT 0;
CREATE TABLE vectors(user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, model TEXT NOT NULL, hash TEXT NOT NULL, vector BLOB NOT NULL, PRIMARY KEY(user_id, model, hash));
