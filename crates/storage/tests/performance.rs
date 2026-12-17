//! Measures the local database with a large mailbox. Not a normal test, because it takes minutes:
//! `cargo test --release -p velora-storage --test performance -- --ignored --nocapture`
#![allow(clippy::unwrap_used, clippy::print_stdout)]

use std::time::{Duration, Instant};

use velora_domain::*;
use velora_storage::Database;

const WORDS: [&str; 40] = [
    "lamp", "oak", "invoice", "meeting", "ticket", "garden", "window", "paper", "river", "train",
    "contract", "summer", "kitchen", "letter", "market", "music", "signal", "bridge", "cotton",
    "engine", "forest", "harbor", "island", "jacket", "ladder", "mirror", "needle", "orange",
    "pencil", "quarry", "ribbon", "saddle", "timber", "umbrella", "velvet", "walnut", "yellow",
    "zipper", "anchor", "basket",
];

/// Repeatable, and spread well enough for text.
fn word(seed: usize) -> &'static str {
    WORDS[(seed.wrapping_mul(2_654_435_761) >> 7) % WORDS.len()]
}

fn sentence(seed: usize, words: usize) -> String {
    (0..words).map(|index| word(seed * 31 + index)).collect::<Vec<_>>().join(" ")
}

async fn measure<T, F: Future<Output = T>>(
    name: &str,
    limit: Duration,
    mut run: impl FnMut() -> F,
) {
    let mut times = Vec::new();
    for _ in 0..20 {
        let start = Instant::now();
        run().await;
        times.push(start.elapsed());
    }
    times.sort();
    let (median, worst) = (times[10], times[19]);
    println!("{name:<44} median {median:>10.2?}   worst {worst:>10.2?}");
    assert!(worst < limit, "{name} took {worst:?}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes"]
async fn large_mailbox() {
    let count: usize =
        std::env::var("VELORA_MESSAGES").ok().and_then(|n| n.parse().ok()).unwrap_or(100_000);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("velora.sqlite3");
    let db = Database::open(&path).await.unwrap();
    let endpoint = Endpoint { host: "mail.example".into(), port: 993, security: Security::Tls };
    let config = AccountConfig {
        name: "Work".into(),
        email: "me@example.com".into(),
        provider: Provider::Custom,
        protocol: Protocol::Imap,
        auth: AuthMethod::Password,
        username: "me".into(),
        incoming: endpoint.clone(),
        outgoing: Some(endpoint),
        outgoing_sign_in: OutgoingSignIn::Same,
        outgoing_username: String::new(),
        sync_days: 30,
        delete_after_days: None,
    };
    let account = AccountId::new();
    db.account_insert(&account, &config, "Me").await.unwrap();
    let inbox = RemoteMailbox {
        remote_id: "INBOX".into(),
        path: "INBOX".into(),
        role: Some(MailboxRole::Inbox),
    };
    db.mailboxes_replace(&account, &[inbox]).await.unwrap();
    let inbox = db.stored_mailboxes(&account).await.unwrap().remove(0).id;

    let start = Instant::now();
    let mut last = None;
    for batch in (0..count).collect::<Vec<_>>().chunks(500) {
        let messages: Vec<Envelope> = batch.iter().map(|&n| envelope(n)).collect();
        for (id, n) in
            db.messages_insert(&account, &inbox, &messages, true).await.unwrap().iter().zip(batch)
        {
            let body = ParsedBody {
                text: sentence(*n, 120),
                html: None,
                preview: sentence(*n, 12),
                has_remote_content: false,
                attachments: Vec::new(),
                crypto: None,
            };
            db.body_save(id, &body).await.unwrap();
            last = Some(id.clone());
        }
    }
    let took = start.elapsed();
    println!(
        "{count} messages with text stored in {took:.1?}, {:.0} per second",
        count as f64 / took.as_secs_f64()
    );
    println!("database file: {} MB", std::fs::metadata(&path).unwrap().len() / 1_000_000);

    let list =
        |view: MailView, filter: ListFilter, query: &'static str, after: Option<ListCursor>| {
            let db = db.clone();
            async move {
                let request = ListRequest { view, filter, query: query.into(), after, limit: 100 };
                db.messages_list(&request).await.unwrap()
            }
        };
    let inbox_view = || MailView::Unified { role: MailboxRole::Inbox };
    let middle = ListCursor { received_at: at(count / 2), id: MessageId::new() };
    let fast = Duration::from_millis(300);
    let search = Duration::from_millis(500);
    measure("inbox, first page", fast, || list(inbox_view(), ListFilter::All, "", None)).await;
    measure("inbox, page in the middle", fast, || {
        list(inbox_view(), ListFilter::All, "", Some(middle.clone()))
    })
    .await;
    measure("inbox, unread", fast, || list(inbox_view(), ListFilter::Unread, "", None)).await;
    measure("starred", fast, || list(MailView::Starred, ListFilter::All, "", None)).await;
    measure("mailbox counts", fast, || async { db.mailboxes().await.unwrap() }).await;
    let last = last.unwrap();
    measure("open a message", fast, || async { db.message(&last).await.unwrap() }).await;
    measure("conversation", fast, || async { db.conversation(&last).await.unwrap() }).await;
    let all = || MailView::Everything { account_id: None };
    measure("search, one common word", search, || list(all(), ListFilter::All, "lamp", None)).await;
    measure("search, three words", search, || {
        list(all(), ListFilter::All, "lamp oak velvet", None)
    })
    .await;
    measure("search, rare number", search, || list(all(), ListFilter::All, "number77", None)).await;
    measure("search, from: and is:unread", search, || {
        list(all(), ListFilter::All, "from:sender12 is:unread", None)
    })
    .await;
    measure("search, nothing found", search, || list(all(), ListFilter::All, "xylophone", None))
        .await;

    db.close().await;
    let start = Instant::now();
    let db = Database::open(&path).await.unwrap();
    println!("open the database at startup: {:.2?}", start.elapsed());
    let start = Instant::now();
    assert!(db.integrity_check().await.unwrap().is_empty());
    println!("full integrity check: {:.2?}", start.elapsed());
}

fn at(number: usize) -> i64 {
    1_700_000_000_000 + i64::try_from(number).unwrap() * 60_000
}

fn envelope(number: usize) -> Envelope {
    let sender = number % 300;
    let references = if number.is_multiple_of(3) {
        Vec::new()
    } else {
        vec![format!("m{}@example.org", number - number % 3)]
    };
    Envelope {
        remote_uid: (number + 1).to_string(),
        provider_id: None,
        message_id: Some(format!("m{number}@example.org")),
        references,
        subject: format!("{} number{number}", sentence(number, 5)),
        from: Address::new(format!("Sender{sender}"), format!("s{sender}@example.org")),
        to: vec![Address::new("Me", "me@example.com")],
        cc: Vec::new(),
        bcc: Vec::new(),
        reply_to: Vec::new(),
        received_at: at(number),
        size: 4_000,
        flags: Flags {
            read: !number.is_multiple_of(5),
            starred: number.is_multiple_of(50),
            ..Flags::default()
        },
        has_attachments: false,
        list: ListInfo::default(),
    }
}
