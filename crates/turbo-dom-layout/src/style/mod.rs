//! The style system (§4): CSS parsing, selector matching on turbo-dom's selector
//! engine, named style tokens,
//! render-time node styles, and cascade + inheritance into a styled tree from a
//! turbo-dom [`Tree`](turbo_dom::Tree) ([`style_input`] over a [`TreeView`]; the
//! live-DOM input is [`crate::live`]).

mod cascade;
mod layer_order;
mod parser;
mod quad_shorthand;

/// The four side longhands a `margin` / `padding` / `inset` / `border-{width,style,color}`
/// value sets, in top-right-bottom-left order (`None` when it is not a valid one).
pub(crate) fn expand_quad<'a>(
    property: &str,
    value: &'a str,
) -> Option<[(&'static str, &'a str); 4]> {
    quad_shorthand::expand(property, value)
}
mod token;

pub use cascade::{
    cascade_matched_tokens, ordered_matched_declarations, presentational_declarations,
    resolve_layered_matched_style, resolve_matched_style, style_input, Cascade, CascadeOrigin,
    ComputedStyle, LayeredMatchedDeclaration, LeveledRule, MatchedDeclaration,
    NativeTopLayerBackdrop, Navigator, Roots, SiblingPosition, StyleInput, StyleOptions,
    StyledElement, StyledNode, StyledText, TreeView,
};
pub(crate) use cascade::{
    has_variable_failure, presentational_declarations_of, resolve_layered_paragraph_style,
    resolve_matched_paragraph_style, AUTHOR_BORDER,
};
pub use layer_order::{LayerId, LayerOrder};
pub use parser::{
    parse_declarations, parse_stylesheet, AtRule, Declaration, Rule, RuleSelectors, Stylesheet,
};
pub use token::{StyleToken, TokenSet};

/// Chrome's UA-default `display` for an HTML tag (`None` for the CSS initial `inline`).
/// Mirrors every non-`inline` rule in [`UA_CSS`]: block, list-item, table family and
/// inline-block form controls. The ordinary HTML cascade reaches it through those
/// rules; the live-DOM input ([`crate::live`]) relies on this fallback when an
/// embedder does not supply the UA origin, and test-built styled trees that bypass
/// the UA cascade set `display` through [`ensure_default_display`]
/// (miaskiewicz/turbo-dom#375, #395, R1 expert H2 + meshde).
#[must_use]
pub fn html_default_display(tag: &str) -> Option<&'static str> {
    const BLOCK: &[&str] = &[
        "address",
        "article",
        "aside",
        "blockquote",
        "body",
        "center",
        "dd",
        "details",
        "dialog",
        "dir",
        "div",
        "dl",
        "dt",
        "fieldset",
        "figcaption",
        "figure",
        "footer",
        "form",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "header",
        "hgroup",
        "hr",
        "html",
        "legend",
        "listing",
        "main",
        "menu",
        "nav",
        "ol",
        "optgroup",
        "option",
        "p",
        "plaintext",
        "pre",
        "search",
        "section",
        "ul",
        "xmp",
    ];
    if BLOCK.contains(&tag) {
        return Some("block");
    }
    // Chrome's html.css `display` rules beyond `block` (every tag whose UA default
    // is not `inline`). Covering these keeps the #395 fix from leaking its scope:
    // a surf-level inline override on, e.g., a `<li>`, a `<td>` or a form control
    // would otherwise collapse the border box to zero when the embedder supplies
    // no UA origin (R1 expert H2 + meshde).
    //
    // Review R2 layout H1: the BLOCK list dropped `summary` (Chrome's actual UA
    // is `display: list-item` with `list-style: disclosure-closed inside` so
    // `<details>` paints its disclosure triangle), and the match below now also
    // covers `datalist` / `marquee` / `slot` / the ruby family. `input` /
    // `select` / `textarea` here default to `inline-block`; `input[type=hidden]`
    // is attribute-driven and handled per-element at the call site (see
    // `live::style`).
    // Chrome 156: `summary { display: list-item; counter-increment: list-item 0;
    //                        list-style: disclosure-closed inside }` — the
    // disclosure triangle for `<details>` paints only when summary is a
    // list-item. Groups with the same default land on one arm each (the
    // match-same-arms lint folds them for us); the specific keyword lives
    // in the branch name so a future reader can grep for it.
    match tag {
        "li" | "summary" => Some("list-item"),
        "table" => Some("table"),
        "thead" => Some("table-header-group"),
        "tbody" => Some("table-row-group"),
        "tfoot" => Some("table-footer-group"),
        "tr" => Some("table-row"),
        "caption" => Some("table-caption"),
        "td" | "th" => Some("table-cell"),
        "colgroup" => Some("table-column-group"),
        "col" => Some("table-column"),
        // Form controls + `<marquee>` share `inline-block` as the honest
        // default; `<marquee>` is grouped here so clippy's match-same-arms
        // is clean.
        "input" | "textarea" | "select" | "button" | "progress" | "meter" | "marquee" => {
            Some("inline-block")
        }
        // Hidden-by-default tags.
        "template" | "datalist" | "rp" => Some("none"),
        "slot" => Some("contents"),
        // Ruby family (Chrome 156 html.css): the containers render as
        // ruby-text / ruby-text-container; `<rp>` is handled above as
        // `display: none`. Full ruby layout is a future consumer; the
        // honest fallback still keeps a width/height inline override
        // applying to the border box.
        "rt" => Some("ruby-text"),
        "rtc" => Some("ruby-text-container"),
        _ => None,
    }
}

/// Apply [`html_default_display`] to `style` when it carries no explicit `display`.
pub fn ensure_default_display(style: &mut ComputedStyle, tag: &str) {
    if style.get("display").is_none() {
        if let Some(value) = html_default_display(tag) {
            style.set("display", value.into());
        }
    }
}

