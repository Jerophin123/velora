//! JMAP over HTTP/1.1. Folders double as mailboxes, so every message is in exactly one mailbox.

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

use crate::{Sent, Shared, Store, Stream, TOKEN, USER, calendar, store::Message};

type Io = std::io::Result<()>;

pub async fn serve(stream: Box<dyn Stream>, shared: Shared, _: Option<()>) -> Io {
    let mut stream = BufReader::new(stream);
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        let request = line.trim_end().to_owned();
        let (mut length, mut authorization, mut host) = (0, String::new(), String::new());
        loop {
            let mut line = String::new();
            stream.read_line(&mut line).await?;
            let Some((name, value)) = line.trim_end().split_once(": ") else { break };
            match name.to_ascii_lowercase().as_str() {
                "content-length" => length = value.parse().unwrap_or(0),
                "authorization" => authorization = value.to_owned(),
                "host" => host = value.to_owned(),
                _ => {}
            }
        }
        let mut body = vec![0; length];
        stream.read_exact(&mut body).await?;

        let basic = STANDARD.encode(format!("{USER}:{}", shared.store().password));
        let allowed =
            authorization == format!("Basic {basic}") || authorization == format!("Bearer {TOKEN}");
        let path = request.split(' ').nth(1).unwrap_or_default().to_owned();
        let (status, kind, answer) = if path == "/token" {
            let (status, answer) = token(&mut shared.store(), &String::from_utf8_lossy(&body));
            (status, "application/json", answer.to_string().into_bytes())
        } else if !allowed {
            ("401 Unauthorized", "text/plain", b"no".to_vec())
        } else if path == "/.well-known/jmap" {
            let base = format!("https://{host}");
            let session = json!({
                "capabilities": {
                    "urn:ietf:params:jmap:core": { "maxObjectsInGet": 3, "maxObjectsInSet": 3 },
                    "urn:ietf:params:jmap:mail": {},
                    "urn:ietf:params:jmap:submission": {},
                },
                "primaryAccounts": { "urn:ietf:params:jmap:mail": "A1" },
                "apiUrl": format!("{base}/api"),
                "downloadUrl": format!("{base}/download/{{accountId}}/{{blobId}}/{{name}}?type={{type}}"),
                "uploadUrl": format!("{base}/upload/{{accountId}}"),
                "eventSourceUrl": format!("{base}/events?types={{types}}&closeafter={{closeafter}}&ping={{ping}}"),
            });
            ("200 OK", "application/json", session.to_string().into_bytes())
        } else if path == "/api" {
            let request: Value = serde_json::from_slice(&body).unwrap_or_default();
            let calls = request["methodCalls"].as_array().cloned().unwrap_or_default();
            let names: Vec<&str> = calls.iter().filter_map(|call| call[0].as_str()).collect();
            let names = names.join(",");
            shared.store().log.push(names.clone());
            if shared.fault(&format!("before {names}")) {
                return Ok(());
            }
            let responses: Vec<Value> = calls
                .iter()
                .map(|call| {
                    let name = call[0].as_str().unwrap_or_default();
                    match method(&mut shared.store(), name, &call[1]) {
                        Ok(result) => json!([name, result, call[2]]),
                        Err(kind) => json!(["error", { "type": kind }, call[2]]),
                    }
                })
                .collect();
            if shared.fault(&format!("after {names}")) {
                return Ok(());
            }
            (
                "200 OK",
                "application/json",
                json!({ "methodResponses": responses, "sessionState": "1" })
                    .to_string()
                    .into_bytes(),
            )
        } else if path.starts_with("/upload/") {
            let mut store = shared.store();
            let id = format!("B{}", store.tick());
            store.uploads().insert(id.clone(), body);
            (
                "201 Created",
                "application/json",
                json!({ "accountId": "A1", "blobId": id, "size": length }).to_string().into_bytes(),
            )
        } else if path.starts_with("/download/A1/") {
            let id = path.split('/').nth(3).unwrap_or_default();
            let store = shared.store();
            match store.folders.iter().flat_map(|f| &f.messages).find(|m| m.id == id) {
                Some(message) => ("200 OK", "message/rfc822", message.raw.clone()),
                None => ("404 Not Found", "text/plain", Vec::new()),
            }
        } else if path.starts_with("/events") {
            // Registered before the client may assume that news is reported.
            let changed = shared.changed.clone();
            let notified = changed.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n: hello\n\n")
                .await?;
            stream.flush().await?;
            notified.await;
            stream.write_all(b"event: state\ndata: {}\n\n").await?;
            stream.flush().await?;
            return stream.shutdown().await;
        } else {
            ("404 Not Found", "text/plain", Vec::new())
        };
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n",
            answer.len()
        );
        stream.write_all(head.as_bytes()).await?;
        stream.write_all(&answer).await?;
        stream.flush().await?;
    }
}

