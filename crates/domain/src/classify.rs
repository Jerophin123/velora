//! Sorting messages by rules that can be explained. Nothing here learns, guesses in secret or asks
//! a service: the same message and the same preferences always give the same answer and reason.

use crate::Address;

stored_enum!(
    /// What kind of mail a message is.
    Category {
        People = "people",
        Work = "work",
        Notifications = "notifications",
        Newsletters = "newsletters",
        Transactions = "transactions",
        Travel = "travel",
        Other = "other",
        Spam = "spam",
    }
);

/// The headers that [`ListInfo::read`] looks at. Sessions ask the server for these.
pub const SORTING_HEADERS: &[&str] = &[
    "List-Id",
    "List-Unsubscribe",
    "Precedence",
    "Auto-Submitted",
    "Importance",
    "X-Priority",
    "Feedback-ID",
    "X-SES-Outgoing",
    "X-SG-EID",
    "X-Mailgun-Sid",
    "X-Auto-Response-Suppress",
    "X-Spam-Flag",
    "X-Spam-Status",
    "X-Spam",
    "X-CMAE-Score",
    "X-MS-Exchange-Organization-SCL",
    "X-Forefront-Antispam-Report",
    "Authentication-Results",
];

/// Tells messages that are spam because of where they are from those that look like it.
pub const IN_JUNK_REASON: &str = "It is in the spam mailbox.";

/// Programs and sending services add these. Mail programs for people do not.
const SERVICE_HEADERS: &[&str] =
    &["Feedback-ID", "X-SES-Outgoing", "X-SG-EID", "X-Mailgun-Sid", "X-Auto-Response-Suppress"];

/// What the headers say about a message that was sent to many people or by a machine.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ListInfo {
    pub list_id: Option<String>,
    /// Web and mail addresses from List-Unsubscribe.
    pub unsubscribe: Vec<String>,
    /// Sent in bulk, according to the Precedence header.
    pub bulk: bool,
    /// Written by a machine in answer to something, according to Auto-Submitted.
    pub automatic: bool,
    /// The sender marked it as important.
    pub important: bool,
    /// A program or a sending service sent it, not a mail program.
    pub service: bool,
    /// The mail server took it for spam.
    pub spam: bool,
    /// The domain of the sender asks for a check of its mail, and this message failed it.
    pub unverified: bool,
}

impl ListInfo {
    /// `header` returns the raw value of a header.
    pub fn read(header: impl Fn(&str) -> Option<String>) -> Self {
        let value = |name| {
            let raw = header(name).unwrap_or_default();
            raw.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let is = |name, starts: &[&str]| {
            let value = value(name).to_lowercase();
            starts.iter().any(|start| value.starts_with(start))
        };
        let id = value("List-Id");
        Self {
            list_id: (!id.is_empty()).then_some(id),
            unsubscribe: Self::unsubscribe_links(&value("List-Unsubscribe")),
            bulk: is("Precedence", &["bulk", "list", "junk"]),
            automatic: is("Auto-Submitted", &["auto-"]),
            important: is("Importance", &["high"]) || is("X-Priority", &["1", "2"]),
            service: SERVICE_HEADERS.iter().any(|name| !value(name).is_empty()),
            spam: is("X-Spam-Flag", &["yes"])
                || is("X-Spam-Status", &["yes"])
                || is("X-Spam", &["yes", "spam"])
                // Cloudmark gives 0 to what is fine and 100 to what is not.
                || value("X-CMAE-Score").parse::<f32>().is_ok_and(|score| score >= 95.0)
                || is("X-MS-Exchange-Organization-SCL", &["5", "6", "7", "8", "9"])
                || value("X-Forefront-Antispam-Report")
                    .split(';')
                    .filter_map(|part| part.trim().strip_prefix("SCL:"))
                    .any(|level| level.parse::<i8>().is_ok_and(|level| level >= 5)),
            // The first one is from the server that received it. Others may be made up.
            unverified: value("Authentication-Results").to_lowercase().contains("dmarc=fail"),
        }
    }

    /// Reads List-Unsubscribe. Only web pages over HTTPS or HTTP and mail addresses are kept.
    pub fn unsubscribe_links(header: &str) -> Vec<String> {
        header
            .split('<')
            .skip(1)
            .filter_map(|part| part.split_once('>').map(|(link, _)| link))
            .map(|link| link.chars().filter(|c| !c.is_whitespace()).collect::<String>())
            .filter(|link| {
                let lower = link.to_lowercase();
                ["https://", "http://", "mailto:"].iter().any(|scheme| lower.starts_with(scheme))
            })
            .collect()
    }

    fn many(&self) -> bool {
        self.bulk || self.list_id.is_some() || !self.unsubscribe.is_empty()
    }
}

entity! {
    /// What the person decided about a sender.
    #[derive(Eq)]
    pub struct SenderPreference {
        pub email: String,
        pub category: Option<Category>,
        /// Always or never a priority. `None` leaves it to the signals.
        pub priority: Option<bool>,
        /// Signs of spam do not count for this sender.
        pub not_spam: bool,
    }
}

/// Which signals may make a message a priority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrioritySignals {
    /// Someone in the contacts.
    pub contacts: bool,
    /// Someone the person writes to, or an answer in a conversation they take part in.
    pub conversations: bool,
    /// The sender marked the message as important, and is known.
    pub marked: bool,
}

