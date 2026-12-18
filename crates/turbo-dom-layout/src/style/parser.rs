//! A small CSS parser for the v1 supported subset (§4.1). Hand-rolled rather
//! than built on Servo's `selectors`/`cssparser` stack: the subset is narrow,
//! and a focused parser keeps the engine dependency-light and deterministic.
//! At-rules (`@page`, `@media`, …) are sliced out here and handled elsewhere
//! (page geometry in the pagination phase); unknown at-rules are dropped.
//! Selector lists are parsed by turbo-dom's one selector engine
//! ([`parse_for_cascade`]), with Chrome's stylesheet validity.

use turbo_dom::rtdom::query::{
    match_for_cascade, parse_for_cascade, CascadeSelector, SelectorList, Specificity,
};
use turbo_dom::Handle;

/// A single `property: value` declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub property: String,
    pub value: String,
    pub important: bool,
}

/// A style rule: a selector list sharing a declaration block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub selectors: RuleSelectors,
    pub declarations: Vec<Declaration>,
}

/// A style rule's selector list: its prelude text and, when Chrome accepts it, the
/// parsed list. An invalid list keeps its rule (and that rule's place in the source
/// order) but never matches.
#[derive(Debug, Clone)]
pub struct RuleSelectors {
    prelude: String,
    list: Option<SelectorList>,
    pub(crate) layer_path: Vec<super::layer_order::LayerComponent>,
    pub(crate) layer_position: Option<usize>,
}

impl PartialEq for RuleSelectors {
    fn eq(&self, other: &Self) -> bool {
        self.prelude == other.prelude
    }
}

impl Eq for RuleSelectors {}

impl RuleSelectors {
    /// Parse a rule prelude (see [`parse_for_cascade`]).
    #[must_use]
    pub fn parse(prelude: &str) -> Self {
        RuleSelectors {
            prelude: prelude.to_string(),
            list: parse_for_cascade(prelude).ok(),
            layer_path: Vec::new(),
            layer_position: None,
        }
    }

    /// The prelude text.
    #[must_use]
    pub fn prelude(&self) -> &str {
        &self.prelude
    }

    /// Whether the list is valid (an invalid one never matches).
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.list.is_some()
    }

    /// The complex selectors (none when invalid).
    #[must_use]
    pub fn selectors(&self) -> &[CascadeSelector] {
        self.list.as_ref().map_or(&[], SelectorList::selectors)
    }

    /// The highest specificity among the selectors matching `h` through `nav`.
    pub(crate) fn best_match(&self, nav: &super::Navigator, h: Handle) -> Option<Specificity> {
        self.selectors()
            .iter()
            .filter(|s| match_for_cascade(nav, h, s))
            .map(CascadeSelector::specificity)
            .max()
    }
}

/// Whether a prelude takes a rule slot: it has some character besides whitespace, commas
/// and combinators (what the legacy parser required before keeping a rule). A rule whose
/// list Chrome rejects still takes its slot (and never matches), so the cascade order of
/// every other rule is unchanged.
fn takes_rule_slot(prelude: &str) -> bool {
    prelude
        .chars()
        .any(|c| !(c.is_whitespace() || matches!(c, ',' | '>' | '+' | '~')))
}

/// A parsed stylesheet plus any at-rule preludes/bodies kept verbatim for later
/// phases (e.g. `@page`). Each at-rule remembers where it sat among the qualified
/// rules ([`Stylesheet::at_rule_position`]), so the cascade can place a conditional
/// group rule's contents at its source position.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stylesheet {
    pub rules: Vec<Rule>,
    pub at_rules: Vec<AtRule>,
    /// Per at-rule: how many of `rules` precede it in the source.
    at_rule_positions: Vec<usize>,
    at_rule_statements: Vec<bool>,
}

