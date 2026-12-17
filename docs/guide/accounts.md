# Connect an account

The setup asks for your provider, then for what it needs. VELORA signs in to both the incoming and the
outgoing server before it saves anything, and says which of the two refused and why.

## Providers

| Provider   | Sign in with                    | Protocols        | Before you start                                                                     |
| ---------- | ------------------------------- | ---------------- | ------------------------------------------------------------------------------------ |
| Google     | App password, or the browser¹   | IMAP, POP3       | Turn on 2-Step Verification, then create an [app password](https://myaccount.google.com/apppasswords) |
| Microsoft  | The browser¹ only               | IMAP             | Microsoft accepts no passwords from mail programs                                    |
| Yahoo      | App password                    | IMAP, POP3       | Create one under [Account security](https://login.yahoo.com/account/security)        |
| Fastmail   | App password, or API token (JMAP) | IMAP, POP3, JMAP | Create one under [Privacy & Security](https://app.fastmail.com/settings/security/apps) |
| Any other  | Password                        | IMAP, POP3, JMAP | Your provider's help page names the servers if VELORA does not find them             |

¹ Only in builds with a [registration](../development/oauth.md) at that provider. Without one, VELORA does
not offer the button, and **Microsoft accounts cannot be connected**.

Google Workspace and Microsoft 365 administrators can turn off IMAP, POP3 or SMTP for their users.

## Which protocol

- **IMAP** keeps VELORA and the server the same. Choose it unless you have a reason not to.
- **JMAP** does the same, faster. Few providers offer it.
- **POP3** downloads the inbox only. Folders, stars and read marks stay on this computer. Messages
  remain on the server unless you choose to remove them after a number of days.

## Servers

For other providers VELORA looks the servers up: in the provider's own configuration file, in
Mozilla's public directory, and then by trying the usual names and ports. Only your domain is sent,
never your address. You can change everything under **Server settings**:

| Field                     | Notes                                                                     |
| ------------------------- | ------------------------------------------------------------------------- |
| Incoming and outgoing server | Separate, each with its own port and security                          |
| TLS                       | Encrypted from the start. IMAP 993, POP3 995, SMTP 465                    |
| STARTTLS                  | Encrypted after connecting. IMAP 143, POP3 110, SMTP 587. The connection is refused if the server cannot |
| None                      | Not encrypted. See below                                                  |
| User name                 | Usually the whole address; some old servers want only the part before @   |
| Sign-in for outgoing mail | The same as incoming, its own user name and password, or none             |

### Old servers

Servers from before TLS 1.2, or without encryption at all, still exist in companies and at home.

- **No encryption** works, but only if you choose it. Anyone on the same network can then read your
  password and mail, and VELORA says so before you connect and in the account list. VELORA never
  suggests it, never falls back to it and refuses it for browser sign-in and JMAP.
- **Outgoing servers without sign-in** (relays that trust your network) work with *No sign-in*.
- TLS 1.0 and 1.1, self-signed certificates, CRAM-MD5 and APOP do not work. Adding your company's
  certificate authority to the operating system does.

## More than one account

Add as many as you like under **Settings → Accounts**. *All inboxes*, *Starred* and the other lists at
the top of the sidebar combine them; each account also has its own folders. An account can have several
identities (name, address, signature).
