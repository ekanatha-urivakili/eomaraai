-- Track passkeys enrolled via pairing bootstrap and limit each pairing session to one bootstrap passkey.
ALTER TABLE passkeys ADD COLUMN from_pairing INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sessions ADD COLUMN paired_passkey_used INTEGER NOT NULL DEFAULT 0;