impl Stylesheet {
    /// Whether this at-rule ended in a semicolon rather than a block.
    #[must_use]
    pub fn at_rule_is_statement(&self, index: usize) -> bool {
        self.at_rule_statements.get(index).copied().unwrap_or(false)
    }

    /// How many of [`Stylesheet::rules`] precede at-rule `index` in the source. An
    /// at-rule pushed by hand (no recorded position) counts as following every rule.
    #[must_use]
    pub fn at_rule_position(&self, index: usize) -> usize {
        self.at_rule_positions
            .get(index)
            .copied()
            .unwrap_or(self.rules.len())
            .min(self.rules.len())
    }
}

/// An at-rule kept for a later phase, e.g. `@page { ... }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtRule {
    pub name: String,
    pub prelude: String,
    pub body: String,
}

/// Remove `/* ... */` comments from CSS source.
pub fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(open) = rest.find("/*") {
        out.push_str(&rest[..open]);
        let after = &rest[open + 2..];
        rest = after.find("*/").map_or("", |close| &after[close + 2..]);
    }
    out.push_str(rest);
    out
}

fn preserves_css_space(property: &str) -> bool {
    property.starts_with("--")
        || property.starts_with("margin")
        || property.starts_with("padding")
        || property.starts_with("border")
        || matches!(
            property,
            "left"
                | "right"
                | "top"
                | "bottom"
                | "inset"
                | "inset-block"
                | "inset-inline"
                | "inset-block-start"
                | "inset-block-end"
                | "inset-inline-start"
                | "inset-inline-end"
                | "flex-grow"
                | "flex-shrink"
                | "flex-basis"
                | "width"
                | "height"
                | "min-width"
                | "max-width"
                | "min-height"
                | "max-height"
                | "inline-size"
                | "block-size"
                | "min-inline-size"
                | "max-inline-size"
                | "min-block-size"
                | "max-block-size"
                | "display"
                | "direction"
                | "writing-mode"
                | "flex-direction"
                | "flex-wrap"
                | "justify-content"
                | "align-items"
                | "position"
                | "overflow"
                | "overflow-x"
                | "overflow-y"
                | "transform"
                | "translate"
                | "rotate"
                | "scale"
                | "will-change"
                | "flex"
                | "flex-flow"
                | "-webkit-flex-flow"
                | "grid-template-columns"
                | "grid-template-rows"
                | "grid-auto-rows"
                | "grid-auto-columns"
                | "grid-auto-flow"
                | "grid-gap"
                | "column-gap"
                | "row-gap"
                | "gap"
        )
}

/// Parse a single declaration like `font-weight: 700 !important`.
fn parse_declaration(text: &str) -> Option<Declaration> {
    let mut input = cssparser::ParserInput::new(text);
    let mut parser = cssparser::Parser::new(&mut input);
    let name = parser.expect_ident_cloned().ok()?;
    parser.expect_colon().ok()?;
    let raw_val = &text[parser.position().byte_index()..];
    let property = if name.starts_with("--") {
        name.to_string()
    } else {
        name.to_ascii_lowercase()
    };
    if property.is_empty() {
        // tarpaulin::unreachable: successful CSS identifier token always has nonempty text
        return None;
    }
    let (value, important) = if preserves_css_space(&property) {
        fn css_trim(s: &str) -> &str {
            s.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c'))
        }
        let value = css_trim(raw_val);
        split_css_important(value)
    } else {
        split_important(raw_val.trim())
    };
    if value.is_empty() && !property.starts_with("--") {
        return None;
    }
    Some(Declaration {
        property,
        value,
        important,
    })
}

