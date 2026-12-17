use std::collections::{HashMap, HashSet};

use velora_domain::{
    AccountId, Address, Category, Contact, ContactId, Label, LabelId, ListRequest, Mailbox,
    MailboxId, MailboxRole, MessageId, MessagePage, MessageSummary, Rule, RuleId, SenderPreference,
    now_ms,
};
use velora_storage::OperationKind;

use crate::{Result, ServiceError, Services};

dto! {
    #[serde(tag = "type", rename_all_fields = "camelCase")]
    pub enum MessageAction {
        Read { on: bool },
        Star { on: bool },
        Archive,
        Trash,
        Junk,
        /// Back to the inbox, from the trash, spam or archive.
        Inbox,
        Move { mailbox_id: MailboxId },
        Label { label_id: LabelId, on: bool },
        /// Hides messages until a time, or shows them again.
        Snooze { until: Option<i64> },
        /// Cannot be undone.
        DeleteForever,
    }
}

dto! {
    /// Moving these messages back undoes an action.
    pub struct MoveBack {
        pub mailbox_id: MailboxId,
        pub ids: Vec<MessageId>,
    }
}

dto! {
    pub struct ActionResult {
        pub changed: u32,
        pub undo: Vec<MoveBack>,
    }
}

impl Services {
    pub async fn mailboxes(&self) -> Result<Vec<Mailbox>> {
        Ok(self.db.mailboxes().await?)
    }

    pub async fn messages_list(&self, mut request: ListRequest) -> Result<MessagePage> {
        request.limit = request.limit.clamp(1, 200);
        Ok(self.db.messages_list(&request).await?)
    }

    pub async fn message_summary(&self, id: &MessageId) -> Result<MessageSummary> {
        let found = self.db.message_summaries(std::slice::from_ref(id)).await?;
        Ok(found.into_iter().next().ok_or(velora_storage::StorageError::NotFound)?)
    }

    pub async fn conversation(&self, id: &MessageId) -> Result<Vec<MessageSummary>> {
        Ok(self.db.conversation(id).await?)
    }

    /// Applies an action here at once. The server follows as soon as it can be reached.
    pub async fn messages_act(
        &self,
        ids: &[MessageId],
        action: &MessageAction,
        from: Option<&MailboxId>,
    ) -> Result<ActionResult> {
        let mut undo = Vec::new();
        let mut changed = ids.len();
        match action {
            MessageAction::Read { on } => {
                changed = self.db.flag_set(ids, &OperationKind::Read { on: *on }).await?.len();
            }
            MessageAction::Star { on } => {
                changed = self.db.flag_set(ids, &OperationKind::Starred { on: *on }).await?.len();
            }
            MessageAction::Label { label_id, on } => self.db.label_set(ids, label_id, *on).await?,
            MessageAction::Snooze { until } => {
                if until.is_some_and(|until| until <= now_ms()) {
                    return Err(ServiceError::invalid("Please choose a time in the future."));
                }
                self.db.snooze(ids, *until).await?;
                self.engine.snooze_changed();
            }
            MessageAction::DeleteForever => {
                for id in self.db.messages_delete(ids).await? {
                    self.files.remove(&self.files.message(&id)).await;
                }
            }
            MessageAction::Move { mailbox_id } => {
                changed = self.move_to(ids, mailbox_id, from, &mut undo).await?;
            }
            MessageAction::Archive
            | MessageAction::Trash
            | MessageAction::Junk
            | MessageAction::Inbox => {
                let (role, name) = match action {
                    MessageAction::Archive => (MailboxRole::Archive, "archive"),
                    MessageAction::Trash => (MailboxRole::Trash, "trash"),
                    MessageAction::Junk => (MailboxRole::Junk, "spam"),
                    _ => (MailboxRole::Inbox, "inbox"),
                };
                let mut targets: HashMap<MailboxId, Vec<MessageId>> = HashMap::new();
                for (id, target) in self.db.role_targets(ids, role).await? {
                    let target = target.ok_or_else(|| {
                        ServiceError::invalid(format!("This account has no {name} mailbox."))
                    })?;
                    targets.entry(target).or_default().push(id);
                }
                changed = 0;
                for (target, ids) in targets {
                    changed += self.move_to(&ids, &target, from, &mut undo).await?;
                }
            }
        }
        self.learn_spam(&undo, action).await?;
        if changed > 0 {
            self.engine.operations_added();
            self.engine.notify_changed();
        }
        Ok(ActionResult { changed: changed.try_into().unwrap_or(u32::MAX), undo })
    }