/// An OAuth token endpoint that checks PKCE and replaces refresh tokens.
fn token(store: &mut Store, form: &str) -> (&'static str, Value) {
    let field = |name: &str| {
        form.split('&')
            .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
            .unwrap_or_default()
    };
    store.log.push(format!("token {}", field("grant_type")));
    let verifier = URL_SAFE_NO_PAD.encode(Sha256::digest(field("code_verifier")));
    let good = match field("grant_type") {
        "authorization_code" => field("code") == "good-code" && verifier == store.challenge,
        "refresh_token" => field("refresh_token").starts_with("refresh-") && !store.withdrawn,
        _ => false,
    };
    if !good || field("client_id") != "velora-test" {
        return ("400 Bad Request", json!({ "error": "invalid_grant" }));
    }
    let refresh = if field("grant_type") == "refresh_token" { "refresh-2" } else { "refresh-1" };
    (
        "200 OK",
        json!({ "access_token": TOKEN, "refresh_token": refresh, "expires_in": 3600, "token_type": "Bearer" }),
    )
}

fn keyword(flag: &str) -> String {
    match flag {
        "\\Seen" => "$seen".into(),
        "\\Flagged" => "$flagged".into(),
        "\\Answered" => "$answered".into(),
        "\\Draft" => "$draft".into(),
        other => other.to_lowercase(),
    }
}

fn header(message: &Message, name: &str) -> Option<String> {
    let text = String::from_utf8_lossy(&message.raw).into_owned();
    let head = text.split("\r\n\r\n").next()?.to_owned();
    let prefix = format!("{}: ", name.to_lowercase());
    head.split("\r\n")
        .find(|line| line.to_lowercase().starts_with(&prefix))
        .map(|line| line[prefix.len()..].to_owned())
}

fn ids(message: &Message, name: &str) -> Value {
    header(message, name).map_or(Value::Null, |value| {
        json!(value.split_whitespace().map(|id| id.trim_matches(['<', '>'])).collect::<Vec<_>>())
    })
}

fn people(message: &Message, name: &str) -> Value {
    header(message, name).map_or(Value::Null, |value| {
        let each = value.split(", ").map(|one| match one.split_once(" <") {
            Some((name, email)) => {
                json!({ "name": name.trim_matches('"'), "email": email.trim_end_matches('>') })
            }
            None => json!({ "name": null, "email": one }),
        });
        Value::Array(each.collect())
    })
}

fn email(message: &Message, mailbox: &str) -> Value {
    let keywords: Map<String, Value> =
        message.flags.iter().map(|flag| (keyword(flag), json!(true))).collect();
    let (year, month, day, h, m, s) = calendar(message.received);
    let mut email = json!({
        "id": message.id, "blobId": message.id, "mailboxIds": { mailbox: true }, "keywords": keywords,
        "receivedAt": format!("{year}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}Z"),
        "size": message.raw.len(), "messageId": ids(message, "Message-ID"), "inReplyTo": ids(message, "In-Reply-To"),
        "references": ids(message, "References"), "from": people(message, "From"), "to": people(message, "To"),
        "cc": people(message, "Cc"), "subject": header(message, "Subject"), "hasAttachment": false,
    });
    for name in ["List-Id", "List-Unsubscribe", "Precedence", "Auto-Submitted", "Importance"] {
        email[format!("header:{name}:asRaw")] = json!(header(message, name));
    }
    email
}