/// A minimal user-agent stylesheet (§4.2): the defaults the cascade starts from.
/// Block elements need no rule (display resolves to `block` by default); this
/// declares the inline, table, and list-item defaults plus a few typographic
/// ones so real HTML lays out without author CSS.
///
/// The `font-family` defaults pin the document to the CSS generic families so a
/// doc renders with no author CSS: `body` resolves to `sans-serif` (inherited by
/// everything) and code-ish elements to `monospace`. With the default
/// `bundled-fonts` feature the [`FontRegistry`](crate::FontRegistry) expands
/// `sans-serif` → Inter → Roboto, `serif` → Liberation Serif → PT Serif, and
/// `monospace` → Fira Code → IBM Plex Mono, so these resolve to embedded faces
/// with no caller fonts.
///
/// Chrome 156's `html.css` makes `button`, `select`, `meter`, `progress` and the
/// button-like / checkable / color / search inputs `box-sizing: border-box`
/// (miaskiewicz/turbo-dom#193); text inputs, `input[type=file]` and `textarea` stay
/// content-box. Form controls take Chrome 156's `html.css` defaults (the 13.333px
/// control font, 2px inset / outset borders, paddings, checkbox / radio / range / color
/// sizes and margins; miaskiewicz/turbo-dom#239); their font-dependent intrinsic sizes are
/// `layout::form_controls`. A `<progress>` / `<meter>` is an inline-block of html.css's
/// `10em` / `5em` by `1em` logical size (the internal `-internal-ua-css-size`, which
/// `appearance: none` keeps; miaskiewicz/turbo-dom#293).
// Share all UA rules; only snapshot rendering adds its historical font preference.
macro_rules! base_user_agent_css {
    ($font_preference:literal) => {
        concat!("
address, article, aside, blockquote, body, center, dd, details, dialog, dir, div, dl, dt, fieldset, figcaption, figure, footer, form, h1, h2, h3, h4, h5, h6, header, hgroup, hr, html, legend, listing, main, menu, nav, ol, optgroup, option, p, plaintext, pre, search, section, ul, xmp { display: block }
summary { display: list-item; counter-increment: list-item 0; list-style: disclosure-closed inside }
datalist { display: none }
marquee { display: inline-block }
slot { display: contents }
rt { display: ruby-text }
rtc { display: ruby-text-container }
rp { display: none }
", $font_preference, "code, kbd, samp, pre { font-family: monospace }
pre, listing, xmp, plaintext { white-space: pre }
b { font-weight: bold }
strong { font-weight: bold }
i { font-style: italic }
em { font-style: italic }
a { color: #0000ee; display: inline }
h1 { font-weight: bold; font-size: 2em; margin: 0.67em 0 }
h2 { font-weight: bold; font-size: 1.5em; margin: 0.83em 0 }
h3 { font-weight: bold; font-size: 1.17em; margin: 1em 0 }
h4 { font-weight: bold; margin: 1.33em 0 }
h5 { font-weight: bold; font-size: 0.83em; margin: 1.67em 0 }
h6 { font-weight: bold; font-size: 0.67em; margin: 2.33em 0 }
p { margin: 1em 0 }
ul, ol { margin: 1em 0; padding-left: 40px }
small { font-size: 0.8em; display: inline }
span { display: inline }
img { display: inline }
svg:not(:root) { overflow: hidden }
b, strong, i, em { display: inline }
code, kbd, samp { display: inline }
sub, sup, abbr, cite, q, mark, u, s, label, time, bdi, bdo { display: inline }
sub, sup { font-size: 0.83em }
sub { vertical-align: sub }
sup { vertical-align: super }
table { display: table; text-align: left; box-sizing: border-box; border-spacing: 2px }
thead { display: table-header-group }
tbody { display: table-row-group }
tfoot { display: table-footer-group }
tr { display: table-row }
caption { display: table-caption; text-align: -webkit-center }
td, th { display: table-cell; padding: 1px }
th { font-weight: bold; text-align: center }
colgroup { display: table-column-group }
col { display: table-column }
li { display: list-item }
ul, menu, dir { list-style-type: disc }
ol { list-style-type: decimal }
ul ul, ol ul { list-style-type: circle }
ol ol ul, ol ul ul, ul ol ul, ul ul ul { list-style-type: square }
ul ul, ul ol, ol ul, ol ol { margin-top: 0; margin-bottom: 0 }
center { display: block; text-align: -webkit-center }
hr { display: block; height: 1px; background-color: #cccccc }
input, textarea, select, button { display: inline-block; margin: 0; font-family: Arial; font-size: 13.333333px; font-weight: normal; font-style: normal; line-height: normal; letter-spacing: normal; word-spacing: normal; text-transform: none; text-indent: 0; text-align: start; color: #000000 }
input { -internal-ua-padding: 1px 2px; border: 2px inset #767676; background-color: #ffffff }
input[type=hidden] { display: none }
[hidden]:not([hidden=until-found i]):not(embed) { display: none }
input[type=image] { padding: 0; border: 0; background-color: transparent }
textarea { font-family: monospace; padding: 2px; border: 1px solid #767676; background-color: #ffffff; white-space: pre-wrap }
select { border: 1px solid #767676; background-color: #ffffff; white-space: pre }
button, input[type=button], input[type=submit], input[type=reset] { -internal-ua-padding: 1px 6px; border: 2px outset #000000; background-color: #efefef; text-align: center }
input[type=checkbox] { margin: 3px 3px 3px 4px; padding: 0; border: 0; -internal-ua-size: 13px 13px }
input[type=radio] { margin: 3px 3px 0 5px; padding: 0; border: 0; -internal-ua-size: 13px 13px }
input[type=range] { margin: 2px; padding: 0; border: 0; -internal-ua-size: 129px 16px }
input[type=color] { -internal-ua-size: 50px 27px; padding: 1px 2px; border: 1px solid #767676; background-color: #efefef }
progress, meter { display: inline-block }
progress { -internal-ua-css-size: 10em 1em }
meter { -internal-ua-css-size: 5em 1em }
button, select, meter, progress, input[type=button], input[type=submit], input[type=reset], input[type=color], input[type=checkbox], input[type=radio], input[type=search] { box-sizing: border-box }
template { display: none }
canvas, video, audio, object, embed { display: inline }
audio:not([controls]) { display: none }
video { object-fit: contain }
[dir=rtl i] { direction: rtl }
[dir=ltr i] { direction: ltr }
[dir=rtl i], [dir=ltr i], [dir=auto i], bdi { unicode-bidi: isolate }
bdo { unicode-bidi: bidi-override }
bdo[dir=rtl i], bdo[dir=ltr i], bdo[dir=auto i] { unicode-bidi: isolate-override }
textarea[dir=auto i], pre[dir=auto i] { unicode-bidi: plaintext }
")
    };
}
const UA_CSS: &str = base_user_agent_css!("body { font-family: sans-serif }\n");
const COMPUTED_DOCUMENT_UA_CSS: &str = base_user_agent_css!("");

/// The user-agent rules a whole HTML document adds to [`UA_CSS`] when it is styled
/// from its root element ([`Roots::Document`], the HTML drive): Chrome's `<head>` is
/// not rendered and `<body>` has an 8px margin. The flows html2pdf styles detached
/// (template bodies, notes, regions) never contain these elements, and the live-DOM
/// input brings its own supplement, so these rules stay out of [`UA_CSS`].
const DOCUMENT_UA_CSS: &str = "
head { display: none }
body { margin: 8px }
";

/// Original document-only UA supplement for independent selector adapters.
pub const DOCUMENT_USER_AGENT_CSS: &str = DOCUMENT_UA_CSS;

static DOCUMENT_UA_SHEET: std::sync::LazyLock<Stylesheet> =
    std::sync::LazyLock::new(|| parse_stylesheet(DOCUMENT_UA_CSS));

/// Chrome 156's user-agent rules for the fullscreen element (its `fullscreen.css`,
/// miaskiewicz/turbo-dom#82): fixed to the viewport at 100% x 100%, border-box, no margin
/// or transform, its min / max sizes reset, `object-fit: contain`. The internal
/// `-internal-top-layer` value puts its box in the top layer (laid out above everything
/// else as a child of the initial containing block, with its `::backdrop`). They match
/// only an element in the tree's fullscreen stack (`Tree::fullscreen_stack`), so a
/// cascade carries them only when that stack is non-empty
/// ([`Cascade::with_fullscreen`], [`fullscreen_user_agent_css`]): a document without
/// fullscreen pays nothing for them.
const FULLSCREEN_UA_CSS: &str = ":not(:root):fullscreen { object-fit: contain; \
position: fixed !important; inset: 0 !important; margin: 0 !important; \
box-sizing: border-box !important; min-width: 0 !important; max-width: none !important; \
min-height: 0 !important; max-height: none !important; width: 100% !important; \
height: 100% !important; transform: none !important; \
-internal-top-layer: fullscreen !important }";

/// The internal property the live style pass sets on every element of a quirks-mode
/// (`BackCompat`) document: its lines follow the line height quirk (a line takes the
/// block's strut only for text directly in the block; miaskiewicz/turbo-dom#190).
pub const QUIRKS_LINE_HEIGHT: &str = "-internal-quirks-line-height";

/// Chrome 156's quirks.css rule for forms (miaskiewicz/turbo-dom#282): in a quirks-mode
/// (`BackCompat`) document a `<form>` takes `margin-block-end: 1em`. The HTML drive adds
/// it at the UA level ([`Cascade::with_quirks`]); the live style pass adds the same
/// declaration to a quirks document's forms ([`quirks_form_declarations`]). It is the
/// internal `-internal-ua-margin-block-end` (`layout::value`): a UA logical margin that
/// any author `margin-bottom` / `margin-block-end` replaces, whatever its cascade order
/// against the logical longhand, as Chrome's logical property groups resolve.
const QUIRKS_UA_CSS: &str = "form { -internal-ua-margin-block-end: 1em }";

/// The internal property the quirks marking sets on a quirks-mode document's `<body>`,
/// `<td>` and `<th>` (Blink's "quirky containers"): a quirks.css margin collapsing
/// through an empty box (nested ones too) at the start of its content is ignored there, like Chrome 156 (miaskiewicz/turbo-dom#282).
pub const QUIRKY_CONTAINER: &str = "-internal-quirky-container";

/// The actual document body's identity, independent of anonymous formatting boxes.
pub(crate) const QUIRKS_DOCUMENT_BODY: &str = "-internal-quirks-document-body";

/// Physical-side bits (top/right/bottom/left = 1/2/4/8) whose winning paragraph
/// margins came from UA rules, not identical-valued author declarations. Writing
/// relabels permute these with the margins; a quirky container consults bit 0.
pub(crate) const UA_QUIRKY_MARGIN_START: &str = "-internal-ua-quirky-margin-start";

static QUIRKS_UA_SHEET: std::sync::LazyLock<Stylesheet> =
    std::sync::LazyLock::new(|| parse_stylesheet(QUIRKS_UA_CSS));

/// The quirks-mode form rule's declarations as UA-origin matched declarations (its
/// `form` type selector's specificity, before every embedder UA rule).
pub(crate) fn quirks_form_declarations() -> impl Iterator<Item = MatchedDeclaration> {
    QUIRKS_UA_SHEET.rules[0]
        .declarations
        .iter()
        .map(|declaration| MatchedDeclaration {
            declaration: declaration.clone(),
            origin: CascadeOrigin::UserAgent,
            scope_depth: 0,
            inline: false,
            specificity: (0, 0, 1),
            order: 0,
        })
}

/// HTML hidden presentation, beneath author declarations and above tag defaults.
pub(crate) fn hidden_declaration() -> MatchedDeclaration {
    MatchedDeclaration {
        declaration: Declaration {
            property: "display".into(),
            value: "none".into(),
            important: false,
        },
        origin: CascadeOrigin::UserAgent,
        scope_depth: 0,
        inline: false,
        specificity: (0, 2, 1),
        order: 0,
    }
}

/// Placeholder `MathML` user-agent rules ([miaskiewicz/turbo-dom#376](https://github.com/miaskiewicz/turbo-dom/issues/376)):
/// a `MathML` root is an inline-block with 0×0 placeholder metrics (Chrome 156's
/// own empty `<math>`: 0×0 on the current line box baseline), and every `MathML`
/// descendant takes `display: none` so no `MathML` content enters the box. The real
/// `MathML` layout — glyph-driven widths and heights per element — is future work.
const MATHML_ROOT_CSS: &str = "math { display: inline-block; width: 0; height: 0 }";
const MATHML_DESCENDANT_CSS: &str = "math * { display: none }";

static MATHML_ROOT_SHEET: std::sync::LazyLock<Stylesheet> =
    std::sync::LazyLock::new(|| parse_stylesheet(MATHML_ROOT_CSS));
static MATHML_DESCENDANT_SHEET: std::sync::LazyLock<Stylesheet> =
    std::sync::LazyLock::new(|| parse_stylesheet(MATHML_DESCENDANT_CSS));

/// The placeholder `MathML`-root declarations as UA-origin matched declarations (before
/// every embedder UA rule); see [`MATHML_ROOT_CSS`].
pub(crate) fn mathml_root_declarations() -> impl Iterator<Item = MatchedDeclaration> {
    MATHML_ROOT_SHEET.rules[0]
        .declarations
        .iter()
        .map(|declaration| MatchedDeclaration {
            declaration: declaration.clone(),
            origin: CascadeOrigin::UserAgent,
            scope_depth: 0,
            inline: false,
            specificity: (0, 0, 1),
            order: 0,
        })
}

/// The placeholder `MathML`-descendant declarations as UA-origin matched declarations
/// (see [`MATHML_DESCENDANT_CSS`]).
pub(crate) fn mathml_descendant_declarations() -> impl Iterator<Item = MatchedDeclaration> {
    MATHML_DESCENDANT_SHEET.rules[0]
        .declarations
        .iter()
        .map(|declaration| MatchedDeclaration {
            declaration: declaration.clone(),
            origin: CascadeOrigin::UserAgent,
            scope_depth: 0,
            inline: false,
            specificity: (0, 0, 1),
            order: 0,
        })
}

static FULLSCREEN_UA_SHEET: std::sync::LazyLock<Stylesheet> =
    std::sync::LazyLock::new(|| parse_stylesheet(FULLSCREEN_UA_CSS));

/// The user-agent rules an embedder adds to [`user_agent_css`] while its tree's
/// fullscreen stack is non-empty (miaskiewicz/turbo-dom#82; see [`Cascade::with_fullscreen`]).
#[must_use]
pub fn fullscreen_user_agent_css() -> &'static str {
    FULLSCREEN_UA_CSS
}

impl Cascade {
    /// This cascade for a whole HTML document styled from its root element: the
    /// document UA rules (`head { display: none }`, `body { margin: 8px }`) join the UA
    /// level, and `document_css` — the document's own `<style>` sheets in document order,
    /// plus any linked sheets the caller fetched — is author CSS ordered BEFORE this
    /// cascade's own author rules (a caller's extra CSS keeps winning ties). `@media` /
    /// `@supports` blocks in `document_css` are evaluated against the current viewport
    /// (see [`build_cascade_with_width`]).
    #[must_use]
    pub fn for_document(&self, document_css: &str) -> Cascade {
        let mut rules = Vec::with_capacity(self.rules.len());
        let mut order = 0;
        let (ua, rest): (Vec<_>, Vec<_>) = self.rules.iter().partition(|r| r.level == 0);
        for r in ua {
            rules.push(LeveledRule { order, ..r.clone() });
            order += 1;
        }
        add_leveled(&mut rules, &mut order, 0, DOCUMENT_UA_SHEET.clone());
        add_leveled(&mut rules, &mut order, 1, parse_stylesheet(document_css));
        for r in rest {
            rules.push(LeveledRule { order, ..r.clone() });
            order += 1;
        }
        finalize_layer_order(&mut rules);
        Cascade {
            rules,
            tokens: self.tokens.clone(),
        }
    }
}

impl Cascade {
    /// This cascade plus the fullscreen element's user-agent rules (at the UA level,
    /// after its other UA rules) — for a tree whose fullscreen stack is non-empty
    /// (miaskiewicz/turbo-dom#82). The HTML drive adds them itself.
    #[must_use]
    pub fn with_fullscreen(&self) -> Cascade {
        let mut rules = self.rules.clone();
        // A cascade numbers its rules 0, 1, ... in order: the fullscreen rules follow.
        let mut order = rules.len();
        add_leveled(&mut rules, &mut order, 0, FULLSCREEN_UA_SHEET.clone());
        Cascade {
            rules,
            tokens: self.tokens.clone(),
        }
    }

    /// This cascade plus Chrome's quirks.css form rule (at the UA level, after its other
    /// UA rules) — for a quirks-mode document (miaskiewicz/turbo-dom#282).
    #[must_use]
    pub fn with_quirks(&self) -> Cascade {
        let mut rules = self.rules.clone();
        let mut order = rules.len();
        add_leveled(&mut rules, &mut order, 0, QUIRKS_UA_SHEET.clone());
        Cascade {
            rules,
            tokens: self.tokens.clone(),
        }
    }
}

/// The same UA declarations used by the ordinary cascade. A DOM embedder can
/// match these against each original tree scope before resolving matched styles.
#[must_use]
pub fn user_agent_stylesheet() -> Stylesheet {
    parse_stylesheet(UA_CSS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screenshot_media_pixel_ranges_have_exact_boundaries() {
        let env = MediaEnvironment::default();
        let matches = |query: &str| screenshot_media_matches(query, 40.0, 60.0, env);
        assert!(matches("screen and (width >= 30px)"));
        assert!(matches("(width = 40px)"));
        assert!(!matches("(width > 40px)"));
        assert!(matches("(height <= 60px)"));
        assert!(!matches("(height < 60px)"));
        assert!(matches("(width >= 0)"));
        assert!(!matches("(width >= 30px\u{a0})"));
        assert!(!matches("(width >= 30px\u{b})"));
        assert!(matches("(width >= 30px\u{a0}), screen"));
        assert!(!screenshot_media_matches(
            "(width >= 0)",
            f32::NAN,
            60.0,
            env
        ));
        assert!(!screenshot_media_matches(
            "not (width >= 0)",
            -1.0,
            60.0,
            env
        ));
        for invalid in [
            "(width >= 30)",
            "(width >= 30.px)",
            "(width >= -1px)",
            "(width >= 1e99px)",
        ] {
            assert!(!matches(invalid), "{invalid}");
            assert!(!matches(&format!("not {invalid}")), "{invalid}");
        }
    }

    /// Review R2 layout H1: every HTML tag whose Chrome 156 `html.css` default
    /// is NOT `inline` must have a fallback in [`html_default_display`]. Each
    /// row pairs a tag with Chrome's actual UA default; the fallback keeps the
    /// live-DOM input Chrome-correct when the embedder supplies no UA origin.
    #[test]
    fn html_default_display_covers_every_chrome_non_inline_tag() {
        // Chrome `html.css` display rules beyond the block list. Each row:
        // (tag, Chrome's default `display` keyword).
        let cases: &[(&str, &str)] = &[
            // Block tags carrying a display other than `block`.
            ("li", "list-item"),
            // The `<details>` disclosure triangle: Chrome sets
            // `summary { display: list-item; list-style: disclosure-closed inside }`
            // — R2 layout H1 / L7 (so the triangle paints).
            ("summary", "list-item"),
            // Table family.
            ("table", "table"),
            ("thead", "table-header-group"),
            ("tbody", "table-row-group"),
            ("tfoot", "table-footer-group"),
            ("tr", "table-row"),
            ("caption", "table-caption"),
            ("td", "table-cell"),
            ("th", "table-cell"),
            ("colgroup", "table-column-group"),
            ("col", "table-column"),
            // Form controls — `inline-block` (not `inline`).
            ("input", "inline-block"),
            ("textarea", "inline-block"),
            ("select", "inline-block"),
            ("button", "inline-block"),
            ("progress", "inline-block"),
            ("meter", "inline-block"),
            // `<template>` is hidden.
            ("template", "none"),
            // R2 layout H1 additions.
            ("optgroup", "block"),
            ("datalist", "none"),
            ("marquee", "inline-block"),
            ("slot", "contents"),
            ("rt", "ruby-text"),
            ("rp", "none"),
            ("rtc", "ruby-text-container"),
        ];
        for (tag, want) in cases {
            assert_eq!(
                html_default_display(tag),
                Some(*want),
                "{tag}: html_default_display mismatch",
            );
        }
        // `<span>` / unknown tags stay `inline` (the CSS initial): no fallback.
        assert_eq!(html_default_display("span"), None);
        assert_eq!(html_default_display("x-custom"), None);
    }

    /// turbo-dom#445 drift guard: `UA_CSS` and `html_default_display` are two sources of
    /// truth for the same per-tag `display`. Derive a tag-to-display map from `UA_CSS`'s
    /// bare-selector `display:` rules (one-token selectors with no attribute / combinator
    /// parts) and assert `html_default_display` returns the same keyword for every tag
    /// `UA_CSS` sets, and conversely never claims a non-`inline` default for a tag
    /// `UA_CSS` leaves at the CSS initial. A new tag added to only one source fails this
    /// test.
    #[test]
    fn html_default_display_matches_ua_css_display_rules() {
        let mut from_ua: std::collections::BTreeMap<&str, &str> = std::collections::BTreeMap::new();
        for rule in UA_CSS.split('}') {
            let Some((selector, body)) = rule.split_once('{') else {
                continue;
            };
            // Only consider rules whose body declares `display:` as the first/only decl.
            let Some(display_value) = extract_display_value(body) else {
                continue;
            };
            // Split the comma-separated selector list and keep only bare tag selectors
            // (one ASCII-ident token, no `[` / `:` / `>` / `.` / `#` / space) — a compound
            // like `input[type=hidden]` is per-attribute and not a plain tag default.
            for sel in selector.split(',') {
                let sel = sel.trim();
                if sel.is_empty() || !is_bare_tag(sel) {
                    continue;
                }
                // Later rules override earlier ones for the same tag (cascade order).
                from_ua.insert(sel, display_value);
            }
        }
        // `<body>` is a block in the main `UA_CSS`; `html_default_display` agrees. Every
        // UA_CSS entry except `inline` (which is the CSS initial, so no fallback needed)
        // must have an `html_default_display` row.
        let mut mismatches = Vec::new();
        for (tag, display_value) in &from_ua {
            match html_default_display(tag) {
                Some(got) if got == *display_value => {}
                Some(got) => mismatches.push(format!(
                    "{tag}: UA_CSS says {display_value:?}, html_default_display says {got:?}"
                )),
                None if *display_value == "inline" => {}
                None => mismatches.push(format!(
                    "{tag}: UA_CSS says {display_value:?}, html_default_display returns None"
                )),
            }
        }
        // And the converse: every html_default_display row must be grounded in UA_CSS,
        // so a surf-mode fallback does not invent a default UA_CSS does not declare.
        for tag in [
            "address",
            "article",
            "aside",
            "blockquote",
            "body",
            "center",
            "dd",
            "details",
            "dialog",
            "dir",
            "div",
            "dl",
            "dt",
            "fieldset",
            "figcaption",
            "figure",
            "footer",
            "form",
            "h1",
            "h2",
            "h3",
            "h4",
            "h5",
            "h6",
            "header",
            "hgroup",
            "hr",
            "html",
            "legend",
            "listing",
            "main",
            "menu",
            "nav",
            "ol",
            "optgroup",
            "option",
            "p",
            "plaintext",
            "pre",
            "search",
            "section",
            "ul",
            "xmp",
            "li",
            "summary",
            "table",
            "thead",
            "tbody",
            "tfoot",
            "tr",
            "caption",
            "td",
            "th",
            "colgroup",
            "col",
            "input",
            "textarea",
            "select",
            "button",
            "progress",
            "meter",
            "marquee",
            "template",
            "datalist",
            "rp",
            "slot",
            "rt",
            "rtc",
        ] {
            let Some(got) = html_default_display(tag) else {
                mismatches.push(format!(
                    "{tag}: html_default_display None but is a known tag"
                ));
                continue;
            };
            match from_ua.get(tag) {
                Some(ua) if *ua == got => {}
                Some(ua) => mismatches.push(format!(
                    "{tag}: html_default_display says {got:?}, UA_CSS says {ua:?}"
                )),
                None => mismatches.push(format!(
                    "{tag}: html_default_display says {got:?}, UA_CSS has no rule"
                )),
            }
        }
        assert!(
            mismatches.is_empty(),
            "UA_CSS vs html_default_display drift ({}): \n  {}",
            mismatches.len(),
            mismatches.join("\n  "),
        );
    }

    /// Return the value of a `display:` declaration in a `UA_CSS` rule body, or `None`
    /// if the body declares no `display`.
    fn extract_display_value(body: &str) -> Option<&str> {
        for decl in body.split(';') {
            let decl = decl.trim();
            let Some((prop, value)) = decl.split_once(':') else {
                continue;
            };
            if prop.trim() == "display" {
                return Some(value.trim());
            }
        }
        None
    }

    /// A bare lowercase ASCII-tag selector: nothing but `[a-z0-9]+`.
    fn is_bare_tag(sel: &str) -> bool {
        !sel.is_empty()
            && sel
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    }
}

/// Original UA source for embedders that use a different selector parser.
#[must_use]
pub fn user_agent_css() -> &'static str {
    UA_CSS
}

/// Chrome-document profile without the snapshot renderer's font preference.
/// The historical layout profile and its source order remain unchanged.
#[must_use]
pub fn computed_document_user_agent_css() -> &'static str {
    COMPUTED_DOCUMENT_UA_CSS
}

/// Add `sheet`'s rules at `level` in source order. A `@media` / `@supports` block
/// whose condition holds contributes its rules (recursively, so nested blocks too)
/// at the block's own source position, as Chrome orders every style rule by where
/// it appears whether or not it is nested (miaskiewicz/turbo-dom#24): a conditional
/// rule before a plain rule of equal specificity loses to it. Layer declarations
/// retain their order; unsupported conditional groups register layer names but
/// do not contribute their style rules.
fn add_leveled(rules: &mut Vec<LeveledRule>, order: &mut usize, level: u8, sheet: Stylesheet) {
    add_layered_sheet(rules, order, level, sheet, &[], false);
}

fn add_layered_sheet(
    rules: &mut Vec<LeveledRule>,
    order: &mut usize,
    level: u8,
    sheet: Stylesheet,
    path: &[layer_order::LayerComponent],
    registration_only: bool,
) {
    let positions: Vec<_> = (0..sheet.at_rules.len())
        .map(|i| (sheet.at_rule_position(i), sheet.at_rule_is_statement(i)))
        .collect();
    let mut at_rules = sheet.at_rules.into_iter().zip(positions).peekable();
    for (index, mut rule) in sheet.rules.into_iter().enumerate() {
        while let Some((at, (_, statement))) =
            at_rules.next_if(|(_, (position, _))| *position <= index)
        {
            add_group(rules, order, level, &at, statement, path, registration_only);
        }
        if !registration_only {
            rule.selectors.layer_path = path.to_vec();
            rules.push(LeveledRule {
                level,
                order: *order,
                rule,
            });
            *order += 1;
        }
    }
    for (at, (_, statement)) in at_rules {
        add_group(rules, order, level, &at, statement, path, registration_only);
    }
}

/// Parse a comma-separated list of dotted CSS layer names into decoded identifiers.
#[must_use]
pub fn parse_layer_names(prelude: &str) -> Option<Vec<Vec<String>>> {
    use cssparser::{Parser, ParserInput, Token};
    let mut input = ParserInput::new(prelude);
    let mut parser = Parser::new(&mut input);
    let mut result = Vec::new();
    let mut path = Vec::new();
    let mut need_name = true;
    let mut whitespace = false;
    while let Ok(token) = parser.next_including_whitespace_and_comments() {
        match token {
            Token::WhiteSpace(_) => whitespace = true,
            Token::Comment(_) => {}
            Token::Ident(name)
                if need_name
                    && (path.is_empty() || !whitespace)
                    && !matches!(
                        name.to_ascii_lowercase().as_str(),
                        "initial" | "inherit" | "unset" | "revert" | "revert-layer" | "default"
                    ) =>
            {
                path.push(name.to_string());
                need_name = false;
                whitespace = false;
            }
            Token::Delim('.') if !need_name && !whitespace => {
                need_name = true;
                whitespace = false;
            }
            Token::Comma if !need_name => {
                result.push(std::mem::take(&mut path));
                need_name = true;
                whitespace = false;
            }
            _ => return None,
        }
    }
    if need_name {
        return None;
    }
    result.push(path);
    Some(result)
}

fn layer_marker(
    rules: &mut Vec<LeveledRule>,
    order: &mut usize,
    level: u8,
    path: Vec<layer_order::LayerComponent>,
) {
    let mut selectors = RuleSelectors::parse("");
    selectors.layer_path = path;
    rules.push(LeveledRule {
        level,
        order: *order,
        rule: Rule {
            selectors,
            declarations: Vec::new(),
        },
    });
    *order += 1;
}

fn group_layer_names(
    at: &AtRule,
    statement: bool,
) -> Option<Vec<Vec<layer_order::LayerComponent>>> {
    use layer_order::LayerComponent;
    let names = if at.prelude.trim().is_empty() && !statement {
        static NEXT_ANONYMOUS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        vec![vec![LayerComponent::Anonymous(
            NEXT_ANONYMOUS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        )]]
    } else {
        let names = parse_layer_names(&at.prelude)?;
        if !statement && names.len() != 1 {
            return None;
        }
        names
            .into_iter()
            .map(|name| name.into_iter().map(LayerComponent::Named).collect())
            .collect()
    };
    Some(names)
}

fn add_named_layers(
    rules: &mut Vec<LeveledRule>,
    order: &mut usize,
    level: u8,
    at: &AtRule,
    statement: bool,
    path: &[layer_order::LayerComponent],
    registration_only: bool,
) {
    let Some(names) = group_layer_names(at, statement) else {
        return;
    };
    for name in names {
        if path.len().saturating_add(name.len()) > 256 {
            continue;
        }
        let mut nested = path.to_vec();
        nested.extend(name);
        layer_marker(rules, order, level, nested.clone());
        if !statement {
            add_layered_sheet(
                rules,
                order,
                level,
                parse_stylesheet(&at.body),
                &nested,
                registration_only,
            );
        }
    }
}

fn add_group(
    rules: &mut Vec<LeveledRule>,
    order: &mut usize,
    level: u8,
    at: &AtRule,
    statement: bool,
    path: &[layer_order::LayerComponent],
    registration_only: bool,
) {
    if at.name == "layer" {
        add_named_layers(rules, order, level, at, statement, path, registration_only);
        return;
    }
    if matches!(at.name.as_str(), "container" | "scope" | "starting-style") && !statement {
        add_layered_sheet(rules, order, level, parse_stylesheet(&at.body), path, true);
        return;
    }
    let apply = match at.name.as_str() {
        "media" => media_matches(&at.prelude, VIEWPORT_WIDTH.get(), VIEWPORT_HEIGHT.get()),
        "supports" => supports_matches(&at.prelude),
        _ => false,
    };
    if apply && !statement {
        add_layered_sheet(
            rules,
            order,
            level,
            parse_stylesheet(&at.body),
            path,
            registration_only,
        );
    }
}

/// Rebuild layer order after joining document and caller sheets.
fn finalize_layer_order(rules: &mut [LeveledRule]) {
    use layer_order::{LayerComponent, LayerId, LayerOrder};
    use std::collections::HashMap;
    let mut trees: HashMap<u8, LayerOrder> = HashMap::new();
    let mut paths: HashMap<(u8, Vec<LayerComponent>), LayerId> = HashMap::new();
    for rule in rules.iter() {
        let tree = trees.entry(rule.level).or_default();
        let mut path = Vec::new();
        let mut parent = None;
        for component in &rule.rule.selectors.layer_path {
            path.push(component.clone());
            let key = (rule.level, path.clone());
            parent = Some(if let Some(&id) = paths.get(&key) {
                id
            } else {
                let id = match component {
                    LayerComponent::Named(name) => {
                        tree.named(parent, &[name]).expect("nonempty parsed layer")
                    }
                    LayerComponent::Anonymous(_) => {
                        tree.anonymous(parent).expect("valid layer parent")
                    }
                };
                paths.insert(key, id);
                id
            });
        }
    }
    let positions: HashMap<_, _> = trees
        .iter()
        .map(|(&level, tree)| (level, tree.positions()))
        .collect();
    for rule in rules.iter_mut() {
        if !rule.rule.selectors.layer_path.is_empty() {
            let key = (rule.level, rule.rule.selectors.layer_path.clone());
            rule.rule.selectors.layer_position = paths[&key].position(&positions[&rule.level]);
        }
    }
}

/// Whether an `@supports` condition holds for this engine. We render like a modern
/// browser, so a bare feature test `(prop: value)` is treated as supported; `not`
/// negates and `and`/`or` combine. This makes progressive-enhancement blocks —
/// e.g. Wikipedia's `@supports (display:grid){ .vector-pinned-container{display:
/// block} }`, which un-hides the sidebar TOC + appearance panel — actually apply,
/// while their `not(...)` legacy fallbacks stay dropped.
fn supports_matches(cond: &str) -> bool {
    supports_or(&cond.trim().to_ascii_lowercase())
}

/// Split the (already lowercased) `s` on the whole word `op` (space-delimited) at
/// paren depth 0.
fn split_top<'a>(s: &'a str, op: &str) -> Vec<&'a str> {
    let needle = format!(" {op} ");
    let (mut out, mut depth, mut start, bytes) = (Vec::new(), 0i32, 0usize, s.as_bytes());
    let mut i = 0;
    while i < s.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ => {}
        }
        if depth == 0 && s[i..].starts_with(&needle) {
            out.push(&s[start..i]);
            i += needle.len();
            start = i;
            continue;
        }
        i += 1;
    }
    out.push(&s[start..]);
    out
}

fn supports_or(s: &str) -> bool {
    let parts = split_top(s, "or");
    if parts.len() > 1 {
        return parts.iter().any(|p| supports_and(p.trim()));
    }
    supports_and(s)
}

fn supports_and(s: &str) -> bool {
    let parts = split_top(s, "and");
    if parts.len() > 1 {
        return parts.iter().all(|p| supports_unary(p.trim()));
    }
    supports_unary(s)
}

fn supports_unary(s: &str) -> bool {
    let s = s.trim();
    if let Some(rest) = s.strip_prefix("not ").or_else(|| s.strip_prefix("not(")) {
        // `not(` keeps the paren the strip consumed only for the spaced form; re-add
        // it for the parenless `not(...)` case so the group parses.
        let inner = if s.starts_with("not(") { &s[3..] } else { rest };
        return !supports_unary(inner);
    }
    match strip_group(s) {
        // A parenthesised group holding an operator expression → recurse.
        Some(inner) if is_group_expr(inner) => supports_or(inner),
        // A leaf `(property: value)` → assume supported; any other parenthesised text
        // (`(not foo)`, `(foo)`) is <general-enclosed>, which is false (CSS Conditional
        // 3 §2.1; Chrome 156, miaskiewicz/turbo-dom#123).
        Some(inner) => is_declaration(inner),
        // Parenthesised text that is not one group (`(not a) (b)`) does not parse, so
        // Chrome drops the rule; a bare function (`selector(...)`) → assume supported.
        None => !s.starts_with('('),
    }
}

/// Whether a leaf group's inside is a `property: value` declaration: an identifier
/// (custom properties included) before the colon.
fn is_declaration(inner: &str) -> bool {
    inner.split_once(':').is_some_and(|(name, _)| {
        let name = name.trim();
        !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    })
}

/// Whether a group's inside is a nested operator expression (holds a sub-group or a
/// top-level `and`/`or`) rather than a single `(property: value)` leaf.
fn is_group_expr(inner: &str) -> bool {
    inner.contains('(') || split_top(inner, "and").len() > 1 || split_top(inner, "or").len() > 1
}

/// The inside of `s` if it is exactly one matching-paren group, else `None`.
fn strip_group(s: &str) -> Option<&str> {
    let inner = s.trim().strip_prefix('(')?.strip_suffix(')')?;
    // Confirm the opening paren matches the closing one (not `(a) and (b)`).
    let mut depth = 0i32;
    for ch in inner.chars() {
        match ch {
            '(' => depth += 1,
            ')' if depth == 0 => return None,
            ')' => depth -= 1,
            _ => {}
        }
    }
    (depth == 0).then_some(inner)
}

/// The viewport width (px) `@media` width conditions are evaluated against for the
/// current cascade build. A thread-local so `build_cascade`'s signature (used by
/// many callers) stays unchanged; the screenshot path sets it per render via
/// [`build_cascade_with_width`].
mod viewport {
    use std::cell::Cell;
    thread_local!(static WIDTH: Cell<f32> = const { Cell::new(1280.0) });
    thread_local!(static HEIGHT: Cell<f32> = const { Cell::new(800.0) });
    pub(super) struct ViewportWidth;
    #[allow(clippy::unused_self)] // zero-sized handle: the method form mirrors the thread-local it wraps
    impl ViewportWidth {
        pub(super) fn get(&self) -> f32 {
            WIDTH.with(Cell::get)
        }
        pub(super) fn set(&self, w: f32) {
            WIDTH.with(|c| c.set(w));
        }
    }
    pub(super) struct ViewportHeight;
    #[allow(clippy::unused_self)] // zero-sized handle: the method form mirrors the thread-local it wraps
    impl ViewportHeight {
        pub(super) fn get(&self) -> f32 {
            HEIGHT.with(Cell::get)
        }
        pub(super) fn set(&self, h: f32) {
            HEIGHT.with(|c| c.set(h));
        }
    }
}
static VIEWPORT_WIDTH: viewport::ViewportWidth = viewport::ViewportWidth;

thread_local!(static ROOT_FONT: std::cell::Cell<f32> = const { std::cell::Cell::new(16.0) });

/// The root element's computed font size (px) that `rem` lengths resolve against on
/// this thread: the initial 16px unless a [`root_font_scope`] is active.
#[must_use]
pub fn root_font_px() -> f32 {
    ROOT_FONT.with(std::cell::Cell::get)
}

/// Restores the previous root font size when dropped (see [`root_font_scope`]).
#[must_use = "the root font size is restored when the scope is dropped"]
pub struct RootFontScope(f32);

impl Drop for RootFontScope {
    fn drop(&mut self) {
        ROOT_FONT.with(|c| c.set(self.0));
    }
}

/// Make `rem` resolve against `px` on this thread until the returned guard drops —
/// the root element's computed font size while its document is styled and laid out.
/// Styling a [`Roots::Document`] scope sets it for the root element's descendants;
/// the HTML drive (and html2pdf's document render) holds one around layout, where
/// `rem` lengths resolve ([`document_root_font_px`]).
pub fn root_font_scope(px: f32) -> RootFontScope {
    RootFontScope(ROOT_FONT.with(|c| c.replace(px)))
}

/// The computed font size (px) of a styled document's root element — the top-level
/// `<html>` element of a [`Roots::Document`] styling — or the initial 16px when the
/// styled tree has none (a detached flow).
#[must_use]
pub fn document_root_font_px(styled: &[StyledNode]) -> f32 {
    styled
        .iter()
        .filter_map(StyledNode::as_element)
        .find(|e| matches!(&e.tag, crate::tag::Tag::Html(name) if name == "html"))
        .map_or(16.0, |e| cascade::computed_font_px(&e.style))
}
static VIEWPORT_HEIGHT: viewport::ViewportHeight = viewport::ViewportHeight;

/// Color preference supplied by the embedding renderer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorScheme {
    /// The default light appearance.
    #[default]
    Light,
    /// A dark appearance.
    Dark,
}

/// Media preferences supplied by the embedding renderer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MediaEnvironment {
    /// Preferred color scheme.
    pub color_scheme: ColorScheme,
    /// Whether forced colors are active.
    pub forced_colors: bool,
}

thread_local! {
    static MEDIA_ENVIRONMENT: std::cell::Cell<MediaEnvironment> = const { std::cell::Cell::new(MediaEnvironment {
        color_scheme: ColorScheme::Light,
        forced_colors: false,
    }) };
}

/// Run a cascade with these media preferences, restoring the previous preferences
/// even when the closure unwinds. Nested renders may choose different settings.
pub fn with_media_environment<T>(environment: MediaEnvironment, f: impl FnOnce() -> T) -> T {
    struct Restore(MediaEnvironment);
    impl Drop for Restore {
        fn drop(&mut self) {
            MEDIA_ENVIRONMENT.with(|current| current.set(self.0));
        }
    }
    let _restore = Restore(MEDIA_ENVIRONMENT.with(|current| current.replace(environment)));
    f()
}

/// Evaluate static screenshot media using the renderer's explicit environment.
#[must_use]
pub fn screenshot_media_matches(
    query: &str,
    width: f32,
    height: f32,
    environment: MediaEnvironment,
) -> bool {
    with_media_environment(environment, || media_matches(query, width, height))
}

/// Evaluate a static screenshot supports condition using the renderer's CSS support.
#[must_use]
pub fn screenshot_supports_matches(condition: &str) -> bool {
    supports_matches(condition)
}

/// Unknown features yield unknown, including under negation.
fn media_matches(query: &str, width: f32, height: f32) -> bool {
    let query = query.to_ascii_lowercase();
    MEDIA_ENVIRONMENT.with(|environment| {
        split_media(&query, ",").iter().any(|part| {
            let non_css_whitespace = part
                .chars()
                .any(|c| c.is_whitespace() && !matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}'));
            !non_css_whitespace
                && media_clause(part.trim(), width, height, environment.get()) == Some(true)
        })
    })
}

fn split_media<'a>(input: &'a str, separator: &str) -> Vec<&'a str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (i, ch) in input.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 && i >= start && input[i..].starts_with(separator) {
            parts.push(&input[start..i]);
            start = i + separator.len();
        }
    }
    parts.push(&input[start..]);
    parts
}

