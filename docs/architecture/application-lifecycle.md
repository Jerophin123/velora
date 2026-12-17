# Application lifecycle

## Start

1. A second launch focuses the existing window and exits.
2. Logging starts. If the log folder is unusable, VELORA reports that on stderr and carries on.
3. A backup that waits to be restored is put in place.
4. The database is opened, checked and migrated.
5. Messages that were being sent when VELORA last stopped become *uncertain*.
6. The window opens with the stored theme, and every account starts to synchronise.

If step 3 or 4 fails, the window still opens and explains the problem. VELORA does not repair, replace
or delete a database it cannot open.

## Stop

Closing the window ends the process, unless **Keep running when the window is closed** is on. Then
VELORA stays in the tray, where it can be opened or ended.

When it ends, the accounts stop, queued writes finish and SQLite folds its write-ahead log into the
main file. Changes are stored when they are made, so a crash does not lose them.

## Files

| Platform | Folder                                          |
| -------- | ----------------------------------------------- |
| Windows  | `%LOCALAPPDATA%\dev.velora.desktop`             |
| macOS    | `~/Library/Application Support/dev.velora.desktop` |
| Linux    | `~/.local/share/dev.velora.desktop`             |

| Name                 | Holds                                                              |
| -------------------- | ------------------------------------------------------------------ |
| `velora.sqlite3`     | Everything except files                                            |
| `files/`             | Messages as received, attachments of drafts, the outbox            |
| `logs/`              | Daily files, seven kept                                            |
| `restore/`           | A backup waiting for the next start                                |
| `before-restore/`    | What the last restore replaced                                     |
| `oauth-clients.json` | Optional, see [OAuth registration](../development/oauth.md)        |

Passwords, tokens and private keys are not here but in Windows Credential Manager, the macOS Keychain
or the Linux Secret Service.

- `VELORA_DATA_DIR` uses another folder as a separate profile, which can run beside the normal one.
- `VELORA_LOG` changes the log filter, for example `VELORA_LOG=velora=debug`.
