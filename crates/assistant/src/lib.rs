//! # velora-assistant
//!
//! **Responsibility:** sends one question to a language model service and returns its text. It knows
//! nothing about mail. Whether a question may be asked at all is decided by the caller.
//!
//! A local service is reached on this computer only. Every other one needs HTTPS. Redirects are never
//! followed, so a question cannot end up anywhere but at the address the person chose.

use std::time::Duration;

use reqwest::{RequestBuilder, StatusCode, redirect::Policy};
use serde_json::{Value, json};
use url::{Host, Url};
use velora_protocol_core::{Secret, Tls};

const ANTHROPIC_VERSION: &str = "2026-10-21";
const ANTHROPIC_FALLBACK: &str = "server-side-fallback-2026-07-01";

/// The protocol a service speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    /// Chat completions, as offered by OpenAI and by most local model programs.
    OpenAi,
    /// The Anthropic Messages API.
    Anthropic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Person,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub role: Role,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AssistantError {
    #[error("{0}")]
    Address(&'static str),
    #[error("The assistant could not be reached: {0}")]
    Network(String),
    #[error("The assistant did not accept the key.")]
    Key,
    #[error("The assistant reported a problem: {0}")]
    Service(String),
    #[error("The assistant declined to answer this.")]
    Declined,
    #[error("The assistant sent no answer.")]
    Empty,
}

type Result<T, E = AssistantError> = std::result::Result<T, E>;

/// The address of a service, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    base: Url,
    local: bool,
}

fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(name)) => name == "localhost",
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

impl Endpoint {
    /// `local` must be a service on this computer. Any other must be encrypted.
    pub fn new(address: &str, local: bool) -> Result<Self> {
        let mut base = Url::parse(address.trim())
            .map_err(|_| AssistantError::Address("Please enter the address of the assistant."))?;
        if !base.username().is_empty() || base.password().is_some() {
            return Err(AssistantError::Address("The address must not contain a password."));
        }
        if local && !(is_loopback(&base) && matches!(base.scheme(), "http" | "https")) {
            return Err(AssistantError::Address(
                "A local assistant runs on this computer, for example at http://localhost:11434/v1.",
            ));
        }
        if !local && base.scheme() != "https" {
            return Err(AssistantError::Address(
                "An external assistant needs an address that starts with https://.",
            ));
        }
        base.set_query(None);
        base.set_fragment(None);
        Ok(Self { base, local })
    }

    /// Identifies the service. An agreement and a key are only valid for one origin.
    pub fn origin(&self) -> String {
        self.base.origin().ascii_serialization()
    }

    pub fn is_local(&self) -> bool {
        self.local
    }

    fn url(&self, path: &str) -> String {
        format!("{}/{path}", self.base.as_str().trim_end_matches('/'))
    }
}

pub struct Assistant {
    http: reqwest::Client,
    endpoint: Endpoint,
    dialect: Dialect,
    key: Option<Secret>,
}