fn media_clause(input: &str, width: f32, height: f32, env: MediaEnvironment) -> Option<bool> {
    let input = input.trim();
    // The modifier on a media type negates the entire clause.
    if let Some(rest) = input.strip_prefix("not ") {
        return media_clause(rest, width, height, env).map(|value| !value);
    }
    let input = input.strip_prefix("only ").unwrap_or(input);
    let alternatives = split_media(input, " or ");
    if alternatives.len() > 1 {
        let values: Vec<_> = alternatives
            .iter()
            .map(|part| media_clause(part, width, height, env))
            .collect();
        return if values.contains(&Some(true)) {
            Some(true)
        } else if values.contains(&None) {
            None
        } else {
            Some(false)
        };
    }
    let terms = split_media(input, " and ");
    if terms.len() > 1 {
        let values: Vec<_> = terms
            .iter()
            .map(|part| media_clause(part, width, height, env))
            .collect();
        return if values.contains(&Some(false)) {
            Some(false)
        } else if values.contains(&None) {
            None
        } else {
            Some(true)
        };
    }
    media_feature(input, width, height, env)
}

fn media_feature(input: &str, width: f32, height: f32, env: MediaEnvironment) -> Option<bool> {
    match input {
        "all" | "screen" => return Some(true),
        "print" => return Some(false),
        _ => {}
    }
    let inner = input.strip_prefix('(')?.strip_suffix(')')?.trim();
    let parts = split_media(inner, ":");
    let [name, value] = parts.as_slice() else {
        return match inner {
            "forced-colors" => Some(env.forced_colors),
            "prefers-color-scheme" => Some(true),
            _ => media_range(inner, width, height)
                .or_else(|| media_clause(inner, width, height, env)),
        };
    };
    let (name, value) = (name.trim(), value.trim());
    match name {
        "prefers-color-scheme" => match value {
            "light" => Some(env.color_scheme == ColorScheme::Light),
            "dark" => Some(env.color_scheme == ColorScheme::Dark),
            _ => None,
        },
        "forced-colors" => match value {
            "active" => Some(env.forced_colors),
            "none" => Some(!env.forced_colors),
            _ => None,
        },
        "min-width" | "max-width" | "min-height" | "max-height" => {
            media_dimension(input, name, width, height)
        }
        _ => None,
    }
}

