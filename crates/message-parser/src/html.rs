use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    collections::HashSet,
    sync::LazyLock,
};

use ammonia::{Builder, UrlRelative};
use html5ever::{
    tendril::StrTendril,
    tokenizer::{
        BufferQueue, Tag, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer,
        states::{Rawtext, Rcdata, ScriptData},
    },
};

use crate::css;

fn builder() -> Builder<'static> {
    let mut builder = Builder::default();
    builder
        .add_tags(["font", "center", "big", "tt", "strike", "u", "s"])
        // Otherwise the text of the title would become the first line of the message.
        .add_clean_content_tags(["title"])
        .add_generic_attributes([
            "style", "align", "valign", "bgcolor", "width", "height", "border", "color", "dir",
            "role",
        ])
        .add_tag_attributes("table", ["cellpadding", "cellspacing"])
        .add_tag_attributes("font", ["face", "size"])
        .filter_style_properties(css::PROPERTIES.iter().copied().collect())
        .url_schemes(HashSet::from(["http", "https", "mailto", "cid", "data"]))
        .url_relative(UrlRelative::Deny)
        .link_rel(Some("noopener noreferrer"))
        .attribute_filter(|element, attribute, value| match (element, attribute) {
            // Shows the real target instead, see `reveal_links`.
            ("a", "title") => None,
            (_, "background") => (starts_with(value, "https://") || starts_with(value, "http://"))
                .then_some(Cow::Borrowed(value)),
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
}

static OUTGOING: LazyLock<Builder<'static>> = LazyLock::new(builder);

/// Also keeps what the style sheets of a message refer to.
static INCOMING: LazyLock<Builder<'static>> = LazyLock::new(|| {
    let mut builder = builder();
    builder.add_generic_attributes(["class", "id"]);
    for element in ["div", "table", "td", "th", "tr"] {
        builder.add_tag_attributes(element, ["background"]);
    }
    builder
});

