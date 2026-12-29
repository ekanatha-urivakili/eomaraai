-- Model usage from reviews contributes to the Plan budget, including correction attempts.
ALTER TABLE reviews ADD COLUMN tokens_used INTEGER NOT NULL DEFAULT 0;
