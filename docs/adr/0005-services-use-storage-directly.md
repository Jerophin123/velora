# 5. Use cases call the storage crate directly

**Status:** accepted, replaces the repository ports of M0

M0 put a trait between use cases and storage. With mail, that would have meant a trait of about a
hundred methods with one implementation, and fakes that behave differently from SQLite exactly where it
matters: transactions, constraints and full-text search.

`application-services` and `sync-engine` therefore use `velora-storage` directly. Tests run against real
SQLite files, which open in milliseconds. SQL stays inside `storage`, and protocols stay behind the
`MailSession` trait, because there are four of them.

The cost is that storage cannot be replaced without touching its callers. We do not plan to.
