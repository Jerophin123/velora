-- What the message says about being sent in bulk, as JSON. NULL until its headers have been read for
-- this, which happens later for messages stored by older versions.
ALTER TABLE messages ADD COLUMN list_info TEXT CHECK (list_info IS NULL OR json_valid(list_info));
-- Written by a machine, such as an out-of-office note, so it does not answer anyone.
ALTER TABLE messages ADD COLUMN automatic INTEGER NOT NULL DEFAULT 0;
-- The message names a way to unsubscribe.
ALTER TABLE messages ADD COLUMN unsubscribes INTEGER NOT NULL DEFAULT 0;
-- Decided on this computer. NULL until then, and for messages the person wrote.
ALTER TABLE messages ADD COLUMN category TEXT;
ALTER TABLE messages ADD COLUMN category_reason TEXT NOT NULL DEFAULT '';
ALTER TABLE messages ADD COLUMN priority INTEGER NOT NULL DEFAULT 0;
ALTER TABLE messages ADD COLUMN priority_reason TEXT NOT NULL DEFAULT '';
-- The decision is up to date.
ALTER TABLE messages ADD COLUMN sorted INTEGER NOT NULL DEFAULT 0;
-- What a rule decided, so that signals no longer do: 1 for the category, 2 for the priority.
ALTER TABLE messages ADD COLUMN fixed INTEGER NOT NULL DEFAULT 0;
CREATE INDEX messages_unsorted ON messages (received_at DESC) WHERE sorted = 0;
CREATE INDEX messages_category ON messages (category, received_at DESC);
CREATE INDEX messages_priority ON messages (received_at DESC) WHERE priority = 1;
CREATE INDEX messages_sender ON messages (lower(from_email), received_at DESC);

-- What the person decided about a sender. It wins over every other signal.
CREATE TABLE sender_preferences (
    email    TEXT PRIMARY KEY NOT NULL COLLATE NOCASE,
    category TEXT,
    priority INTEGER,
    set_at   INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE follow_ups (
    id          TEXT PRIMARY KEY NOT NULL,
    account_id  TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    message_id  TEXT NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
    -- Waiting for an answer, or reminding the person to give one.
    kind        TEXT NOT NULL CHECK (kind IN ('reply', 'respond')),
    -- `dismissed` is a suggestion the person did not want, so that it is not made again.
    state       TEXT NOT NULL CHECK (state IN ('open', 'answered', 'done', 'dismissed')),
    due_at      INTEGER NOT NULL,
    note        TEXT NOT NULL DEFAULT '',
    created_at  INTEGER NOT NULL,
    reminded_at INTEGER,
    resolved_at INTEGER
) STRICT;
CREATE INDEX follow_ups_due ON follow_ups (due_at) WHERE state = 'open';
CREATE INDEX follow_ups_message ON follow_ups (message_id);

-- What happened to accounts, for the timeline and the diagnostics page. Never contains message text.
CREATE TABLE activity (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    at         INTEGER NOT NULL,
    kind       TEXT NOT NULL,
    -- Not a reference, because the removal of an account is worth remembering.
    account_id TEXT,
    detail     TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE INDEX activity_at ON activity (at DESC);

CREATE TABLE rule_runs (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    rule_id    TEXT NOT NULL REFERENCES rules (id) ON DELETE CASCADE,
    message_id TEXT REFERENCES messages (id) ON DELETE CASCADE,
    at         INTEGER NOT NULL,
    actions    TEXT NOT NULL,
    error      TEXT
) STRICT;
CREATE INDEX rule_runs_rule ON rule_runs (rule_id, id DESC);
CREATE INDEX rule_runs_message ON rule_runs (message_id);

-- What the person has been told already, so that nothing is announced twice.
CREATE TABLE announced (
    key TEXT PRIMARY KEY NOT NULL,
    at  INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
