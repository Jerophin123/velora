//! Serves message content to the isolated frame in the reader.
//!
//! The frame has its own origin and a policy that allows neither scripts nor connections, so a
//! message can reach neither the interface nor the commands.

use tauri::{
    Manager, UriSchemeContext, UriSchemeResponder, Wry,
    http::{Request, Response, StatusCode, header},
};
use velora_app_core::reading::Reading;
use velora_domain::MessageId;

use crate::state::AppState;

pub const SCHEME: &str = "velora-mail";

const NOT_SHOWN: &str = "<!doctype html><meta charset=\"utf-8\">\
<style>body{margin:48px 28px;font:15px/1.55 system-ui,sans-serif;color:#566074;text-align:center}</style>\
<p>This message could not be shown. Open it again, or choose \u{201c}Show as plain text\u{201d}.</p>";

/// Whether an address belongs to the message frame. Windows maps custom schemes to a host.
pub fn is_frame(url: &url::Url) -> bool {
    url.scheme() == SCHEME || url.host_str() == Some("velora-mail.localhost")
}

pub fn serve(
    context: UriSchemeContext<'_, Wry>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    let uri = request.uri().clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let path: Vec<String> =
            uri.path().trim_start_matches('/').splitn(3, '/').map(decoded).collect();
        let asked = |what| uri.query().is_some_and(|query| query.split('&').any(|one| one == what));
        let reading = Reading {
            images: asked("images=1"),
            size: state.settings().reading_size,
            dark: asked("dark=1"),
        };
        responder.respond(answer(&state, &path, reading).await.unwrap_or_else(|| {
            // Seen by the person if the message itself is missing, instead of an empty page.
            let mut response = Response::new(NOT_SHOWN.as_bytes().to_vec());
            *response.status_mut() = StatusCode::NOT_FOUND;
            let headers = response.headers_mut();
            headers.insert(
                header::CONTENT_TYPE,
                header::HeaderValue::from_static("text/html; charset=utf-8"),
            );
            headers.insert(
                header::CONTENT_SECURITY_POLICY,
                header::HeaderValue::from_static(
                    "default-src 'none'; style-src 'unsafe-inline'; sandbox",
                ),
            );
            response
        }));
    });
}

/// Addresses in content identifiers arrive percent-encoded.
fn decoded(part: &str) -> String {
    let query = format!("x={}", part.replace('+', "%2B").replace('&', "%26"));
    url::form_urlencoded::parse(query.as_bytes())
        .next()
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default()
}

async fn answer(state: &AppState, path: &[String], reading: Reading) -> Option<Response<Vec<u8>>> {
    let mail = state.mail().ok()?;
    let id = MessageId::from(path.first()?.clone());
    let (mime, policy, body) = match path.get(1)?.as_str() {
        "body" => {
            let page = mail
                .message_document(&id, reading)
                .await
                .inspect_err(|error| tracing::warn!(%error, "a message could not be shown"))
                .ok()??;
            ("text/html; charset=utf-8".to_owned(), page.policy, page.html.into_bytes())
        }
        "cid" => {
            let image = mail.message_image(&id, path.get(2)?).await.ok()??;
            (
                image.mime,
                "default-src 'none'; style-src 'unsafe-inline'; sandbox".to_owned(),
                image.data,
            )
        }
        _ => return None,
    };
    Response::builder()
        .header(header::CONTENT_TYPE, mime)
        .header(header::CONTENT_SECURITY_POLICY, policy)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::REFERRER_POLICY, "no-referrer")
        // Looking up the servers of links would tell their owners that the message was opened.
        .header("x-dns-prefetch-control", "off")
        .header(header::CACHE_CONTROL, "no-store")
        .body(body)
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_content_identifiers() {
        assert_eq!(decoded("logo%40x+1&y"), "logo@x+1&y");
    }
}
