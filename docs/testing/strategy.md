# Testing

| Level               | Where                                  | Covers                                                          |
| ------------------- | -------------------------------------- | --------------------------------------------------------------- |
| Rust unit tests     | Beside the code                        | Validation, parsing, sanitising, search syntax, files           |
| Protocol and engine tests | `crates/*/tests`                 | Adapters, sync engine and use cases against real servers on this computer |
| Architecture tests  | `tests/architecture`                   | Crate dependency rules                                          |
| Interface tests     | `apps/desktop/src/tests`               | The whole interface against a fake core                         |
| Desktop test        | `tests/desktop/smoke.mjs`              | The real application, from setup to a damaged database          |
| Notification test   | `tests/desktop/notifications.mjs`      | Presses the buttons of real Windows notifications. Needs VELORA to be installed |
| Performance         | `tests/desktop/performance.mjs`, `crates/storage/tests/performance.rs` | Targets below                  |

`velora-test-servers` speaks IMAP, POP3, JMAP, SMTP and OAuth over real sockets and TLS with its own
certificate authority. Tests can make it refuse, disconnect at a chosen moment, renumber a mailbox or
lose capabilities. It has no knowledge of VELORA's code, but the same people wrote both, so it cannot
show how other servers behave. That is what the live test is for.

```sh
scripts/test.sh                     # Rust and interface
pnpm e2e:build && pnpm e2e          # the desktop test, Windows only
pnpm e2e:notifications              # real notifications, with VELORA installed
pnpm e2e:performance                # 20,000 messages in the application
cargo test --release -p velora-storage --test performance -- --ignored --nocapture   # 100,000 in the database
cargo test -p velora-provider-integrations -- --ignored                              # real providers, without signing in
```

The desktop tests attach to WebView2 and therefore run only on Windows. The CI workflows for Linux and
macOS check that the packaged application starts and creates its database.

## Real accounts

No automated test may depend on a mail provider. Before a release, run the live test by hand with an
account made for testing. It connects, downloads, sends one message to itself, waits for it, stars and
deletes it:

```sh
VELORA_LIVE_EMAIL=… VELORA_LIVE_PASSWORD=… VELORA_LIVE_PROTOCOL=imap \
  cargo test -p velora-application-services --test live -- --ignored
```

## Targets

| Measure                           | Target  |
| --------------------------------- | ------- |
| Start until the inbox is on screen | 2 s    |
| Show a list                       | 300 ms  |
| Search                            | 500 ms  |
| Answer to a key or click          | 100 ms  |
| Scrolling                         | 60 fps  |

The latest measurements are in the [readiness report](../release/readiness.md).