impl Default for PrioritySignals {
    fn default() -> Self {
        Self { contacts: true, conversations: true, marked: true }
    }
}

/// Everything the decision is based on.
#[derive(Debug, Clone, Default)]
pub struct Evidence {
    pub from: Address,
    pub subject: String,
    pub list: ListInfo,
    /// The address of the account that received the message.
    pub own_email: String,
    pub preference: Option<SenderPreference>,
    pub is_contact: bool,
    /// How many messages the person has sent to this address.
    pub written_to: u32,
    /// The person wrote an earlier message of this conversation.
    pub own_conversation: bool,
    /// The message is in a spam mailbox.
    pub in_junk: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    pub category: Category,
    /// Shown to the person.
    pub category_reason: String,
    pub priority: bool,
    pub priority_reason: String,
}

/// Addresses at these domains say nothing about where someone works.
const PUBLIC_DOMAINS: &[&str] = &[
    "gmail.com",
    "googlemail.com",
    "outlook.com",
    "hotmail.com",
    "live.com",
    "msn.com",
    "yahoo.com",
    "ymail.com",
    "icloud.com",
    "me.com",
    "mac.com",
    "aol.com",
    "gmx.com",
    "gmx.de",
    "gmx.net",
    "web.de",
    "mail.com",
    "proton.me",
    "protonmail.com",
    "fastmail.com",
    "zoho.com",
    "yandex.com",
    "mail.ru",
    "qq.com",
    "163.com",
    "rediffmail.com",
    "localhost",
];

const TRAVEL: &[&str] = &[
    "itinerary",
    "boarding pass",
    "flight",
    "flights",
    "e-ticket",
    "check-in",
    "check in for",
    "hotel",
    "your trip",
    "your flight",
    "travel booking",
    "train ticket",
    "car rental",
    "reservation confirmed",
    "booking confirmation",
    "booking confirmed",
];

const TRANSACTIONS: &[&str] = &[
    "invoice",
    "invoices",
    "receipt",
    "payment",
    "payments",
    "order confirmation",
    "order confirmed",
    "your order",
    "order #",
    "has shipped",
    "been shipped",
    "shipping confirmation",
    "out for delivery",
    "delivered",
    "delivery",
    "refund",
    "statement",
    "transaction",
    "purchase",
    "subscription renewal",
    "bill is",
    "your bill",
];

const CODES: &[&str] = &[
    "verification code",
    "security code",
    "sign-in",
    "signin",
    "login",
    "log-in",
    "password",
    "one-time",
    "verify your",
    "confirm your email",
    "security alert",
];

/// Names in front of the @ that belong to machines.
const MACHINES: &[&str] = &[
    "noreply",
    "no-reply",
    "no_reply",
    "donotreply",
    "do-not-reply",
    "notification",
    "alert",
    "mailer-daemon",
    "postmaster",
    "automated",
    "robot",
    "bot@",
    "system@",
    "updates@",
];

/// Names in front of the @ that belong to a desk or a product, not to one person.
const DESKS: &[&str] = &[
    "account",
    "accounts",
    "admin",
    "billing",
    "community",
    "contact",
    "events",
    "feedback",
    "hello",
    "help",
    "helpdesk",
    "hi",
    "info",
    "mail",
    "marketing",
    "news",
    "newsletter",
    "newsletters",
    "offers",
    "office",
    "sales",
    "security",
    "service",
    "support",
    "team",
    "usergroups",
    "webmaster",
    "website",
    "welcome",
];