    /// Remembers senders whose mail the person moved into a spam mailbox or took out of one.
    async fn learn_spam(&self, moved: &[MoveBack], action: &MessageAction) -> Result<()> {
        if moved.is_empty() {
            return Ok(());
        }
        let target = match action {
            MessageAction::Junk => Some(MailboxRole::Junk),
            MessageAction::Inbox => Some(MailboxRole::Inbox),
            MessageAction::Move { mailbox_id } => self.db.stored_mailbox(mailbox_id).await?.role,
            _ => return Ok(()),
        };
        // Deleting spam does not make it welcome.
        if target == Some(MailboxRole::Trash) {
            return Ok(());
        }
        let into = target == Some(MailboxRole::Junk);
        let mut senders = HashSet::new();
        for back in moved {
            let source = self.db.stored_mailbox(&back.mailbox_id).await?.role;
            if into || source == Some(MailboxRole::Junk) {
                let messages = self.db.message_summaries(&back.ids).await?;
                senders.extend(messages.into_iter().map(|m| m.from.email.to_lowercase()));
            }
        }
        senders.remove("");
        for sender in senders {
            let known = self.db.sender_preferences().await?;
            let old = known.into_iter().find(|one| one.email.eq_ignore_ascii_case(&sender));
            let mut new = old.unwrap_or(SenderPreference {
                email: sender.clone(),
                category: None,
                priority: None,
                not_spam: false,
            });
            if into {
                // Swindlers write in the name of people one knows. Those people stay welcome.
                if self.db.is_known(&sender).await? {
                    continue;
                }
                new.category = Some(Category::Spam);
                new.not_spam = false;
            } else if new.category == Some(Category::Spam) {
                new.category = None;
            } else {
                new.not_spam = true;
            }
            self.db.sender_preference_save(&new).await?;
        }
        self.engine.sort_now().await?;
        Ok(())
    }

    async fn move_to(
        &self,
        ids: &[MessageId],
        target: &MailboxId,
        from: Option<&MailboxId>,
        undo: &mut Vec<MoveBack>,
    ) -> Result<usize> {
        let before = self.db.message_summaries(ids).await?;
        let moved = self.db.messages_move(ids, target, from).await?;
        for message in self.db.message_summaries(&moved).await? {
            let Some(old) = before.iter().find(|old| old.id == message.id) else { continue };
            let left = old.mailbox_ids.iter().find(|id| !message.mailbox_ids.contains(id));
            let Some(source) = left else { continue };
            match undo.iter_mut().find(|back| back.mailbox_id == *source) {
                Some(back) => back.ids.push(message.id),
                None => undo.push(MoveBack { mailbox_id: source.clone(), ids: vec![message.id] }),
            }
        }
        Ok(moved.len())
    }

    /// Marks everything in a mailbox as read.
    pub async fn mailbox_mark_read(&self, id: &MailboxId) -> Result<u32> {
        let unread = self.db.mailbox_unread(id).await?;
        let result = self.messages_act(&unread, &MessageAction::Read { on: true }, None).await?;
        Ok(result.changed)
    }

