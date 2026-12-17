use crate::{AccountId, Category, LabelId, MailboxId, MailboxRole, MessageId, MessageSummary};

entity! {
    /// Which messages a list shows.
    #[derive(Eq)]
    #[serde(tag = "kind", rename_all_fields = "camelCase")]
    pub enum MailView {
        /// The mailboxes with this role in all accounts.
        Unified { role: MailboxRole },
        Mailbox { mailbox_id: MailboxId },
        Starred,
        Snoozed,
        /// Messages in the inboxes that matter most, with the reason stored on each.
        Priority,
        /// Messages of one kind in the inboxes.
        Category { category: Category },
        Label { label_id: LabelId },
        /// All mail except junk and trash.
        Everything { account_id: Option<AccountId> },
    }
}

stored_enum!(ListFilter { All = "all", Unread = "unread", Attachments = "attachments" });

entity! {
    #[derive(Eq)]
    pub struct ListRequest {
        pub view: MailView,
        pub filter: ListFilter,
        /// Words plus operators such as `from:ann` or `has:attachment`.
        pub query: String,
        /// Continues after this message.
        pub after: Option<ListCursor>,
        pub limit: u32,
    }
}

entity! {
    #[derive(Eq)]
    pub struct ListCursor {
        pub received_at: i64,
        pub id: MessageId,
    }
}

entity! {
    #[derive(Eq)]
    pub struct MessagePage {
        pub messages: Vec<MessageSummary>,
        pub next: Option<ListCursor>,
    }
}

/// A parsed search box.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SearchQuery {
    pub words: Vec<String>,
    pub from: Vec<String>,
    pub to: Vec<String>,
    pub subject: Vec<String>,
    pub attachment: bool,
    pub read: Option<bool>,
    pub starred: Option<bool>,
    /// Inclusive start, in milliseconds.
    pub after: Option<i64>,
    /// Exclusive end, in milliseconds.
    pub before: Option<i64>,
    pub account: Option<String>,
    pub mailbox: Option<String>,
    pub label: Vec<String>,
    pub category: Option<Category>,
    pub priority: bool,
    pub snoozed: bool,
    pub file_name: Vec<String>,
    /// In bytes.
    pub larger: Option<i64>,
    pub smaller: Option<i64>,
}

impl SearchQuery {
    /// Never fails: anything that is not a known operator is searched for as text.
    pub fn parse(input: &str) -> Self {
        let mut query = Self::default();
        for token in tokens(input) {
            let Some((key, value)) = token.split_once(':').filter(|(_, value)| !value.is_empty())
            else {
                query.words.push(token);
                continue;
            };
            let value = value.to_owned();
            match key.to_lowercase().as_str() {
                "from" => query.from.push(value),
                "to" => query.to.push(value),
                "subject" => query.subject.push(value),
                "in" => query.mailbox = Some(value),
                "account" => query.account = Some(value),
                "has" if value.starts_with("attach") || value == "file" => query.attachment = true,
                "is" if value == "read" => query.read = Some(true),
                "is" if value == "unread" => query.read = Some(false),
                "is" if value == "starred" => query.starred = Some(true),
                "is" if value == "priority" => query.priority = true,
                "is" if value == "snoozed" => query.snoozed = true,
                "label" => query.label.push(value),
                "category" if Category::parse(&value.to_lowercase()).is_some() => {
                    query.category = Category::parse(&value.to_lowercase());
                }
                "filename" => query.file_name.push(value),
                "larger" if bytes(&value).is_some() => query.larger = bytes(&value),
                "smaller" if bytes(&value).is_some() => query.smaller = bytes(&value),
                "after" if day_ms(&value).is_some() => query.after = day_ms(&value),
                "before" if day_ms(&value).is_some() => query.before = day_ms(&value),
                _ => query.words.push(token),
            }
        }
        query
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The FTS5 expression for the text parts. Every term is quoted, so input cannot inject syntax.
    pub fn fts_expression(&self) -> Option<String> {
        let term = |text: &String| format!("\"{}\"*", text.replace('"', "\"\""));
        let scoped = |column: &str, terms: &[String]| {
            terms.iter().map(|text| format!("{column} : {}", term(text))).collect::<Vec<_>>()
        };
        let mut parts: Vec<String> = self.words.iter().map(term).collect();
        parts.extend(scoped("sender", &self.from));
        parts.extend(scoped("recipients", &self.to));
        parts.extend(scoped("subject", &self.subject));
        parts.retain(|part| part.chars().any(char::is_alphanumeric));
        (!parts.is_empty()).then(|| parts.join(" AND "))
    }
}

/// Splits on spaces, keeping quoted phrases together, including in `subject:"two words"`.
fn tokens(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for c in input.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => tokens.push(std::mem::take(&mut current)),
            c => current.push(c),
        }
    }
    tokens.push(current);
    tokens.retain(|token| !token.is_empty());
    tokens
}

