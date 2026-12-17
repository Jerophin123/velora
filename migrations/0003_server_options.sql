-- How an account signs in to its outgoing server: like the incoming one, with its own user name and
-- password, or not at all.
ALTER TABLE accounts ADD COLUMN outgoing_sign_in TEXT NOT NULL DEFAULT 'same'
    CHECK (outgoing_sign_in IN ('same', 'own', 'none'));
ALTER TABLE accounts ADD COLUMN outgoing_username TEXT NOT NULL DEFAULT '';

-- Allows servers without encryption. SQLite cannot change a check, so the table is copied.
CREATE TABLE account_endpoints_new (
    account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    direction  TEXT NOT NULL CHECK (direction IN ('incoming', 'outgoing')),
    host       TEXT NOT NULL,
    port       INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
    security   TEXT NOT NULL CHECK (security IN ('tls', 'startTls', 'none')),
    PRIMARY KEY (account_id, direction)
) STRICT, WITHOUT ROWID;
INSERT INTO account_endpoints_new
    SELECT account_id, direction, host, port, security FROM account_endpoints;
DROP TABLE account_endpoints;
ALTER TABLE account_endpoints_new RENAME TO account_endpoints;
