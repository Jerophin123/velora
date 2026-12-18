# Known limitations

## Not verified

- **Real accounts.** Servers of Google, Microsoft, Yahoo, Fastmail and six others were reached over
  verified TLS, but nobody has signed in with a real account. All mail flows were tested against our own test servers.
- **Microsoft accounts** need a [registration](development/oauth.md). Registration for this release
  has yet to be confirmed for Microsoft and Google.
- **Windows ARM64, macOS and Linux** still need 1.0.0 checks with real accounts on each desktop.
  See the [package results](release/readiness.md#platforms) for what CI covered.
- **Windows x64** passed [desktop tests](https://github.com/Jerophin123/velora/actions/runs/50370054062)
  and installation checks for MSI and NSIS. Neither installed copy has been verified with real mail.
- **The assistant** was tested only against test servers with prepared answers. Nobody has tried OpenRouter,
  Hugging Face or any other service with a real key, nor judged how well real models use *Ask VELORA*. Small
  models often do not keep to the form it needs.
- **Notifications** that already moved to the notification centre of Windows: their buttons should work
  while VELORA runs, but only those on screen were tested.
- **Windows notifications** can be hard to test reliably when several arrive in quick succession.
- **The legal documents** have marked gaps. Legal review is unconfirmed.
- **Publisher signing** is incomplete. The Windows installers lack Authenticode signatures.
  The Mac apps use ad hoc signing and have no Apple notarisation. The updater signatures and apt
  repository metadata were verified separately.

## Not supported

| Area        | Limitation                                                                                         |
| ----------- | -------------------------------------------------------------------------------------------------- |
| Encryption  | S/MIME messages are recognised but cannot be opened, verified or sent. OpenPGP works                |
| Encryption  | The local database and files are not encrypted; see the [threat model](security/threat-model.md)   |
| Old servers | TLS 1.0 and 1.1, self-signed certificates, CRAM-MD5, APOP, Kerberos and NTLM                       |
| Providers   | Gmail and Microsoft are used through IMAP and SMTP, not their own APIs. Exchange (EWS) is not supported. No POP3 preset for Microsoft |
| Updates     | Version 0.1.0 cannot update itself. A test build updated to 1.0.0 on Windows x64 and Apple silicon. Upgrades from real 0.1.1 profiles, Windows ARM64, Intel Macs and AppImage remain unverified. DEB and RPM use system updates. There is no RPM repository. |
| Integration | VELORA does not register itself for `mailto:` links from other programs                            |
| Integration | On macOS, saved attachments do not get the quarantine mark. On Windows they get the equivalent     |
| Notifications | Inline replies work only on Windows. Sound, buttons chosen in Settings and opening a message by clicking still need testing on macOS and Linux. The desktop notification service must report clicks. |
| Providers   | No push through Google Pub/Sub or Microsoft Graph; see [why](architecture/data-flow.md#push-from-gmail-and-microsoft) |
| Other       | No calendar, no CardDAV or other contact sync, no server-side (Sieve) rules                        |

## Works differently than you may expect

- Scheduled messages, snoozed messages and reminders need VELORA to be running. What became due
  meanwhile happens at the next start.
- Categories, dates and questions in messages are recognised best in English.
- Nothing is announced after the window was closed, unless VELORA may stay in the tray. *Do not disturb* of
  Windows hides notifications, and VELORA cannot see that it is on.
- In the dark theme the colours of messages are computed, not designed. Logos made for a white page can be hard
  to see; the sun button above the message shows it light again. The dark design that a sender provides is not used.
- Spam is recognised by a few simple signs and by what your server reports, not by a learning filter. Some
  will be missed. It is only grouped, never moved by itself.
- The charts of the Command Centre count what is stored on this computer, so they miss mail from before the
  period you synchronise. Spam, trash and drafts are left out.
- *Ask VELORA* keeps its conversation only until VELORA closes, and leaves out old results when it grows long.
- Drafts stay on this computer.
- Replies quote the plain text of a message, not its formatting.
- Labels are IMAP keywords. Servers that do not allow new keywords keep them only on this computer,
  and Gmail's labels appear as folders.
- "Always show images" goes by the sender's address, which can be forged. It never applies to
  encrypted messages.
- Keyboard shortcuts do not work while the text of an HTML message has the focus. Press Tab or click
  outside it.
- Messages over 25 MB are downloaded only when opened. Attachments to send are limited to 35 MB.
- Servers without push are asked every two minutes, POP3 servers every five.
