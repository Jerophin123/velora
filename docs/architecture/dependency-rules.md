# Dependency rules

`tests/architecture/dependency_rules.rs` checks these against the real crate graph:

1. Only `desktop-shell` depends on Tauri.
2. `domain` and `settings` depend on no other VELORA crate.
3. `application-services` knows no protocol adapter and no SQL. It uses `storage` and `sync-engine`
   directly; see [decision 5](../adr/0005-services-use-storage-directly.md).
4. Protocol adapters do not depend on each other. They share code through `protocol-core`.
5. `test-servers` and the `test-support` feature are never part of the application.

Cargo itself rejects circular dependencies.

ESLint checks that only `src/lib/tauri` imports `@tauri-apps/*`.
