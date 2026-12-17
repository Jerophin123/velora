# Architecture overview

VELORA is one process: a Rust core that owns all data, connections and logic, and a webview that only
displays it.

```text
React interface        apps/desktop
      │  typed commands and events
Tauri shell            apps/desktop-shell      window, tray, dialogs, notifications, updates
      │
Composition root       crates/app-core         starts and stops everything
      │
Use cases              crates/application-services
      │
Sync engine            crates/sync-engine      one task per account: read, replay, send
      │
      ├── storage                               SQLite and message files
      ├── protocol-imap, -pop3, -jmap, -smtp    over protocol-core (TLS, errors, the session trait)
      ├── auth, provider-integrations           credentials, OAuth, server settings
      ├── assistant                             questions to a model service, if turned on
      └── message-parser, mime-engine, security reading, writing and OpenPGP
```

| Crate                   | Responsibility                                                        |
| ----------------------- | --------------------------------------------------------------------- |
| `domain`                | Accounts, messages, drafts, rules, search syntax, validation          |
| `settings`              | Preferences                                                           |
| `storage`               | SQLite, migrations, full-text search, files, the operation journal    |
| `protocol-core`         | TLS, connecting, `MailSession`, typed mail errors                     |
| `protocol-*`            | One adapter each                                                      |
| `message-parser`        | MIME and HTML from outside: parsing and sanitising                    |
| `mime-engine`           | Messages that VELORA writes                                           |
| `security`              | OpenPGP keys, signing and encryption                                  |
| `auth`                  | Credential vault and OAuth                                            |
| `provider-integrations` | Presets and discovery of server settings                              |
| `platform`              | The operating system's credential store, and notifications of Windows that can be answered |
| `assistant`             | Asks a language model service. Knows nothing about mail               |
| `sync-engine`           | Synchronisation, offline changes, sending, rules, snoozing            |
| `application-services`  | What the interface can ask for                                        |
| `observability`         | Logs                                                                  |
| `test-servers`          | IMAP, POP3, JMAP, SMTP and OAuth servers for tests. Never shipped     |

## Further reading

- [Dependency rules](dependency-rules.md), [data flow](data-flow.md), [lifecycle](application-lifecycle.md)
- [Protocols](protocols.md)
- [Decisions](../adr)
