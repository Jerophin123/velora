use std::collections::HashSet;

use velora_domain::{
    Account, AccountId, Address, Category, FollowUpKind, MailboxRole, MessageId, Rule, RuleAction,
    RuleSubject,
};
use velora_storage::{MessageFacts, OperationKind};

use crate::{Event, MailChange, Result, engine::Context, sorting};

const DAY_MS: i64 = 86_400_000;

/// Passes the parts of a message that rules look at to `test`.
pub fn subject_of<T>(
    account: &AccountId,
    facts: &MessageFacts,
    test: impl FnOnce(&RuleSubject<'_>) -> T,
) -> T {
    let people = |list: &[Address]| {
        list.iter().map(|a| format!("{} <{}>", a.name, a.email)).collect::<Vec<_>>().join(", ")
    };
    test(&RuleSubject {
        account_id: account,
        from: &people(std::slice::from_ref(&facts.from)),
        to: &people(&facts.to),
        subject: &facts.subject,
        body: &facts.text,
        file_names: &facts.file_names.join(", "),
        has_attachments: facts.has_attachments,
        size: facts.size,
        received_at: facts.received_at,
        category: facts.category,
    })
}

/// Sorts new messages, runs rules over them, and then tells the person about what is left.
pub(crate) async fn announce(
    context: &Context,
    account: &Account,
    arrived: Vec<MessageId>,
) -> Result<()> {
    // Rules and notifications depend on the category and the priority.
    sorting::run(context).await?;
    let silenced = run(context, account).await?;
    if arrived.is_empty() {
        return Ok(());
    }
    let mut messages = still_unread_in_inbox(context, &arrived).await?;
    messages.retain(|id| !silenced.contains(id));
    if !messages.is_empty() {
        context.emit(Event::NewMail { messages });
    }
    Ok(())
}

/// Runs rules over messages that arrived in the inbox since the last time. Returns the ones the
/// person does not want to hear about.
async fn run(context: &Context, account: &Account) -> Result<HashSet<MessageId>> {
    let db = &context.db;
    let mut silenced = HashSet::new();
    let rules: Vec<_> = db.rules().await?.into_iter().filter(|rule| rule.enabled).collect();
    let needs_body = rules.iter().any(Rule::needs_body);
    let messages = db.messages_unruled(&account.id, needs_body).await?;
    if messages.is_empty() {
        return Ok(silenced);
    }
    let mut changed = false;
    for id in messages.iter().filter(|_| !rules.is_empty()) {
        // It may have been deleted meanwhile.
        let Ok(facts) = db.message_facts(id).await else { continue };
        let matching = subject_of(&account.id, &facts, |subject| {
            let mut matching: Vec<&Rule> = Vec::new();
            for rule in rules.iter().filter(|rule| rule.matches(subject)) {
                matching.push(rule);
                if rule.stop {
                    break;
                }
            }
            matching
        });
        for rule in matching {
            changed = true;
            let (mut done, mut problem) = (Vec::new(), None);
            for action in &rule.actions {
                if *action == RuleAction::Silence {
                    silenced.insert(id.clone());
                }
                match act(context, id, rule, &facts, action).await {
                    Ok(()) => done.push(describe(action)),
                    Err(error) => {
                        // For example a mailbox that no longer exists.
                        tracing::warn!(%error, "a rule could not be applied");
                        problem = Some(format!("{}: {error}", describe(action)));
                    }
                }
            }
            db.rule_run_add(&rule.id, id, &done.join(", "), problem.as_deref()).await?;
        }
    }
    db.messages_mark_ruled(&messages).await?;
    if changed {
        context.emit(Event::MailChanged(MailChange::Other));
    }
    Ok(silenced)
}

fn describe(action: &RuleAction) -> &'static str {
    match action {
        RuleAction::MarkRead => "marked as read",
        RuleAction::Star => "starred",
        RuleAction::Archive => "archived",
        RuleAction::Trash => "moved to trash",
        RuleAction::Move { .. } => "moved",
        RuleAction::Label { .. } => "labelled",
        RuleAction::SetPriority { on: true } => "made a priority",
        RuleAction::SetPriority { on: false } => "not a priority",
        RuleAction::SetCategory { .. } => "sorted",
        RuleAction::FollowUp { .. } => "reminder set",
        RuleAction::Silence => "no notification",
    }
}

async fn act(
    context: &Context,
    id: &MessageId,
    rule: &Rule,
    facts: &MessageFacts,
    action: &RuleAction,
) -> Result<()> {
    let db = &context.db;
    let one = std::slice::from_ref(id);
    let reason = format!("Your rule “{}” decided this.", rule.name);
    let to_role = async |role| -> Result<()> {
        for (id, target) in db.role_targets(one, role).await? {
            if let Some(target) = target {
                db.messages_move(&[id], &target, None).await?;
            }
        }
        Ok(())
    };
    match action {
        RuleAction::MarkRead => drop(db.flag_set(one, &OperationKind::Read { on: true }).await?),
        RuleAction::Star => drop(db.flag_set(one, &OperationKind::Starred { on: true }).await?),
        RuleAction::Archive => to_role(MailboxRole::Archive).await?,
        RuleAction::Trash => to_role(MailboxRole::Trash).await?,
        RuleAction::Move { mailbox_id } => drop(db.messages_move(one, mailbox_id, None).await?),
        RuleAction::Label { label_id } => db.label_set(one, label_id, true).await?,
        RuleAction::SetPriority { on } => db.priority_fix(id, *on, &reason).await?,
        RuleAction::SetCategory { category } => db.category_fix(id, *category, &reason).await?,
        RuleAction::FollowUp { days } => {
            let due_at = facts.received_at + i64::from(*days) * DAY_MS;
            db.follow_up_set(id, FollowUpKind::Respond, due_at, "").await?;
            context.follow_ups.notify_one();
            context.emit(Event::FollowUpsChanged);
        }
        RuleAction::Silence => {}
    }
    Ok(())
}

async fn still_unread_in_inbox(context: &Context, ids: &[MessageId]) -> Result<Vec<MessageId>> {
    let inboxes: Vec<_> = context
        .db
        .mailboxes()
        .await?
        .into_iter()
        .filter(|mailbox| mailbox.role == Some(MailboxRole::Inbox))
        .map(|mailbox| mailbox.id)
        .collect();
    let messages = context.db.message_summaries(ids).await?;
    Ok(messages
        .into_iter()
        .filter(|message| {
            // Spam does not ring.
            !message.read
                && message.category != Some(Category::Spam)
                && message.mailbox_ids.iter().any(|id| inboxes.contains(id))
        })
        .map(|message| message.id)
        .collect())
}
