# 6. The local database is not encrypted

**Status:** accepted, may be revisited

We evaluated [SQLCipher](https://www.zetetic.net/sqlcipher/) for mail at rest.

**For:** it protects a copied file, for example a backup or a stolen disk without disk encryption.

**Against:**

- The key has to be in the system's credential store, so that VELORA can start by itself. Any program
  running as the same person can ask for it, or read VELORA's memory. Against malware, it adds almost
  nothing.
- Stored messages and attachments are separate files. Encrypting only the database would look safer than
  it is.
- A lost credential store would make all local mail unreadable, including drafts and POP3 mail that
  exist nowhere else.
- It replaces the bundled SQLite with a fork that follows later, and needs OpenSSL or another
  cryptographic library on three platforms.

**Decision:** say plainly in the interface that mail is stored unencrypted, and recommend BitLocker,
FileVault or LUKS, which protect everything on the disk. Text of OpenPGP messages is never written to
the disk in readable form.

Reconsider it if people need a separate password for VELORA. Then both the database and the files must
be encrypted.
