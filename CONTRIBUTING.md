# Contributing

1. Read the [architecture overview](docs/architecture/overview.md).
2. Put code where the [dependency rules](docs/architecture/dependency-rules.md) allow it. A test
   enforces them.
3. Run `scripts/verify.sh` before you open a pull request.

## Conventions

- **Rust:** typed errors with `thiserror`. `unwrap`, `expect` and `panic` are lint errors outside
  tests. Never block inside async code.
- **Migrations:** add a new numbered file. Never edit one that has been released, because existing
  databases check its hash.
- **Interface:** use the tokens in `apps/desktop/src/styles/tokens.css`, never raw colours. Call
  Rust only through `@/lib/tauri/bridge`.
- **Unfinished features:** leave them out. Never fake a result.
- **Logs:** never log message content, subjects, addresses, credentials or tokens. Log account ids.
- **Protocols:** a change to an adapter needs a test against `velora-test-servers`.

## Add a command

1. Write the handler in `apps/desktop-shell/src/commands`.
2. Register it in `src/lib.rs`, add it to `COMMANDS` in `build.rs`, and allow it in
   `capabilities/main.json`. Without all three, the call is denied.
3. Derive `ts_rs::TS` on new types and run `cargo test` to generate their TypeScript.
4. Add the command to `Commands` in `apps/desktop/src/lib/tauri/bridge.ts`.
