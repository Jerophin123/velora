# Protocols

Each is marked by how it was checked. **Tested** means against `velora-test-servers`, which speak the
protocol over real sockets and TLS. No adapter has been used with a real account yet.

## IMAP

| Feature                              | State   | Notes                                                              |
| ------------------------------------ | ------- | ------------------------------------------------------------------ |
| TLS, STARTTLS, no encryption         | Tested  | STARTTLS never falls back                                          |
| PLAIN/LOGIN, XOAUTH2                 | Tested  |                                                                    |
| UIDs and UIDVALIDITY                 | Tested  | Sequence numbers are never stored. A renumbered mailbox is read again |
| CONDSTORE                            | Tested  | Only changed flags are read. Without it, flags are compared        |
| IDLE                                 | Tested  | Without it, the inbox is checked every two minutes                 |
| MOVE, UIDPLUS                        | Tested  | Otherwise COPY, then delete; without UIDPLUS only marked as deleted |
| SPECIAL-USE                          | Tested  | Otherwise by common folder names                                   |
| Modified UTF-7 names                 | Tested  |                                                                    |
| Gmail message ids (X-GM-EXT-1)       | Tested  | One message in several labels is stored once                       |
| QRESYNC, COMPRESS, NOTIFY            | No      |                                                                    |

## POP3

TLS, STLS and no encryption, USER/PASS, XOAUTH2, UIDL, download and optional removal after some days:
tested. A server without UIDL is refused, because messages could not be told apart. APOP: no.

## JMAP

Session discovery, `Mailbox`, `Email` with `/changes`, `EmailSubmission`, password and token
sign-in: tested. Changes arrive through EventSource push or, without it, through polling.

## SMTP submission

| Feature                               | State  | Notes                                                              |
| ------------------------------------- | ------ | ------------------------------------------------------------------ |
| TLS, STARTTLS, no encryption          | Tested | A password is sent unencrypted only if the person chose that        |
| PLAIN, LOGIN, XOAUTH2, no sign-in     | Tested |                                                                    |
| Permanent and temporary refusals      | Tested | Temporary ones are retried up to twelve times with growing pauses  |
| Connection lost after the text was sent | Tested | Marked *uncertain*. Never sent again without the person           |
| DSN, CRAM-MD5                         | No     |                                                                    |

## Connecting

IPv6 and IPv4 are tried 250 ms apart and the first answer wins. TLS is 1.2 or 1.3 with the operating
system's trusted certificates.
