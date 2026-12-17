# Database

One SQLite file, `velora.sqlite3`, in WAL mode with foreign keys on and one writer
([decision 1](../adr/0001-sqlite-single-writer.md)). Deleted rows are overwritten (`secure_delete`).

The columns are documented where they are defined, in [migrations](../../migrations).

| Tables                                                    | Hold                                                      |
| --------------------------------------------------------- | --------------------------------------------------------- |
| `app_preferences`                                         | One row per changed setting                               |
| `accounts`, `account_endpoints`, `identities`             | Accounts and servers. **Never passwords or tokens**       |
| `mailboxes`                                               | Folders, with the adapter's opaque synchronisation state  |
| `messages`, `message_bodies`, `attachments`               | Envelopes, sanitised bodies, and where attachments are in the stored file |
| `locations`                                               | Which mailboxes hold a message, and its server UID there  |
| `message_references`                                      | Headers that join conversations                           |
| `message_fts`                                             | Full-text index of subject, people and body               |
| `labels`, `message_labels`                                | Labels                                                    |
| `pending_operations`                                      | Changes that the server has not confirmed                 |
| `pop3_seen`                                               | Downloaded POP3 messages, so deleted ones stay deleted    |
| `drafts`, `draft_attachments`                             | Drafts and the outbox                                     |
| `contacts`, `contact_emails`, `correspondents`            | Contacts and address suggestions                          |
| `rules`, `trusted_senders`                                | Rules; senders whose images are shown                     |
| `sender_preferences`                                      | Category and priority the person chose for a sender, and whether it is not spam |
| `follow_ups`                                              | Reminders to answer or to expect an answer                |
| `activity`, `rule_runs`                                   | What happened to accounts, and what rules did. No message text |
| `announced`                                               | What was announced already, so nothing is announced twice |
| `crypto_keys`                                             | Public keys. Private keys are in the credential store     |

Decrypted text is written to none of them.

## Migrations

Embedded in the application and run at startup, each in its own transaction. A failed one leaves the
database as it was. A database from a newer version is refused.

| Version | Adds                                                                           |
| ------- | ------------------------------------------------------------------------------ |
| 1       | Settings                                                                       |
| 2       | Accounts, mail, search, drafts, contacts, rules, keys, the operation journal   |
| 3       | Unencrypted servers, and a separate sign-in for outgoing mail                  |
| 4       | Categories and priorities, sender preferences, follow-ups, activity, rule history |
| 5       | Senders that are not spam; has all mail sorted again, with headers that were never read |
| 6       | Which version read the text and HTML of a message, so that older ones are read again when opened |

To add one, create the next numbered file, raise the version in the tests of
`crates/storage/src/database.rs`, and test the upgrade with data from the version before, like
`upgrading_keeps_accounts_and_their_servers`.
