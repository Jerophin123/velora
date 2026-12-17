//! Runs the test servers for the desktop test: `serve <file for the root certificate> [messages]`.
//!
//! Prints the ports as one line of JSON, then answers one JSON command per line:
//! `{"do":"deliver","raw":"…"}`, `{"do":"sent"}`, `{"do":"folder","name":"INBOX"}`,
//! `{"do":"offline","on":true}` and `{"do":"reject","address":"…"}`.

use std::io::{BufRead, Write};

use serde_json::{Value, json};
use velora_test_servers::{MONTHS, Store, TestServer, calendar, mail};

const NAMES: [&str; 8] = [
    "Mara Lind",
    "Jonas Weber",
    "Priya Nair",
    "Tomás Ruiz",
    "Elif Kaya",
    "Noah Berg",
    "Aiko Sato",
    "Lena Vogt",
];
const TOPICS: [&str; 8] = [
    "Lighting plan for the reading room",
    "Invoice for March",
    "Train tickets to Vienna",
    "Notes from today",
    "Oak samples are on their way",
    "Dinner on Friday?",
    "Changes to the contract",
    "Photos from the weekend",
];

fn fill(store: &mut Store, count: usize) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = now.expect("the clock is right").as_secs();
    for number in 0..count {
        let (name, topic) = (NAMES[number % 8], TOPICS[number / 3 % 8]);
        let email =
            format!("{}@example.org", name.split(' ').next().unwrap_or_default().to_lowercase());
        let body = format!(
            "Hello Ann,\r\n\r\nthis is about {topic}. It is message {number} of this mailbox.\r\n\r\n{name}"
        );
        // The newest is from a few minutes ago, and each older one from three hours earlier.
        let age = (count - 1 - number) as u64 * 3 * 3600 + 600;
        let raw = mail(&format!("{name} <{email}>"), &format!("{topic} ({number})"), &body)
            .replace("Sun, 1 Mar 2026 09:00:00 +0000", &header_date(now.saturating_sub(age)));
        let flags: &[&str] = if number % 4 == 0 { &[] } else { &["\\Seen"] };
        store.epoch = now.saturating_sub(age + store.modseq + 1);
        store.add("INBOX", raw.into_bytes(), flags);
    }
    // Whatever comes next has just arrived.
    store.epoch = now - store.modseq;
}

/// A time as the header of a message writes it, in UTC.
fn header_date(seconds: u64) -> String {
    let (year, month, day, hour, minute, second) = calendar(seconds);
    let month = MONTHS[month - 1];
    format!("{day} {month} {year} {hour:02}:{minute:02}:{second:02} +0000")
}

#[tokio::main]
async fn main() {
    let mut arguments = std::env::args().skip(1);
    let root = arguments.next().expect("a path for the root certificate");
    let count = arguments.next().and_then(|count| count.parse().ok()).unwrap_or(40);
    let mut store = Store::default();
    fill(&mut store, count);
    let server = TestServer::start_with(store).await;
    std::fs::write(root, server.root_pem()).expect("the root certificate can be written");
    reply(
        &json!({ "imap": server.imap, "smtp": server.smtp, "pop3": server.pop3, "jmap": server.jmap }),
    );

    // The runtime's other threads keep serving while this one waits for input.
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { return };
        let command: Value = serde_json::from_str(&line).expect("a command");
        let text = |name: &str| command[name].as_str().unwrap_or_default().to_owned();
        match text("do").as_str() {
            "deliver" => {
                // INTERNALDATE must reflect arrival, even after a long interactive test.
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
                let mut store = server.store();
                let epoch = now.expect("the clock is right").as_secs() - store.modseq - 1;
                store.epoch = store.epoch.max(epoch);
                drop(store);
                reply(&json!(server.deliver("INBOX", &text("raw"))));
            }
            "sent" => {
                let store = server.store();
                let sent: Vec<Value> = store
                    .sent
                    .iter()
                    .map(|m| json!({ "from": m.from, "to": m.to, "raw": m.raw }))
                    .collect();
                reply(&json!(sent));
            }
            "folder" => {
                let store = server.store();
                let messages: Vec<Value> = store
                    .messages(&text("name"))
                    .iter()
                    .map(|m| json!({ "flags": m.flags, "raw": String::from_utf8_lossy(&m.raw) }))
                    .collect();
                reply(&json!(messages));
            }
            "offline" => {
                server.store().offline = command["on"] == true;
                reply(&Value::Null);
            }
            "reject" => {
                server.store().rejected.push(text("address"));
                reply(&Value::Null);
            }
            other => panic!("unknown command {other}"),
        }
    }
}

fn reply(value: &Value) {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{value}").and_then(|()| out.flush()).expect("output");
}