fn find(store: &Store, id: &str) -> Option<(String, Message)> {
    store.folders.iter().find_map(|folder| {
        let message = folder.messages.iter().find(|message| message.id == id)?;
        Some((folder.name.clone(), message.clone()))
    })
}

fn patch(store: &mut Store, id: &str, changes: &Value) -> Result<(), Value> {
    let Some((mut mailbox, message)) = find(store, id) else {
        return Err(json!({ "type": "notFound" }));
    };
    let mut uid = message.uid;
    for (key, value) in changes.as_object().into_iter().flatten() {
        if let Some(target) = key.strip_prefix("mailboxIds/").filter(|_| value == true) {
            match store.transfer(&mailbox, uid, target, false) {
                Some(new) => (mailbox, uid) = (target.to_owned(), new),
                None => {
                    return Err(
                        json!({ "type": "invalidProperties", "description": "no such mailbox" }),
                    );
                }
            }
        }
    }
    for (key, value) in changes.as_object().into_iter().flatten() {
        if let Some(name) = key.strip_prefix("keywords/") {
            let flag = match name {
                "$seen" => "\\Seen",
                "$flagged" => "\\Flagged",
                "$answered" => "\\Answered",
                "$draft" => "\\Draft",
                other => other,
            };
            store.set_flag(&mailbox, uid, flag, value == true);
        }
    }
    Ok(())
}