fn media_dimension(input: &str, name: &str, width: f32, height: f32) -> Option<bool> {
    let bound = feature_len(input, name)?;
    let axis = if name.ends_with("width") {
        width
    } else {
        height
    };
    Some(if name.starts_with("min-") {
        axis >= bound
    } else {
        axis <= bound
    })
}

// Support the finite pixel range form emitted when CSS media queries are
// serialized, leaving other range syntax unknown.
fn media_range(input: &str, width: f32, height: f32) -> Option<bool> {
    let (axis, rest) = if let Some(rest) = input.strip_prefix("width") {
        (width, rest)
    } else {
        (height, input.strip_prefix("height")?)
    };
    if !axis.is_finite() || axis < 0.0 {
        return None;
    }
    let rest = rest.trim();
    let (operator, value) = [">=", "<=", ">", "<", "="]
        .into_iter()
        .find_map(|op| rest.strip_prefix(op).map(|value| (op, value.trim())))?;
    let bound = media_range_bound(value)?;
    Some(match operator {
        ">=" => axis >= bound,
        "<=" => axis <= bound,
        ">" => axis > bound,
        "<" => axis < bound,
        "=" => axis == bound,
        _ => return None,
    })
}

fn validate_media_number(number: &str) -> Option<()> {
    if number.is_empty()
        || !number.as_bytes().last()?.is_ascii_digit()
        || number.bytes().filter(|&b| b == b'.').count() > 1
        || !number.bytes().all(|b| b.is_ascii_digit() || b == b'.')
    {
        return None;
    }
    Some(())
}

