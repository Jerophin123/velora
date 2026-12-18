# Known limitations

## Not verified

- **Real accounts.** Servers of Google, Microsoft, Yahoo, Fastmail and six others were reached over
  verified TLS, but nobody has signed in with a real account. All mail flows were tested against our own test servers.
- **Microsoft accounts** need a [registration](development/oauth.md) that does not exist yet.
- **macOS and Linux** have never been built or run. The CI workflows exist but have not run.
- **The assistant** was tested only against test servers with prepared answers. Nobody has tried OpenRouter,
  Hugging Face or any other service with a real key, nor judged how well real models use *Ask VELORA*. Small
  models often do not keep to the form it needs.
- **Notifications** that already moved to the notification centre of Windows: their buttons should work
  while VELORA runs, but only those on screen were tested.
- **The legal documents** are drafts with marked gaps, and no lawyer has read them.
- **Installers** are unsigned, so Windows and macOS warn about them.

## Not supported

| Area        | Limitation                                                                                         |
| ----------- | -------------------------------------------------------------------------------------------------- |
| Encryption  | S/MIME messages are recognised but cannot be opened, verified or sent. OpenPGP works                |
| Encryption  | The local database and files are not encrypted; see the [threat model](security/threat-model.md)   |
| Old servers | TLS 1.0 and 1.1, self-signed certificates, CRAM-MD5, APOP, Kerberos and NTLM                       |
| Providers   | Gmail and Microsoft are used through IMAP and SMTP, not their own APIs. Exchange (EWS) is not supported. No POP3 preset for Microsoft |
| Updates     | Version 0.1.0 cannot update itself. Updating was tried on Windows (x64) and macOS (Apple silicon), not on ARM64 Windows, Intel Macs or with the AppImage. There is no server for RPM packages |
| Integration | VELORA does not register itself for `mailto:` links from other programs                            |
| Integration | On macOS, saved attachments do not get the quarantine mark. On Windows they get the equivalent     |
| Notifications | Replying inside a notification works only on Windows. On macOS and Linux a notification has the mail sound, the buttons and opens the message on a click, as far as the system's notification service reports clicks; this was not yet tried on a real Mac or Linux desktop |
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