// Recognize the final top-level CSS priority without treating text inside a
// string, function, or block as a declaration priority.
fn split_css_important(value: &str) -> (String, bool) {
    use cssparser::{parse_important, Delimiter, ParseError, Parser, ParserInput};
    if !value.contains('!') {
        return (value.to_owned(), false);
    }
    let mut input = ParserInput::new(value);
    let mut parser = Parser::new(&mut input);
    loop {
        let scanned: Result<(), ParseError<'_, ()>> =
            parser.parse_until_before(Delimiter::Bang, |part| {
                while part.next().is_ok() {}
                Ok(())
            });
        if scanned.is_err() || parser.is_exhausted() {
            break;
        }
        let before = parser.position().byte_index();
        if parser.try_parse(parse_important).is_ok() && parser.is_exhausted() {
            let head =
                value[..before].trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c'));
            return (head.to_string(), true);
        }
        if parser.next().is_err() {
            break;
        }
    }
    (value.to_owned(), false)
}

fn split_important(value: &str) -> (String, bool) {
    match value.strip_suffix("!important") {
        Some(head) => (head.trim().to_string(), true),
        None => (value.trim().to_string(), false),
    }
}

/// Parse a `;`-separated declaration block body. Splits on top-level `;` only —
/// a `;` inside `url(...)` (a `data:image/svg+xml;utf8,<svg…>` mask) or a quoted
/// string is part of the value, not a declaration separator.
#[must_use]
pub fn parse_declarations(body: &str) -> Vec<Declaration> {
    use cssparser::{Delimiter, ParseError, Parser, ParserInput};
    let mut input = ParserInput::new(body);
    let mut parser = Parser::new(&mut input);
    let mut out = Vec::new();
    loop {
        let start = parser.position().byte_index();
        let scan: Result<(), ParseError<'_, ()>> =
            parser.parse_until_before(Delimiter::Semicolon, |part| {
                while part.next().is_ok() {}
                Ok(())
            });
        let end = parser.position().byte_index();
        if let Some(declaration) = parse_declaration(&body[start..end]) {
            out.push(declaration);
        }
        if scan.is_err() || parser.next_including_whitespace_and_comments().is_err() {
            break;
        }
    }
    out
}

/// A top-level chunk of the stylesheet: either a qualified rule or an at-rule.
struct Chunk {
    prelude: String,
    body: String,
    is_at_rule: bool,
    statement: bool,
}

fn finish_chunk(prelude: &str, body: &str, statement: bool) -> Option<Chunk> {
    let trimmed = prelude.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(Chunk {
        prelude: trimmed.to_string(),
        body: body.to_string(),
        is_at_rule: trimmed.starts_with('@'),
        statement,
    })
}

/// Split a stylesheet into top-level brace-delimited chunks, tracking nesting so
/// at-rule bodies with inner braces stay intact.
fn split_chunks(css: &str) -> Vec<Chunk> {
    let mut chunks = Vec::new();
    let mut scan = Scan::default();
    for ch in css.chars() {
        scan.feed(ch, &mut chunks);
    }
    chunks
}

#[derive(Default)]
struct Scan {
    prelude: String,
    body: String,
    depth: u32,
    prelude_nesting: u32,
    prelude_quote: Option<char>,
    prelude_escape: bool,
}

impl Scan {
    fn feed(&mut self, ch: char, chunks: &mut Vec<Chunk>) {
        if self.depth == 0 && self.feed_prelude(ch, chunks) {
            return;
        }
        self.feed_body(ch, chunks);
    }

    fn feed_prelude(&mut self, ch: char, chunks: &mut Vec<Chunk>) -> bool {
        if self.prelude_escape {
            self.prelude_escape = false;
            self.prelude.push(ch);
            return true;
        }
        if ch == '\\' {
            self.prelude_escape = true;
            self.prelude.push(ch);
            return true;
        }
        if let Some(quote) = self.prelude_quote {
            if ch == quote {
                self.prelude_quote = None;
            }
            self.prelude.push(ch);
            return true;
        }
        if matches!(ch, '\'' | '"') {
            self.prelude_quote = Some(ch);
            self.prelude.push(ch);
            return true;
        }
        match ch {
            '(' | '[' => self.prelude_nesting += 1,
            ')' | ']' => self.prelude_nesting = self.prelude_nesting.saturating_sub(1),
            ';' if self.prelude_nesting == 0 && self.prelude.trim_start().starts_with('@') => {
                if let Some(chunk) = finish_chunk(&self.prelude, "", true) {
                    chunks.push(chunk);
                }
                self.prelude.clear();
                return true;
            }
            _ => {}
        }
        false
    }