fn media_range_bound(value: &str) -> Option<f32> {
    let number = if value == "0" {
        value
    } else {
        value.strip_suffix("px")?
    };
    validate_media_number(number)?;
    let bound = number.parse::<f32>().ok()?;
    if !bound.is_finite() {
        return None;
    }
    Some(bound)
}

/// The px value of a `(min-width: …)` / `(max-width: …)` feature in `clause`.
fn feature_len(feat: &str, name: &str) -> Option<f32> {
    let rest = feat.split_once(name)?.1.trim_start();
    // Drop the leading `:` and the feature's own closing paren; a `calc(...)` value
    // keeps its own parens, so strip exactly one trailing `)` (the feature's).
    let val = rest.strip_prefix(':')?.trim();
    let val = val.strip_suffix(')').unwrap_or(val).trim();
    if let Some(inner) = val.strip_prefix("calc(").and_then(|s| s.strip_suffix(')')) {
        return eval_calc(inner);
    }
    parse_len(val)
}

/// A single length token → px (`px` bare, or `em`/`rem` against a 16px root).
fn parse_len(val: &str) -> Option<f32> {
    let val = val.trim();
    if let Some(em) = val.strip_suffix("rem").or_else(|| val.strip_suffix("em")) {
        return em.trim().parse::<f32>().ok().map(|n| n * 16.0);
    }
    val.trim_end_matches("px").trim().parse::<f32>().ok()
}