fn starts_with(value: &str, prefix: &str) -> bool {
    value.get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

/// Keeps structure, styles, links and images. Removes scripts, forms, frames, event handlers and
/// every URL scheme other than web, mail and embedded images. Style sheets keep known properties.
///
/// Remote images keep their address: the frame's content security policy decides whether they load.
///
/// The result is a style element and a body, if the message has them, and what is in the body.
pub fn sanitize(html: &str) -> String {
    // Embedded images are served from the frame's own address, next to the message.
    let content = INCOMING.clean(html).to_string().replace("src=\"cid:", "src=\"cid/");
    let content = reveal_links(&content);
    let outside = Outside::read(html);
    let style = css::sheet(&outside.styles.take());
    let style = if style.is_empty() { style } else { format!("<style>{style}</style>") };
    match outside.body.take() {
        Some(body) => format!("{style}{}{content}</body>", body_tag(&body)),
        None => style + &content,
    }
}

/// The start of the body, with the attributes that a `div` may have.
fn body_tag(tag: &Tag) -> String {
    let mut attributes = String::new();
    for attribute in &tag.attrs {
        let value = attribute.value.replace('&', "&amp;").replace('"', "&quot;");
        match &*attribute.name.local {
            // Before the styles, which count more.
            "text" => attributes.insert_str(0, &format!(" color=\"{value}\"")),
            name @ ("class" | "id" | "style" | "bgcolor" | "background" | "dir") => {
                attributes.push_str(&format!(" {name}=\"{value}\""));
            }
            _ => {}
        }
    }
    let clean = INCOMING.clean(&format!("<div{attributes}></div>")).to_string();
    let attributes = clean.strip_prefix("<div").and_then(|rest| rest.strip_suffix("></div>"));
    format!("<body{}>", attributes.unwrap_or_default().replace(" color=", " text="))
}

/// What the parser of fragments ignores: style sheets and the body element.
#[derive(Default)]
struct Outside {
    styles: RefCell<String>,
    body: RefCell<Option<Tag>>,
    /// Dark and light backgrounds. The one of the body counts twice.
    backgrounds: Cell<(u32, u32)>,
    in_style: Cell<bool>,
}

impl Outside {
    fn read(html: &str) -> Self {
        let input = BufferQueue::default();
        input.push_back(StrTendril::from(html));
        let tokenizer = Tokenizer::new(Self::default(), Default::default());
        let _ = tokenizer.feed(&input);
        tokenizer.end();
        tokenizer.sink
    }

    fn count(&self, dark: bool, weight: u32) {
        let (darks, lights) = self.backgrounds.get();
        self.backgrounds.set(if dark {
            (darks + weight, lights)
        } else {
            (darks, lights + weight)
        });
    }
}

impl TokenSink for Outside {
    type Handle = ();

    fn process_token(&self, token: Token, _: u64) -> TokenSinkResult<()> {
        match token {
            Token::CharacterTokens(text) if self.in_style.get() => {
                self.styles.borrow_mut().push_str(&text);
            }
            Token::TagToken(tag) => {
                let start = tag.kind == TagKind::StartTag;
                let name = tag.name.clone();
                self.in_style.set(start && &*name == "style");
                if !start {
                    return TokenSinkResult::Continue;
                }
                let found = tag.attrs.iter().filter_map(|a| match &*a.name.local {
                    "bgcolor" => css::dark(&a.value),
                    "style" => css::background(&a.value),
                    _ => None,
                });
                if let Some(dark) = found.last() {
                    self.count(dark, if &*name == "body" { 2 } else { 1 });
                }
                match &*name {
                    "body" => {
                        self.body.borrow_mut().get_or_insert(tag);
                    }
                    "style" | "xmp" | "iframe" | "noembed" | "noframes" => {
                        return TokenSinkResult::RawData(Rawtext);
                    }
                    "script" => return TokenSinkResult::RawData(ScriptData),
                    "title" | "textarea" => return TokenSinkResult::RawData(Rcdata),
                    _ => {}
                }
            }
            _ => {}
        }
        TokenSinkResult::Continue
    }
}

/// Whether a message is mostly light text on dark backgrounds already.
pub fn is_dark(safe: &str) -> bool {
    let outside = Outside::read(safe);
    let styles = outside.styles.take();
    if let Some(dark) = styles
        .split('}')
        .filter_map(|rule| rule.split_once('{'))
        .filter(|(selectors, _)| selectors.split(',').any(|one| one.trim() == "body"))
        .filter_map(|(_, declarations)| css::background(declarations))
        .next_back()
    {
        outside.count(dark, 2);
    }
    let (dark, light) = outside.backgrounds.get();
    dark > light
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
    OUTGOING.clean(html).to_string().replace(" rel=\"noopener noreferrer\"", "")
}

pub(crate) fn has_remote_content(safe: &str) -> bool {
    let lower = safe.to_lowercase();
    lower.contains("src=\"http") || lower.contains("background=\"http") || lower.contains("url(")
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
            for banned in
                ["alert", "evil", "<script", "<iframe", "<form", "<input", "onerror", "<svg"]
            {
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
    fn keeps_the_look_of_the_whole_page() {
        let safe = sanitize(
            "<html><head><title>Not text</title><style>body{margin:0}.w{color:#fff}</style>\
             <!--[if mso]><style>.mso{color:red}</style><![endif]--></head>\
             <body class=\"b\" bgcolor=\"#101820\" text=\"#eee\" onload=\"alert(1)\" style=\"position:fixed;padding:0\">\
             <td><p class=\"w\">Hello</p></td></body></html>",
        );
        assert!(safe.starts_with("<style>body{margin:0;}.w{color:#fff;}</style><body "), "{safe}");
        for part in
            ["class=\"b\"", "bgcolor=\"#101820\"", "text=\"#eee\"", "padding", "class=\"w\""]
        {
            assert!(safe.contains(part), "{part} is missing: {safe}");
        }
        for part in ["Not text", "mso", "onload", "alert", "position"] {
            assert!(!safe.contains(part), "{part} is still there: {safe}");
        }
        let attack = sanitize("<body bgcolor='\"><script>alert(1)</script>'>x</body>");
        assert!(!attack.contains("<script"), "{attack}");
        assert_eq!(sanitize("<p>x</p>"), "<p>x</p>");
        assert!(!sanitize_outgoing("<p class=a id=b>x</p>").contains("class"));
    }

    #[test]
    fn recognises_messages_that_are_dark_already() {
        for dark in [
            "<body bgcolor=#000><p>x</p></body>",
            "<style>body, td{background:#111;color:#eee}</style><p>x</p>",
            "<table style=\"background-color:rgb(20,20,20)\"><tr><td>x</td></tr></table>",
        ] {
            assert!(is_dark(&sanitize(dark)), "{dark}");
        }
        for light in [
            "<p>x</p>",
            "<body bgcolor=#fff><table bgcolor=#000><tr><td>Header</td></tr></table></body>",
            "<style>.button{background:#000}</style><p>x</p>",
        ] {
            assert!(!is_dark(&sanitize(light)), "{light}");
        }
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
