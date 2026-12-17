use crate::{AccountId, Category, ContactId, LabelId, MailboxId, RuleId, ValidationError};

entity! {
    #[derive(Eq)]
    pub struct Label {
        pub id: LabelId,
        pub name: String,
        /// Stored on servers that support keywords.
        pub keyword: String,
    }
}

/// Turns a label name into an IMAP and JMAP keyword.
pub fn keyword_for(name: &str) -> String {
    let safe: String = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
        .collect();
    let distinct = !name.trim().to_lowercase().is_ascii();
    if distinct {
        // Two names in another script would otherwise both become underscores.
        let hash =
            name.trim().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            });
        format!("{safe}_{hash:x}")
    } else {
        safe
    }
}

entity! {
    #[derive(Eq)]
    pub struct Contact {
        pub id: ContactId,
        pub name: String,
        pub emails: Vec<String>,
        pub notes: String,
    }
}

impl Contact {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.emails.is_empty() {
            return Err(ValidationError::Empty("email address"));
        }
        self.emails
            .iter()
            .try_for_each(|email| crate::Address::new(self.name.clone(), email.clone()).validate())
    }
}

stored_enum!(RuleField {
    From = "from",
    To = "to",
    Subject = "subject",
    Body = "body",
    /// The names of attached files.
    FileName = "fileName",
    /// `yes` or `no`.
    Attachment = "attachment",
    /// In megabytes.
    Size = "size",
    /// `YYYY-MM-DD`, compared with the day of arrival in UTC.
    Date = "date",
    Category = "category",
});
stored_enum!(RuleTest {
    Contains = "contains",
    NotContains = "notContains",
    Is = "is",
    /// Larger, or later.
    Over = "over",
    /// Smaller, or earlier.
    Under = "under",
});

impl RuleField {
    /// The tests that make sense for this field.
    pub const fn tests(self) -> &'static [RuleTest] {
        match self {
            Self::From | Self::To | Self::Subject | Self::Body | Self::FileName => {
                &[RuleTest::Contains, RuleTest::NotContains, RuleTest::Is]
            }
            Self::Attachment | Self::Category => &[RuleTest::Is],
            Self::Size | Self::Date => &[RuleTest::Over, RuleTest::Under],
        }
    }
}

entity! {
    #[derive(Eq)]
    pub struct RuleCondition {
        pub field: RuleField,
        pub test: RuleTest,
        pub value: String,
    }
}

impl RuleCondition {
    pub fn validate(&self) -> Result<(), ValidationError> {
        let value = self.value.trim();
        let readable = match self.field {
            RuleField::Attachment => matches!(value, "yes" | "no"),
            RuleField::Category => Category::parse(value).is_some(),
            RuleField::Size => value.parse::<u32>().is_ok(),
            RuleField::Date => day(value).is_some(),
            _ => !value.is_empty(),
        };
        if !readable || !self.field.tests().contains(&self.test) {
            return Err(ValidationError::Empty("rule condition"));
        }
        Ok(())
    }

    fn matches(&self, message: &RuleSubject<'_>) -> bool {
        let value = self.value.trim().to_lowercase();
        let compare = |found: i64, limit: Option<i64>| {
            limit.is_some_and(|limit| match self.test {
                RuleTest::Over => found > limit,
                _ => found < limit,
            })
        };
        let text = match self.field {
            RuleField::From => message.from,
            RuleField::To => message.to,
            RuleField::Subject => message.subject,
            RuleField::Body => message.body,
            RuleField::FileName => message.file_names,
            RuleField::Attachment => return (value == "yes") == message.has_attachments,
            RuleField::Category => {
                return message.category.is_some_and(|category| category.as_str() == value);
            }
            RuleField::Size => {
                let limit = value.parse::<i64>().ok().map(|size| size * 1_000_000);
                return compare(i64::try_from(message.size).unwrap_or(i64::MAX), limit);
            }
            RuleField::Date => {
                return compare(message.received_at.div_euclid(86_400_000), day(&value));
            }
        }
        .to_lowercase();
        match self.test {
            RuleTest::Contains => text.contains(&value),
            RuleTest::NotContains => !text.contains(&value),
            // Address fields read `Name <a@b.c>, …`, so compare with each address as well.
            _ => {
                text.trim() == value
                    || text.split(',').any(|one| {
                        one.trim() == value || one.trim().ends_with(&format!("<{value}>"))
                    })
            }
        }
    }
}

/// Days since 1970 of a `YYYY-MM-DD` date.
fn day(text: &str) -> Option<i64> {
    let mut parts = text.splitn(3, '-').map(|part| part.parse::<i64>().ok());
    crate::days_from_civil(parts.next()??, parts.next()??, parts.next()??)
}

entity! {
    #[derive(Eq)]
    #[serde(tag = "type", rename_all_fields = "camelCase")]
    pub enum RuleAction {
        MarkRead,
        Star,
        Archive,
        Trash,
        Move { mailbox_id: MailboxId },
        Label { label_id: LabelId },
        SetPriority { on: bool },
        SetCategory { category: Category },
        /// Reminds the person to answer, this many days after the message arrived.
        FollowUp { days: u16 },
        /// The message arrives without a notification.
        Silence,
    }
}

