-- Only newly redeemed pairing codes can grant a bootstrap enrollment.
UPDATE sessions SET paired_passkey_used=1;
