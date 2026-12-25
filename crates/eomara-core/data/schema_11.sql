-- Optional authentication & email-keyed local profiles.
-- Pre-existing accounts keep auth_mode='protected' and email_set=1 for full backward compatibility.
ALTER TABLE users ADD COLUMN auth_mode TEXT NOT NULL DEFAULT 'protected'
  CHECK (auth_mode IN ('local_anon', 'email_local', 'protected'));
ALTER TABLE users ADD COLUMN email_set INTEGER NOT NULL DEFAULT 1;

-- Machine-level metadata such as the active local profile for localhost & CLI.
CREATE TABLE machine_state(
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

-- Short-lived single-use pairing codes for signing in a phone PWA over LAN/Tunnel without requiring a password.
CREATE TABLE pairing_codes(
  code_hash TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at TEXT NOT NULL,
  expires_at TEXT NOT NULL
);