/// Evaluate a minimal `calc()` body of two length terms — `A + B` / `A - B` (as in
/// Vector's `calc(1120px - 1px)` breakpoint). Falls back to the single term, or a
/// bare parse, so unknown shapes don't silently drop the whole media condition.
fn eval_calc(inner: &str) -> Option<f32> {
    for (op, sign) in [(" - ", -1.0), (" + ", 1.0)] {
        if let Some((a, b)) = inner.split_once(op) {
            return Some(parse_len(a)? + sign * parse_len(b)?);
        }
    }
    parse_len(inner)
}

/// Set the validated continuous-media viewport for layout unit resolution.
pub(crate) fn set_layout_viewport(width: f32, height: f32) {
    VIEWPORT_WIDTH.set(width);
    VIEWPORT_HEIGHT.set(height);
}

/// The user-agent stylesheet, parsed once. It is a fixed constant, so parsing it
/// on every `build_cascade` (i.e. every render) is pure waste; cache the parse
/// and clone its rules into each cascade instead.
static UA_SHEET: std::sync::LazyLock<Stylesheet> =
    std::sync::LazyLock::new(|| parse_stylesheet(UA_CSS));

/// Build a [`Cascade`] from author CSS, render-time node-style CSS, and tokens.
/// The UA stylesheet is layered underneath automatically (§4.2).
pub fn build_cascade(author_css: &str, node_style_css: &str, tokens: TokenSet) -> Cascade {
    let mut rules = Vec::new();
    let mut order = 0;
    add_leveled(&mut rules, &mut order, 0, UA_SHEET.clone());
    add_leveled(&mut rules, &mut order, 1, parse_stylesheet(author_css));
    add_leveled(&mut rules, &mut order, 3, parse_stylesheet(node_style_css));
    finalize_layer_order(&mut rules);
    Cascade { rules, tokens }
}