entity! {
    /// Runs in VELORA when a message arrives in an inbox. Servers know nothing about it.
    #[derive(Eq)]
    pub struct Rule {
        pub id: RuleId,
        pub name: String,
        pub enabled: bool,
        /// Limits the rule to one account.
        pub account_id: Option<AccountId>,
        /// Every condition must match, rather than any.
        pub match_all: bool,
        pub conditions: Vec<RuleCondition>,
        pub actions: Vec<RuleAction>,
        /// Rules further down do not see a message that matched this one.
        #[serde(default)]
        pub stop: bool,
    }
}

/// The parts of a message that rules look at.
pub struct RuleSubject<'a> {
    pub account_id: &'a AccountId,
    pub from: &'a str,
    pub to: &'a str,
    pub subject: &'a str,
    pub body: &'a str,
    pub file_names: &'a str,
    pub has_attachments: bool,
    pub size: u64,
    pub received_at: i64,
    pub category: Option<Category>,
}

impl Rule {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.name.trim().is_empty() {
            return Err(ValidationError::Empty("rule name"));
        }
        if self.conditions.is_empty() {
            return Err(ValidationError::Empty("rule condition"));
        }
        self.conditions.iter().try_for_each(RuleCondition::validate)?;
        let usable = |action: &RuleAction| match action {
            RuleAction::FollowUp { days } => (1..=365).contains(days),
            _ => true,
        };
        if self.actions.is_empty() || !self.actions.iter().all(usable) {
            return Err(ValidationError::Empty("rule action"));
        }
        Ok(())
    }

    /// Whether the rule can only be tested once the whole message is here.
    pub fn needs_body(&self) -> bool {
        self.conditions.iter().any(|condition| {
            matches!(condition.field, RuleField::Body | RuleField::FileName | RuleField::Attachment)
        })
    }

    /// Whether an enabled rule applies to a message.
    pub fn matches(&self, message: &RuleSubject<'_>) -> bool {
        self.enabled && self.describes(message)
    }

    /// Whether the conditions fit, also for a rule that is switched off.
    pub fn describes(&self, message: &RuleSubject<'_>) -> bool {
        if self.account_id.as_ref().is_some_and(|id| id != message.account_id) {
            return false;
        }
        let mut conditions = self.conditions.iter();
        if self.match_all {
            conditions.all(|condition| condition.matches(message))
        } else {
            conditions.any(|condition| condition.matches(message))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(match_all: bool, conditions: &[(RuleField, RuleTest, &str)]) -> Rule {
        Rule {
            id: RuleId::new(),
            name: "r".into(),
            enabled: true,
            account_id: None,
            match_all,
            conditions: conditions
                .iter()
                .map(|&(field, test, value)| RuleCondition { field, test, value: value.into() })
                .collect(),
            actions: vec![RuleAction::MarkRead],
            stop: false,
        }
    }

    #[test]
    fn rules_look_at_files_sizes_dates_and_kinds() {
        let account = AccountId::new();
        let message = RuleSubject {
            account_id: &account,
            from: "",
            to: "",
            subject: "",
            body: "",
            file_names: "plan.pdf, photo.png",
            has_attachments: true,
            size: 6_000_000,
            received_at: 1_772_355_600_000, // 2026-03-01
            category: Some(Category::Travel),
        };
        for (field, test, value, wanted) in [
            (RuleField::FileName, RuleTest::Contains, ".PDF", true),
            (RuleField::Attachment, RuleTest::Is, "no", false),
            (RuleField::Size, RuleTest::Over, "5", true),
            (RuleField::Size, RuleTest::Under, "5", false),
            (RuleField::Date, RuleTest::Over, "2026-02-28", true),
            (RuleField::Date, RuleTest::Under, "2026-03-01", false),
            (RuleField::Category, RuleTest::Is, "travel", true),
        ] {
            let rule = rule(true, &[(field, test, value)]);
            rule.validate().unwrap();
            assert_eq!(rule.matches(&message), wanted, "{field:?} {value}");
        }
        assert!(rule(true, &[(RuleField::Size, RuleTest::Contains, "5")]).validate().is_err());
        assert!(rule(true, &[(RuleField::Date, RuleTest::Over, "soon")]).validate().is_err());
    }

    #[test]
    fn rules_match_case_insensitively_and_respect_any_and_all() {
        let account = AccountId::new();
        let message = RuleSubject {
            account_id: &account,
            from: "Fenwick Print <accounts@fenwick.example>",
            to: "me@x.example",
            subject: "Invoice 2207",
            body: "",
            file_names: "",
            has_attachments: false,
            size: 0,
            received_at: 0,
            category: None,
        };
        use RuleField::{From, Subject};
        use RuleTest::{Contains, Is, NotContains};
        assert!(
            rule(true, &[(From, Is, "ACCOUNTS@fenwick.example"), (Subject, Contains, "invoice")])
                .matches(&message)
        );
        assert!(!rule(true, &[(From, Is, "fenwick.example")]).matches(&message));
        assert!(
            !rule(true, &[(Subject, Contains, "invoice"), (Subject, NotContains, "2207")])
                .matches(&message)
        );
        assert!(
            rule(false, &[(Subject, Contains, "nope"), (Subject, Contains, "2207")])
                .matches(&message)
        );
        let other = Rule {
            account_id: Some(AccountId::new()),
            ..rule(false, &[(Subject, Contains, "2207")])
        };
        assert!(!other.matches(&message));
    }

    #[test]
    fn keywords_are_valid_atoms_and_distinct() {
        assert_eq!(keyword_for(" To Do! "), "to_do_");
        assert_ne!(keyword_for("日本"), keyword_for("中国"));
        assert!(keyword_for("日本").is_ascii());
    }
}
