//! Decides categories and priorities, in the background and before anyone is told about new mail.

use velora_storage::Sorted;

use crate::{Event, MailChange, Result, engine::Context};

/// Enough for everything that arrived since the last time, without holding up the database.
const BATCH: u32 = 400;

/// Sorts the newest messages that need it. Returns whether there are more.
pub(crate) async fn run(context: &Context) -> Result<bool> {
    // One at a time, so that nobody is counted twice as a recipient.
    let _guard = context.sorting.lock().await;
    let db = &context.db;
    db.sorting_follow_junk().await?;
    let messages = db.messages_unsorted(BATCH).await?;
    if messages.is_empty() {
        return Ok(false);
    }
    let more = messages.len() == BATCH as usize;
    let signals = context.signals();
    let mut sorted = Vec::with_capacity(messages.len());
    for mut message in messages {
        let mut known = !message.unread_headers;
        if message.unread_headers && message.downloaded {
            // Stored before VELORA looked at these headers. The message file still has them, and
            // without the file nothing more can be found out.
            known = true;
            if let Ok(raw) = context.files.read(&context.files.message(&message.id)).await {
                message.evidence.list = velora_message_parser::parse_headers(&raw).list;
            }
        }
        // The others wait for the next synchronisation, see `Pass::read_headers`.
        let list = known.then(|| message.evidence.list.clone());
        let classification = message.sent_to.is_none().then(|| message.evidence.classify(signals));
        sorted.push(Sorted { id: message.id, list, classification });
    }
    db.sorting_save(&sorted).await?;
    if db.follow_ups_settle().await? > 0 {
        context.emit(Event::FollowUpsChanged);
    }
    context.emit(Event::MailChanged(MailChange::Sorted));
    Ok(more)
}

/// Sorts everything that is left. For the background.
pub(crate) async fn run_all(context: &Context) {
    loop {
        match run(context).await {
            Ok(true) => tokio::task::yield_now().await,
            Ok(false) => return,
            Err(error) => {
                tracing::error!(%error, "messages could not be sorted");
                return;
            }
        }
    }
}
