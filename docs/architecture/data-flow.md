# Data flow

## Reading

1. The sync engine runs one task per account. It lists mailboxes, then new envelopes, then bodies of
   the last 90 days (adjustable), newest first.
2. Everything goes into SQLite first. Then a `core:event` says what kind of thing changed.
3. The interface asks for the list again. It never receives mail in events.
4. It then waits for IMAP IDLE or JMAP push, and does a full pass every five minutes.

## Changing

1. A control changes the list on screen and calls `messages_act`.
2. One transaction changes the local state and appends to `pending_operations`.
3. The sync engine replays that journal in order. An operation that was interrupted is checked, not
   blindly repeated. One that the server refuses for good is listed under Storage and backup.

So everything works offline, and nothing is lost when VELORA closes.

## Sending

1. *Send* builds the complete message once, stores it and waits for the time to undo.
2. The state becomes `sending`, and that is flushed to the disk **before** the server is contacted.
3. Accepted: the draft goes away and a copy is stored in Sent, unless the provider does that itself.
4. Refused: back to the outbox with the reason.
5. Connection lost after the text was handed over, or VELORA stopped meanwhile: `uncertain`. Only the
   person can decide to send it again, because repeating could deliver it twice.

Retries send the same bytes with the same Message-ID.

## Notifications

The engine reports new messages to the desktop shell, which asks the settings whether to announce them.
Messages that were announced before are left out. On Windows the buttons answer to a handler inside the
running process that already knows the message, so a notification carries no address or command that
another program could forge. A reply uses `quick_reply`, which goes through the outbox. VELORA takes its
notifications away when it ends, because their buttons would do nothing.

## Push from Gmail and Microsoft

VELORA uses IMAP IDLE for both, and polling where a server lacks it. The providers' own push services
cannot reach a desktop program directly:

- **Gmail API** publishes to Google Cloud Pub/Sub. It needs a Cloud project, a topic, and a subscriber
  with credentials; watches expire after seven days.
- **Microsoft Graph** calls a public HTTPS address, with subscriptions that must be renewed.

Both need a server between the provider and this computer. VELORA has none, by design, and has no
adapter for either API.

## Contract with the interface

- **Types** are generated from Rust into `apps/desktop/src/types/generated` by `cargo test`. CI fails
  if they are out of date.
- **Errors** always have the shape `{ code, message }`. The message is safe to display; the cause goes
  to the log.
- **Events** are `settings:updated` and `core:event`. They carry a `version`; the interface ignores
  versions it does not know.
- **Commands** are listed in `apps/desktop/src/lib/tauri/bridge.ts`, with arguments and results.
