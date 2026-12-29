-- Record whether a review finding cites a line on the old (deleted) or new side of the diff.
ALTER TABLE review_findings ADD COLUMN side TEXT NOT NULL DEFAULT 'new' CHECK(side IN ('old','new'));
