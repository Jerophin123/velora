# Final Product Readiness Report

**Version** [1.0.0](https://github.com/Jerophin123/velora/releases/tag/v1.0.0) · **Commit** `2e0afcb` · **Checked** 19 December 2026

## Decision: Not Production Ready

The owner approved publication with the limitations below. GitHub published 1.0.0 as a normal
release. Real account sign-in, notifications on physical desktops, publisher signing, clean-machine
tests and [legal review](#conditions) remain open.

The [publication workflow](https://github.com/Jerophin123/velora/actions/runs/50373891104) built
packages for six targets and passed all six Linux installation and startup jobs. All 15 entries in
the published SHA256SUMS.txt matched the downloaded files. The eight updater signatures, version
claims and download URLs verified against the embedded key and expected release. The
[live update list](https://jerophin123.github.io/velora/updates.json) matched the released
`updates.json` byte for byte and named 1.0.0.

The [apt workflow](https://github.com/Jerophin123/velora/actions/runs/50376410435) installed and
started 1.0.0 on Ubuntu 22.04 and 24.04 and Debian 12 and 13 on x64, plus Ubuntu 24.04 on ARM64.
The live InRelease signature verified against `packaging/apt/velora.asc`. Both package indexes
matched their signed hashes and the DEB hashes matched the GitHub downloads.

The product, protocol, provider and security summaries describe earlier work. See the
[0.1.1 report](https://github.com/Jerophin123/velora/blob/ea4a73e/docs/release/readiness.md)
for earlier test counts and benchmarks. Only checks listed for 1.0.0 count toward this decision.

## Product

A local-first desktop client: guided setup, several accounts, a combined inbox, folders, conversations,
search, labels, rules, snoozing, follow-ups, a smart inbox, an attachment finder, people, newsletters, a
timeline, focus mode, notifications that can be answered, an optional assistant, a dashboard, writing with formatting
and attachments, undo and scheduled sending, OpenPGP, offline work, backup and restore, light and dark themes. Mail goes straight between
this computer and the mail server.

## Protocols and providers

*Tested* means over real sockets and TLS against our own test servers. It does not mean a real account.

| Protocol                         | State                                    |
| -------------------------------- | ---------------------------------------- |
| IMAP                             | Implemented, tested                      |
| POP3                             | Implemented, tested                      |
| JMAP                             | Implemented, tested                      |
| SMTP                             | Implemented, tested                      |
| Unencrypted and no-sign-in servers | Implemented, tested. Only if chosen by hand |
| OAuth with PKCE                  | Implemented, tested against a test server |
| OpenPGP                          | Implemented, tested                      |
| S/MIME                           | Unsupported. Recognised only             |

Details are in [Protocols](../architecture/protocols.md).

| Provider  | State               | Real servers answer over verified TLS | Real sign-in |
| --------- | ------------------- | ------------------------------------- | ------------ |
| Google    | Partially supported: app password. Browser sign-in needs a registration | Yes | Not tested |
| Microsoft | **Cannot be connected** without a registration | Yes          | Not possible |
| Yahoo     | Implemented         | Yes                                   | Not tested   |
| Fastmail  | Implemented         | Yes (IMAP, POP3, SMTP); JMAP not tried | Not tested  |
| Other     | Implemented         | Settings found and servers answered for iCloud, AOL, GMX, WEB.DE, Zoho and Posteo | Not tested |

## Platforms

| Target | Package evidence for 1.0.0 | Still to check |
| --- | --- | --- |
| Windows x64 | MSI and NSIS built. NSIS installed, launched and uninstalled. [Desktop tests](https://github.com/Jerophin123/velora/actions/runs/50370054062) passed. [Chocolatey](https://github.com/Jerophin123/velora/actions/runs/50377809315) installed and removed the MSI. | Publisher signing and desktop checks with real mail |
| Windows ARM64 | MSI and NSIS built. NSIS installed, launched and uninstalled on Windows 11 ARM. | MSI installation and removal, publisher signing and desktop checks with real mail |
| macOS Apple silicon | [CI](https://github.com/Jerophin123/velora/actions/runs/50370054129) built the DMG, passed workspace tests and started the app directly. Homebrew installed and removed the cask. The ad hoc bundle signature passed verification. | Developer ID, notarisation and desktop checks |
| macOS Intel | Cross-built the app and DMG. The ad hoc bundle signature passed verification. | DMG installation, launch on Intel hardware, Developer ID and notarisation |
| Linux x64 | DEB installed and started on Ubuntu 22.04 and 24.04 and Debian 12 and 13. RPM installed and started on Fedora. AppImage started in extraction mode on all five. Arch built, installed and removed velora-bin and found its runtime libraries. | Normal AppImage launch, Arch startup and real desktop checks |
| Linux ARM64 | DEB, RPM and AppImage built. Debian 12 installed and started the DEB and started the AppImage in extraction mode. | RPM installation and launch, normal AppImage launch and real desktop checks |

The [candidate workflow](https://github.com/Jerophin123/velora/actions/runs/50367975953) tested
`2e0afcb`. The eight updater signatures verified against the embedded key. All four Windows
installers reported `NotSigned` for Authenticode. Linux startup checks used virtual displays.

For every package, record the signature result, installation and launch, real sign-in, and a new
message with sound in front, minimised and in the tray. Check the selected buttons and that clicking
opens the right message. Verify an upgrade preserves accounts, mail and drafts. Record what uninstall
leaves in the [data folder](../architecture/application-lifecycle.md#files) and credential store.
The expected handling of local data on uninstall still needs documentation for each package.
These checks remain open unless explicitly recorded above. No install or uninstall ran on the owner's PC
during this review.

The [Update workflow](https://github.com/Jerophin123/velora/actions/runs/50376629383) passed.
A test build numbered 0.0.1 installed the live 1.0.0 update and restarted on Windows x64
(MSI and NSIS) and Apple silicon. An upgrade from a populated 0.1.1 profile, Windows ARM64,
Intel Macs and AppImage need separate tests. DEB and RPM use the system package manager.

The [package manager checks](https://github.com/Jerophin123/velora/actions/runs/50378607402)
passed on hosted runners. WinGet 1.30 validated the manifest and installed the x64 MSI.
Chocolatey installed and removed it. Homebrew installed the cask and verified the app signature
before removal. Arch built the package from the DEB, checked its linked libraries and removed it.
See the [installation instructions](../../packaging/README.md) for distribution channels.

## Tests

GitHub [Checks](https://github.com/Jerophin123/velora/actions/runs/50370054054) and the
[dependency audit](https://github.com/Jerophin123/velora/actions/runs/50370054114) passed.

[Windows CI](https://github.com/Jerophin123/velora/actions/runs/50347789009) passed the build and
Rust tests, then stopped at the first launch in `tests/desktop/app.mjs:138` after 60 seconds.

> AssertionError [ERR_ASSERTION]: the webview did not open its debugging port

The [diagnostic run](https://github.com/Jerophin123/velora/actions/runs/50354657548) found the WebView2
profile but no debugging endpoint. Elevated hosts can ignore browser arguments from the environment.
At `a026338` the isolated test build requests the port directly through WebView2. All 39 steps passed
locally and on the Windows runner. The runner also passed Rust tests and the NSIS installation and
removal check. The desktop test uses a separate test executable. Other platforms were not rerun.

Windows x64 passed formatting, lint, type checking, workspace Clippy, the third-party licence check
and 94 frontend tests. The first sandbox run stopped at `Windows ERROR_NO_SUCH_LOGON_SESSION`.
In a Windows login session the credential-store test passed. The workspace had 293 Rust tests pass
and four ignored (real account, two provider checks and the large mailbox benchmark).

The full `scripts/verify.sh` rerun passed, including a release build and all 39 desktop steps
against isolated test servers. The app rejected a modified update package.

The earlier Windows toast runs covered each step across attempts. Closely
spaced notifications were intermittent. A repeatable full run remains open.

The locked macOS dependency tree uses notify-rust 4.19.0 without `preview-macos-un`. Its backend uses
`NSUserNotificationDefaultSoundName` for the default sound. Listening for it on a Mac and checking
`message-new-email` on Linux are still necessary.

## Performance

Windows x64 passed `pnpm e2e:performance` with 20,000 messages. The first download from the local
test server took 21 seconds. Private memory was 323 MB in the inbox and 253 MB minimised.

| Measure | Median | Worst |
| --- | --- | --- |
| Start until the inbox appears | 792 ms | 872 ms |
| Switch lists | 31 ms | 33 ms |
| Open the next message | 31 ms | 64 ms |
| Search | 61 ms | 82 ms |
| Scroll | 60 fps | 58 fps |

The earlier Windows x64 run with 5,000 messages measured about 0.7 seconds to start, 30–50 ms for
interactions and 60 fps scrolling. Memory was about 311 MB in the inbox and 248 MB minimised.

## Security

The design is in the [threat model](../security/threat-model.md). The tests check that:

- passwords are only in Windows Credential Manager, and removed with the account
- scripts, forms, redirects and remote images in hostile mail do nothing; a counting server saw no
  connection until *Show images* was pressed
- the interface cannot call anything outside the allowed list, reach the network or navigate away
- a wrong certificate is refused and STARTTLS never falls back to an unencrypted connection
- the log holds no password, address, subject or text from the test run
- decrypted text is written neither to the database nor to any file
- a message whose delivery is unclear is never sent again by itself
- mail that fools the assistant still cannot make it send anything without a click

Accepted risks: local mail is not encrypted, unencrypted servers can be chosen, sender addresses are not
authenticated, and three advisories in the OpenPGP library have no fix yet.

The assistant was tested against test servers with prepared answers only. No real service, OpenRouter and
Hugging Face included, has been tried with a key.

There has been no outside review.

## Conditions

| Item | Evidence and next action |
| --- | --- |
| Licence and legal review | Owner selected [Apache License, Version 2.0](../../LICENSE). Owner and lawyer to complete and review the marked gaps in privacy, terms and assistant notices. |
| Security contact | Owner to supply a public reporting channel for `SECURITY.md`. |
| Identifier | Owner confirmed `dev.velora.desktop` as the permanent identifier. |
| OAuth | Owner to confirm Google and Microsoft registrations. No local override found in the default Windows data folder. See [OAuth registration](../development/oauth.md). |
| Real accounts | Owner to provision dedicated test accounts. Maintainer to run the [live test](../testing/strategy.md#real-accounts) and check provider sign-in. |
| Windows and Apple | Owner to confirm certificate, signing method, Apple account and notarisation credentials. The Windows builds are unsigned. macOS is configured for ad hoc signing. |
| Update and apt keys | The updater and apt metadata signatures verified. Owner to confirm offline key backups. |
| Release | Published with owner approval. Maintainer to finish clean-machine checks and record the outstanding upgrade and uninstall tests. |

See the [known limitations](../known-limitations.md).
