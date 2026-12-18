<div align="center">

<img src="apps/desktop-shell/icons/128x128@2x.png" width="112" height="112" alt="VELORA icon">

# VELORA

**Email, reimagined.** A private, local-first desktop mail client for Windows, macOS and Linux.

[![Release](https://img.shields.io/github/v/release/Jerophin123/velora?label=release)](https://github.com/Jerophin123/velora/releases/latest)
[![Licence](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)
[![Checks](https://github.com/Jerophin123/velora/actions/workflows/ci.yml/badge.svg)](https://github.com/Jerophin123/velora/actions/workflows/ci.yml)
[![Windows](https://github.com/Jerophin123/velora/actions/workflows/windows.yml/badge.svg)](https://github.com/Jerophin123/velora/actions/workflows/windows.yml)
[![macOS](https://github.com/Jerophin123/velora/actions/workflows/macos.yml/badge.svg)](https://github.com/Jerophin123/velora/actions/workflows/macos.yml)
[![Linux](https://github.com/Jerophin123/velora/actions/workflows/linux.yml/badge.svg)](https://github.com/Jerophin123/velora/actions/workflows/linux.yml)
[![Dependency audit](https://github.com/Jerophin123/velora/actions/workflows/security.yml/badge.svg)](https://github.com/Jerophin123/velora/actions/workflows/security.yml)

[Download](#install) · [Features](#features) · [Status](#status-of-100) · [Security](#privacy-and-security) ·
[Build from source](#build-from-source) · [Documentation](#documentation)

<img src="apps/desktop/src/features/whatsNew/shots/home.webp" width="820" alt="The Command Centre: unread, waiting and scheduled mail at a glance, with recent messages and who writes most">

</div>

VELORA connects your computer directly to your mail server over IMAP, POP3, JMAP and SMTP. It has no
VELORA server, no account with us and no telemetry. Mail, drafts, contacts, rules and settings are
stored on your computer and work offline. Passwords and tokens go to the system's credential store,
never to a file.

The core is Rust. A Tauri 2 shell hosts a React interface that can display data but cannot reach the
network or see a credential.

---

## Contents

- [Features](#features)
- [Status of 1.0.0](#status-of-100)
- [Install](#install)
- [Privacy and security](#privacy-and-security)
- [Architecture](#architecture)
- [Build from source](#build-from-source)
- [Testing](#testing)
- [Performance](#performance)
- [Releasing](#releasing)
- [Documentation](#documentation)
- [Contributing](#contributing)
- [Reporting a vulnerability](#reporting-a-vulnerability)
- [Licence](#licence)

## Features

**Mail**

- Several accounts and one combined inbox, with folders, conversations, labels and starring.
- Search over a local full-text index, with filters such as `from:`, `to:`, `subject:`,
  `has:attachment`, `before:`, `after:` and `larger:`.
- Rules that run on this computer. Each rule has a dry run that shows what it would match before you
  save it.
- Snoozing, scheduled sending, undo send, and follow-ups that find questions still waiting for an
  answer.
- Offline work. Changes are journalled and replayed when the server is reachable again.

**Reading and writing**

- HTML mail in a sandboxed frame without scripts. Remote images load only when you ask.
- Light or dark per message: one button switches a single message without changing the app.
- A formatting editor with attachments, several identities and drafts saved as you type.
- OpenPGP signing and encryption, with keys kept on this computer.

**Overview**

- **Command Centre**: unread, important and waiting mail, activity over time, and who writes most.
- **Smart inbox**: People, Work, Notifications, Newsletters and Transactions, sorted by fixed rules
  on this computer. Messages stay where they are on the server.
- Attachment finder, people pages, newsletter management with one-click unsubscribe, and a timeline.
- Focus mode, a command palette, and keyboard shortcuts for moving through mail.

**Desktop**

- Native notifications with the mail sound and buttons you choose: Star, Delete, Archive, Mark as
  read. On Windows you can also reply from the notification.
- Keep running in the tray, start at sign-in, a single instance, and the window's place remembered.
- Windows 11 Mica material, live system theme, and capsule-shaped controls.
- Signed automatic updates on Windows, macOS and the AppImage. DEB and RPM packages update through
  the system's package manager.

**Assistant (optional, off by default)**

- Summaries, rewrites, replies and *Ask VELORA*, through a local model (Ollama, LM Studio) or a
  service you choose (OpenRouter, Hugging Face).
- Anything that would change your mail is only proposed, as a card that lists every effect. It
  happens only after you click. Encrypted mail is never sent. See
  [the assistant's safeguards](docs/security/threat-model.md#the-assistant-that-acts).

<p align="center">
  <img src="apps/desktop/src/features/whatsNew/shots/look.webp" width="49%" alt="A newsletter shown dark, with the button that shows it light">
  <img src="apps/desktop/src/features/whatsNew/shots/settings.webp" width="49%" alt="Settings, grouped into Mail, App, Data and VELORA">
</p>

## Status of 1.0.0

1.0.0 is the first public release. The owner approved publishing it with known limitations, and the
[readiness report](docs/release/readiness.md) still says **Not Production Ready**. Before you depend
on VELORA, read these points:

| Area | State |
| --- | --- |
| Accounts | IMAP, POP3, JMAP and SMTP are tested against our own test servers over real TLS. **Sign-in with real accounts has not yet been tested.** |
| Google | Works with an app password. Browser sign-in needs an OAuth registration that has not been made yet. |
| Microsoft | **Cannot be connected yet.** It needs an OAuth registration. |
| Windows installers | Not signed by a publisher. SmartScreen warns. Choose *More info → Run anyway*. |
| macOS app | Signed ad hoc and not notarised by Apple. Gatekeeper may block the first launch. |
| Notifications | Tested with real Windows toasts. On macOS and Linux they are built but not yet checked on a real desktop. |
| S/MIME | Recognised but cannot be opened, verified or sent. Use OpenPGP. |
| Local data | The database and message files are not encrypted at rest. Use full-disk encryption ([why](docs/adr/0006-no-database-encryption.md)). |

The full list is in [known limitations](docs/known-limitations.md). Keep another way to reach your
mail, and make a backup in *Settings → Storage and backup*.

## Install

Download from the [1.0.0 release](https://github.com/Jerophin123/velora/releases/tag/v1.0.0):

| System | Minimum | Package |
| --- | --- | --- |
| Windows x64 | Windows 10 with WebView2 | `VELORA_1.0.0_x64_en-US.msi` or `VELORA_1.0.0_x64-setup.exe` |
| Windows ARM64 | Windows 11 | `VELORA_1.0.0_arm64_en-US.msi` or `VELORA_1.0.0_arm64-setup.exe` |
| macOS, Apple silicon | macOS 14 | `VELORA_1.0.0_aarch64.dmg` |
| macOS, Intel | macOS 14 | `VELORA_1.0.0_x64.dmg` |
| Linux x64 | glibc 2.35, WebKitGTK 4.1 | `VELORA_1.0.0_amd64.deb`, `VELORA-1.0.0-1.x86_64.rpm` or `VELORA_1.0.0_amd64.AppImage` |
| Linux ARM64 | glibc 2.35, WebKitGTK 4.1 | `VELORA_1.0.0_arm64.deb`, `VELORA-1.0.0-1.aarch64.rpm` or `VELORA_1.0.0_aarch64.AppImage` |

The installers add WebView2 on Windows if it is missing. macOS 14 is the minimum because menus use the
popover API, which needs Safari 17.

**Check the download** against `SHA256SUMS.txt` from the same release:

```sh
sha256sum --check --ignore-missing SHA256SUMS.txt          # Linux
shasum -a 256 --check --ignore-missing SHA256SUMS.txt      # macOS
```

```powershell
(Get-FileHash .\VELORA_1.0.0_x64_en-US.msi -Algorithm SHA256).Hash   # Windows: compare with the file
```

### Package managers

| Manager | Command | Notes |
| --- | --- | --- |
| apt (Ubuntu 22.04+, Debian 12+) | see below | Signed repository with updates |
| Homebrew (macOS) | `brew tap jerophin123/velora https://github.com/Jerophin123/velora.git`<br>`brew install --cask jerophin123/velora/velora` | Picks the right DMG |
| WinGet | local manifest from the release | [Community listing pending](https://github.com/microsoft/winget-pkgs/pull/510880) |
| Chocolatey | local package from the release | Not on the community repository yet |
| Arch Linux | `velora-bin` PKGBUILD from the release | Not on the AUR yet |

Step-by-step commands for each are in [packaging/README.md](packaging/README.md).

```sh
sudo apt install -y wget
sudo mkdir -p /etc/apt/keyrings
sudo wget -O /etc/apt/keyrings/velora.asc https://jerophin123.github.io/velora/velora.asc
sudo wget -O /etc/apt/sources.list.d/velora.sources https://jerophin123.github.io/velora/velora.sources
sudo apt update
sudo apt install velora
```

### First run

The setup finds the server settings for most providers from your address. Choose **Other** for
anything else. Advanced fields cover ports, TLS or STARTTLS, and a separate sign-in for outgoing
mail. A short tour then points out the main controls. [Connecting an account](docs/guide/accounts.md)
lists the providers and their quirks.

### Uninstall and your data

VELORA keeps mail in its data folder and passwords in the system's credential store. Both are
described under [files](docs/architecture/application-lifecycle.md#files). What an uninstall leaves
behind is not yet documented for each package, so make a [backup](docs/guide/backup.md) before you
remove VELORA. Use backup and restore to move to another computer.

## Privacy and security

- **No middleman.** Connections go from your computer to your mail server. Nothing passes through a
  VELORA service, because there is none.
- **No telemetry.** VELORA sends no usage data, crash reports or analytics. Logs never contain
  message content, subjects, addresses or secrets. A desktop test searches the log for them.
- **Credentials** live in Windows Credential Manager, the macOS Keychain or the Secret Service, with
  no fallback to a file. The interface never receives a password, token or private key after you
  enter it.
- **TLS 1.2 or 1.3** with certificate checks that cannot be turned off. STARTTLS never falls back to
  plain text. Unencrypted servers are possible only when you choose them by hand, with a warning.
- **OAuth** uses PKCE and `state` through the system browser, with a random port on `127.0.0.1`.
- **Hostile mail** is sanitised in Rust, shown in a sandbox with its own origin, scripts and forms
  blocked, and style sheets reduced to known properties. Only `http`, `https` and `mailto` links
  open, and they open in your browser.
- **A locked-down interface.** Commands are denied by default and allowed one by one. A strict content
  policy applies, with no navigation and no new windows.
- **Signed updates.** The updater accepts only a package signed with the release key, for exactly
  the version it was offered.

The [threat model](docs/security/threat-model.md) covers each threat, its protection and what is out
of scope.

## Architecture

One process: a Rust core that owns all data, connections and logic, and a webview that only shows it.

```text
React interface        apps/desktop             typed commands and events only
      │
Tauri shell            apps/desktop-shell       window, tray, dialogs, notifications, updates
      │
Composition root       crates/app-core          starts and stops everything
      │
Use cases              crates/application-services
      │
Sync engine            crates/sync-engine       one task per account: read, replay, send
      ├── storage                                SQLite (single writer), message files, FTS
      ├── protocol-imap · -pop3 · -jmap · -smtp  over protocol-core (TLS, errors, sessions)
      ├── auth · provider-integrations           credential vault, OAuth, server discovery
      ├── message-parser · mime-engine · security  reading, writing, OpenPGP
      └── assistant                              model services, only when turned on
```

The [dependency rules](docs/architecture/dependency-rules.md) say what may depend on what, and a test
enforces them. Types shared with the interface are generated from Rust with `ts-rs`, so the two
sides cannot drift apart. The main decisions are recorded as [ADRs](docs/adr):

| ADR | Decision |
| --- | --- |
| [0001](docs/adr/0001-sqlite-single-writer.md) | One SQLite writer, several readers |
| [0002](docs/adr/0002-generated-bridge-types.md) | Bridge types generated from Rust |
| [0003](docs/adr/0003-deny-by-default-webview.md) | A webview denied everything by default |
| [0005](docs/adr/0005-services-use-storage-directly.md) | Use cases call storage directly |
| [0006](docs/adr/0006-no-database-encryption.md) | No database encryption, rely on the disk's |
| [0007](docs/adr/0007-no-smime.md) | No S/MIME in 1.0 |

### Repository layout

```text
apps/desktop/          React 19, TypeScript, Tailwind v4, TanStack Query, Zustand
apps/desktop-shell/    Tauri 2: commands, capabilities, tray, notifications, updater, installers
crates/                Rust core, one crate per responsibility (see docs/architecture/overview.md)
migrations/            numbered SQLite migrations; released ones are never edited
tests/desktop/         end-to-end, notification and performance tests that drive the built app
packaging/             apt, Homebrew, WinGet, Chocolatey and Arch packaging
scripts/               lint, test, verify, package, licences, installer artwork
docs/                  guides, architecture, security, testing, release
```

## Build from source

**Prerequisites:** Rust stable 1.94 or newer, Node.js 24, and pnpm 12 (or `corepack enable`).
You also need the platform toolchain:

| System | Install |
| --- | --- |
| Windows | Visual Studio Build Tools with the C++ workload. Run the shell scripts in Git Bash. |
| macOS | `xcode-select --install` |
| Debian, Ubuntu | `sudo apt install build-essential curl file libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev` |

```sh
git clone https://github.com/Jerophin123/velora.git
cd velora
pnpm install
pnpm dev                        # the app with hot reload
```

| Command | Does |
| --- | --- |
| `pnpm dev` | Runs the app with hot reload |
| `pnpm tauri build --no-bundle` | Release binary in `target/release` |
| `pnpm tauri build` | Release binary plus installers in `target/release/bundle` |
| `scripts/package.sh` | Unsigned installers for this platform |
| `scripts/lint.sh` | Formatting, lints and types for Rust and TypeScript |
| `scripts/test.sh` | Rust and interface tests |
| `scripts/verify.sh` | Everything CI checks, including a release build and the desktop test |
| `node scripts/licences.mjs` | Regenerates the third-party licence list after a dependency changes |

Browser sign-in for Google and Microsoft needs your own client registrations in
`apps/desktop-shell/oauth-clients.json`. Git ignores that file, so never commit it. See
[OAuth registration](docs/development/oauth.md).

If you call `cargo` directly, first run `pnpm --filter @velora/desktop build` once. The Tauri build
reads `apps/desktop/dist`. More detail is in [Building](docs/development/building.md).

## Testing

| Layer | What | How |
| --- | --- | --- |
| Rust unit and integration | Domain, storage, sync, parsing, security | `cargo test --workspace` |
| Protocols | IMAP, POP3, JMAP, SMTP and OAuth over real sockets and TLS | `crates/test-servers`, in the Rust tests |
| Interface | Components and flows against a fake core | `pnpm --filter @velora/desktop test` (Vitest) |
| End to end | The built app, driven through the DevTools protocol against test servers | `pnpm e2e:build && pnpm e2e` (Windows) |
| Notifications | Presses the buttons of real Windows toasts | `pnpm e2e:notifications` (needs VELORA's notification identity registered) |
| Performance | A large mailbox against the targets below | `pnpm e2e:performance` (Windows) |
| Supply chain | `cargo deny`, `pnpm audit`, licence check | CI, weekly and on every push |

`unwrap`, `expect` and `panic` are lint errors outside tests. Clippy runs with warnings as errors.
How each layer is tested, and what still needs a real account, is in
[the testing strategy](docs/testing/strategy.md).

## Performance

Measured by `tests/desktop/performance.mjs` on Windows x64 with 20,000 messages in the local store:

| Measure | Median | Target |
| --- | --- | --- |
| Start until the inbox is on screen | 792 ms | 2,000 ms |
| Switch to another list | 31 ms | 300 ms |
| Open the next message | 31 ms | 100 ms |
| Search until results are on screen | 61 ms | 500 ms |
| Scrolling | 60 fps | 58 fps |
| Private memory, inbox / minimised | 323 MB / 253 MB | — |

While VELORA is minimised or in the tray, its webview gives memory back. Mail keeps arriving and is
announced, because synchronisation and notifications run in the Rust core.

## Releasing

Versions are set in `apps/desktop/package.json` and the root `Cargo.toml` and must match. A push to
a `release/**` branch builds and tests every package. A `v*` tag also publishes the release, signs
the updater packages and the apt repository, and updates the update list. Tags before 1.0.0 and tags
with a suffix, such as `v1.1.0-beta.1`, are published as pre-releases.
[Releasing](docs/release/releasing.md) has the full checklist, the secrets involved, and how to roll
back.

## Documentation

**Using VELORA**

- [Connect an account](docs/guide/accounts.md)
- [Work with your mail](docs/guide/workspace.md): Command Centre, notifications, rules, the assistant
- [Backup and recovery](docs/guide/backup.md)
- [Troubleshooting](docs/guide/troubleshooting.md)
- [Known limitations](docs/known-limitations.md)
- [Platform support](docs/platform/compatibility.md)
- Drafts of the [privacy notice](docs/legal/privacy.md), [terms](docs/legal/terms.md) and
  [notice about the assistant](docs/legal/ai.md)

**Working on VELORA**

- [Building](docs/development/building.md) and [OAuth registration](docs/development/oauth.md)
- [Architecture](docs/architecture/overview.md), [data flow](docs/architecture/data-flow.md) and
  [application lifecycle](docs/architecture/application-lifecycle.md)
- [Protocols](docs/architecture/protocols.md) and [database and migrations](docs/database/schema.md)
- [Threat model](docs/security/threat-model.md)
- [Testing](docs/testing/strategy.md), [releasing](docs/release/releasing.md) and the
  [readiness report](docs/release/readiness.md)
- [Release notes](docs/release/notes)

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. In short:

- Put code where the [dependency rules](docs/architecture/dependency-rules.md) allow it.
- Run `scripts/verify.sh` before opening a pull request.
- Add a migration as a new numbered file. Never edit one that has been released.
- Use the design tokens in `apps/desktop/src/styles/tokens.css`, never raw colours.
- A change to a protocol adapter needs a test against `velora-test-servers`.
- Never log message content, addresses, credentials or tokens.
- Leave unfinished features out instead of faking them.

## Reporting a vulnerability

Do not open a public issue. Follow [SECURITY.md](SECURITY.md) to report privately.

## Licence

VELORA is licensed under the [Apache License, Version 2.0](LICENSE). Third-party components and their
licences are listed in the app under *Settings → Legal → Licences*, generated by
`scripts/licences.mjs`.