/// A size such as `500k` or `10mb`. A bare number counts megabytes.
fn bytes(text: &str) -> Option<i64> {
    let text = text.to_lowercase();
    let digits = text.trim_end_matches(char::is_alphabetic);
    let unit = match &text[digits.len()..] {
        "k" | "kb" => 1_000,
        "" | "m" | "mb" => 1_000_000,
        "g" | "gb" => 1_000_000_000,
        _ => return None,
    };
    digits.parse::<i64>().ok()?.checked_mul(unit)
}

/// Midnight UTC at the start of a `YYYY-MM-DD` day, or a moment in milliseconds. The interface
/// sends moments, because only it knows when a day starts for the person.
fn day_ms(text: &str) -> Option<i64> {
    if text.len() > 10 && text.bytes().all(|byte| byte.is_ascii_digit()) {
        return text.parse().ok();
    }
    let mut parts = text.splitn(3, '-').map(str::parse::<i64>);
    let (year, month, day) = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?);
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    days_from_civil(year, month, day).map(|days| days * 86_400_000)
}

/// Days from 1970-01-01 to a date of the Gregorian calendar, for years from 0 on.
pub fn days_from_civil(year: i64, month: i64, day: i64) -> Option<i64> {
    if year < 0 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Howard Hinnant's days-from-civil algorithm.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y / 400;
    let year_of_era = y - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    Some(era * 146_097 + day_of_era - 719_468)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_operators_phrases_and_plain_words() {
        let q = SearchQuery::parse(
            r#"lamp from:ann subject:"two words" is:unread has:attachment after:2026-03-01 10:30"#,
        );
        assert_eq!(q.words, ["lamp", "10:30"]);
        assert_eq!((q.from, q.subject), (vec!["ann".to_owned()], vec!["two words".to_owned()]));
        assert_eq!((q.read, q.attachment, q.after), (Some(false), true, Some(1_772_323_200_000)));
    }

    #[test]
    fn parses_places_sizes_and_moments() {
        let q = SearchQuery::parse(
            "label:\"to do\" category:travel is:priority filename:plan larger:5mb smaller:x after:1772323200000",
        );
        assert_eq!((q.label, q.file_name), (vec!["to do".to_owned()], vec!["plan".to_owned()]));
        assert_eq!((q.category, q.priority), (Some(Category::Travel), true));
        assert_eq!(
            (q.larger, q.smaller, q.after),
            (Some(5_000_000), None, Some(1_772_323_200_000))
        );
        assert_eq!(q.words, ["smaller:x"]);
    }

    #[test]
    fn expressions_cannot_inject_fts_syntax() {
        let q = SearchQuery::parse("OR body:x* a\"b NEAR(");
        let fts = q.fts_expression().unwrap();
        assert_eq!(fts, r#""OR"* AND "body:x*"* AND "ab NEAR("*"#);
        assert_eq!(SearchQuery::parse("***").fts_expression(), None);
    }
}