/// Like [`build_cascade`] but evaluates `@media` width conditions against
/// `viewport_width` px (instead of the 1280px desktop default). The screenshot
/// tier passes its viewport so responsive stylesheets pick the right breakpoint.
#[must_use]
pub fn build_cascade_with_width(
    author_css: &str,
    node_style_css: &str,
    tokens: TokenSet,
    viewport_width: f32,
) -> Cascade {
    VIEWPORT_WIDTH.set(viewport_width);
    build_cascade(author_css, node_style_css, tokens)
    // NB: the viewport width is left set (not reset to the 1280 default) so the same
    // value backs `vw`/`vmin`/`vmax` unit resolution during the layout pass that
    // follows this cascade build (see `viewport_px`).
}

/// The layout viewport `(width, height)` px that `vw`/`vh`/`vmin`/`vmax` units
/// resolve against — the last values set by [`build_cascade_with_width`] +
/// [`set_media_viewport_height`] (the screenshot tier's canvas size), or the
/// 1280x800 desktop default.
pub(crate) fn viewport_px() -> (f32, f32) {
    (VIEWPORT_WIDTH.get(), VIEWPORT_HEIGHT.get())
}

/// Set the viewport WIDTH (px) `@media` width conditions and `vw` units evaluate against
/// for the next cascade build and layout on this thread, as [`build_cascade_with_width`]
/// does — for embedders that resolve their own media rules (the live-DOM input).
pub fn set_media_viewport_width(viewport_width: f32) {
    VIEWPORT_WIDTH.set(viewport_width);
}

