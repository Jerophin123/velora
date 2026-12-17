//! Style sheets and colours of messages.

use cssparser::{
    AtRuleParser, BasicParseErrorKind, CowRcStr, DeclarationParser, ParseError, Parser,
    ParserState, QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser, StyleSheetParser, Token,
    color::{parse_hash_color, parse_named_color},
};

/// Layout and text properties that email uses. Nothing here can cover other parts of the window,
/// which the isolated frame prevents as well.
pub const PROPERTIES: &[&str] = &[
    "align-content",
    "align-items",
    "align-self",
    "background",
    "background-clip",
    "background-color",
    "background-image",
    "background-origin",
    "background-position",
    "background-repeat",
    "background-size",
    "border",
    "border-bottom",
    "border-bottom-color",
    "border-bottom-left-radius",
    "border-bottom-right-radius",
    "border-bottom-style",
    "border-bottom-width",
    "border-collapse",
    "border-color",
    "border-left",
    "border-left-color",
    "border-left-style",
    "border-left-width",
    "border-radius",
    "border-right",
    "border-right-color",
    "border-right-style",
    "border-right-width",
    "border-spacing",
    "border-style",
    "border-top",
    "border-top-color",
    "border-top-left-radius",
    "border-top-right-radius",
    "border-top-style",
    "border-top-width",
    "border-width",
    "box-shadow",
    "box-sizing",
    "caption-side",
    "clear",
    "color",
    "column-gap",
    "direction",
    "display",
    "empty-cells",
    "flex",
    "flex-basis",
    "flex-direction",
    "flex-flow",
    "flex-grow",
    "flex-shrink",
    "flex-wrap",
    "float",
    "font",
    "font-family",
    "font-size",
    "font-style",
    "font-variant",
    "font-weight",
    "gap",
    "height",
    "hyphens",
    "justify-content",
    "letter-spacing",
    "line-height",
    "list-style",
    "list-style-position",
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
    "object-fit",
    "opacity",
    "order",
    "outline",
    "overflow",
    "overflow-wrap",
    "overflow-x",
    "overflow-y",
    "padding",
    "padding-bottom",
    "padding-left",
    "padding-right",
    "padding-top",
    "row-gap",
    "table-layout",
    "text-align",
    "text-decoration",
    "text-decoration-color",
    "text-decoration-line",
    "text-decoration-style",
    "text-indent",
    "text-overflow",
    "text-shadow",
    "text-transform",
    "vertical-align",
    "visibility",
    "white-space",
    "width",
    "word-break",
    "word-spacing",
    "word-wrap",
];

type Failed = ParseError<()>;

/// Keeps rules with known properties, also inside `@media`. Imports, fonts and everything else go.
/// So do rules for dark mode: VELORA darkens messages itself, all in the same way.
pub fn sheet(css: &str) -> String {
    let mut parser = Parser::new(css);
    StyleSheetParser::new(&mut parser, &mut Sheet).flatten().collect()
}

/// The text between two positions, unless it could end the style element.
fn written<'i>(input: &mut Parser<'i>) -> Result<&'i str, Failed> {
    let start = input.position();
    while input.next_including_whitespace_and_comments().is_ok() {}
    let text = input.slice_from(start);
    if text.contains('<') { Err(ParseError::custom(())) } else { Ok(text.trim()) }
}

struct Sheet;

impl<'i> QualifiedRuleParser<'i> for Sheet {
    type Prelude = &'i str;
    type QualifiedRule = String;
    type Error = ();

    fn parse_prelude(&mut self, input: &mut Parser<'i>) -> Result<Self::Prelude, Failed> {
        written(input)
    }

    fn parse_block(
        &mut self,
        selector: Self::Prelude,
        _: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<String, Failed> {
        let kept: String = RuleBodyParser::new(input, &mut Declarations).flatten().collect();
        Ok(if kept.is_empty() { kept } else { format!("{selector}{{{kept}}}") })
    }
}

impl<'i> AtRuleParser<'i> for Sheet {
    type Prelude = &'i str;
    type AtRule = String;
    type Error = ();

    fn parse_prelude(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
    ) -> Result<Self::Prelude, Failed> {
        let query = written(input)?;
        if name.eq_ignore_ascii_case("media")
            && !query.to_ascii_lowercase().contains("prefers-color-scheme")
        {
            Ok(query)
        } else {
            Err(ParseError::from_basic_kind(BasicParseErrorKind::AtRuleInvalid))
        }
    }

    fn parse_block(
        &mut self,
        query: Self::Prelude,
        _: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<String, Failed> {
        let rules: String = StyleSheetParser::new(input, &mut Sheet).flatten().collect();
        Ok(if rules.is_empty() { rules } else { format!("@media {query}{{{rules}}}") })
    }
}

struct Declarations;

impl<'i> DeclarationParser<'i> for Declarations {
    type Declaration = String;
    type Error = ();

