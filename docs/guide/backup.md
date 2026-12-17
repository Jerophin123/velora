# Backup and recovery

## Back up

**Settings → Storage and backup → Back up…** writes a folder with mail, drafts, contacts, rules and
settings while VELORA keeps running. It does not contain passwords, sign-in tokens or private OpenPGP
keys. **The folder is not encrypted.** Keep it somewhere that is.

Export private keys separately under **Settings → Encryption and privacy**. Without the key, encrypted
mail in a backup cannot be read.

## Restore

**Restore…** checks the backup first (integrity, version), then restarts VELORA with it. A damaged
backup, or one from a newer version, is refused and nothing changes. What you had before is kept in
the folder `before-restore` until the next restore.

Accounts ask you to sign in again if their password is not on this computer.

## By hand

Close VELORA and copy the whole [data folder](../architecture/application-lifecycle.md#files). Never
copy only `velora.sqlite3` while it runs: recent changes may still be in the `-wal` file.

## If VELORA does not start

- **"The local database is damaged"**: VELORA has not changed the file. Rename `velora.sqlite3`, start
  VELORA, and restore a backup. Without one, connect the account again: IMAP and JMAP mail is downloaded again from
  the server. Drafts, contacts, rules and POP3 mail that is no longer on the server are only in backups.
- **"Made by a newer version"**: install that version or a later one.
- **A migration failed**: each runs in one transaction, so the database is as it was. Report the log.
