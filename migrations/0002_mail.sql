-- Sample mail is gone, and with it the setting that controlled it.
DELETE FROM app_preferences WHERE key = 'showDemoData';

-- All times are milliseconds since the Unix epoch, in UTC.

CREATE TABLE accounts (
    id                TEXT PRIMARY KEY NOT NULL,
    position          INTEGER NOT NULL,
    name              TEXT NOT NULL,
    email             TEXT NOT NULL,
    provider          TEXT NOT NULL,
    protocol          TEXT NOT NULL CHECK (protocol IN ('imap', 'pop3', 'jmap')),
    auth              TEXT NOT NULL CHECK (auth IN ('password', 'oauth')),
    username          TEXT NOT NULL,
    sync_days         INTEGER NOT NULL,
    delete_after_days INTEGER,
    last_sync_at      INTEGER
) STRICT;

CREATE TABLE account_endpoints (
    account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    direction  TEXT NOT NULL CHECK (direction IN ('incoming', 'outgoing')),
    host       TEXT NOT NULL,
    port       INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
    security   TEXT NOT NULL CHECK (security IN ('tls', 'startTls')),
    PRIMARY KEY (account_id, direction)
) STRICT, WITHOUT ROWID;

CREATE TABLE identities (
    id         TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    name       TEXT NOT NULL,
    email      TEXT NOT NULL,
    signature  TEXT NOT NULL DEFAULT '',
    is_default INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX identities_account ON identities (account_id);

CREATE TABLE mailboxes (
    id         TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    -- The IMAP name or JMAP id. NULL for mailboxes that exist only on this device (POP3).
    remote_id  TEXT,
    path       TEXT NOT NULL,
    role       TEXT,
    -- Opaque to everything but the protocol adapter.
    sync_state TEXT,
    UNIQUE (account_id, remote_id)
) STRICT;
CREATE INDEX mailboxes_role ON mailboxes (role);

CREATE TABLE messages (
    -- Integer key for the full-text index.
    rid             INTEGER PRIMARY KEY,
    id              TEXT NOT NULL UNIQUE,
    account_id      TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    thread_id       TEXT NOT NULL,
    -- Identifier that the provider keeps stable across mailboxes, where it has one.
    provider_id     TEXT,
    -- From the message itself. Not unique, and may be missing.
    message_id      TEXT,
    subject         TEXT NOT NULL,
    from_name       TEXT NOT NULL,
    from_email      TEXT NOT NULL,
    recipients      TEXT NOT NULL CHECK (json_valid(recipients)),
    preview         TEXT NOT NULL DEFAULT '',
    received_at     INTEGER NOT NULL,
    size            INTEGER NOT NULL,
    read            INTEGER NOT NULL,
    starred         INTEGER NOT NULL,
    answered        INTEGER NOT NULL,
    forwarded       INTEGER NOT NULL,
    has_attachments INTEGER NOT NULL DEFAULT 0,
    body            TEXT NOT NULL DEFAULT 'missing' CHECK (body IN ('missing', 'present')),
    snoozed_until   INTEGER,
    -- Rules have run, or do not apply.
    ruled           INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE UNIQUE INDEX messages_provider ON messages (account_id, provider_id) WHERE provider_id IS NOT NULL;
CREATE INDEX messages_message_id ON messages (account_id, message_id);
CREATE INDEX messages_thread ON messages (thread_id, received_at);
CREATE INDEX messages_received ON messages (received_at DESC, id);
CREATE INDEX messages_unread ON messages (id) WHERE read = 0;
CREATE INDEX messages_starred ON messages (received_at DESC) WHERE starred = 1;
CREATE INDEX messages_snoozed ON messages (snoozed_until) WHERE snoozed_until IS NOT NULL;
CREATE INDEX messages_unruled ON messages (account_id) WHERE ruled = 0;

-- Where a message is. `remote_uid` is NULL until the server confirms a local move or copy.
CREATE TABLE locations (
    id          INTEGER PRIMARY KEY,
    message_id  TEXT NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
    mailbox_id  TEXT NOT NULL REFERENCES mailboxes (id) ON DELETE CASCADE,
    remote_uid  TEXT,
    received_at INTEGER NOT NULL,
    UNIQUE (mailbox_id, remote_uid)
) STRICT;
CREATE INDEX locations_message ON locations (message_id);
CREATE INDEX locations_list ON locations (mailbox_id, received_at DESC, message_id);

-- Message-IDs named in References and In-Reply-To.
CREATE TABLE message_references (
    account_id TEXT NOT NULL,
    reference  TEXT NOT NULL,
    message_id TEXT NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
    PRIMARY KEY (account_id, reference, message_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX message_references_message ON message_references (message_id);

CREATE TABLE message_bodies (
    message_id         TEXT PRIMARY KEY NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
    text               TEXT NOT NULL,
    -- Already sanitised.
    html               TEXT,
    has_remote_content INTEGER NOT NULL,
    crypto             TEXT CHECK (crypto IS NULL OR json_valid(crypto))
) STRICT;

-- Attachment content stays in the stored message file; `part` says where.
CREATE TABLE attachments (
    id         TEXT PRIMARY KEY NOT NULL,
    message_id TEXT NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
    part       INTEGER NOT NULL,
    name       TEXT NOT NULL,
    mime       TEXT NOT NULL,
    size       INTEGER NOT NULL,
    content_id TEXT,
    inline     INTEGER NOT NULL
) STRICT;
CREATE INDEX attachments_message ON attachments (message_id);

CREATE VIRTUAL TABLE message_fts USING fts5 (
    subject, sender, recipients, body,
    content = '', contentless_delete = 1,
    tokenize = 'unicode61 remove_diacritics 2'
);
CREATE TRIGGER messages_fts_delete AFTER DELETE ON messages BEGIN
    DELETE FROM message_fts WHERE rowid = old.rid;
END;

CREATE TABLE labels (
    id      TEXT PRIMARY KEY NOT NULL,
    name    TEXT NOT NULL COLLATE NOCASE UNIQUE,
    keyword TEXT NOT NULL UNIQUE
) STRICT;

CREATE TABLE message_labels (
    message_id TEXT NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
    label_id   TEXT NOT NULL REFERENCES labels (id) ON DELETE CASCADE,
    PRIMARY KEY (message_id, label_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX message_labels_label ON message_labels (label_id);

-- Changes made here that a server has not confirmed yet, replayed in order.
CREATE TABLE pending_operations (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id  TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    message_id  TEXT NOT NULL,
    kind        TEXT NOT NULL CHECK (json_valid(kind)),
    -- Where the server has the message. Set for moves and deletions.
    mailbox_id  TEXT REFERENCES mailboxes (id) ON DELETE CASCADE,
    remote_uid  TEXT,
    target_id   TEXT REFERENCES mailboxes (id) ON DELETE CASCADE,
    running     INTEGER NOT NULL DEFAULT 0,
    attempts    INTEGER NOT NULL DEFAULT 0,
    -- Set when the server refused for good. Kept for the diagnostics page.
    error       TEXT,
    created_at  INTEGER NOT NULL
) STRICT;
CREATE INDEX pending_operations_account ON pending_operations (account_id, id);
CREATE INDEX pending_operations_message ON pending_operations (message_id);

-- POP3 messages already downloaded, so that deleting one here does not bring it back.
CREATE TABLE pop3_seen (
    account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    uidl       TEXT NOT NULL,
    seen_at    INTEGER NOT NULL,
    PRIMARY KEY (account_id, uidl)
) STRICT, WITHOUT ROWID;

CREATE TABLE drafts (
    id         TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    kind       TEXT NOT NULL,
    source_id  TEXT,
    content    TEXT NOT NULL CHECK (json_valid(content)),
    state      TEXT NOT NULL DEFAULT 'editing'
        CHECK (state IN ('editing', 'queued', 'sending', 'failed', 'uncertain')),
    error      TEXT,
    attempts   INTEGER NOT NULL DEFAULT 0,
    send_at    INTEGER,
    updated_at INTEGER NOT NULL
) STRICT;
CREATE INDEX drafts_state ON drafts (state, send_at);

CREATE TABLE draft_attachments (
    id       TEXT PRIMARY KEY NOT NULL,
    draft_id TEXT NOT NULL REFERENCES drafts (id) ON DELETE CASCADE,
    name     TEXT NOT NULL,
    mime     TEXT NOT NULL,
    size     INTEGER NOT NULL
) STRICT;
CREATE INDEX draft_attachments_draft ON draft_attachments (draft_id);

CREATE TABLE contacts (
    id    TEXT PRIMARY KEY NOT NULL,
    name  TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE TABLE contact_emails (
    contact_id TEXT NOT NULL REFERENCES contacts (id) ON DELETE CASCADE,
    position   INTEGER NOT NULL,
    email      TEXT NOT NULL COLLATE NOCASE,
    PRIMARY KEY (contact_id, position)
) STRICT, WITHOUT ROWID;
CREATE INDEX contact_emails_email ON contact_emails (email);

-- Everyone written to, for address suggestions.
CREATE TABLE correspondents (
    email     TEXT PRIMARY KEY NOT NULL COLLATE NOCASE,
    name      TEXT NOT NULL,
    uses      INTEGER NOT NULL,
    last_used INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE rules (
    id         TEXT PRIMARY KEY NOT NULL,
    position   INTEGER NOT NULL,
    account_id TEXT REFERENCES accounts (id) ON DELETE CASCADE,
    definition TEXT NOT NULL CHECK (json_valid(definition))
) STRICT;

-- Senders whose remote images load without asking.
CREATE TABLE trusted_senders (
    email TEXT PRIMARY KEY NOT NULL COLLATE NOCASE
) STRICT, WITHOUT ROWID;

-- Public keys and certificates. Private keys live in the system credential store.
CREATE TABLE crypto_keys (
    fingerprint TEXT NOT NULL,
    kind        TEXT NOT NULL CHECK (kind IN ('openPgp', 'smime')),
    email       TEXT NOT NULL COLLATE NOCASE,
    name        TEXT NOT NULL,
    public_key  BLOB NOT NULL,
    has_private INTEGER NOT NULL,
    expires_at  INTEGER,
    PRIMARY KEY (kind, fingerprint)
) STRICT, WITHOUT ROWID;
CREATE INDEX crypto_keys_email ON crypto_keys (email);
