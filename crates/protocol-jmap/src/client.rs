use std::collections::HashMap;

use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use velora_domain::Endpoint;
use velora_protocol_core::{Credentials, MailError, Result, Tls};

pub const CORE: &str = "urn:ietf:params:jmap:core";
pub const MAIL: &str = "urn:ietf:params:jmap:mail";
pub const SUBMISSION: &str = "urn:ietf:params:jmap:submission";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionObject {
    capabilities: HashMap<String, Value>,
    primary_accounts: HashMap<String, String>,
    api_url: String,
    download_url: String,
    upload_url: String,
    #[serde(default)]
    event_source_url: String,
}

/// Sends authenticated requests and reads their answers.
pub struct JmapClient {
    http: Client,
    credentials: Credentials,
    session: SessionObject,
    pub account: String,
    /// The most objects the server handles in one call.
    pub batch: usize,
}

fn authorise(request: RequestBuilder, credentials: &Credentials) -> RequestBuilder {
    match credentials {
        Credentials::Password { username, password } => {
            request.basic_auth(username, Some(password.expose()))
        }
        Credentials::OAuth { access_token, .. } => request.bearer_auth(access_token.expose()),
    }
}

pub fn http_error(error: reqwest::Error) -> MailError {
    // The address can contain identifiers, so it is left out.
    let error = error.without_url();
    let mut text = error.to_string();
    let mut source = std::error::Error::source(&error);
    while let Some(inner) = source {
        text = inner.to_string();
        source = inner.source();
    }
    if text.to_lowercase().contains("certificate") {
        MailError::Certificate(text)
    } else {
        MailError::Network(text)
    }
}

async fn check(response: Response) -> Result<Response> {
    let status = response.status();
    let text = status.to_string();
    match status {
        _ if status.is_success() => Ok(response),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(MailError::Auth(text)),
        StatusCode::TOO_MANY_REQUESTS => Err(MailError::Busy(text)),
        _ if status.is_server_error() => Err(MailError::Busy(text)),
        _ => Err(MailError::Refused(text)),
    }
}

impl JmapClient {
    pub async fn connect(
        tls: &Tls,
        endpoint: &Endpoint,
        credentials: &Credentials,
    ) -> Result<Self> {
        let http = tls.http()?;
        let url = format!("https://{}:{}/.well-known/jmap", endpoint.host, endpoint.port);
        let response = authorise(http.get(url), credentials).send().await.map_err(http_error)?;
        if response.status() == StatusCode::NOT_FOUND {
            return Err(MailError::Unsupported("JMAP at this address".into()));
        }
        let session: SessionObject = check(response)
            .await?
            .json()
            .await
            .map_err(|_| MailError::Protocol("this does not look like a JMAP server".into()))?;
        let account = session
            .primary_accounts
            .get(MAIL)
            .cloned()
            .ok_or_else(|| MailError::Unsupported("mail for this sign-in".into()))?;
        let limit = session.capabilities.get(CORE).and_then(|core| {
            let get = core.get("maxObjectsInGet")?.as_u64()?;
            let set = core.get("maxObjectsInSet")?.as_u64()?;
            usize::try_from(get.min(set)).ok()
        });
        let batch = limit.unwrap_or(100).clamp(1, 500);
        Ok(Self { http, credentials: credentials.clone(), session, account, batch })
    }

    pub fn capabilities(&self) -> Vec<String> {
        let mut all: Vec<_> = self.session.capabilities.keys().cloned().collect();
        all.sort_unstable();
        all
    }

    /// Runs method calls in one request. The account is added to each. The first call that the
    /// server rejects makes the whole request fail, with the error type as the reason.
    pub async fn call(&self, calls: &[(&str, Value)]) -> Result<Vec<Value>> {
        let method_calls: Vec<Value> = calls
            .iter()
            .enumerate()
            .map(|(index, (name, arguments))| {
                let mut arguments = arguments.clone();
                arguments["accountId"] = json!(self.account);
                json!([name, arguments, index.to_string()])
            })
            .collect();
        let mut using = vec![CORE, MAIL];
        if self.session.capabilities.contains_key(SUBMISSION) {
            using.push(SUBMISSION);
        }
        let request = self.http.post(&self.session.api_url).json(&json!({
            "using": using,
            "methodCalls": method_calls,
        }));
        let response = authorise(request, &self.credentials).send().await.map_err(http_error)?;
        let mut answer: Value = check(response).await?.json().await.map_err(http_error)?;
        let Some(Value::Array(responses)) = answer.get_mut("methodResponses").map(Value::take)
        else {
            return Err(MailError::Protocol("the answer has no results".into()));
        };
        let mut results = Vec::with_capacity(calls.len());
        for mut response in responses {
            let arguments = response.get_mut(1).map(Value::take).unwrap_or_default();
            if response[0] == "error" {
                let kind = arguments["type"].as_str().unwrap_or("unknown").to_owned();
                return Err(match kind.as_str() {
                    "serverUnavailable" | "serverFail" | "serverPartialFail" | "rateLimit" => {
                        MailError::Busy(kind)
                    }
                    _ => MailError::Refused(kind),
                });
            }
            results.push(arguments);
        }
        if results.len() < calls.len() {
            return Err(MailError::Protocol("a result is missing".into()));
        }
        Ok(results)
    }

    pub async fn one(&self, name: &str, arguments: Value) -> Result<Value> {
        Ok(self.call(&[(name, arguments)]).await?.swap_remove(0))
    }

    pub async fn download(&self, blob: &str) -> Result<Vec<u8>> {
        let url = self
            .session
            .download_url
            .replace("{accountId}", &encode(&self.account))
            .replace("{blobId}", &encode(blob))
            .replace("{type}", "message%2Frfc822")
            .replace("{name}", "message.eml");
        let response =
            authorise(self.http.get(url), &self.credentials).send().await.map_err(http_error)?;
        Ok(check(response).await?.bytes().await.map_err(http_error)?.to_vec())
    }

    /// Returns the blob's identifier.
    pub async fn upload(&self, raw: &[u8]) -> Result<String> {
        let url = self.session.upload_url.replace("{accountId}", &encode(&self.account));
        let request =
            self.http.post(url).header("content-type", "message/rfc822").body(raw.to_vec());
        let response = authorise(request, &self.credentials).send().await.map_err(http_error)?;
        let answer: Value = check(response).await?.json().await.map_err(http_error)?;
        answer["blobId"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| MailError::Protocol("the upload was not confirmed".into()))
    }

    pub fn pushes(&self) -> bool {
        !self.session.event_source_url.is_empty()
    }

    /// Opens the push channel, if there is one.
    pub async fn events(&self) -> Result<Option<Response>> {
        if self.session.event_source_url.is_empty() {
            return Ok(None);
        }
        let url = self
            .session
            .event_source_url
            .replace("{types}", "Email,Mailbox")
            .replace("{closeafter}", "state")
            .replace("{ping}", "60");
        let request = self.http.get(url).header("accept", "text/event-stream");
        let response = authorise(request, &self.credentials).send().await.map_err(http_error)?;
        Ok(Some(check(response).await?))
    }
}

fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
