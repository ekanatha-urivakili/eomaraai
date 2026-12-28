-- The folders and collections that a task got text from, beside its own: from a result that was handed to it, and from its searches.
ALTER TABLE runs ADD COLUMN origin TEXT;