    /// Deletes everything in a trash or spam mailbox for good.
    pub async fn mailbox_empty(&self, id: &MailboxId) -> Result<u32> {
        let mailbox = self.db.stored_mailbox(id).await?;
        if !matches!(mailbox.role, Some(MailboxRole::Trash | MailboxRole::Junk)) {
            return Err(ServiceError::invalid("Only the trash and spam mailboxes can be emptied."));
        }
        let ids = self.db.mailbox_messages(id).await?;
        Ok(self.messages_act(&ids, &MessageAction::DeleteForever, None).await?.changed)
    }

    pub async fn mailbox_create(&self, account: &AccountId, name: &str) -> Result<()> {
        Ok(self.engine.create_mailbox(account, checked_name(name, "mailbox", 200)?).await?)
    }

    pub async fn mailbox_rename(&self, id: &MailboxId, name: &str) -> Result<()> {
        self.own_mailbox(id).await?;
        Ok(self.engine.rename_mailbox(id, checked_name(name, "mailbox", 200)?).await?)
    }

    pub async fn mailbox_delete(&self, id: &MailboxId) -> Result<()> {
        self.own_mailbox(id).await?;
        Ok(self.engine.delete_mailbox(id).await?)
    }

    async fn own_mailbox(&self, id: &MailboxId) -> Result<()> {
        if self.db.stored_mailbox(id).await?.role.is_some() {
            return Err(ServiceError::invalid(
                "The account needs this mailbox, so it cannot be changed.",
            ));
        }
        Ok(())
    }

    pub async fn labels(&self) -> Result<Vec<Label>> {
        Ok(self.db.labels().await?)
    }

    pub async fn label_create(&self, name: &str) -> Result<Label> {
        Ok(self.db.label_create(checked_name(name, "label", 60)?).await?)
    }

    pub async fn label_rename(&self, id: &LabelId, name: &str) -> Result<()> {
        Ok(self.db.label_rename(id, checked_name(name, "label", 60)?).await?)
    }

    pub async fn label_delete(&self, id: &LabelId) -> Result<()> {
        self.db.label_delete(id).await?;
        self.engine.notify_changed();
        Ok(())
    }

    pub async fn rules(&self) -> Result<Vec<Rule>> {
        Ok(self.db.rules().await?)
    }

    pub async fn rule_save(&self, mut rule: Rule) -> Result<()> {
        rule.validate()?;
        if rule.id.as_str().is_empty() {
            rule.id = RuleId::new();
        }
        Ok(self.db.rule_save(&rule).await?)
    }

    pub async fn rule_delete(&self, id: &RuleId) -> Result<()> {
        Ok(self.db.rule_delete(id).await?)
    }

    pub async fn contacts(&self, search: &str) -> Result<Vec<Contact>> {
        Ok(self.db.contacts(search).await?)
    }

    pub async fn contact_save(&self, mut contact: Contact) -> Result<()> {
        contact.name = contact.name.trim().to_owned();
        contact.emails =
            contact.emails.iter().map(|e| e.trim().to_owned()).filter(|e| !e.is_empty()).collect();
        contact.validate()?;
        if contact.id.as_str().is_empty() {
            contact.id = ContactId::new();
        }
        self.db.contact_save(&contact).await?;
        self.sort_again(&contact.emails).await
    }

    pub async fn contact_delete(&self, id: &ContactId) -> Result<()> {
        let known = self.db.contacts("").await?.into_iter().find(|contact| contact.id == *id);
        self.db.contact_delete(id).await?;
        self.sort_again(&known.map(|contact| contact.emails).unwrap_or_default()).await
    }

    pub async fn addresses_suggest(&self, typed: &str) -> Result<Vec<Address>> {
        Ok(self.db.addresses_suggest(typed, 8).await?)
    }
}

fn checked_name<'a>(name: &'a str, what: &str, longest: usize) -> Result<&'a str> {
    let name = name.trim();
    if name.is_empty() || name.contains(char::is_control) || name.chars().count() > longest {
        return Err(ServiceError::invalid(format!("Please enter a name for the {what}.")));
    }
    Ok(name)
}