impl Assistant {
    pub fn new(
        tls: &Tls,
        endpoint: Endpoint,
        dialect: Dialect,
        key: Option<Secret>,
    ) -> Result<Self> {
        let mut http = reqwest::Client::builder()
            .tls_backend_preconfigured(tls.config().clone())
            .https_only(!endpoint.local)
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(15))
            // A model on an ordinary computer can take minutes.
            .timeout(Duration::from_secs(if endpoint.local { 600 } else { 180 }))
            .user_agent("VELORA");
        if endpoint.local {
            http = http.no_proxy();
        }
        let http = http.build().map_err(|error| network(&error))?;
        Ok(Self { http, endpoint, dialect, key })
    }

    fn signed(&self, request: RequestBuilder) -> RequestBuilder {
        let key = self.key.as_ref().map(Secret::expose);
        match (self.dialect, key) {
            (Dialect::OpenAi, Some(key)) => request.bearer_auth(key),
            (Dialect::OpenAi, None) => request,
            (Dialect::Anthropic, key) => request
                .header("anthropic-version", ANTHROPIC_VERSION)
                .header("x-api-key", key.unwrap_or_default()),
        }
    }

    async fn call(&self, request: RequestBuilder) -> Result<Value> {
        let response = self.signed(request).send().await.map_err(|error| network(&error))?;
        let status = response.status();
        if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
            return Err(AssistantError::Key);
        }
        if status.is_redirection() {
            return Err(AssistantError::Service("it answered from another address".into()));
        }
        let body = response.json::<Value>().await;
        if status.is_success() {
            return body.map_err(|_| AssistantError::Service("its answer makes no sense".into()));
        }
        let said = body.ok().and_then(|body| reported(&body["error"]));
        Err(AssistantError::Service(said.unwrap_or_else(|| format!("status {}", status.as_u16()))))
    }

    /// The models the service offers. Also shows that the address and the key work.
    pub async fn models(&self) -> Result<Vec<String>> {
        let path = match self.dialect {
            Dialect::OpenAi => "models",
            Dialect::Anthropic => "v1/models?limit=100",
        };
        let answer = self.call(self.http.get(self.endpoint.url(path))).await?;
        let models = answer["data"].as_array().into_iter().flatten();
        Ok(models.filter_map(|model| model["id"].as_str().map(str::to_owned)).collect())
    }

    /// Asks one question. `rules` is trusted, `text` is not.
    pub async fn ask(&self, model: &str, rules: &str, text: &str) -> Result<String> {
        let turn = Turn { role: Role::Person, text: text.to_owned() };
        self.answer(model, rules, &[turn], true).await
    }

    /// Continues a conversation, which starts and ends with the person.
    pub async fn converse(&self, model: &str, rules: &str, turns: &[Turn]) -> Result<String> {
        self.answer(model, rules, turns, false).await
    }

    /// `brief` tasks need little thought.
    async fn answer(
        &self,
        model: &str,
        rules: &str,
        turns: &[Turn],
        brief: bool,
    ) -> Result<String> {
        let messages = turns.iter().map(|turn| {
            let role = if turn.role == Role::Person { "user" } else { "assistant" };
            json!({ "role": role, "content": turn.text })
        });
        let messages: Vec<Value> = messages.collect();
        let answer = match self.dialect {
            Dialect::OpenAi => self.ask_open_ai(model, rules, messages).await?,
            Dialect::Anthropic => self.ask_anthropic(model, rules, messages, brief).await?,
        };
        let answer = without_thoughts(&answer).trim().to_owned();
        if answer.is_empty() { Err(AssistantError::Empty) } else { Ok(answer) }
    }

    async fn ask_open_ai(
        &self,
        model: &str,
        rules: &str,
        mut messages: Vec<Value>,
    ) -> Result<String> {
        messages.insert(0, json!({ "role": "system", "content": rules }));
        let body = json!({ "model": model, "messages": messages });
        let request = self.http.post(self.endpoint.url("chat/completions")).json(&body);
        let answer = self.call(request).await?;
        let choice = &answer["choices"][0];
        // Services that pass questions on can report that another one failed, as a success.
        if let Some(said) = reported(&choice["error"]).or_else(|| reported(&answer["error"])) {
            return Err(AssistantError::Service(said));
        }
        let message = &choice["message"];
        if message["refusal"].is_string() {
            return Err(AssistantError::Declined);
        }
        Ok(message["content"].as_str().unwrap_or_default().to_owned())
    }

    async fn ask_anthropic(
        &self,
        model: &str,
        rules: &str,
        messages: Vec<Value>,
        brief: bool,
    ) -> Result<String> {
        let mut body = json!({
            "model": model,
            "max_tokens": 16_000,
            "system": rules,
            "messages": messages,
        });
        let mut request = self.http.post(self.endpoint.url("v1/messages"));
        // These models may decline harmless mail by mistake. The service then asks another of its
        // models.
        let current = ["claude-opus-5", "claude-fable-5", "claude-sonnet-5-5"];
        if current.iter().any(|known| model.starts_with(known)) {
            request = request.header("anthropic-beta", ANTHROPIC_FALLBACK);
            body["fallbacks"] = json!("default");
            if brief {
                body["output_config"] = json!({ "effort": "low" });
            }
        }
        let answer = self.call(request.json(&body)).await?;
        if answer["stop_reason"] == "refusal" {
            return Err(AssistantError::Declined);
        }
        let blocks = answer["content"].as_array().into_iter().flatten();
        Ok(blocks
            .filter(|block| block["type"] == "text")
            .filter_map(|block| block["text"].as_str())
            .collect())
    }
}

/// What a service says went wrong, short enough to show.
fn reported(error: &Value) -> Option<String> {
    let said = error["message"].as_str().or(error.as_str())?;
    Some(said.chars().filter(|c| !c.is_control()).take(200).collect())
}

fn network(error: &reqwest::Error) -> AssistantError {
    // The error can name the address, but never the question or the key.
    tracing::info!(%error, "the assistant could not be reached");
    AssistantError::Network(if error.is_timeout() {
        "it took too long".into()
    } else if error.is_connect() {
        "there is no answer at this address".into()
    } else {
        "the connection failed".into()
    })
}

