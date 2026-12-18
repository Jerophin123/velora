# VELORA

Email, Reimagined. A private, local-first desktop email client for Windows, macOS and Linux, built
with Rust, Tauri 2 and React.

It connects straight to your mail server over IMAP, POP3, JMAP and SMTP. There is no VELORA server
and no telemetry. Mail, drafts, contacts and rules are stored on your computer and work offline.

VELORA is licensed under the [Apache License, Version 2.0](LICENSE).
Desktop tests use test mail servers. Real account verification is still pending.
Read the [readiness report](docs/release/readiness.md) before you rely on it, and the
[known limitations](docs/known-limitations.md).

## Install it

Download [VELORA 1.0.0](https://github.com/Jerophin123/velora/releases/tag/v1.0.0) or follow the
[WinGet, Chocolatey, Homebrew and Arch instructions](packaging/README.md). The Windows installers
are unsigned. The Mac app is ad hoc signed and has no Apple notarisation.

On Ubuntu 22.04, Debian 12 or later, use the signed apt repository.

```sh
sudo apt install -y wget
sudo mkdir -p /etc/apt/keyrings
sudo wget -O /etc/apt/keyrings/velora.asc https://jerophin123.github.io/velora/velora.asc
sudo wget -O /etc/apt/sources.list.d/velora.sources https://jerophin123.github.io/velora/velora.sources
sudo apt update
sudo apt install velora
```

## Run it from source

Install the [prerequisites](docs/development/building.md), then:

```sh
pnpm install
pnpm dev
```

| Command                             | Does                                                    |
| ----------------------------------- | ------------------------------------------------------- |
| `pnpm dev`                          | Runs the application with hot reload                    |
| `scripts/lint.sh`                   | Checks formatting, lints and types                      |
| `scripts/test.sh`                   | Runs the Rust and interface tests                       |
| `pnpm e2e:build && pnpm e2e`        | Drives the real application against test servers (Windows) |
| `pnpm e2e:performance`              | Measures it with a large mailbox (Windows)              |
| `pnpm e2e:notifications`            | Presses the buttons of real notifications (Windows, with VELORA installed) |
| `scripts/package.sh`                | Builds unsigned installers for this platform            |
| `node scripts/licences.mjs`         | Updates the list of licences after a library changed    |
| `scripts/verify.sh`                 | Runs all checks                                         |

## Documentation

**Using it**

- [Connect an account](docs/guide/accounts.md): providers, incoming and outgoing servers, old servers
- [Work with your mail](docs/guide/workspace.md): Command Centre, follow-ups, notifications, assistant
- [Backup and recovery](docs/guide/backup.md)
- [Troubleshooting](docs/guide/troubleshooting.md)
- [Known limitations](docs/known-limitations.md)
- Drafts of the [privacy notice](docs/legal/privacy.md), [terms](docs/legal/terms.md) and
  [notice about the assistant](docs/legal/ai.md)

**Working on it**

- [Building](docs/development/building.md) and [OAuth registration](docs/development/oauth.md)
- [Architecture](docs/architecture/overview.md), [data flow](docs/architecture/data-flow.md) and
  [lifecycle](docs/architecture/application-lifecycle.md)
- [Protocols](docs/architecture/protocols.md)
- [Database and migrations](docs/database/schema.md)
- [Security architecture and threat model](docs/security/threat-model.md)
- [Testing](docs/testing/strategy.md), [platforms](docs/platform/compatibility.md) and
  [releasing](docs/release/releasing.md)

The code is in [apps/desktop](apps/desktop) (interface), [apps/desktop-shell](apps/desktop-shell)
(Tauri layer) and [crates](crates) (Rust core).
