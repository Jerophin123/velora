-- "Not spam", said by the person about a sender.
ALTER TABLE sender_preferences ADD COLUMN not_spam INTEGER NOT NULL DEFAULT 0;

-- Older versions sorted messages that had not been downloaded without ever seeing their list headers,
-- and did not look for signs of spam. Read the headers again, from the stored file or the server, and
-- decide again. What a rule or the person decided stays.
UPDATE messages SET list_info = NULL, sorted = 0;
CREATE INDEX messages_unread_headers ON messages (account_id, received_at DESC) WHERE list_info IS NULL;