/// Some local models write their reasoning in front of the answer.
fn without_thoughts(answer: &str) -> &str {
    match (answer.trim_start().starts_with("<think>"), answer.split_once("</think>")) {
        (true, Some((_, rest))) => rest,
        _ => answer,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        sync::mpsc,
    };

    use super::*;

    /// Answers one request and reports what was asked.
    fn service(status: &'static str, answer: Value) -> (String, mpsc::Receiver<(String, Value)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (report, asked) = mpsc::channel();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let (mut head, mut length) = (String::new(), 0);
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                head.push_str(&line);
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let answer = answer.to_string();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nLocation: https://example.org\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                answer.len()
            )
            .unwrap();
            report.send((head, serde_json::from_slice(&body).unwrap_or(Value::Null))).unwrap();
        });
        (address, asked)
    }

    fn assistant(address: &str, dialect: Dialect) -> Assistant {
        let endpoint = Endpoint::new(address, true).unwrap();
        Assistant::new(&Tls::new().unwrap(), endpoint, dialect, Some(Secret::new("k-1".into())))
            .unwrap()
    }

    #[test]
    fn only_this_computer_is_local_and_everything_else_is_encrypted() {
        for address in ["http://localhost:11434/v1", "http://127.0.0.1:1", "http://[::1]:8080"] {
            assert!(Endpoint::new(address, true).unwrap().is_local(), "{address}");
            assert!(Endpoint::new(address, false).is_err(), "{address}");
        }
        for address in [
            "http://192.168.0.2:11434",
            "http://localhost.example.org",
            "https://example.org",
            "file:///x",
            "",
        ] {
            assert!(Endpoint::new(address, true).is_err(), "{address}");
        }
        assert!(Endpoint::new("https://me:secret@example.org", false).is_err());
        let endpoint = Endpoint::new(" https://api.example.org/v1/?a=b ", false).unwrap();
        assert_eq!(endpoint.origin(), "https://api.example.org");
        assert_eq!(endpoint.url("models"), "https://api.example.org/v1/models");
    }

    #[tokio::test]
    async fn asks_in_the_open_ai_dialect() {
        let said =
            json!({ "choices": [{ "message": { "content": "<think>hm</think>\nShort." } }] });
        let (address, asked) = service("200 OK", said);
        let answer = assistant(&format!("{address}/v1"), Dialect::OpenAi);
        assert_eq!(answer.ask("m", "rules", "text").await.unwrap(), "Short.");
        let (head, body) = asked.recv().unwrap();
        assert!(head.starts_with("POST /v1/chat/completions "), "{head}");
        assert!(head.contains("Bearer k-1"), "{head}");
        assert_eq!(body["messages"][1], json!({ "role": "user", "content": "text" }));
    }

    #[tokio::test]
    async fn continues_a_conversation_and_notices_hidden_failures() {
        let turn = |role, text: &str| Turn { role, text: text.into() };
        let turns = [turn(Role::Person, "a"), turn(Role::Assistant, "b"), turn(Role::Person, "c")];
        let (address, asked) =
            service("200 OK", json!({ "choices": [{ "message": { "content": "d" } }] }));
        let answer = assistant(&address, Dialect::OpenAi).converse("m", "r", &turns).await;
        assert_eq!(answer.unwrap(), "d");
        let (_, body) = asked.recv().unwrap();
        let roles: Vec<_> =
            body["messages"].as_array().unwrap().iter().map(|m| m["role"].clone()).collect();
        assert_eq!(roles, ["system", "user", "assistant", "user"]);

        let failed = json!({ "choices": [{ "error": { "message": "provider is down" } }] });
        let (address, _asked) = service("200 OK", failed);
        let answer = assistant(&address, Dialect::OpenAi).converse("m", "r", &turns).await;
        assert_eq!(answer.unwrap_err(), AssistantError::Service("provider is down".into()));
    }

    #[tokio::test]
    async fn asks_in_the_anthropic_dialect() {
        let said = json!({
            "stop_reason": "end_turn",
            "content": [{ "type": "thinking", "thinking": "" }, { "type": "text", "text": "Short." }],
        });
        let (address, asked) = service("200 OK", said);
        let answer = assistant(&address, Dialect::Anthropic).ask("claude-opus-5-5", "r", "t").await;
        assert_eq!(answer.unwrap(), "Short.");
        let (head, body) = asked.recv().unwrap();
        assert!(head.starts_with("POST /v1/messages "), "{head}");
        assert!(head.contains("x-api-key: k-1"), "{head}");
        assert_eq!((&body["system"], &body["fallbacks"]), (&json!("r"), &json!("default")));

        let (address, _asked) =
            service("200 OK", json!({ "stop_reason": "refusal", "content": [] }));
        let refused = assistant(&address, Dialect::Anthropic).ask("m", "r", "t").await;
        assert_eq!(refused.unwrap_err(), AssistantError::Declined);
    }

    #[tokio::test]
    async fn problems_are_told_apart() {
        let ask = async |status, said| {
            let (address, _asked) = service(status, said);
            assistant(&address, Dialect::OpenAi).models().await.unwrap_err()
        };
        assert_eq!(ask("401 Unauthorized", json!({})).await, AssistantError::Key);
        let said = json!({ "error": { "message": "no such model" } });
        assert_eq!(
            ask("404 Not Found", said).await,
            AssistantError::Service("no such model".into())
        );
        // A redirect would carry the question somewhere else.
        assert!(matches!(
            ask("307 Temporary Redirect", json!({})).await,
            AssistantError::Service(_)
        ));
        let nobody = assistant("http://127.0.0.1:1", Dialect::OpenAi).models().await;
        assert!(matches!(nobody, Err(AssistantError::Network(_))));
    }
}