    fn feed_body(&mut self, ch: char, chunks: &mut Vec<Chunk>) {
        match ch {
            '{' if self.depth == 0 => self.depth = 1,
            '{' => self.push_nested(ch, true),
            '}' if self.depth == 1 => self.close(chunks),
            '}' => self.push_nested(ch, false),
            _ if self.depth == 0 => self.prelude.push(ch),
            _ => self.body.push(ch),
        }
    }

    fn push_nested(&mut self, ch: char, opening: bool) {
        self.depth = if opening {
            self.depth + 1
        } else {
            self.depth - 1
        };
        self.body.push(ch);
    }

    fn close(&mut self, chunks: &mut Vec<Chunk>) {
        if let Some(chunk) = finish_chunk(&self.prelude, &self.body, false) {
            chunks.push(chunk);
        }
        self.prelude.clear();
        self.body.clear();
        self.depth = 0;
    }
}

fn at_rule_from(chunk: &Chunk) -> AtRule {
    let prelude = chunk.prelude.trim_start_matches('@');
    // The name ends at the first whitespace *or* `(` — `@media(min-width:640px)`
    // (no space, common in minified CSS) must still yield name `media`, not
    // `media(min-width:640px)`, or the whole media block is dropped.
    let (name, rest) = match prelude.find(|c: char| c.is_whitespace() || c == '(') {
        Some(i) => (&prelude[..i], &prelude[i..]),
        None => (prelude, ""),
    };
    AtRule {
        name: name.trim().to_ascii_lowercase(),
        prelude: rest.trim().to_string(),
        body: chunk.body.trim().to_string(),
    }
}

fn rule_from(chunk: &Chunk) -> Option<Rule> {
    if !takes_rule_slot(&chunk.prelude) {
        return None;
    }
    Some(Rule {
        selectors: RuleSelectors::parse(&chunk.prelude),
        declarations: parse_declarations(&chunk.body),
    })
}

fn absorb(sheet: &mut Stylesheet, chunk: &Chunk) {
    if chunk.is_at_rule {
        sheet.at_rules.push(at_rule_from(chunk));
        sheet.at_rule_positions.push(sheet.rules.len());
        sheet.at_rule_statements.push(chunk.statement);
    } else if let Some(rule) = rule_from(chunk) {
        sheet.rules.push(rule);
    }
}

/// Parse a CSS stylesheet into qualified rules and at-rules.
#[must_use]
pub fn parse_stylesheet(css: &str) -> Stylesheet {
    let cleaned = strip_comments(css);
    let mut sheet = Stylesheet::default();
    for chunk in split_chunks(&cleaned) {
        absorb(&mut sheet, &chunk);
    }
    sheet
}

#[cfg(test)]
mod relative_inset_whitespace_tests {
    use super::parse_declarations;

    #[test]
    fn css_priority_is_token_aware() {
        let values = parse_declarations(
            r#"width:calc(10px + 2px) ! IMPORTANT;inline-size:52px !/**/ImPoRtAnT;left:2px !\69mportant;--literal:"!important";--nested:var(--v, !important);top:1px !importantjunk;right:2px ! important"#,
        );
        assert_eq!(values[0].value, "calc(10px + 2px)");
        assert!(values[0].important);
        assert_eq!(values[1].value, "52px");
        assert!(values[1].important);
        assert!(values[2].important);
        assert!(!values[3].important);
        assert_eq!(values[3].value, "\"!important\"");
        assert!(!values[4].important);
        assert!(!values[5].important);
        assert!(!values[6].important);
    }