fn method(store: &mut Store, name: &str, arguments: &Value) -> Result<Value, &'static str> {
    let state = store.modseq.to_string();
    let wanted: Option<Vec<String>> = arguments["ids"]
        .as_array()
        .map(|ids| ids.iter().filter_map(|id| id.as_str().map(str::to_owned)).collect());
    Ok(match name {
        "Mailbox/get" => {
            let roles = [
                ("INBOX", "inbox"),
                ("Sent", "sent"),
                ("Drafts", "drafts"),
                ("Archive", "archive"),
                ("Junk", "junk"),
                ("Trash", "trash"),
            ];
            let list: Vec<Value> = store
                .folders
                .iter()
                .map(|folder| {
                    let role =
                        roles.iter().find(|(name, _)| *name == folder.name).map(|(_, role)| *role);
                    let title = if folder.name == "INBOX" { "Inbox" } else { &folder.name };
                    json!({ "id": folder.name, "name": title, "parentId": null, "role": role })
                })
                .collect();
            json!({ "state": state, "list": list, "notFound": [] })
        }
        "Mailbox/set" => {
            for (_, create) in arguments["create"].as_object().into_iter().flatten() {
                let name = create["name"].as_str().unwrap_or_default().to_owned();
                store.folders.push(crate::Folder {
                    name,
                    attributes: "",
                    validity: 1,
                    next: 1,
                    messages: Vec::new(),
                });
            }
            for id in arguments["destroy"].as_array().into_iter().flatten() {
                store.folders.retain(|folder| id != &json!(folder.name));
            }
            store.tick();
            json!({ "newState": state })
        }
        "Email/get" => {
            let ids = wanted.unwrap_or_default();
            if ids.len() > 3 {
                return Err("requestTooLarge");
            }
            let list: Vec<Value> = ids
                .iter()
                .filter_map(|id| find(store, id))
                .map(|(mailbox, message)| email(&message, &mailbox))
                .collect();
            json!({ "state": state, "list": list, "notFound": [] })
        }
        "Email/query" => {
            let mailbox = arguments["filter"]["inMailbox"].as_str().unwrap_or_default();
            let position =
                usize::try_from(arguments["position"].as_u64().unwrap_or(0)).unwrap_or(0);
            let messages =
                store.folder(mailbox).map(|folder| folder.messages.clone()).unwrap_or_default();
            // Two per page, so that paging is always exercised.
            let ids: Vec<&str> =
                messages.iter().rev().skip(position).take(2).map(|m| m.id.as_str()).collect();
            json!({ "queryState": state, "ids": ids, "position": position })
        }
        "Email/changes" => {
            let since: u64 =
                arguments["sinceState"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0);
            if since < store.oldest_state {
                return Err("cannotCalculateChanges");
            }
            let messages = || store.folders.iter().flat_map(|folder| &folder.messages);
            let created: Vec<&str> =
                messages().filter(|m| m.created > since).map(|m| m.id.as_str()).collect();
            let updated: Vec<&str> = messages()
                .filter(|m| m.created <= since && m.modseq > since)
                .map(|m| m.id.as_str())
                .collect();
            let destroyed: Vec<&str> = store
                .destroyed
                .iter()
                .filter(|(at, _)| *at > since)
                .map(|(_, id)| id.as_str())
                .collect();
            json!({ "oldState": since.to_string(), "newState": state, "hasMoreChanges": false, "created": created, "updated": updated, "destroyed": destroyed })
        }
        "Email/set" => {
            let mut refused = Map::new();
            for (id, changes) in arguments["update"].as_object().into_iter().flatten() {
                if let Err(reason) = patch(store, id, changes) {
                    refused.insert(id.clone(), reason);
                }
            }
            let mut not_destroyed = Map::new();
            for id in
                arguments["destroy"].as_array().into_iter().flatten().filter_map(Value::as_str)
            {
                match find(store, id) {
                    Some((mailbox, message)) => store.remove(&mailbox, message.uid),
                    None => {
                        drop(not_destroyed.insert(id.to_owned(), json!({ "type": "notFound" })))
                    }
                }
            }
            json!({ "newState": store.modseq.to_string(), "notUpdated": refused, "notDestroyed": not_destroyed })
        }
        "Email/import" => {
            let email = &arguments["emails"]["e"];
            let raw = store
                .uploads()
                .remove(email["blobId"].as_str().unwrap_or_default())
                .unwrap_or_default();
            let mailbox = email["mailboxIds"]
                .as_object()
                .and_then(|ids| ids.keys().next().cloned())
                .unwrap_or_default();
            let uid = store.add(&mailbox, raw, &[]);
            let id = store
                .messages(&mailbox)
                .iter()
                .find(|m| m.uid == uid)
                .map(|m| m.id.clone())
                .unwrap_or_default();
            for key in email["keywords"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(key, _)| key.clone())
                .collect::<Vec<_>>()
            {
                let _ = patch(store, &id, &json!({ format!("keywords/{key}"): true }));
            }
            json!({ "created": { "e": { "id": id, "blobId": id } } })
        }
        "Identity/get" => {
            json!({ "list": [{ "id": "I1", "name": "Ann", "email": USER }], "state": state })
        }
        "EmailSubmission/set" => {
            let submission = &arguments["create"]["s"];
            let to: Vec<String> = submission["envelope"]["rcptTo"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|to| to["email"].as_str().map(str::to_owned))
                .collect();
            if let Some(bad) = to.iter().find(|to| store.rejected.contains(to)) {
                return Ok(
                    json!({ "notCreated": { "s": { "type": "invalidRecipients", "description": format!("{bad} does not exist") } } }),
                );
            }
            let id = submission["emailId"].as_str().unwrap_or_default().to_owned();
            let raw = find(store, &id)
                .map(|(_, message)| String::from_utf8_lossy(&message.raw).into_owned())
                .unwrap_or_default();
            store.sent.push(Sent {
                from: submission["envelope"]["mailFrom"]["email"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                to,
                raw,
            });
            let _ = patch(store, &id, &arguments["onSuccessUpdateEmail"]["#s"]);
            json!({ "created": { "s": { "id": "S1" } } })
        }
        _ => return Err("unknownMethod"),
    })
}