/// Set the viewport HEIGHT (px) `@media (min-height:…)`/`(max-height:…)` conditions
/// evaluate against for the next cascade build on this thread. Defaults to 800.
/// The screenshot tier sets this to its canvas height so height-gated responsive
/// variants (e.g. Google's tall vs compact search box) pick the right one; without
/// it every height feature was ignored and its rules always applied.
pub fn set_media_viewport_height(viewport_height: f32) {
    if viewport_height > 0.0 {
        VIEWPORT_HEIGHT.set(viewport_height);
    }
}

#[cfg(test)]
mod coverage_boundary_tests {
    use super::{
        add_leveled, parse_layer_names, parse_stylesheet, screenshot_media_matches,
        screenshot_supports_matches, MediaEnvironment,
    };

    #[test]
    fn layer_comments_preserve_paths_but_incomplete_and_reserved_names_fail() {
        assert_eq!(
            parse_layer_names("a/**/.b,c"),
            Some(vec![vec!["a".into(), "b".into()], vec!["c".into()]])
        );
        for invalid in [
            "",
            "a.",
            "a,",
            "a. b",
            "initial",
            "inherit",
            "unset",
            "revert",
            "revert-layer",
            "default",
        ] {
            assert!(parse_layer_names(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn invalid_layer_blocks_cannot_publish_declarations_and_paths_are_bounded() {
        let contributes = |css: &str| {
            let mut rules = Vec::new();
            add_leveled(&mut rules, &mut 0, 1, parse_stylesheet(css));
            rules
                .iter()
                .any(|entry| !entry.rule.declarations.is_empty())
        };
        assert!(contributes("@layer good { div { color:red } }"));
        for invalid in [
            "@layer .bad { div { color:red } }",
            "@layer a,b { div { color:red } }",
        ] {
            assert!(!contributes(invalid), "{invalid}");
        }
        let layer = |depth| {
            format!(
                "@layer {} {{ div {{ color:red }} }}",
                vec!["a"; depth].join(".")
            )
        };
        assert!(contributes(&layer(256)));
        assert!(!contributes(&layer(257)));
    }

    #[test]
    fn screenshot_conditions_preserve_supported_and_unknown_outcomes() {
        assert!(screenshot_supports_matches("(display:grid)"));
        assert!(!screenshot_supports_matches("not (display:grid)"));
        let env = MediaEnvironment::default();
        assert!(screenshot_media_matches(
            "(max-height:80px)",
            100.0,
            80.0,
            env
        ));
        for unknown in [
            "(unknown-feature:1) or print",
            "screen and (unknown-feature:1)",
            "(prefers-color-scheme:sepia)",
            "(forced-colors:yes)",
        ] {
            assert!(
                !screenshot_media_matches(unknown, 100.0, 80.0, env),
                "{unknown}"
            );
            assert!(
                !screenshot_media_matches(&format!("not ({unknown})"), 100.0, 80.0, env),
                "{unknown}"
            );
        }
    }

    #[test]
    fn screenshot_range_overflow_stays_unknown_under_negation() {
        let query = format!("(width >= {}px)", "9".repeat(60));
        let env = MediaEnvironment::default();
        assert!(!screenshot_media_matches(&query, 100.0, 80.0, env));
        assert!(!screenshot_media_matches(
            &format!("not {query}"),
            100.0,
            80.0,
            env
        ));
    }
}
