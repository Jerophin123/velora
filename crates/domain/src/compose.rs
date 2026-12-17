use crate::{AccountId, Address, AttachmentId, DraftId, IdentityId, MessageId, ValidationError};

stored_enum!(ComposeKind { New = "new", Reply = "reply", ReplyAll = "replyAll", Forward = "forward" });

stored_enum!(
    DraftState {
        Editing = "editing",
        /// Waiting in the outbox.
        Queued = "queued",
        Sending = "sending",
        /// The server rejected it, or it could not be built.
        Failed = "failed",
        /// The connection broke after the content was handed over, so it may have been sent.
        Uncertain = "uncertain",
    }
);

entity! {
    #[derive(Eq)]
    pub struct DraftAttachment {
        pub id: AttachmentId,
        pub name: String,
        pub mime: String,
        pub size: u64,
    }
}

entity! {
    /// What the person writes. Stored on this device only.
    #[derive(Eq)]
    pub struct DraftContent {
        pub identity_id: IdentityId,
        pub to: Vec<Address>,
        pub cc: Vec<Address>,
        pub bcc: Vec<Address>,
        pub subject: String,
        /// Rich text. Empty for a plain-text message.
        pub html: String,
        pub text: String,
        pub sign: bool,
        pub encrypt: bool,
        /// Reminds the person if nobody has answered by then.
        #[serde(default)]
        pub follow_up_at: Option<i64>,
    }
}

impl DraftContent {
    pub fn recipients(&self) -> impl Iterator<Item = &Address> {
        self.to.iter().chain(&self.cc).chain(&self.bcc)
    }

    pub fn validate_for_sending(&self) -> Result<(), ValidationError> {
        if self.recipients().next().is_none() {
            return Err(ValidationError::NoRecipients);
        }
        self.recipients().try_for_each(Address::validate)?;
        if self.subject.contains(char::is_control) {
            return Err(ValidationError::ControlCharacter("subject"));
        }
        Ok(())
    }
}

entity! {
    #[derive(Eq)]
    pub struct Draft {
        pub id: DraftId,
        pub account_id: AccountId,
        pub kind: ComposeKind,
        /// The message being answered or forwarded.
        pub source_id: Option<MessageId>,
        pub content: DraftContent,
        pub attachments: Vec<DraftAttachment>,
        pub state: DraftState,
        pub error: Option<String>,
        pub send_at: Option<i64>,
        pub updated_at: i64,
    }
}
