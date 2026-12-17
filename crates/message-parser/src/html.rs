use std::{borrow::Cow, collections::HashSet, sync::LazyLock};

use ammonia::{Builder, UrlRelative};

/// Layout and text properties that email uses. Nothing here can cover other parts of the window,
/// which the isolated frame prevents as well.
const STYLES: &[&str] = &[
    "background",
    "background-color",
    "background-image",
    "background-position",
    "background-repeat",
    "background-size",
    "border",
    "border-bottom",
    "border-collapse",
    "border-color",
    "border-left",
    "border-radius",
    "border-right",
    "border-spacing",
    "border-style",
    "border-top",
    "border-width",
    "box-sizing",
    "clear",
    "color",
    "direction",
    "display",
    "float",
    "font",
    "font-family",
    "font-size",
    "font-style",
    "font-variant",
    "font-weight",
    "height",
    "letter-spacing",
    "line-height",
    "list-style",
    "list-style-type",
    "margin",
    "margin-bottom",
    "margin-left",
    "margin-right",
    "margin-top",
    "max-height",
    "max-width",
    "min-height",
    "min-width",
    "overflow",
    "overflow-wrap",
    "padding",
    "padding-bottom",
    "padding-left",
    "padding-right",
    "padding-top",
    "table-layout",
    "text-align",
    "text-decoration",
    "text-indent",
    "text-transform",
    "vertical-align",
    "white-space",
    "width",
    "word-break",
    "word-spacing",
    "word-wrap",
];

static INCOMING: LazyLock<Builder<'static>> = LazyLock::new(|| {
    let mut builder = Builder::default();
    builder
        .add_tags(["font", "center", "big", "tt", "strike", "u", "s"])
        .add_generic_attributes([
            "style", "align", "valign", "bgcolor", "width", "height", "border", "color", "dir",
            "role",
        ])
        .add_tag_attributes("table", ["cellpadding", "cellspacing"])
        .add_tag_attributes("font", ["face", "size"])
        .filter_style_properties(STYLES.iter().copied().collect())
        .url_schemes(HashSet::from(["http", "https", "mailto", "cid", "data"]))
        .url_relative(UrlRelative::Deny)
        .link_rel(Some("noopener noreferrer"))
        .attribute_filter(|element, attribute, value| match (element, attribute) {
            // Shows the real target instead, see `reveal_links`.
            ("a", "title") => None,
            ("img", "src") if starts_with(value, "cid:") => {
                Some(format!("cid:{}", &value[4..]).into())
            }
            ("img", "src") if starts_with(value, "data:") => {
                starts_with(value, "data:image/").then_some(Cow::Borrowed(value))
            }
            (_, "src" | "href" | "cite")
                if starts_with(value, "data:") || starts_with(value, "cid:") =>
            {
                None
            }
            _ => Some(Cow::Borrowed(value)),
        });
    builder
});

fn starts_with(value: &str, prefix: &str) -> bool {
    value.get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

/// Keeps structure, inline styles, links and images. Removes scripts, forms, frames, style sheets,
/// event handlers and every URL scheme other than web, mail and embedded images.
///
/// Remote images keep their address: the frame's content security policy decides whether they load.
pub fn sanitize(html: &str) -> String {
    // Embedded images are served from the frame's own address, next to the message.
    reveal_links(&INCOMING.clean(html).to_string().replace("src=\"cid:", "src=\"cid/"))
}

/// Gives every link a tooltip with its target, since the text of a link can claim anything.
fn reveal_links(safe: &str) -> String {
    const HREF: &str = " href=\"";
    let mut revealed = String::with_capacity(safe.len() + safe.len() / 8);
    let mut rest = safe;
    while let Some(at) = rest.find(HREF) {
        let value = &rest[at + HREF.len()..];
        // Only inside a link's own tag. Text can contain the same characters.
        let tag =
            revealed.rfind('<').map_or("", |start| &revealed[start..]).to_owned() + &rest[..at];
        let tag = tag.rfind('<').map_or("", |start| &tag[start..]);
        revealed.push_str(&rest[..at]);
        if let (true, Some(end)) = (tag.starts_with("<a") && !tag.contains('>'), value.find('"')) {
            revealed.push_str(&format!(" title=\"{}\"", &value[..end]));
        }
        revealed.push_str(HREF);
        rest = value;
    }
    revealed + rest
}

/// For messages written here, including quoted ones.
pub fn sanitize_outgoing(html: &str) -> String {
    INCOMING.clean(html).to_string().replace(" rel=\"noopener noreferrer\"", "")
}

pub(crate) fn has_remote_content(safe: &str) -> bool {
    let lower = safe.to_lowercase();
    lower.contains("src=\"http") || lower.contains("url(")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_everything_active() {
        for attack in [
            "<script>alert(1)</script>",
            "<img src=x onerror=alert(1)>",
            "<a href=\"javascript:alert(1)\">x</a>",
            "<a href=\"data:text/html,<script>alert(1)</script>\">x</a>",
            "<iframe src=\"https://evil.example\"></iframe>",
            "<form action=\"https://evil.example\"><input name=p></form>",
            "<svg><script>alert(1)</script></svg>",
            "<math><mtext><table><mglyph><style><img src=x onerror=alert(1)>",
            "<meta http-equiv=refresh content=\"0;url=https://evil.example\">",
            "<base href=\"https://evil.example/\">",
            "<link rel=stylesheet href=\"https://evil.example/x.css\">",
            "<style>@import 'https://evil.example/x.css';</style>",
            "<object data=\"x\"></object><embed src=x>",
        ] {
            let safe = sanitize(attack).to_lowercase();
            for banned in [
                "alert", "evil", "<script", "<iframe", "<form", "<input", "<style", "onerror",
                "<svg",
            ] {
                assert!(!safe.contains(banned) || safe.contains("&lt;"), "{attack} -> {safe}");
            }
        }
    }

    #[test]
    fn keeps_what_email_needs() {
        let safe = sanitize(
            "<table width=600 bgcolor=#fff><tr><td style=\"color: red; position: fixed\">\
             <a href=\"https://a.example/?q=1&amp;r=2\">go</a><img src=\"cid:logo@x\"></td></tr></table>",
        );
        assert!(safe.contains("width=\"600\"") && safe.contains("color:"), "{safe}");
        assert!(!safe.contains("position"), "{safe}");
        assert!(safe.contains("href=\"https://a.example/?q=1&amp;r=2\""), "{safe}");
        assert!(safe.contains("src=\"cid/logo@x\""), "{safe}");
        assert!(!has_remote_content(&safe));
    }

    #[test]
    fn links_show_where_they_lead() {
        let safe = sanitize(
            "<a title=\"https://bank.example\" href=\"https://evil.example/?a=1&b=2\">https://bank.example</a> href=\"x\"",
        );
        assert!(safe.contains("title=\"https://evil.example/?a=1&amp;b=2\""), "{safe}");
        assert!(!safe.contains("title=\"https://bank.example"), "{safe}");
        assert!(safe.ends_with(" href=\"x\""), "{safe}");
    }

    #[test]
    fn finds_remote_content() {
        for html in [
            "<img src=\"https://t.example/p.gif\">",
            "<div style=\"background-image: url(https://t.example/p.gif)\">x</div>",
        ] {
            assert!(has_remote_content(&sanitize(html)), "{html}");
        }
        assert!(!has_remote_content(&sanitize("<a href=\"https://a.example\">x</a>")));
        // Without a scheme the address is ambiguous, so it goes.
        assert!(!sanitize("<img src=\"//t.example/p.gif\">").contains("t.example"));
    }
}
