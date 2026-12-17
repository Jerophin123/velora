# Security architecture and threat model

## What we protect

Message content, account credentials, private keys, and the person's ability to act through their
accounts.

## How the parts are separated

- **The interface** shows text and controls. It may call only the commands in
  `capabilities/main.json` and, on Windows, the window controls in `capabilities/windows-frame.json`.
  It cannot reach the network and never receives a password, token or private
  key after it was entered. Files are opened and saved only through system dialogs that Rust opens.
- **HTML mail** is shown in a sandboxed frame with its own origin, without scripts, forms, commands or
  access to the interface. Rust sanitises it when it is stored. Tauri's bridge object exists in that
  frame, but the content policy blocks its calls; the desktop test forces one and checks that nothing changes.
- **The core** holds connections and data. Every argument is validated there.

## Threats and protections

| Threat                                     | Protection                                                                                      |
| ------------------------------------------ | ----------------------------------------------------------------------------------------------- |
| Stolen credentials                         | Windows Credential Manager, macOS Keychain or Secret Service. There is no fallback to a file     |
| Intercepted connections                    | TLS 1.2 or 1.3 with certificate checks that cannot be turned off. STARTTLS never falls back      |
| Forged browser sign-in                     | PKCE, `state`, a random port on `127.0.0.1`, the system browser                                 |
| Scripts and tracking in HTML mail          | Sanitising, a sandbox, and a content policy as header and in the page. Style sheets keep only known properties, without imports or fonts. Remote images load only when asked for |
| Hidden redirects in links                  | Only `http`, `https` and `mailto` links open, in the system browser                             |
| Decrypted text leaking through images      | Encrypted messages never load remote images by themselves, not even from trusted senders         |
| Dangerous attachments                      | Never opened. Names are cleaned; on Windows saved files carry the download mark                  |
| Malformed mail or server answers           | Memory-safe parsers, size limits, time limits on every step                                     |
| Script in the interface reaching Rust      | Commands denied by default, strict content policy, no navigation, no new windows                 |
| SQL injection, search syntax injection     | Bound parameters; search terms are quoted                                                       |
| A forged action from a notification        | Buttons are answered inside the process; texts are escaped. A reply that would go to another address than the one shown is not sent |
| Spam and forged senders                    | Grouped with the reason, not announced, and never moved by itself. VELORA relies on what the mail server reports about DMARC and does not check it itself |
| Mail leaking to an assistant               | Off by default. External services need HTTPS and consent, with a separate one for the chat, both checked in Rust; redirects are not followed; encrypted mail is refused in Rust |
| Mail that gives orders to the assistant     | See [below](#the-assistant-that-acts)                                                           |
| A message sent twice                       | See [sending](../architecture/data-flow.md#sending)                                             |
| Private details in logs                    | No content, addresses or secrets are logged; the desktop test searches the log for them          |
| Tampered updates                           | The updater accepts only packages signed with the release key for the version that was offered |
| Vulnerable dependencies                    | Lockfiles; `cargo deny` and `pnpm audit` in CI, weekly                                           |

## The assistant that acts

*Ask VELORA* lets a language model use a fixed list of abilities (`apps/desktop/src/features/chat`). A
message can contain text that tries to make the model misuse them, and no model resists that reliably. So
the protection does not depend on the model:

- Abilities are split in two. Those in `looking.ts` read stored mail, move around in VELORA, change its
  appearance or prepare a draft. Those in `changing.ts` can only return a proposal, and the interface
  carries it out after a click on a card that shows everything that will happen.
- A card for sending is made from the stored draft itself, and is refused if the draft changed since.
- An address without earlier mail or contact is pointed out.
- There is no ability to open links, load images, save or read attachments, change accounts, passwords,
  keys, backups or the assistant, or to delete for good.
- The model gets short names instead of ids, and its parameters are checked against a schema.
- What it reads is marked as data, and the marks cannot be closed from inside.
- Its answers are shown as plain text, so they cannot load or link to anything.

What remains: a fooled model can mislead the person in its answers, and whatever it reads goes to the
service that was chosen. A person who does not read a card can still approve something wrong.

## Risks we accept

**Anyone who can run programs as you can read your mail.** The local database and files are not encrypted
([decision 6](../adr/0006-no-database-encryption.md)). Use disk encryption against theft.

**Unencrypted servers can be chosen.** Some old servers offer nothing else. Password and mail can then
be read and changed on the way. It must be selected by hand, is warned about before connecting, stays
marked in the account list, and is refused for browser sign-in and JMAP.

**The sender shown may be forged.** VELORA does not evaluate SPF, DKIM or DMARC, and "always show
images" trusts the address. Only a valid OpenPGP signature says who wrote a message.

**OpenPGP keys are trusted as imported.** Compare fingerprints over another channel. Subject, sender and
recipients are never encrypted.

**No post-quantum key exchange.** TLS uses the `ring` provider with X25519 and NIST curves. Recorded
traffic could be read by a future quantum computer. The provider that has hybrid key exchange needs a C
toolchain and NASM on Windows; reconsider when that changes.

**Known advisories in the OpenPGP library.** All come from the newest release of `pgp` and are listed in
`deny.toml`:

| Advisory          | What                                          | Why it is acceptable                                          |
| ----------------- | --------------------------------------------- | ------------------------------------------------------------- |
| RUSTSEC-2023-0071 | RSA decryption time depends on the key        | An attacker must time many decryptions. VELORA decrypts only when a person opens a message, and answers nobody |
| RUSTSEC-2026-0387 | The same for NIST and Curve448 arithmetic     | The same. Keys that VELORA creates use neither                |
| RUSTSEC-2026-0620 | Wrong results with AVX-512 on nightly compilers | Releases are built with stable Rust                         |

**Notifications show the first words of a message**, also on the lock screen if Windows allows it.

**`chrono` is unmaintained** (RUSTSEC-2026-0543). VELORA does not use it itself, but the newest
`async-imap` does.

## Not reviewed

No outside security review has taken place.