    fn parse_value(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
        _: &ParserState,
    ) -> Result<String, Failed> {
        let name = name.to_ascii_lowercase();
        let value = written(input)?;
        if PROPERTIES.binary_search(&name.as_str()).is_err() {
            return Err(ParseError::custom(()));
        }
        Ok(format!("{name}:{value};"))
    }
}

impl<'i> QualifiedRuleParser<'i> for Declarations {
    type Prelude = ();
    type QualifiedRule = String;
    type Error = ();
}

impl AtRuleParser<'_> for Declarations {
    type Prelude = ();
    type AtRule = String;
    type Error = ();
}

impl RuleBodyItemParser<'_, String, ()> for Declarations {
    fn parse_declarations(&self) -> bool {
        true
    }

    fn parse_qualified(&self) -> bool {
        false
    }
}

/// The last background colour among declarations such as `color:red;background:#fff`.
pub fn background(style: &str) -> Option<bool> {
    let lower = style.to_ascii_lowercase();
    lower
        .split(';')
        .filter_map(|declaration| declaration.split_once(':'))
        .filter(|(name, _)| matches!(name.trim(), "background" | "background-color"))
        .filter_map(|(_, value)| dark(value))
        .next_back()
}

/// Whether the first colour in a value is dark. `None` if there is none, or it is see-through.
pub fn dark(value: &str) -> Option<bool> {
    let mut parser = Parser::new(value);
    while let Ok(token) = parser.next().cloned() {
        let colour = match &token {
            Token::Hash(hex) | Token::IDHash(hex) => {
                parse_hash_color(hex.as_bytes()).ok().map(|(r, g, b, a)| ([r, g, b], a))
            }
            Token::Ident(name) => parse_named_color(name).ok().map(|(r, g, b)| ([r, g, b], 1.0)),
            Token::Function(name) if name.to_ascii_lowercase().starts_with("rgb") => parser
                .parse_nested_block(|inner| -> Result<_, Failed> {
                    let mut parts = Vec::new();
                    while let Ok(token) = inner.next() {
                        match token {
                            Token::Number { value, .. } => parts.push(*value),
                            Token::Percentage { unit_value, .. } => {
                                let whole = if parts.len() < 3 { 255.0 } else { 1.0 };
                                parts.push(unit_value * whole);
                            }
                            _ => {}
                        }
                    }
                    Ok(parts)
                })
                .ok()
                .filter(|parts| parts.len() >= 3)
                .map(|p| {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let byte = |value: f32| value.clamp(0.0, 255.0) as u8;
                    ([byte(p[0]), byte(p[1]), byte(p[2])], p.get(3).copied().unwrap_or(1.0))
                }),
            _ => None,
        };
        if let Some(([r, g, b], alpha)) = colour {
            let light = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
            return (alpha > 0.5).then_some(light < 110.0);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn properties_are_sorted() {
        assert!(PROPERTIES.is_sorted());
    }

    #[test]
    fn keeps_known_rules_only() {
        let kept = sheet(
            "<!-- @import url(https://x.example/a.css); @font-face{font-family:A;src:url(x)} \
             .a > b, #c{color:red !important;position:fixed;behavior:url(x);Width:1px} \
             @media (max-width:600px){.a{display:block}} .empty{position:fixed} \
             @media (prefers-color-scheme: dark){.a{color:#fff}} @charset 'x'; .z{margin:0} -->",
        );
        assert_eq!(
            kept,
            ".a > b, #c{color:red !important;width:1px;}\
             @media (max-width:600px){.a{display:block;}}.z{margin:0;}"
        );
    }

    #[test]
    fn cannot_leave_the_style_element() {
        for css in [
            ".a{color:red</style><script>alert(1)</script>}",
            ".a</style><img src=x>{color:red}",
            ".a{font-family:'</style><script>'}",
            "@media x</style>{.a{color:red}}",
            ".a{color:/*</style>*/red}",
        ] {
            assert!(!sheet(css).contains('<'), "{css}");
        }
    }

    #[test]
    fn survives_broken_style_sheets() {
        for css in [".a{color:red", "}}}.a{color:red}", ".a{color:red;;:x;b}", "@media{", "{", ""] {
            let _ = sheet(css);
        }
        assert_eq!(sheet(".a{color:;b:c;width:2px}"), ".a{color:;width:2px;}");
    }

    #[test]
    fn tells_dark_colours_from_light_ones() {
        for value in ["#000", "#1a1a2eff", "navy", "rgb(10, 20, 30)", "url(x) #111 no-repeat"] {
            assert_eq!(dark(value), Some(true), "{value}");
        }
        for value in ["#fff", "white", "#F4F4F4", "rgba(255,255,255,.9)", "rgb(90% 90% 90%)"] {
            assert_eq!(dark(value), Some(false), "{value}");
        }
        for value in ["transparent", "none", "rgba(0,0,0,0)", "", "url(x)"] {
            assert_eq!(dark(value), None, "{value}");
        }
        assert_eq!(background("color:#fff;Background-Color:#000"), Some(true));
        assert_eq!(background("color:#000"), None);
    }
}
