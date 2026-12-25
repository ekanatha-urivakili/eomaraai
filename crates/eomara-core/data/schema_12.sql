-- What of a file is still a picture that no model has read (a list as JSON; NULL when that was never looked at), and how the file looks.
ALTER TABLE files ADD COLUMN unread TEXT;
ALTER TABLE files ADD COLUMN look TEXT;