    #[test]
    fn inset_values_trim_only_css_whitespace() {
        let values = parse_declarations("left: 1px  !important;top:2px\u{a0};right:3px\x0b");
        assert_eq!(values[0].value, "1px");
        assert!(values[0].important);
        assert_eq!(values[1].value, "2px\u{a0}");
        assert_eq!(values[2].value, "3px\x0b");
        let flex =
            parse_declarations("flex-grow: 1 !important;flex-shrink:1\u{a0};flex-basis:auto\x0b");
        assert_eq!(flex[0].value, "1");
        assert!(flex[0].important);
        assert_eq!(flex[1].value, "1\u{a0}");
        assert_eq!(flex[2].value, "auto\x0b");
        let sizes = parse_declarations(
            "width:100px\u{a0};inline-size:1px\x0b;transform:translate(1px,0px)\u{a0}",
        );
        assert_eq!(sizes[0].value, "100px\u{a0}");
        assert_eq!(sizes[1].value, "1px\x0b");
        assert_eq!(sizes[2].value, "translate(1px,0px)\u{a0}");
    }
}

#[cfg(test)]
mod malformed_priority_tests {
    #[test]
    fn unmatched_close_after_priority_keeps_the_unproved_value() {
        for value in ["red!important )", "red!important ]", "red!important }"] {
            assert_eq!(super::split_css_important(value), (value.to_owned(), false));
        }
        assert_eq!(
            super::split_css_important("red!important"),
            ("red".to_owned(), true)
        );
    }
}

#[cfg(test)]
mod mapped_scanner_controls {
    use super::*;

    #[test]
    fn quoted_preludes_keep_semicolons_braces_and_escaped_quotes() {
        let chunks =
            split_chunks(r#"@import url("a;{b}.css");[data-x='{;}'][data-y="a\"b"]{color:red}"#);
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].prelude, r#"@import url("a;{b}.css")"#);
        assert!(chunks[0].is_at_rule);
        assert!(chunks[0].statement);
        assert!(chunks[0].body.is_empty());
        assert_eq!(chunks[1].prelude, r#"[data-x='{;}'][data-y="a\"b"]"#);
        assert_eq!(chunks[1].body, "color:red");
        assert!(!chunks[1].statement);
    }

    #[test]
    fn escaped_opening_brace_stays_in_the_qualified_prelude() {
        let chunks = split_chunks(r".a\{x{color:red}");
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].prelude, r".a\{x");
        assert_eq!(chunks[0].body, "color:red");
        assert!(!chunks[0].is_at_rule);
    }

    #[test]
    fn only_top_level_at_rule_semicolons_end_statement_chunks() {
        let chunks =
            split_chunks("@supports (name: a;b) {.x{a:b}} @layer a;@unknown; .x; .y {color:blue}");
        assert_eq!(chunks.len(), 4);
        assert_eq!(chunks[0].prelude, "@supports (name: a;b)");
        assert_eq!(chunks[0].body, ".x{a:b}");
        assert!(!chunks[0].statement);
        assert_eq!(chunks[1].prelude, "@layer a");
        assert!(chunks[1].statement);
        assert_eq!(chunks[2].prelude, "@unknown");
        assert!(chunks[2].statement);
        assert_eq!(chunks[3].prelude, ".x; .y");
        assert!(!chunks[3].is_at_rule);
        assert_eq!(chunks[3].body, "color:blue");
    }

    #[test]
    fn whitespace_chunks_and_missing_identifiers_do_not_create_rules_or_declarations() {
        assert!(finish_chunk(" \t\n", "color:red", false).is_none());
        assert!(split_chunks(" {} ").is_empty());
        assert!(parse_declaration(":red").is_none());
        let declaration = parse_declaration(r"\63 olor: red").unwrap();
        assert_eq!(declaration.property, "color");
        assert_eq!(declaration.value, "red");
    }
}
