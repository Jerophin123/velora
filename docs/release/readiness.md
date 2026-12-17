# Final Product Readiness Report

**Version** 0.1.1 · **Date** 18 December 2026 · **Checked on** Windows 11 x64

## Decision: Not Production Ready

The application is complete for its scope, and everything that can be checked on this computer passes.
But nobody has yet signed in to a real mail account with it, it has never been built on macOS or Linux,
Microsoft accounts cannot be connected, and the installers are unsigned. Software that people trust with
their mail should not be released in that state.

What would change the decision is under [Conditions](#conditions).

## Product

A local-first desktop client: guided setup, several accounts, a combined inbox, folders, conversations,
search, labels, rules, snoozing, follow-ups, a smart inbox, an attachment finder, people, newsletters, a
timeline, focus mode, notifications that can be answered, an optional assistant with a chat that works
VELORA, a dashboard, writing with formatting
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

| Platform | Built | Run | Packages                                                         |
| -------- | ----- | --- | ---------------------------------------------------------------- |
| Windows  | Yes   | Yes | MSI 13.2 MB and setup 9.4 MB, **unsigned**. Built on 17 December but **not installed**; the setup of 16 December was installed, started, closed and removed |
| macOS    | Yes   | Started | DMG for Apple silicon and Intel, **not notarised**. Built by CI, the Intel one never started |
| Linux    | Yes   | Started | DEB, RPM and AppImage for x64 and ARM. CI installs and starts them on Ubuntu, Debian and Fedora |

## Tests

| Check                                       | Result                                             |
| ------------------------------------------- | -------------------------------------------------- |
| Prettier, ESLint, TypeScript, rustfmt, Clippy | Clean                                            |
| Rust tests                                  | 291 passed, 0 failed, 4 ignored                    |
| Interface tests                             | 89 passed                                          |
| Desktop test on the real application        | 39 of 39 steps                                     |
| Real Windows notifications: content, Star, Delete, reply, open, in front, several at once, spam, example | 7 of 7 steps |
| Real providers, without signing in (2 of the 4 ignored) | Passed on 16 December, not repeated    |
| Database performance (1 of the 4 ignored)   | Passed, see below                                  |
| Real account (1 of the 4 ignored)           | **Not run.** Needs a test account                  |
| `pnpm audit`                                | No known vulnerabilities                           |
| `cargo deny`                                | Passes with three documented exceptions            |
| CI                                          | Runs on GitHub on every push; see its Actions page |

Our test servers were written together with VELORA, so they may share its misunderstandings. Testing
against an independent mail server on this computer was not possible in this session.

## Performance

The application with 20,000 messages, on the development computer:

| Measure                             | Median  | Worst  | Target  |
| ----------------------------------- | ------- | ------ | ------- |
| Start until the inbox is on screen  | 712 ms  | 812 ms | 2 s     |
| Show another list                   | 32 ms   | 32 ms  | 300 ms  |
| Open the next message               | 31 ms   | 45 ms  | 100 ms  |
| Search                              | 46 ms   | 48 ms  | 500 ms  |
| Scroll                              | 60 fps  | 57 fps | 60 fps  |
| First download, from a local server | 18 s    |        |         |

The database alone with 100,000 messages:

| Measure                        | Median  | Worst  |
| ------------------------------ | ------- | ------ |
| First page of the inbox        | 1.9 ms  | 26 ms  |
| Unread only                    | 177 ms  | 192 ms |
| Search for a common word       | 342 ms  | 364 ms |
| Search for three words         | 368 ms  | 379 ms |
| Open at startup, with its check | 891 ms |        |

Not measured: slower computers, and mailboxes above 100,000 messages.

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

**Only the owner can do these:**

1. Register VELORA with Microsoft and Google ([how](../development/oauth.md)). Without it, Microsoft
   accounts do not work at all. Google requires a paid security assessment for public use.
2. Provide accounts made for testing, so that the [live test](../testing/strategy.md#real-accounts) can
   run against each provider.
3. Try the packages for macOS and Linux with real mail. CI only starts them.
4. Obtain a Windows signing certificate and an Apple developer account.
5. Choose a licence, a security contact and the final application identifier. Complete the marked places
   in the [legal documents](../legal/privacy.md) and have a lawyer check them.
6. Store the update key as the secret `TAURI_SIGNING_PRIVATE_KEY` on GitHub, and keep a copy offline.

**Then:** fix what these bring up, try it on real macOS and Linux desktops, use it daily for some weeks,
and have the handling of HTML mail and credentials reviewed by someone else.

Passing 1 to 5 without serious findings would make this a release candidate.

The [known limitations](../known-limitations.md) would remain.