/// First parts of domains that only send mail, such as `mg.example.com`.
const SENDING_DOMAINS: &[&str] = &[
    "calendar",
    "communication",
    "communications",
    "e",
    "em",
    "email",
    "info",
    "mail",
    "mailer",
    "marketing",
    "mg",
    "news",
    "newsletter",
    "notifications",
    "notify",
    "send",
    "updates",
];

/// Names that swindlers borrow. Their real mail comes from a domain with the name in it.
const BORROWED: &[&str] = &[
    "amazon",
    "apple",
    "coinbase",
    "dhl",
    "docusign",
    "facebook",
    "fedex",
    "google",
    "instagram",
    "microsoft",
    "netflix",
    "paypal",
    "whatsapp",
];
/// What follows a borrowed name. Anything else, such as "Apple Growers", is left alone.
const BORROWED_WITH: &[&str] = &[
    "account",
    "accounts",
    "alert",
    "billing",
    "center",
    "centre",
    "customer",
    "help",
    "helpdesk",
    "id",
    "inc",
    "notification",
    "pay",
    "security",
    "service",
    "services",
    "support",
    "team",
];

/// What no honest stranger writes in a subject.
const BAIT: &[&str] = &[
    "you have won",
    "you've won",
    "you are a winner",
    "claim your prize",
    "claim your reward",
    "claim your bitcoin",
    "lottery winner",
    "unclaimed inheritance",
    "inheritance fund",
    "next of kin",
    "double your bitcoin",
    "crypto giveaway",
    "guaranteed loan",
    "make money fast",
    "work from home and earn",
    "cheap viagra",
    "casino bonus",
    "i recorded you",
    "your mailbox will be deactivated",
];

fn contains<'a>(text: &str, words: &[&'a str]) -> Option<&'a str> {
    words.iter().copied().find(|word| text.contains(word))
}

/// Like [`contains`], but not inside of longer words.
fn mentions<'a>(text: &str, words: &[&'a str]) -> Option<&'a str> {
    words.iter().copied().find(|word| {
        text.match_indices(word).any(|(at, found)| {
            let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
            edge(text[..at].chars().next_back()) && edge(text[at + found.len()..].chars().next())
        })
    })
}

fn domain(email: &str) -> &str {
    email.rsplit_once('@').map_or("", |(_, domain)| domain)
}

impl Evidence {
    pub fn classify(&self, signals: PrioritySignals) -> Classification {
        let (category, category_reason) = self.category();
        let priority_reason = self.priority(category, signals);
        Classification {
            category,
            category_reason,
            priority: priority_reason.is_some(),
            priority_reason: priority_reason.unwrap_or_default(),
        }
    }

    /// Someone the person knows, whatever the headers say.
    const fn known(&self) -> bool {
        self.is_contact || self.written_to > 0 || self.own_conversation
    }

    /// Why this is taken for spam.
    fn spam(&self, email: &str, subject: &str) -> Option<String> {
        if self.in_junk {
            return Some(IN_JUNK_REASON.into());
        }
        if self.known() || self.preference.as_ref().is_some_and(|known| known.not_spam) {
            return None;
        }
        if self.list.spam || subject.starts_with("[spam]") || subject.starts_with("***spam***") {
            return Some("Your mail server marked it as spam.".into());
        }
        // Mailing lists change messages on the way, which breaks the check.
        if self.list.unverified && self.list.list_id.is_none() {
            return Some("It does not come from where the sender’s address says.".into());
        }
        let theirs = domain(email);
        let name = self.from.name.to_lowercase();
        let shown = name.split_whitespace().find_map(|word| {
            let word = word.trim_matches(|c: char| !c.is_alphanumeric());
            word.split_once('@').map(|(_, shown)| shown).filter(|shown| shown.contains('.'))
        });
        if let Some(shown) = shown.filter(|_| self.list.list_id.is_none()) {
            let same = |a: &str, b: &str| a == b || a.ends_with(&format!(".{b}"));
            if !same(theirs, shown) && !same(shown, theirs) {
                return Some(format!(
                    "The name shows an address at {shown}, but it is from {theirs}."
                ));
            }
        }
        let mut words = name.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty());
        if let Some(brand) = words.next().and_then(|word| BORROWED.iter().find(|b| **b == word))
            && words.all(|word| BORROWED_WITH.contains(&word))
            && !theirs.contains(brand)
        {
            return Some(format!("It calls itself “{}”, but it is from {theirs}.", self.from.name));
        }
        mentions(&subject.replace('’', "'"), BAIT)
            .map(|bait| format!("A stranger writes “{bait}” in the subject."))
    }

    fn category(&self) -> (Category, String) {
        if let Some(category) = self.preference.as_ref().and_then(|known| known.category) {
            let reason = match category {
                Category::Spam => "You marked this sender as spam.",
                _ => "You chose this for the sender.",
            };
            return (category, reason.into());
        }
        let email = self.from.email.to_lowercase();
        let subject = self.subject.to_lowercase();
        if let Some(reason) = self.spam(&email, &subject) {
            return (Category::Spam, reason);
        }
        if email.is_empty() {
            return (Category::Other, "The message names no sender.".into());
        }
        let (local, theirs) = (email.split('@').next().unwrap_or_default(), domain(&email));
        let public = PUBLIC_DOMAINS.contains(&theirs);
        let machine = contains(&email, MACHINES).is_some() || self.list.automatic;
        let many = self.list.many();
        let known = self.is_contact || self.written_to > 0;
        let own = domain(&self.own_email).to_lowercase();
        let colleague = !own.is_empty() && own == theirs && !public;

        // Someone who is known to be a person can write about invoices and flights as well.
        if (machine || many || !known) && !self.own_conversation {
            if let Some(word) =
                mentions(&subject, CODES).filter(|_| machine || many || self.list.service)
            {
                return (
                    Category::Notifications,
                    format!("The subject mentions “{word}” and it was sent automatically."),
                );
            }
            // Mail about projects and tickets has an identifier of its list, and such words in its
            // subject are about the project. A report about delivery is not a parcel.
            let about_work = self.list.list_id.is_some() && self.list.unsubscribe.is_empty()
                || email.contains("notification")
                || local == "postmaster"
                || local == "mailer-daemon";
            if !about_work {
                if let Some(word) = mentions(&subject, TRAVEL).filter(|_| machine || many) {
                    return (Category::Travel, format!("The subject mentions “{word}”."));
                }
                if let Some(word) = mentions(&subject, TRANSACTIONS) {
                    return (Category::Transactions, format!("The subject mentions “{word}”."));
                }
            }
        }
        if self.list.automatic {
            return (Category::Notifications, "A machine wrote this message.".into());
        }
        // Services let people unsubscribe from notifications too, so the address decides first.
        if email.contains("notification") || email.contains("alert") {
            return (Category::Notifications, "The sender’s address is for notifications.".into());
        }
        if !self.list.unsubscribe.is_empty() {
            return (Category::Newsletters, "It offers a way to unsubscribe.".into());
        }
        if many {
            return (Category::Newsletters, "It was sent to a mailing list.".into());
        }
        if machine {
            return (Category::Notifications, "The sender does not accept answers.".into());
        }
        if colleague {
            return (Category::Work, format!("The sender is at {own}, like you."));
        }
        if !known && !self.own_conversation && !public {
            if matches!(local, "news" | "newsletter" | "newsletters" | "marketing" | "offers") {
                return (
                    Category::Newsletters,
                    format!("The address {local}@ is used for newsletters."),
                );
            }
            if self.list.service {
                return (Category::Notifications, "A program or a sending service sent it.".into());
            }
            // `gitlab@mg.gitlab.com` writes for GitLab, and `team@` for all of them.
            let labels: Vec<&str> = theirs.split('.').collect();
            let company = labels.len().checked_sub(2).map_or("", |at| labels[at]);
            let part = |word: &str| local.split(['-', '_', '.', '+']).any(|one| one == word);
            if DESKS.contains(&local)
                || part("team")
                || (company.len() > 2 && part(company))
                || (labels.len() > 2 && SENDING_DOMAINS.contains(&labels[0]))
            {
                return (
                    Category::Notifications,
                    "The address belongs to an organisation, not to one person.".into(),
                );
            }
        }
        let reason = if self.is_contact {
            "The sender is in your contacts."
        } else if self.written_to > 0 {
            "You have written to the sender."
        } else {
            "It looks like a person wrote it: no mailing list and an address that accepts answers."
        };
        (Category::People, reason.into())
    }

    fn priority(&self, category: Category, signals: PrioritySignals) -> Option<String> {
        match self.preference.as_ref().and_then(|known| known.priority) {
            Some(true) => return Some("You chose to prioritise this sender.".into()),
            Some(false) => return None,
            None => {}
        }
        if !matches!(category, Category::People | Category::Work) || self.list.many() {
            return None;
        }
        if signals.conversations && self.own_conversation {
            return Some("It continues a conversation you take part in.".into());
        }
        if signals.contacts && self.is_contact {
            return Some("The sender is in your contacts.".into());
        }
        if signals.conversations && self.written_to >= 2 {
            return Some(format!("You have written to the sender {} times.", self.written_to));
        }
        // Anyone can mark anything as important, so this counts only for someone known.
        (signals.marked && self.list.important && self.written_to > 0)
            .then(|| "The sender marked it as important.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from(email: &str, subject: &str) -> Evidence {
        Evidence {
            from: Address::new("", email),
            subject: subject.into(),
            own_email: "ann@studio.example".into(),
            ..Evidence::default()
        }
    }

    fn category(evidence: &Evidence) -> Category {
        evidence.classify(PrioritySignals::default()).category
    }

    #[test]
    fn mail_is_sorted_by_what_can_be_seen() {
        let list =
            ListInfo { unsubscribe: vec!["https://x.example/u".into()], ..Default::default() };
        let newsletter = Evidence { list: list.clone(), ..from("hello@paper.example", "Issue 12") };
        assert_eq!(category(&newsletter), Category::Newsletters);
        let order = Evidence { list, ..from("shop@paper.example", "Your order has shipped") };
        assert_eq!(category(&order), Category::Transactions);
        for (email, subject, wanted) in [
            ("bo@friend.example", "Lunch on Thursday?", Category::People),
            ("cy@studio.example", "Lamp drawings", Category::Work),
            ("noreply@git.example", "A build finished", Category::Notifications),
            ("no-reply@rail.example", "Your boarding pass", Category::Travel),
            ("no-reply@bank.example", "Your verification code", Category::Notifications),
            ("billing@host.example", "Invoice 2207", Category::Transactions),
            ("", "Nothing", Category::Other),
        ] {
            assert_eq!(category(&from(email, subject)), wanted, "{email} {subject}");
        }
    }

    #[test]
    fn organisations_are_not_people_and_projects_are_not_parcels() {
        let project = ListInfo { list_id: Some("<app.github.com>".into()), ..Default::default() };
        let pull = Evidence { list: project, ..from("ann@github.example", "Retry delivery (#12)") };
        assert_eq!(category(&pull), Category::Newsletters);
        for (email, subject, wanted) in [
            ("notifications@github.example", "Fix check-in delivery", Category::Notifications),
            ("gitlab@mg.gitlab.example", "Pipeline passed", Category::Notifications),
            ("postman-team@email.postman.example", "What is new", Category::Notifications),
            ("support@luma.example", "Your event", Category::Notifications),
            ("news@paper.example", "Issue 12", Category::Newsletters),
            ("mailer-daemon@host.example", "Mail could not be delivered", Category::Notifications),
            ("bo@friend.example", "Inflight magazines and undelivered post", Category::People),
            ("support@gmail.com", "Hello", Category::People),
            ("info@studio.example", "Keys", Category::Work),
        ] {
            assert_eq!(category(&from(email, subject)), wanted, "{email} {subject}");
        }
        let service = ListInfo { service: true, ..Default::default() };
        let sent = Evidence { list: service.clone(), ..from("dx@render.example", "Your service") };
        assert_eq!(category(&sent), Category::Notifications);
        let known = Evidence { list: service, written_to: 1, ..from("bo@friend.example", "Hi") };
        assert_eq!(category(&known), Category::People);
    }

    #[test]
    fn spam_needs_a_sign_that_can_be_explained() {
        let named = |name: &str, email: &str, subject: &str| Evidence {
            from: Address::new(name, email),
            ..from(email, subject)
        };
        let flagged = |list: ListInfo| Evidence { list, ..from("x@y.example", "Hello") };
        let server = ListInfo { spam: true, ..Default::default() };
        let forged = ListInfo { unverified: true, ..Default::default() };
        for evidence in [
            flagged(server.clone()),
            flagged(forged.clone()),
            from("x@y.example", "[SPAM] Hello"),
            from("x@y.example", "You’ve won!"),
            named("PayPal Security", "x@y.example", "Hello"),
            named("service@bank.example", "x@y.example", "Hello"),
            Evidence { in_junk: true, is_contact: true, ..from("bo@friend.example", "Hi") },
        ] {
            let result = evidence.classify(PrioritySignals::default());
            assert_eq!(result.category, Category::Spam, "{evidence:?}");
            assert!(!result.category_reason.is_empty() && !result.priority);
        }
        let list = ListInfo { list_id: Some("<l.example>".into()), ..forged };
        for evidence in [
            flagged(list),
            named("PayPal", "service@mail.paypal.example", "Hello"),
            named("Apple Growers", "x@y.example", "Hello"),
            named("bo@friend.example", "bo@mail.friend.example", "Hello"),
            from("x@y.example", "How have you wondered"),
            Evidence { list: server.clone(), is_contact: true, ..from("bo@friend.example", "Hi") },
        ] {
            assert_ne!(category(&evidence), Category::Spam, "{evidence:?}");
        }
        let preference = |category, not_spam| {
            Some(SenderPreference { email: String::new(), category, priority: None, not_spam })
        };
        let allowed = Evidence { preference: preference(None, true), ..flagged(server) };
        assert_ne!(category(&allowed), Category::Spam);
        let marked = preference(Some(Category::Spam), false);
        let blocked = Evidence { preference: marked, ..from("x@y.example", "Hello") };
        assert_eq!(category(&blocked), Category::Spam);
    }

    #[test]
    fn verdicts_of_servers_are_read() {
        let read = |name: &'static str, value: &'static str| {
            ListInfo::read(move |asked| (asked == name).then(|| value.to_owned()))
        };
        for (name, value, spam) in [
            ("X-Spam-Flag", "YES", true),
            ("X-Spam-Flag", "NO", false),
            ("X-Spam-Status", "Yes, score=7.1 required=5.0", true),
            ("X-Spam-Status", "No, score=-1", false),
            ("X-CMAE-Score", "100", true),
            ("X-CMAE-Score", "0", false),
            ("X-Forefront-Antispam-Report", "CIP:1.2.3.4;SCL:9;SFV:SPM", true),
            ("X-Forefront-Antispam-Report", "CIP:1.2.3.4;SCL:-1;", false),
        ] {
            assert_eq!(read(name, value).spam, spam, "{name}: {value}");
        }
        assert!(read("Authentication-Results", "mx.example; spf=pass; dmarc=fail").unverified);
        assert!(!read("Authentication-Results", "mx.example; dmarc=pass").unverified);
        assert!(read("Feedback-ID", "a:b").service);
    }

    #[test]
    fn people_who_are_known_may_write_about_invoices() {
        let known = Evidence { written_to: 3, ..from("bo@friend.example", "About that invoice") };
        assert_eq!(category(&known), Category::People);
    }

    #[test]
    fn what_the_person_chose_wins() {
        let preference = |category, priority| {
            Some(SenderPreference { email: String::new(), category, priority, not_spam: false })
        };
        let moved = Evidence {
            preference: preference(Some(Category::Work), Some(true)),
            ..from("noreply@git.example", "A build finished")
        };
        let result = moved.classify(PrioritySignals::default());
        assert_eq!((result.category, result.priority), (Category::Work, true));
        let never = Evidence {
            preference: preference(None, Some(false)),
            is_contact: true,
            ..from("bo@friend.example", "Hello")
        };
        assert!(!never.classify(PrioritySignals::default()).priority);
    }

    #[test]
    fn priority_needs_a_reason_and_strangers_cannot_claim_it() {
        let important = ListInfo { important: true, ..Default::default() };
        let stranger = Evidence { list: important, ..from("x@y.example", "URGENT") };
        assert!(!stranger.classify(PrioritySignals::default()).priority);

        let contact = Evidence { is_contact: true, ..from("bo@friend.example", "Hello") };
        let on = contact.classify(PrioritySignals::default());
        assert!(on.priority && !on.priority_reason.is_empty());
        let off = PrioritySignals { contacts: false, ..Default::default() };
        assert!(!contact.classify(off).priority);
    }

    #[test]
    fn only_safe_unsubscribe_links_are_kept() {
        assert_eq!(
            ListInfo::unsubscribe_links(
                "<mailto:off@x.example?subject=off>, <https://x.example/\r\n u>, <javascript:alert(1)>, <file:///c>"
            ),
            ["mailto:off@x.example?subject=off", "https://x.example/u"]
        );
    }
}
