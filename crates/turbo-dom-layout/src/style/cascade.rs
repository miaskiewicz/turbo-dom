//! Cascade + computed-style resolution (§4.2–4.3). Produces a styled tree from
//! the node tree by matching selectors, applying style tokens and render-time
//! node styles, and folding in inheritance. Cascade order (low→high):
//! UA < author sheets < tokens < node styles < inline < `!important` (AC-4.9).

use std::collections::{btree_map::Entry, BTreeMap};
use std::fmt::Write;
use std::sync::Arc;

use super::parser::{parse_declarations, Declaration, Rule};
use super::token::{resolve_tokens, TokenSet};
use crate::tag::{Attr, Tag};
use turbo_dom::rtdom::query::Specificity;
use turbo_dom::Handle;

/// UA backdrop known from the host's certified native top-layer entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeTopLayerBackdrop {
    Transparent,
    ModalDialog,
    Fullscreen,
}

/// Computed property values for one element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComputedStyle {
    map: Arc<BTreeMap<String, String>>,
    resolved_element: bool,
    cascade_provenance: bool,
    variable_error: bool,
    // Sparse initial dimensions still override SVG presentation attributes.
    initial_dimensions: u8,
    presentation_context: bool,
    html_clip_reference: bool,
    native_clip_zoom: Option<u32>,
    native_top_layer_order: Option<usize>,
    native_top_layer_backdrop: Option<NativeTopLayerBackdrop>,
    // Private live-capture order token; never inherited or exposed through CSS.
    native_source_order: Option<(u64, Arc<[usize]>)>,
}

impl ComputedStyle {
    pub(crate) fn set_native_source_order(&mut self, source: u64, path: &[usize]) {
        self.native_source_order = Some((source, Arc::from(path)));
    }

    pub(crate) fn native_source_order(&self) -> Option<(u64, &[usize])> {
        self.native_source_order
            .as_ref()
            .map(|(source, path)| (*source, path.as_ref()))
    }
    #[cfg(test)]
    pub(crate) fn clear_native_source_order(&mut self) {
        self.native_source_order = None;
    }

    pub(crate) fn has_cascade_provenance(&self) -> bool {
        self.cascade_provenance
    }

    /// Whether variable computation exceeded its limits or could not be resolved.
    #[must_use]
    pub fn has_variable_error(&self) -> bool {
        self.variable_error
    }

    pub(crate) fn certify_html_clip_reference(&mut self) {
        self.html_clip_reference = true;
    }

    pub(crate) fn has_html_clip_reference(&self) -> bool {
        self.html_clip_reference
    }

    pub(crate) fn clear_html_clip_reference(&mut self) {
        self.html_clip_reference = false;
        self.native_clip_zoom = None;
    }

    /// Carry clip provenance from the same element's native source style after
    /// a host rebuilds used declarations. The host must supply its effective
    /// zoom for that exact element. Invalid values leave the proof unavailable.
    #[must_use]
    pub fn with_native_clip_context_from(mut self, source: &Self, zoom: f32) -> Self {
        self.html_clip_reference = source.html_clip_reference;
        self.native_clip_zoom = (source.html_clip_reference && zoom.is_finite() && zoom > 0.0)
            .then_some(zoom.to_bits());
        self
    }

    pub(crate) fn native_clip_zoom(&self) -> Option<f32> {
        self.native_clip_zoom.map(f32::from_bits)
    }

    /// Mark a context established by certified native presentation evidence, even
    /// when the sampled value is opaque/identity. This flag is not inherited.
    #[must_use]
    pub fn with_stacking_context(mut self) -> Self {
        self.presentation_context = true;
        self
    }

    /// Mark a native top-layer entry with its host-certified back-to-front rank.
    /// This metadata is not inherited and cannot be supplied by CSS.
    #[must_use]
    pub fn with_native_top_layer_order(mut self, rank: usize) -> Self {
        self.native_top_layer_order = Some(rank);
        self.native_top_layer_backdrop = None;
        self.set("-internal-top-layer", "native".to_string());
        self
    }

    /// Set a host-certified UA backdrop along with its top-layer rank.
    #[must_use]
    pub fn with_native_top_layer_backdrop(
        mut self,
        rank: usize,
        backdrop: NativeTopLayerBackdrop,
    ) -> Self {
        self = self.with_native_top_layer_order(rank);
        self.native_top_layer_backdrop = Some(backdrop);
        self
    }

    /// The host-certified UA backdrop, if present.
    #[must_use]
    pub fn native_top_layer_backdrop(&self) -> Option<NativeTopLayerBackdrop> {
        self.native_top_layer_backdrop
    }

    /// The host-certified top-layer rank, if present.
    #[must_use]
    pub fn native_top_layer_order(&self) -> Option<usize> {
        self.native_top_layer_order
    }

    pub(crate) fn clear_native_top_layer_order(&mut self) {
        if self.native_top_layer_order.take().is_some() {
            self.native_top_layer_backdrop = None;
            self.remove("-internal-top-layer");
        }
    }

    /// Whether canonical presentation supplied a stacking-context certificate.
    #[must_use]
    pub fn has_stacking_context(&self) -> bool {
        self.presentation_context
    }

    pub(crate) fn clear_stacking_context(&mut self) {
        self.presentation_context = false;
    }

    /// Retaining the source style makes mutation copy-on-write, so cached
    /// metrics can validate their declaration identity without rescanning values.
    pub(crate) fn same_storage(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.map, &other.map)
            && self.resolved_element == other.resolved_element
            && self.cascade_provenance == other.cascade_provenance
            && self.variable_error == other.variable_error
            && self.initial_dimensions == other.initial_dimensions
            && self.presentation_context == other.presentation_context
            && self.same_native_storage(other)
    }

    fn same_native_storage(&self, other: &Self) -> bool {
        self.html_clip_reference == other.html_clip_reference
            && self.native_clip_zoom == other.native_clip_zoom
            && self.native_top_layer_order == other.native_top_layer_order
            && self.native_top_layer_backdrop == other.native_top_layer_backdrop
    }

    /// The computed value of a property, if set.
    pub fn get(&self, property: &str) -> Option<&str> {
        self.map.get(property).map(String::as_str)
    }

    pub(crate) fn has_initial_dimension(&self, property: &str) -> bool {
        self.initial_dimensions & dimension_bit(property) != 0
    }

    /// Every computed property and value, in property-name order. Consumers that
    /// derive used values (for example CSS `zoom` scaling) rebuild a style from
    /// these pairs with [`ComputedStyle::from_pairs`].
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.map
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }

    /// Anonymous live formatting boxes inherit text properties, never the
    /// parent's frame/transform/position a second time.
    pub(crate) fn inherited_only(&self) -> Self {
        Self::from_pairs(
            INHERITED
                .iter()
                .filter_map(|&name| self.get(name).map(|value| (name, value))),
        )
    }

    /// Remove a property (the HTML drive moves a propagated background off its
    /// element; see `html_layout`).
    pub(crate) fn remove(&mut self, property: &str) -> Option<String> {
        self.initial_dimensions &= !dimension_bit(property);
        if !self.map.contains_key(property) {
            return None;
        }
        self.native_clip_zoom = None;
        Arc::make_mut(&mut self.map).remove(property)
    }

    /// Set a property's computed value.
    pub(crate) fn set(&mut self, property: &str, value: String) {
        self.initial_dimensions &= !dimension_bit(property);
        if self.map.get(property) == Some(&value) {
            return;
        }
        self.native_clip_zoom = None;
        Arc::make_mut(&mut self.map).insert(property.to_string(), value);
    }

    pub(crate) fn inline_fragment_style(&self, first: bool, last: bool) -> Self {
        let mut style = self.clone();
        for (side, retained) in [("left", first), ("right", last)] {
            if !retained {
                for property in [
                    format!("margin-{side}"),
                    format!("padding-{side}"),
                    format!("border-{side}-width"),
                ] {
                    Arc::make_mut(&mut style.map).insert(property, "0px".into());
                }
            }
        }
        style
    }

    /// Whether no value uses a containing-block-relative (`%`) or font-relative
    /// (`em`/`rem`) or viewport-relative unit. When true, the box's resolved metrics do not depend on
    /// the layout context, so they can be resolved once and cached (a `font-size`
    /// is still required to be absolute — see `is_ctx_independent`). Conservative:
    /// any relative-unit substring (even inside a value like `lemonchiffon`) just
    /// disables the cache, which is always safe.
    #[must_use]
    pub fn has_no_relative_units(&self) -> bool {
        self.map.values().all(|v| !relative_value(v))
    }

    /// Build a computed style directly from property/value pairs. Useful for
    /// programmatic node styles and for layout-level testing.
    pub fn from_pairs<I, K, V>(pairs: I) -> ComputedStyle
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        let map = pairs
            .into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect();
        ComputedStyle {
            map: Arc::new(map),
            resolved_element: true,
            cascade_provenance: false,
            variable_error: false,
            initial_dimensions: 0,
            presentation_context: false,
            html_clip_reference: false,
            native_clip_zoom: None,
            native_top_layer_order: None,
            native_top_layer_backdrop: None,
            native_source_order: None,
        }
    }
}

fn dimension_bit(property: &str) -> u8 {
    match property {
        "width" => 1,
        "height" => 2,
        _ => 0,
    }
}

fn relative_value(value: &str) -> bool {
    value.contains('%')
        || value.as_bytes().windows(2).any(|unit| {
            unit.eq_ignore_ascii_case(b"em")
                || unit.eq_ignore_ascii_case(b"vw")
                || unit.eq_ignore_ascii_case(b"vh")
        })
        || value
            .as_bytes()
            .windows(4)
            .any(|unit| unit.eq_ignore_ascii_case(b"vmin") || unit.eq_ignore_ascii_case(b"vmax"))
}

/// A styled element node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledElement {
    pub tag: Tag,
    pub attrs: Vec<Attr>,
    pub style: ComputedStyle,
    pub children: Vec<StyledNode>,
    /// The turbo-dom node this element was styled from (`None` for synthetic
    /// elements and test-built styled trees). Layout's source-recording mode maps
    /// box ids back to it.
    pub source: Option<Handle>,
}

/// A styled text node: its text plus the turbo-dom text node it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledText {
    pub text: String,
    /// The source text node (`None` for synthetic text and test-built styled trees).
    pub source: Option<Handle>,
}

impl std::ops::Deref for StyledText {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}

impl From<String> for StyledText {
    fn from(text: String) -> Self {
        StyledText { text, source: None }
    }
}

impl From<&str> for StyledText {
    fn from(text: &str) -> Self {
        StyledText {
            text: text.to_string(),
            source: None,
        }
    }
}

/// A node in the styled tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StyledNode {
    Element(StyledElement),
    Text(StyledText),
}

pub(crate) fn has_variable_failure(nodes: &[StyledNode]) -> bool {
    let mut pending = vec![nodes];
    while let Some(nodes) = pending.pop() {
        for node in nodes {
            if let StyledNode::Element(element) = node {
                if element.style.has_variable_error() {
                    return true;
                }
                pending.push(&element.children);
            }
        }
    }
    false
}

impl StyledNode {
    /// Borrow the styled element if this node is one.
    #[must_use]
    pub fn as_element(&self) -> Option<&StyledElement> {
        match self {
            StyledNode::Element(e) => Some(e),
            StyledNode::Text(_) => None,
        }
    }

    /// This subtree with every `source` cleared — styled content compared without its
    /// provenance (two styled copies of the same content from different trees).
    #[must_use]
    pub fn without_sources(&self) -> StyledNode {
        match self {
            StyledNode::Element(e) => StyledNode::Element(StyledElement {
                tag: e.tag.clone(),
                attrs: e.attrs.clone(),
                style: e.style.clone(),
                children: e.children.iter().map(StyledNode::without_sources).collect(),
                source: None,
            }),
            StyledNode::Text(t) => StyledNode::Text(t.text.as_str().into()),
        }
    }
}

/// A rule tagged with its cascade level and source order.
#[derive(Debug, Clone)]
pub struct LeveledRule {
    pub level: u8,
    pub order: usize,
    pub rule: Rule,
}

/// Resolved cascade input shared across a render.
#[derive(Debug, Clone, Default)]
pub struct Cascade {
    pub rules: Vec<LeveledRule>,
    pub tokens: TokenSet,
}

/// Properties that inherit by default (§4.2).
const INHERITED: &[&str] = &[
    "color",
    "font-family",
    "font-size",
    "font-weight",
    "font-style",
    "line-height",
    "text-align",
    "direction",
    "writing-mode",
    "text-orientation",
    "text-indent",
    "letter-spacing",
    "word-spacing",
    "white-space",
    "text-transform",
    // `lang` as a presentational hint (Blink's `-webkit-locale`): the content
    // language `text-transform` maps with (miaskiewicz/turbo-dom#208).
    "-webkit-locale",
    "hyphens",
    "hyphenate-limit-chars",
    "word-break",
    "overflow-wrap",
    "word-wrap",
    "list-style-type",
    "list-style-position",
    "visibility",
    "image-orientation",
    "caption-side",
    "border-spacing",
    "orphans",
    "widows",
];

// --------------------------------------------------------------------------
// the element being styled
// --------------------------------------------------------------------------

/// Where the non-selector cascade inputs (presentational hints, tokens, inline style,
/// `cellpadding`) read an element's attributes: an attribute list, or a turbo-dom
/// element (by local attribute name, in attribute order).
#[derive(Clone, Copy)]
pub(crate) enum Attrs<'a> {
    List(&'a [Attr]),
    Tree(&'a turbo_dom::Tree, Handle),
}

impl<'a> Attrs<'a> {
    /// The first attribute named exactly `name`.
    pub(crate) fn get(self, name: &str) -> Option<&'a str> {
        match self {
            Attrs::List(attrs) => attrs
                .iter()
                .find(|a| a.name == name)
                .map(|a| a.value.as_str()),
            Attrs::Tree(tree, h) => tree.get_attribute_local(h, name),
        }
    }

    /// The first attribute whose name equals `name` ignoring ASCII case.
    pub(crate) fn get_ignore_case(self, name: &str) -> Option<&'a str> {
        match self {
            Attrs::List(attrs) => attrs
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case(name))
                .map(|a| a.value.as_str()),
            Attrs::Tree(tree, h) => tree
                .local_attributes(h)
                .find(|(local, _)| local.eq_ignore_ascii_case(name))
                .map(|(_, value)| value),
        }
    }
}

/// The element being styled, as the non-selector inputs see it: its local name (`None`
/// for a marker) and attributes.
#[derive(Clone, Copy)]
pub(crate) struct Subject<'a> {
    pub(crate) tag: Option<&'a str>,
    pub(crate) attrs: Attrs<'a>,
}

/// The `nth-of-type` grouping key: the element's local name, or a per-kind key for
/// markers that no element name can equal.
fn tag_key(tag: &Tag) -> String {
    match tag {
        Tag::Html(name) => name.clone(),
        Tag::Marker(kind) => marker_key(*kind),
    }
}

fn marker_key(kind: crate::tag::MarkerKind) -> String {
    format!("\u{1}marker:{}", kind.id)
}

// --------------------------------------------------------------------------
// candidate collection + winner selection
// --------------------------------------------------------------------------

/// A candidate declaration's cascade rank, compared lexicographically (the higher wins):
/// importance, then origin ([`origin_rank`]), layer, specificity, source order of
/// its RULE, then its index inside that rule. Ordering by rule order first is what makes a
/// later rule of equal specificity win however many declarations an earlier rule has
/// (miaskiewicz/turbo-dom#21: `p{margin:0;color:red} p{color:green}` is green).
type Key = (bool, u16, (u8, usize), Specificity, usize, usize);

/// The cascade level of the user-agent sheet ([`super::build_cascade`]).
const UA_LEVEL: u8 = 0;

/// The origin part of a [`Key`]: the cascade level (UA < author sheets and hints < tokens <
/// node styles < inline), except that an `!important` UA declaration beats every
/// `!important` author one (CSS Cascade 4 origin order).
fn origin_rank(important: bool, level: u8) -> u16 {
    if important && level == UA_LEVEL {
        u16::from(u8::MAX)
    } else {
        u16::from(level)
    }
}

#[derive(Clone)]
struct Cand {
    key: Key,
    flow_origin: u8,
    flow_inline: bool,
    flow_layer: Option<usize>,
    layer_aware: bool,
    flow_scope: u32,
    property: String,
    value: String,
}

/// Push `decls` (one rule's declarations, or one inline/hint/token group) at source order
/// `order` of their level.
#[cfg(test)]
fn push_decls(
    decls: &[Declaration],
    level: u8,
    spec: Specificity,
    order: usize,
    out: &mut Vec<Cand>,
) {
    push_layered_decls(decls, level, spec, order, None, false, out);
}

fn layer_rank(important: bool, layer: Option<usize>) -> (u8, usize) {
    match (important, layer) {
        (false, Some(position)) => (1, position),
        (false, None) => (2, 0),
        (true, Some(position)) => (2, usize::MAX - position),
        (true, None) => (1, 0),
    }
}

fn push_layered_decls(
    decls: &[Declaration],
    level: u8,
    spec: Specificity,
    order: usize,
    layer: Option<usize>,
    layer_aware: bool,
    out: &mut Vec<Cand>,
) {
    for (i, d) in decls.iter().enumerate() {
        let key = (
            d.important,
            origin_rank(d.important, level),
            layer_rank(d.important, layer),
            spec,
            order,
            i,
        );
        out.push(Cand {
            key,
            flow_origin: u8::from(level != UA_LEVEL) * 2,
            flow_inline: level == 4,
            flow_layer: layer,
            layer_aware,
            flow_scope: 0,
            property: d.property.clone(),
            value: d.value.clone(),
        });
    }
}

fn push_owned_decls(decls: impl IntoIterator<Item = Declaration>, level: u8, out: &mut Vec<Cand>) {
    for (i, d) in decls.into_iter().enumerate() {
        out.push(Cand {
            key: (
                d.important,
                origin_rank(d.important, level),
                if level == 1 {
                    (0, 0)
                } else {
                    layer_rank(d.important, None)
                },
                (0, 0, 0),
                0,
                i,
            ),
            flow_origin: u8::from(level != UA_LEVEL) * 2,
            flow_inline: level == 4,
            flow_layer: None,
            layer_aware: false,
            flow_scope: 0,
            property: d.property,
            value: d.value,
        });
    }
}

fn collect_rules(cascade: &Cascade, nav: &Navigator, h: Handle, out: &mut Vec<Cand>) {
    for lr in &cascade.rules {
        if let Some(spec) = lr.rule.selectors.best_match(nav, h) {
            push_layered_decls(
                &lr.rule.declarations,
                lr.level,
                spec,
                lr.order,
                lr.rule.selectors.layer_position,
                true,
                out,
            );
        }
    }
}

fn collect_tokens(element: Subject, cascade: &Cascade, out: &mut Vec<Cand>) {
    if let Some(t_style) = element.attrs.get("t:style") {
        let decls = resolve_tokens(t_style, &cascade.tokens);
        push_owned_decls(decls, 2, out);
    }
}

fn collect_inline(element: Subject, out: &mut Vec<Cand>) {
    if let Some(style) = element.attrs.get("style") {
        let decls = parse_declarations(style);
        push_owned_decls(decls, 4, out);
    }
}

/// Legacy presentational attributes mapped to CSS declarations (`bgcolor`,
/// `width`/`height`, `<font color>`). These are "presentational hints": they sit
/// just above the UA sheet and below any real author rule (level 1, specificity
/// 0), so an author stylesheet always overrides them. Old table-layout sites
/// (Hacker News' orange header `<td bgcolor>`, sized `<img>`) depend on them.
fn collect_presentational(element: Subject, out: &mut Vec<Cand>) {
    collect_svg_presentational(element, out);
    // Order matters (bgcolor, width, height, then `<font color>`); each entry is
    // present only when its attribute is set and usable.
    let decls: Vec<Declaration> = [
        bgcolor_decl(element),
        dimension_attr(element, "width").map(width_decl),
        dimension_attr(element, "height").map(height_decl),
        font_color_decl(element),
        align_decl(element),
        lang_decl(element),
        list_type_decl(element),
        dir_auto_decl(element),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !decls.is_empty() {
        push_owned_decls(decls, 1, out);
    }
}

/// SVG presentation attributes participate at author specificity zero, before
/// stylesheet rules. Namespace checking keeps HTML attributes from becoming CSS.
fn collect_svg_presentational(element: Subject, out: &mut Vec<Cand>) {
    let Attrs::Tree(tree, source) = element.attrs else {
        return;
    };
    if tree.namespace(source) != turbo_dom::rtdom::tree::Namespace::Svg {
        return;
    }
    let declarations = [
        "color",
        "fill",
        "fill-opacity",
        "fill-rule",
        "stroke",
        "stroke-width",
        "stroke-opacity",
        "stroke-linecap",
        "stroke-linejoin",
        "stroke-miterlimit",
        "stroke-dasharray",
        "stroke-dashoffset",
        "opacity",
        "visibility",
        "font-family",
        "font-size",
        "font-style",
        "font-weight",
        "text-anchor",
        "clip-path",
        "clip-rule",
        "mask",
        "filter",
        "stop-color",
        "stop-opacity",
    ]
    .into_iter()
    .filter_map(|property| {
        element
            .attrs
            .get(property)
            .map(|value| pres_decl(property, value.to_owned()))
    });
    push_owned_decls(declarations, 1, out);
}

/// A `width` / `height` attribute as a presentational length, except on `<canvas>`
/// (its attributes are its natural size) and `<audio>` (Chrome 156 maps neither;
/// miaskiewicz/turbo-dom#252).
fn dimension_attr(element: Subject, name: &str) -> Option<String> {
    if is_tag(element, "canvas") || is_tag(element, "audio") {
        return None;
    }
    element.attrs.get(name).and_then(attr_length)
}

/// A presentational-hint declaration (level 1, never `important`).
fn pres_decl(property: &str, value: String) -> Declaration {
    Declaration {
        property: property.to_string(),
        value,
        important: false,
    }
}

fn width_decl(value: String) -> Declaration {
    pres_decl("width", value)
}

fn height_decl(value: String) -> Declaration {
    pres_decl("height", value)
}

/// `bgcolor="..."` → `background-color`, when non-empty.
fn bgcolor_decl(element: Subject) -> Option<Declaration> {
    let bg = element
        .attrs
        .get("bgcolor")
        .map(str::trim)
        .filter(|v| !v.is_empty())?;
    Some(pres_decl("background-color", bg.to_string()))
}

/// `align="center|left|right|justify"` on a block or table cell/row → `text-align`: the
/// legacy `-webkit-*` value Chrome maps it to (it aligns block children too; `middle` is
/// `center`), `justify` as is (miaskiewicz/turbo-dom#69).
fn align_decl(element: Subject) -> Option<Declaration> {
    const ALIGNED: [&str; 11] = [
        "div", "p", "h1", "h2", "h3", "h4", "h5", "h6", "td", "th", "tr",
    ];
    if !ALIGNED.iter().any(|tag| is_tag(element, tag)) {
        return None;
    }
    let value = match element
        .attrs
        .get_ignore_case("align")?
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "center" | "middle" => "-webkit-center",
        "left" => "-webkit-left",
        "right" => "-webkit-right",
        "justify" => "justify",
        _ => return None,
    };
    Some(pres_decl("text-align", value.to_string()))
}

/// A list's or list item's `type` attribute → `list-style-type` (HTML §15.3.8): `<ol>` /
/// `<li>` take `1` `a` `A` `i` `I` (case-sensitive), `<ul>` / `<li>` `disc` `circle` `square`
/// (miaskiewicz/turbo-dom#128).
fn list_type_decl(element: Subject) -> Option<Declaration> {
    let ordered = is_tag(element, "ol") || is_tag(element, "li");
    let unordered = is_tag(element, "ul") || is_tag(element, "li");
    if !ordered && !unordered {
        return None;
    }
    let value = element.attrs.get_ignore_case("type")?.trim();
    let ordered_type = match value {
        "1" => Some("decimal"),
        "a" => Some("lower-alpha"),
        "A" => Some("upper-alpha"),
        "i" => Some("lower-roman"),
        "I" => Some("upper-roman"),
        _ => None,
    }
    .filter(|_| ordered);
    let lower = value.to_ascii_lowercase();
    let unordered_type = ["disc", "circle", "square"]
        .into_iter()
        .find(|t| *t == lower)
        .filter(|_| unordered);
    let value = ordered_type.or(unordered_type)?;
    Some(pres_decl("list-style-type", value.to_string()))
}

/// `lang="..."` → `-webkit-locale` (Blink maps the attribute the same way), which
/// inherits so a descendant's `text-transform` maps with the content language.
/// `dir=auto` → the `direction` of the element's first strong character (HTML's auto
/// directionality, miaskiewicz/turbo-dom#238); only a tree-backed element has content.
fn dir_auto_decl(element: Subject) -> Option<Declaration> {
    let Attrs::Tree(tree, h) = element.attrs else {
        return None;
    };
    matched::dir_auto_declaration(tree, h)
}

fn lang_decl(element: Subject) -> Option<Declaration> {
    let lang = element.attrs.get("lang")?.trim();
    Some(pres_decl("-webkit-locale", lang.to_string()))
}

/// `<font color="...">` → `color`, when non-empty (only on the `<font>` tag).
fn font_color_decl(element: Subject) -> Option<Declaration> {
    if !is_tag(element, "font") {
        return None;
    }
    let c = element
        .attrs
        .get("color")
        .map(str::trim)
        .filter(|v| !v.is_empty())?;
    Some(pres_decl("color", c.to_string()))
}

/// A presentational length attribute → a CSS length value: a bare number is `px`,
/// a `N%` passes through; anything else (e.g. `width="*"`) is ignored.
fn attr_length(v: &str) -> Option<String> {
    let v = v.trim();
    if let Some(pct) = v.strip_suffix('%') {
        return valid_attr_length(pct).map(|_| v.to_string());
    }
    valid_attr_length(v).map(|n| format!("{n}px"))
}

fn valid_attr_length(value: &str) -> Option<f32> {
    value
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite() && *value >= 0.0)
}

fn is_tag(element: Subject, name: &str) -> bool {
    element.tag.is_some_and(|t| t.eq_ignore_ascii_case(name))
}

/// The `cellpadding` (px) of the nearest ancestor `<table>` (within the matching
/// scope) — a legacy table attribute that pads every cell (e.g. HN's
/// `cellpadding="1"` divider bar, an empty coloured `<td>` that must reserve its padding
/// to show as a line).
fn ancestor_cellpadding(nav: &Navigator, h: Handle) -> Option<f32> {
    let mut ancestor = nav.parent(h);
    while let Some(a) = ancestor {
        let subject = nav.subject(a);
        if subject.tag == Some("table") {
            let value = subject.attrs.get_ignore_case("cellpadding")?;
            return value.trim().parse::<f32>().ok();
        }
        ancestor = nav.parent(a);
    }
    None
}

/// Apply a table's `cellpadding` to its cells as a presentational padding hint.
fn collect_cellpadding(element: Subject, nav: &Navigator, h: Handle, out: &mut Vec<Cand>) {
    if !(is_tag(element, "td") || is_tag(element, "th")) {
        return;
    }
    if let Some(pad) = ancestor_cellpadding(nav, h) {
        let decl = Declaration {
            property: "padding".to_string(),
            value: format!("{pad}px"),
            important: false,
        };
        push_owned_decls([decl], 1, out);
    }
}

/// Preserve provenance before reducing declarations to computed values. A UA
/// paragraph margin and an authored `1em` remain numerically identical.
fn resolve_paragraph_style(cands: Vec<Cand>, parent: &ComputedStyle) -> ComputedStyle {
    let origins = paragraph_margin_origins(&cands);
    let mut style = inherit(pick_winners(cands), parent);
    let mask = paragraph_margin_mask(origins, &style);
    style.remove(super::UA_QUIRKY_MARGIN_START);
    if mask != 0 {
        style.set(super::UA_QUIRKY_MARGIN_START, mask.to_string());
    }
    style
}

fn physical_margin_slot(property: &str) -> Option<usize> {
    match property {
        "margin-top" => Some(0),
        "margin-right" => Some(1),
        "margin-bottom" => Some(2),
        "margin-left" => Some(3),
        _ => None,
    }
}

fn logical_margin_slot(property: &str) -> Option<usize> {
    match property {
        "margin-block-start" => Some(4),
        "margin-block-end" => Some(5),
        "margin-inline-start" => Some(6),
        "margin-inline-end" => Some(7),
        _ => None,
    }
}

fn paragraph_margin_origins(cands: &[Cand]) -> [Option<Key>; 8] {
    let mut origins = [None; 8];
    for cand in cands {
        let slot =
            physical_margin_slot(&cand.property).or_else(|| logical_margin_slot(&cand.property));
        if let Some(slot) = slot {
            if origins[slot].is_none_or(|key| cand.key >= key) {
                origins[slot] = Some(cand.key);
            }
        }
    }
    origins
}

fn logical_margin_sides(style: &ComputedStyle) -> [usize; 4] {
    use crate::layout::writing::WritingMode;
    let mut sides = match WritingMode::of(style) {
        WritingMode::HorizontalTb => [0, 2, 3, 1],
        WritingMode::VerticalRl => [1, 3, 0, 2],
        WritingMode::VerticalLr => [3, 1, 0, 2],
        WritingMode::SidewaysLr => [3, 1, 2, 0],
    };
    if style
        .get("direction")
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("rtl"))
    {
        sides.swap(2, 3);
    }
    sides
}

fn paragraph_margin_mask(mut origins: [Option<Key>; 8], style: &ComputedStyle) -> u8 {
    for (logical, physical) in logical_margin_sides(style).into_iter().enumerate() {
        origins[physical] = origins[physical].max(origins[logical + 4]);
    }
    origins[..4]
        .iter()
        .enumerate()
        .fold(0, |mask, (side, key)| {
            let ua = key.is_some_and(|key| key.1 == origin_rank(key.0, UA_LEVEL));
            mask | (u8::from(ua) << side)
        })
}

/// Map logical box declarations at their original cascade rank after resolving
/// the inherited writing mode and direction. Physical declarations remain in
/// the same competition, including specificity and importance.
fn expand_logical_candidates(mut cands: Vec<Cand>, parent: &ComputedStyle) -> Vec<Cand> {
    let has_typed_sizes = cands.iter().any(|cand| {
        matches!(
            cand.property.as_str(),
            "inset-block" | "inset-inline" | "flex-grow" | "flex-shrink" | "flex-basis"
        ) || logical_box_property(&cand.property, parent).is_some()
            || (physical_box_property(&cand.property)
                && (may_reference_vars(&cand.value)
                    || matches!(
                        cand.value.trim().to_ascii_lowercase().as_str(),
                        "revert" | "revert-layer"
                    )))
    });
    let has_flow = cands
        .iter()
        .any(|cand| matches!(cand.property.as_str(), "writing-mode" | "direction"));
    if !has_typed_sizes && !has_flow {
        return cands;
    }
    let variables = quad_variable_context(&cands, parent);
    // Flow properties inherit. Reject invalid specified values before the
    // cascade, but turn invalid substitutions into unset at computed time.
    cands.retain_mut(|cand| {
        let property = cand.property.as_str();
        if !matches!(property, "writing-mode" | "direction") {
            return true;
        }
        let resolved = substitute_vars(&cand.value, &variables, 0, &[]);
        let value = css_trim(&resolved).to_ascii_lowercase();
        let valid = matches!(
            value.as_str(),
            "inherit" | "initial" | "unset" | "revert" | "revert-layer"
        ) || match property {
            "direction" => matches!(value.as_str(), "ltr" | "rtl"),
            _ => matches!(
                value.as_str(),
                "horizontal-tb"
                    | "vertical-rl"
                    | "vertical-lr"
                    | "sideways-rl"
                    | "sideways-lr"
                    | "lr"
                    | "lr-tb"
                    | "rl"
                    | "rl-tb"
                    | "tb"
                    | "tb-rl"
            ),
        };
        if valid {
            cand.value = value;
            true
        } else if may_reference_vars(&cand.value) {
            cand.value = "unset".into();
            true
        } else {
            false
        }
    });
    resolve_reverts(&mut cands, &["writing-mode", "direction"]);
    if !has_typed_sizes {
        return cands;
    }
    let context = cands
        .iter()
        .filter(|c| {
            matches!(c.property.as_str(), "writing-mode" | "direction")
                || c.property.starts_with("--")
        })
        .map(|c| Cand {
            key: c.key,
            flow_origin: c.flow_origin,
            flow_inline: c.flow_inline,
            flow_layer: c.flow_layer,
            layer_aware: c.layer_aware,
            flow_scope: c.flow_scope,
            property: c.property.clone(),
            value: c.value.clone(),
        })
        .collect();
    let flow = inherit(pick_winners(context), parent);
    let mut expanded = Vec::new();
    for cand in &cands {
        if matches!(cand.property.as_str(), "inset-block" | "inset-inline") {
            let value = substitute_vars(&cand.value, &variables, 0, &[]);
            expanded.extend(shorthand_longhands(cand, "unset", &value));
        }
    }
    cands.extend(expanded);
    // Reject malformed specified longhands before ranking. Invalid var()
    // substitutions unset the winning property instead of reviving an older one.
    cands.retain_mut(|cand| {
        let is_typed = logical_box_property(&cand.property, &flow).is_some()
            || physical_box_property(&cand.property)
            || matches!(
                cand.property.as_str(),
                "flex-grow" | "flex-shrink" | "flex-basis"
            );
        if !is_typed {
            return true;
        }
        let resolved = substitute_vars(&cand.value, &variables, 0, &[]);
        let parsed = turbo_dom::rtdom::css_shorthand::longhand_value_css(&cand.property, &resolved);
        let invalid = matches!(parsed, turbo_dom::rtdom::css_shorthand::Spelled::Invalid);
        if !invalid {
            if resolved.contains("/*") {
                if let turbo_dom::rtdom::css_shorthand::Spelled::Valid(normalized) = &parsed {
                    cand.value.clone_from(normalized);
                }
            }
            if matches!(
                resolved.trim().to_ascii_lowercase().as_str(),
                "inherit" | "initial" | "unset" | "revert" | "revert-layer"
            ) {
                cand.value = resolved.trim().to_ascii_lowercase();
            }
            return true;
        }
        if may_reference_vars(&cand.value) {
            cand.value = "unset".into();
            true
        } else {
            false
        }
    });
    let mut physical = Vec::new();
    for cand in &cands {
        if let Some(property) = logical_box_property(&cand.property, &flow) {
            let value = if substitute_vars(&cand.value, &variables, 0, &[])
                .trim()
                .eq_ignore_ascii_case("inherit")
            {
                let parent_property = logical_box_property(&cand.property, parent).unwrap();
                inherited_logical_value(parent, parent_property, &cand.property)
            } else {
                cand.value.clone()
            };
            physical.push(Cand {
                key: cand.key,
                flow_origin: cand.flow_origin,
                flow_inline: cand.flow_inline,
                flow_layer: cand.flow_layer,
                layer_aware: cand.layer_aware,
                flow_scope: cand.flow_scope,
                property: property.into(),
                value,
            });
        }
    }
    cands.extend(physical);
    resolve_reverts(
        &mut cands,
        &[
            "width",
            "height",
            "min-width",
            "min-height",
            "max-width",
            "max-height",
            "top",
            "right",
            "bottom",
            "left",
        ],
    );
    cands
}

/// Roll back winning CSS-wide keywords, retaining layer identity when supplied.
fn resolve_reverts(cands: &mut Vec<Cand>, properties: &[&str]) {
    use std::collections::{HashMap, HashSet};

    #[derive(Default)]
    struct Removed {
        origin_limit: Option<u8>,
        origins: HashSet<u8>,
        inline: HashSet<u8>,
        layers: HashSet<(u8, u32, Option<usize>)>,
        normal_after: HashMap<(u8, u32), usize>,
    }
    impl Removed {
        fn contains(&self, cand: &Cand) -> bool {
            let origin = cand.flow_origin;
            if self.origin_limit.is_some_and(|limit| origin >= limit)
                || self.origins.contains(&origin)
                || (cand.flow_inline && self.inline.contains(&origin))
            {
                return true;
            }
            if !cand.layer_aware {
                return false;
            }
            if self
                .layers
                .contains(&(origin, cand.flow_scope, cand.flow_layer))
            {
                return true;
            }
            if !cand.key.0 {
                if let Some(&cutoff) = self.normal_after.get(&(origin, cand.flow_scope)) {
                    return cand.flow_layer.is_none_or(|position| position > cutoff);
                }
            }
            false
        }
        fn add(&mut self, cand: &Cand) {
            let origin = cand.flow_origin;
            let layer_rollback = cand.value == "revert-layer";
            if layer_rollback && cand.flow_inline {
                self.inline.insert(origin);
            } else if layer_rollback && cand.layer_aware {
                self.layers
                    .insert((origin, cand.flow_scope, cand.flow_layer));
                if cand.key.0 {
                    if let Some(position) = cand.flow_layer {
                        self.normal_after
                            .entry((origin, cand.flow_scope))
                            .and_modify(|cutoff| *cutoff = (*cutoff).min(position))
                            .or_insert(position);
                    }
                }
            } else {
                self.origin_limit =
                    Some(self.origin_limit.map_or(origin, |limit| limit.min(origin)));
                return;
            }
            if cand.layer_aware && cand.key.0 {
                self.origins.extend((origin + 1)..4);
            }
        }
    }

    let mut groups: HashMap<&str, Vec<usize>> =
        properties.iter().map(|&name| (name, Vec::new())).collect();
    for (index, cand) in cands.iter().enumerate() {
        if let Some(group) = groups.get_mut(cand.property.as_str()) {
            group.push(index);
        }
    }
    let mut discard = vec![false; cands.len()];
    for mut indices in groups.into_values() {
        indices.sort_unstable_by_key(|&index| std::cmp::Reverse((cands[index].key, index)));
        let mut removed = Removed::default();
        for &index in &indices {
            let cand = &cands[index];
            if removed.contains(cand) {
                continue;
            }
            if !matches!(cand.value.as_str(), "revert" | "revert-layer") {
                break;
            }
            removed.add(cand);
        }
        for index in indices {
            discard[index] = removed.contains(&cands[index]);
        }
    }
    let mut index = 0;
    cands.retain(|_| {
        let keep = !discard[index];
        index += 1;
        keep
    });
}

fn inherited_logical_value(parent: &ComputedStyle, physical: &str, logical: &str) -> String {
    use crate::layout::value::{parse_length_pct, LengthPct};
    let raw = parent
        .get(physical)
        .unwrap_or_else(|| logical_initial(logical));
    match parse_length_pct(raw, computed_font_px(parent)) {
        Some(LengthPct::Px(px)) => format!("{px}px"),
        Some(LengthPct::Calc { pct, px }) => format!("calc({pct}% + {px}px)"),
        _ => raw.to_string(),
    }
}

/// Computed logical longhands expose the same winner as their physical axis.
fn sync_logical_box_values(mut style: ComputedStyle) -> ComputedStyle {
    for property in [
        "inline-size",
        "block-size",
        "min-inline-size",
        "min-block-size",
        "max-inline-size",
        "max-block-size",
        "inset-block-start",
        "inset-block-end",
        "inset-inline-start",
        "inset-inline-end",
    ] {
        if !style.map.contains_key(property) {
            continue;
        }
        let physical = logical_box_property(property, &style).unwrap();
        let value = style
            .get(physical)
            .unwrap_or_else(|| logical_initial(property))
            .to_string();
        style.set(property, value);
    }
    style
}

fn logical_initial(property: &str) -> &'static str {
    if property.starts_with("max-") {
        "none"
    } else {
        "auto"
    }
}

fn physical_box_property(property: &str) -> bool {
    matches!(
        property,
        "width"
            | "height"
            | "min-width"
            | "min-height"
            | "max-width"
            | "max-height"
            | "top"
            | "right"
            | "bottom"
            | "left"
    )
}

fn logical_box_property(property: &str, style: &ComputedStyle) -> Option<&'static str> {
    use crate::layout::writing::WritingMode;
    let vertical = WritingMode::of(style).vertical();
    let sizes = match property {
        "inline-size" => ("width", "height"),
        "block-size" => ("height", "width"),
        "min-inline-size" => ("min-width", "min-height"),
        "min-block-size" => ("min-height", "min-width"),
        "max-inline-size" => ("max-width", "max-height"),
        "max-block-size" => ("max-height", "max-width"),
        _ => {
            let logical = match property {
                "inset-block-start" => 0,
                "inset-block-end" => 1,
                "inset-inline-start" => 2,
                "inset-inline-end" => 3,
                _ => return None,
            };
            let sides = logical_margin_sides(style);
            return Some(["top", "right", "bottom", "left"][sides[logical]]);
        }
    };
    Some(if vertical { sizes.1 } else { sizes.0 })
}

fn css_trim(value: &str) -> &str {
    value.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c'))
}

fn is_revert_keyword(value: &str) -> bool {
    let value = css_trim(value);
    value.eq_ignore_ascii_case("revert") || value.eq_ignore_ascii_case("revert-layer")
}

fn resolve_all_reverts(cands: &mut Vec<Cand>) {
    let properties: std::collections::BTreeSet<_> = cands
        .iter()
        .filter(|cand| is_revert_keyword(&cand.value))
        .map(|cand| cand.property.clone())
        .collect();
    if properties.is_empty() {
        return;
    }
    for cand in cands.iter_mut() {
        if properties.contains(&cand.property) && is_revert_keyword(&cand.value) {
            cand.value = css_trim(&cand.value).to_ascii_lowercase();
        }
    }
    let refs: Vec<_> = properties.iter().map(String::as_str).collect();
    resolve_reverts(cands, &refs);
}

/// Retry custom-property cascade when substitution produces a rollback keyword.
fn resolve_custom_reverts(mut cands: Vec<Cand>, parent: &ComputedStyle) -> (Vec<Cand>, bool) {
    const MAX_ROLLBACKS: usize = 16;
    use turbo_dom::rtdom::computed_css::{
        compute_custom_properties_detailed, CustomComputation, RollbackKeyword,
    };
    if !cands
        .iter()
        .any(|cand| cand.property.starts_with("--") && (may_reference_vars(&cand.value)))
    {
        return (cands, false);
    }
    let inherited = parent
        .map
        .iter()
        .filter(|(name, _)| name.starts_with("--"))
        .map(|(name, value)| (name.clone(), css_text(value)))
        .collect();
    let names: std::collections::BTreeSet<_> = cands
        .iter()
        .filter(|cand| cand.property.starts_with("--") && is_revert_keyword(&cand.value))
        .map(|cand| cand.property.clone())
        .collect();
    for cand in &mut cands {
        if names.contains(&cand.property) && is_revert_keyword(&cand.value) {
            cand.value = css_trim(&cand.value).to_ascii_lowercase();
        }
    }
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    resolve_reverts(&mut cands, &names);
    // Bound the aggregate work even when every layer rolls back.
    for retry in 0..=MAX_ROLLBACKS {
        let own = pick_winners(
            cands
                .iter()
                .filter(|cand| cand.property.starts_with("--"))
                .cloned()
                .collect(),
        );
        let own = own
            .into_iter()
            .map(|(name, value)| (name, css_text(&value)))
            .collect();
        let (property, keyword) =
            match compute_custom_properties_detailed(&inherited, &own, VARIABLE_LIMITS) {
                Ok(CustomComputation::Computed(_)) => return (cands, false),
                Ok(CustomComputation::RequiresCascade { property, keyword })
                    if retry < MAX_ROLLBACKS =>
                {
                    (property, keyword)
                }
                Ok(CustomComputation::RequiresCascade { .. }) | Err(_) => return (cands, true),
            };
        let Some(index) = cands
            .iter()
            .enumerate()
            .filter(|(_, cand)| cand.property == property)
            .max_by_key(|(index, cand)| (cand.key, *index))
            .map(|(index, _)| index)
        else {
            return (cands, true);
        };
        cands[index].value = match keyword {
            RollbackKeyword::Revert => "revert",
            RollbackKeyword::RevertLayer => "revert-layer",
        }
        .to_string();
        resolve_reverts(&mut cands, &[&property]);
    }
    (cands, true)
}

/// Resolve CSS-wide rollback keywords produced by `var()` before choosing winners.
fn resolve_computed_reverts(mut cands: Vec<Cand>, parent: &ComputedStyle) -> Vec<Cand> {
    if cands
        .iter()
        .any(|cand| !cand.property.starts_with("--") && may_reference_vars(&cand.value))
    {
        let variables = quad_variable_context(&cands, parent);
        for cand in &mut cands {
            if cand.property.starts_with("--") || !may_reference_vars(&cand.value) {
                continue;
            }
            let value = substitute_vars(&cand.value, &variables, 0, &[]);
            let keyword = css_trim(&value).to_ascii_lowercase();
            if matches!(keyword.as_str(), "revert" | "revert-layer") {
                cand.value = keyword;
            }
        }
    }
    resolve_all_reverts(&mut cands);
    cands
}

fn pick_winners(mut cands: Vec<Cand>) -> BTreeMap<String, String> {
    resolve_all_reverts(&mut cands);
    let mut best: BTreeMap<String, (Key, String)> = BTreeMap::new();
    for cand in cands {
        match best.entry(cand.property) {
            Entry::Vacant(entry) => {
                entry.insert((cand.key, cand.value));
            }
            Entry::Occupied(mut entry) => {
                if cand.key >= entry.get().0 {
                    entry.insert((cand.key, cand.value));
                }
            }
        }
    }
    best.into_iter().map(|(k, (_, v))| (k, v)).collect()
}

/// The initial font size (px): `medium`, the keyword sizes and the root element's
/// own `rem` resolve against it. `rem` everywhere else resolves against the root
/// element's computed font size ([`crate::style::root_font_px`]).
const ROOT_FONT_PX: f32 = 16.0;

/// Resolve `font-size` to an absolute px value against the parent's (already
/// absolute) font size, then store it back as `"<n>px"`. Font-relative units
/// resolve at the element that *declares* them (§4.2): if we left `em`/`%` as a
/// string, every descendant that inherits it would re-multiply against the
/// parent's px — e.g. `h1{font-size:1.8em}` compounding to 1.8²·16 on its text.
fn resolve_font_size(map: &mut BTreeMap<String, String>, parent: &ComputedStyle) {
    let parent_px = parent
        .get("font-size")
        .and_then(parse_abs_px)
        .unwrap_or(ROOT_FONT_PX);
    let Some(raw) = map.get_mut("font-size") else {
        return;
    };
    let px = font_size_px(raw, parent_px);
    // Reuse the inherited/declaration string's allocation for its computed value.
    raw.clear();
    write!(raw, "{px}px").expect("writing to a String is infallible");
}

/// An element's computed `font-size` in px (the cascade stores it absolute), or the
/// initial 16px when it has none.
pub(crate) fn computed_font_px(style: &ComputedStyle) -> f32 {
    style
        .get("font-size")
        .and_then(parse_abs_px)
        .unwrap_or(ROOT_FONT_PX)
}

/// Parse an already-absolute px string (`"28.8px"` / `"16"`); `None` for anything
/// still carrying a relative unit.
fn parse_abs_px(v: &str) -> Option<f32> {
    let t = v.trim();
    t.strip_suffix("px").unwrap_or(t).trim().parse::<f32>().ok()
}

/// Resolve one `font-size` value to px against `parent_px`: `px`/`pt`/`pc`/`in`/
/// `cm`/`mm` absolute, `em`/`%` parent-relative, `rem` root-relative, and the
/// `larger`/`smaller`/`xx-small…xx-large` keywords (coarse steps).
fn font_size_px(value: &str, parent_px: f32) -> f32 {
    let t = value.trim();
    let kw = match t {
        "larger" => Some(parent_px * 1.2),
        "smaller" => Some(parent_px / 1.2),
        "xx-small" => Some(ROOT_FONT_PX * 0.6),
        "x-small" => Some(ROOT_FONT_PX * 0.75),
        "small" => Some(ROOT_FONT_PX * 0.89),
        "medium" => Some(ROOT_FONT_PX),
        "large" => Some(ROOT_FONT_PX * 1.2),
        "x-large" => Some(ROOT_FONT_PX * 1.5),
        "xx-large" => Some(ROOT_FONT_PX * 2.0),
        _ => None,
    };
    if let Some(px) = kw {
        return px;
    }
    let split = t
        .char_indices()
        .find(|(_, c)| c.is_ascii_alphabetic() || *c == '%')
        .map_or(t.len(), |(i, _)| i);
    let Ok(n) = t[..split].parse::<f32>() else {
        return parent_px;
    };
    match t[split..].trim() {
        "" | "px" => n,
        "pt" => n * 96.0 / 72.0,
        "pc" => n * 16.0,
        "in" => n * 96.0,
        "cm" => n * 96.0 / 2.54,
        "mm" => n * 96.0 / 25.4,
        "em" => n * parent_px,
        "rem" => n * crate::style::root_font_px(),
        "%" => n / 100.0 * parent_px,
        _ => parent_px,
    }
}

fn inherits_custom_value(own: Option<&str>) -> bool {
    own.is_none_or(|value| {
        // Substitution and escaped keywords can still request the parent value.
        if may_reference_vars(value) {
            return true;
        }
        let mut input = cssparser::ParserInput::new(value);
        let mut parser = cssparser::Parser::new(&mut input);
        let Ok(name) = parser.expect_ident_cloned() else {
            return false;
        };
        parser.expect_exhausted().is_ok()
            && (name.eq_ignore_ascii_case("inherit") || name.eq_ignore_ascii_case("unset"))
    })
}

fn inherit(mut own: BTreeMap<String, String>, parent: &ComputedStyle) -> ComputedStyle {
    let parent_vars = parent
        .map
        .iter()
        .filter(|(name, _)| {
            name.starts_with("--") && inherits_custom_value(own.get(*name).map(String::as_str))
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    let own_vars = own
        .iter()
        .filter(|(name, _)| name.starts_with("--"))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    let variables = variable_values(&parent_vars, &own_vars);
    let mut map = BTreeMap::new();
    for prop in INHERITED {
        if let Some(v) = parent.get(prop) {
            inherit_value(&mut map, &mut own, prop, v);
        }
    }
    // Custom properties (`--*`) inherit by default (they're how `var()` cascades).
    for (k, v) in parent.map.iter() {
        if k.starts_with("--") {
            inherit_value(&mut map, &mut own, k, v);
        }
    }
    map.extend(own);
    let declared_dimensions =
        u8::from(map.contains_key("width")) | (u8::from(map.contains_key("height")) << 1);
    resolve_wide_keywords(&mut map);
    resolve_explicit_inherit(&mut map, parent);
    let variable_error = resolve_var_refs(&mut map, &variables) || parent.variable_error;
    resolve_font_size(&mut map, parent);
    let initial_dimensions = declared_dimensions
        & (u8::from(!map.contains_key("width")) | (u8::from(!map.contains_key("height")) << 1));
    ComputedStyle {
        map: Arc::new(map),
        resolved_element: true,
        cascade_provenance: true,
        variable_error,
        initial_dimensions,
        presentation_context: false,
        html_clip_reference: false,
        native_clip_zoom: None,
        native_top_layer_order: None,
        native_top_layer_backdrop: None,
        native_source_order: None,
    }
}

fn inherit_value(
    map: &mut BTreeMap<String, String>,
    own: &mut BTreeMap<String, String>,
    property: &str,
    inherited: &str,
) {
    // Keep inherited-property insertion order, while moving an overriding local
    // value directly into its slot instead of first cloning a discarded parent.
    let (key, value) = own
        .remove_entry(property)
        .unwrap_or_else(|| (property.to_string(), inherited.to_string()));
    map.insert(key, value);
}

/// The initial value of each inherited property (and of `display`, whose absence
/// reads as `block` here), for the `initial` / `unset` keywords (CSS Cascade 4 §7.3).
const INITIAL: &[(&str, &str)] = &[
    ("color", "black"),
    ("font-family", "serif"),
    ("font-size", "medium"),
    ("font-weight", "normal"),
    ("font-style", "normal"),
    ("line-height", "normal"),
    ("text-align", "start"),
    ("text-indent", "0px"),
    ("letter-spacing", "normal"),
    ("word-spacing", "normal"),
    ("white-space", "normal"),
    ("text-transform", "none"),
    ("hyphens", "manual"),
    ("hyphenate-limit-chars", "auto"),
    ("word-break", "normal"),
    ("overflow-wrap", "normal"),
    ("word-wrap", "normal"),
    ("list-style-type", "disc"),
    ("list-style-position", "outside"),
    ("visibility", "visible"),
    ("image-orientation", "from-image"),
    ("caption-side", "top"),
    ("border-spacing", "0px"),
    ("display", "inline"),
    ("flex-direction", "row"),
    ("flex-wrap", "nowrap"),
    ("flex-grow", "0"),
    ("flex-shrink", "1"),
    ("flex-basis", "auto"),
    // Multi-column + fragmentation (CSS Multicol 1, CSS Fragmentation 3; turbo-dom#398).
    ("column-count", "auto"),
    ("column-width", "auto"),
    ("column-gap", "normal"),
    ("row-gap", "normal"),
    ("grid-auto-rows", "auto"),
    ("grid-auto-columns", "auto"),
    ("column-rule-width", "medium"),
    ("column-rule-style", "none"),
    ("column-rule-color", "currentcolor"),
    ("column-span", "none"),
    ("column-fill", "balance"),
    ("break-before", "auto"),
    ("break-after", "auto"),
    ("break-inside", "auto"),
];

/// Resolve the CSS-wide `unset` and `initial` keywords (CSS Cascade 4 §7.3): `unset`
/// is `inherit` on an inherited (or custom) property and `initial` otherwise;
/// `initial` takes the property's initial value, or drops the declaration so the
/// property reads as its default.
fn resolve_wide_keywords(map: &mut BTreeMap<String, String>) {
    let keys: Vec<String> = map
        .iter()
        .filter(|(_, v)| matches!(css_trim(v), "unset" | "initial"))
        .map(|(k, _)| k.clone())
        .collect();
    for k in keys {
        let inherited = k.starts_with("--") || INHERITED.contains(&k.as_str());
        if inherited && css_trim(&map[&k]) == "unset" {
            map.insert(k, "inherit".to_string());
            continue;
        }
        match INITIAL.iter().find(|(p, _)| *p == k) {
            Some((_, v)) => drop(map.insert(k, (*v).to_string())),
            None => drop(map.remove(&k)),
        }
    }
}

/// Resolve the explicit `inherit` keyword: a property declared `inherit` takes the
/// parent's computed value (or drops if the parent has none). Nike's editorial cards
/// set `box-sizing:inherit`, inheriting the global `*{box-sizing:border-box}` —
/// without this their `width:50%` resolved as a content width plus padding, so two
/// cards no longer fit a row and every hero image stacked into a half-width column.
fn resolve_explicit_inherit(map: &mut BTreeMap<String, String>, parent: &ComputedStyle) {
    let keys: Vec<String> = map
        .iter()
        .filter(|(_, v)| css_trim(v) == "inherit")
        .map(|(k, _)| k.clone())
        .collect();
    for k in keys {
        match parent.get(&k) {
            Some(pv) => drop(map.insert(k, pv.to_string())),
            None => drop(map.remove(&k)),
        }
    }
}

/// Substitute every `var(--name, fallback)` in the map's values with the resolved
/// custom-property value (or the fallback). Custom properties are read from the
/// same map (already inherited), so `var()` sees the cascaded value. Runs after
/// inheritance so a child's `var()` picks up an ancestor's custom property.
const VARIABLE_LIMITS: turbo_dom::rtdom::computed_css::ComputationLimits =
    turbo_dom::rtdom::computed_css::ComputationLimits {
        max_nesting: 32,
        max_output_units: 1024 * 1024,
        max_total_units: 4 * 1024 * 1024,
    };

struct VariableValues {
    raw: BTreeMap<String, String>,
    computed: Option<turbo_dom::rtdom::computed_css::CustomProperties>,
    failed: std::cell::Cell<bool>,
}

fn may_reference_vars(value: &str) -> bool {
    value
        .as_bytes()
        .windows(4)
        .any(|part| part.eq_ignore_ascii_case(b"var("))
        || value.contains('\\')
}

fn css_text(value: &str) -> turbo_dom::rtdom::computed_css::CssText {
    turbo_dom::rtdom::computed_css::CssText::from_units(value.encode_utf16().collect())
}

fn variable_values(
    parent: &BTreeMap<String, String>,
    own: &BTreeMap<String, String>,
) -> VariableValues {
    use turbo_dom::rtdom::computed_css::compute_custom_properties;
    let source = |values: &BTreeMap<String, String>| {
        values
            .iter()
            .map(|(name, value)| (name.clone(), css_text(value)))
            .collect()
    };
    let computed = compute_custom_properties(&source(parent), &source(own), VARIABLE_LIMITS).ok();
    let mut raw = parent.clone();
    raw.extend(own.clone());
    let failed = computed.is_none();
    VariableValues {
        raw,
        computed,
        failed: std::cell::Cell::new(failed),
    }
}

fn resolve_var_refs(map: &mut BTreeMap<String, String>, vars: &VariableValues) -> bool {
    if let Some(computed) = &vars.computed {
        map.retain(|name, _| !name.starts_with("--") || computed.get(name).is_some());
        for (name, value) in map.iter_mut() {
            if name.starts_with("--") {
                if let Some(resolved) = computed
                    .get(name)
                    .and_then(|v| String::from_utf16(v.as_units()).ok())
                {
                    *value = resolved;
                }
            } else if may_reference_vars(value) {
                *value = substitute_vars(value, vars, 0, &[]);
            }
        }
    } else {
        for value in map.values_mut() {
            if may_reference_vars(value) {
                *value = substitute_vars(value, vars, 0, &[]);
            }
        }
    }
    vars.failed.get()
}

/// Replace `var(--name[, fallback])` references in `value` using `vars`. Balanced
/// parens (a fallback may itself contain `var()` / functions); a missing or empty
/// custom property falls back. Depth-limited against a cyclic `--a: var(--a)`.
fn substitute_vars(value: &str, vars: &VariableValues, _depth: u8, _chain: &[&str]) -> String {
    if !value.to_ascii_lowercase().contains("var(") && !value.contains('\\') {
        return value.to_owned();
    }
    if let Some(computed) = &vars.computed {
        match turbo_dom::rtdom::computed_css::substitute(
            &css_text(value),
            computed,
            VARIABLE_LIMITS,
        ) {
            Ok(Some(text)) => return String::from_utf16(text.as_units()).unwrap_or_default(),
            Ok(None) => return String::new(),
            Err(_) => vars.failed.set(true),
        }
    }
    String::new()
}

fn quad_variable_context(cands: &[Cand], parent: &ComputedStyle) -> VariableValues {
    let custom: Vec<_> = cands
        .iter()
        .filter(|cand| cand.property.starts_with("--"))
        .map(|cand| Cand {
            key: cand.key,
            flow_origin: cand.flow_origin,
            flow_inline: cand.flow_inline,
            flow_layer: cand.flow_layer,
            layer_aware: cand.layer_aware,
            flow_scope: cand.flow_scope,
            property: cand.property.clone(),
            value: cand.value.clone(),
        })
        .collect();
    let inherited: BTreeMap<_, _> = parent
        .map
        .iter()
        .filter(|(name, _)| name.starts_with("--"))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    let own = pick_winners(custom);
    let mut values = variable_values(&inherited, &own);
    resolve_explicit_inherit(&mut values.raw, parent);
    values
}

fn variable_computation_failed(cands: &[Cand], parent: &ComputedStyle) -> bool {
    if !cands.iter().any(|cand| may_reference_vars(&cand.value)) {
        return parent.variable_error;
    }
    let variables = quad_variable_context(cands, parent);
    let mut total = 0usize;
    for cand in cands {
        if !cand.property.starts_with("--") && (may_reference_vars(&cand.value)) {
            let value = substitute_vars(&cand.value, &variables, 0, &[]);
            total = total.saturating_add(value.encode_utf16().count());
            if total > VARIABLE_LIMITS.max_total_units {
                return true;
            }
        }
        if variables.failed.get() {
            return true;
        }
    }
    parent.variable_error || variables.failed.get()
}

fn expand_quad_candidates(cands: Vec<Cand>, parent: &ComputedStyle) -> Vec<Cand> {
    if !cands.iter().any(|cand| {
        super::quad_shorthand::is_quad(&cand.property)
            || matches!(
                cand.property.as_str(),
                "font"
                    | "list-style"
                    | "border-radius"
                    | "background"
                    | "columns"
                    | "flex"
                    | "flex-flow"
                    | "-webkit-flex-flow"
                    | "gap"
                    | "grid-gap",
            )
    }) {
        return cands;
    }
    let variables = quad_variable_context(&cands, parent);
    let mut expanded = Vec::new();
    for cand in cands {
        expanded.extend(expanded_quad(&cand, &variables).into_iter().flatten());
        if cand.property == "background" {
            expanded.extend(expanded_background(&cand, &variables));
            continue;
        }
        expanded.extend(expanded_font(&cand, &variables));
        if !matches!(
            cand.property.as_str(),
            "gap" | "grid-gap" | "flex" | "flex-flow" | "-webkit-flex-flow"
        ) {
            expanded.push(cand);
        }
    }
    expanded
}

/// The `background` shorthand (miaskiewicz/turbo-dom#256) as the longhands it sets at its
/// own cascade position — omitted ones to `initial` — so it and the longhands cascade by
/// origin, importance, specificity and order like Chrome; the shorthand itself is never
/// stored. `background-position-x` / `-y` are rejoined, per layer, into the
/// `background-position` the painter reads.
fn expanded_background(cand: &Cand, variables: &VariableValues) -> Vec<Cand> {
    let value = substitute_vars(&cand.value, variables, 0, &[]);
    // html2pdf's print colour: a `cmyk(...)` the grammar does not know parses as a
    // stand-in colour and is put back as the `background-color`.
    let print = print_colour(&value);
    let parsed = print.map_or_else(
        || value.clone(),
        |cmyk| value.replacen(cmyk, "transparent", 1),
    );
    let mut longhands = shorthand_longhands(cand, "unset", &parsed);
    if let Some(cmyk) = print {
        for longhand in &mut longhands {
            if longhand.property == "background-color" {
                longhand.value = cmyk.to_string();
            }
        }
    }
    let (Some(x), Some(y)) = (
        take_longhand(&mut longhands, "background-position-x"),
        take_longhand(&mut longhands, "background-position-y"),
    ) else {
        return longhands;
    };
    // A layer whose axes agree on a keyword (`initial`, a CSS-wide keyword, `center`)
    // keeps one value, so a lone `initial` still reads as absent; equal lengths keep
    // both (a lone `0px` would centre the y axis).
    let value = x
        .split(", ")
        .zip(y.split(", "))
        .map(|(x, y)| {
            if x == y && x.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-') {
                x.to_string()
            } else {
                format!("{x} {y}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    longhands.push(Cand {
        key: cand.key,
        flow_origin: cand.flow_origin,
        flow_inline: cand.flow_inline,
        flow_layer: cand.flow_layer,
        layer_aware: cand.layer_aware,
        flow_scope: cand.flow_scope,
        property: "background-position".into(),
        value,
    });
    longhands
}

/// The `cmyk(...)` token of a `background` value, when the entry accepts print colour.
fn print_colour(value: &str) -> Option<&str> {
    crate::layout::value::css_value_tokens(value)
        .into_iter()
        .find(|token| {
            token
                .get(..5)
                .is_some_and(|head| head.eq_ignore_ascii_case("cmyk("))
                && crate::layout::value::parse_color(token).is_some()
        })
}

/// Remove the `name` longhand from `longhands`, returning its value.
fn take_longhand(longhands: &mut Vec<Cand>, name: &str) -> Option<String> {
    let i = longhands.iter().position(|l| l.property == name)?;
    Some(longhands.remove(i).value)
}

/// The `font` (miaskiewicz/turbo-dom#176), `list-style` (#128), `border-radius`
/// (#253), `columns` (#398 PR-C1), `column-rule` (#398 PR-D) and `flex-flow`
/// (#522) shorthands'
/// longhands, parsed by turbo-dom's shorthand grammar, at the shorthand's
/// cascade position. An invalid value (or a system-font keyword, which has no
/// longhand values here) contributes nothing; one whose `var()` fails is
/// invalid at computed-value time and unsets every longhand.
fn expanded_font(cand: &Cand, variables: &VariableValues) -> Vec<Cand> {
    let name = cand.property.as_str();
    if !matches!(
        name,
        "font"
            | "list-style"
            | "border-radius"
            | "columns"
            | "column-rule"
            | "flex"
            | "flex-flow"
            | "-webkit-flex-flow"
            | "gap"
            | "grid-gap"
    ) {
        return Vec::new();
    }
    let wide = if matches!(name, "font" | "list-style") {
        "inherit"
    } else {
        "unset"
    };
    let value = substitute_vars(&cand.value, variables, 0, &[]);
    shorthand_longhands(cand, wide, &value)
}

/// `cand`'s shorthand set to `value` (its `var()`s substituted): the longhands, else —
/// for a failed `var()` — every longhand set to `wide`.
fn shorthand_longhands(cand: &Cand, wide: &str, value: &str) -> Vec<Cand> {
    let name = cand.property.as_str();
    let expand = if matches!(
        name,
        "inset-block"
            | "inset-inline"
            | "gap"
            | "grid-gap"
            | "flex"
            | "flex-flow"
            | "-webkit-flex-flow"
    ) {
        turbo_dom::rtdom::css_shorthand::expand_css
    } else {
        turbo_dom::rtdom::css_shorthand::expand
    };
    expand(name, value)
        .or_else(|| {
            // Invalid at computed-value time: a failed `var()` unsets every longhand
            // (every `font` / `list-style` longhand is inherited, so `unset` is `inherit`;
            // the others, `background` / `border-radius`, reset to `initial`).
            may_reference_vars(&cand.value)
                .then(|| expand(name, wide))
                .flatten()
        })
        .unwrap_or_default()
        .into_iter()
        .filter(|longhand| longhand.pending.is_none())
        .map(|longhand| Cand {
            key: cand.key,
            flow_origin: cand.flow_origin,
            flow_inline: cand.flow_inline,
            flow_layer: cand.flow_layer,
            layer_aware: cand.layer_aware,
            flow_scope: cand.flow_scope,
            property: longhand.name.into(),
            value: longhand.value,
        })
        .collect()
}

fn expanded_quad(cand: &Cand, variables: &VariableValues) -> Option<[Cand; 4]> {
    if !super::quad_shorthand::is_quad(&cand.property) {
        return None;
    }
    let value = substitute_vars(&cand.value, variables, 0, &[]);
    resolved_quad(&cand.property, &cand.value, &value).map(|longhands| {
        longhands.map(|(property, value)| Cand {
            key: cand.key,
            flow_origin: cand.flow_origin,
            flow_inline: cand.flow_inline,
            flow_layer: cand.flow_layer,
            layer_aware: cand.layer_aware,
            flow_scope: cand.flow_scope,
            property: property.into(),
            value: value.into(),
        })
    })
}

fn resolved_quad<'a>(
    property: &str,
    original: &str,
    value: &'a str,
) -> Option<[(&'static str, &'a str); 4]> {
    super::quad_shorthand::expand(property, value).or_else(|| {
        // Invalid-at-computed-value-time variables unset the winning longhands;
        // they do not resurrect earlier declarations.
        may_reference_vars(original)
            .then(|| super::quad_shorthand::expand(property, "unset"))
            .flatten()
    })
}

type CachedStyle = (
    bool,
    u32,
    ComputedStyle,
    Vec<(usize, Specificity)>,
    ComputedStyle,
);

// Scope-local index and exact matched styles. The 32-entry bounds cap memory;
// overflow resolves through the ordinary cascade without changing the result.
#[derive(Default)]
struct StyleCache {
    by_tag: std::collections::HashMap<String, Vec<usize>>,
    matched: Vec<(usize, Specificity)>,
    recent: Vec<CachedStyle>,
}

fn indexed_tag<'a>(tag: Option<&'a str>, cache: &StyleCache) -> Option<&'a str> {
    tag.filter(|tag| tag.is_ascii() && (cache.by_tag.len() < 32 || cache.by_tag.contains_key(*tag)))
}

fn match_indexed_rules(
    nav: &Navigator,
    h: Handle,
    cascade: &Cascade,
    tag: &str,
    study: &mut StyleCache,
) {
    use turbo_dom::rtdom::query::SubjectSeed;
    if !study.by_tag.contains_key(tag) {
        let ids = cascade
            .rules
            .iter()
            .enumerate()
            .filter_map(|(i, lr)| {
                lr.rule
                    .selectors
                    .selectors()
                    .iter()
                    .any(|s| match s.subject_seed() {
                        Some(SubjectSeed::Type(name)) => name.eq_ignore_ascii_case(tag),
                        _ => true,
                    })
                    .then_some(i)
            })
            .collect();
        study.by_tag.insert(tag.to_owned(), ids);
    }
    study.matched.clear();
    for &id in &study.by_tag[tag] {
        let lr = &cascade.rules[id];
        if let Some(spec) = lr.rule.selectors.best_match(nav, h) {
            study.matched.push((id, spec));
        }
    }
}

fn cached_style(
    study: &StyleCache,
    parent: &ComputedStyle,
    paragraph: bool,
    root: u32,
    eligible: bool,
) -> Option<ComputedStyle> {
    if eligible {
        for (is_p, fs, origin, matched, prior) in &study.recent {
            if *is_p == paragraph && *fs == root && *matched == study.matched && *origin == *parent
            {
                return Some(prior.clone());
            }
        }
    }
    None
}

fn remember_style(
    study: &mut StyleCache,
    parent: &ComputedStyle,
    result: &ComputedStyle,
    paragraph: bool,
    root: u32,
    eligible: bool,
) {
    if eligible && study.recent.len() < 32 {
        study.recent.push((
            paragraph,
            root,
            parent.clone(),
            study.matched.clone(),
            result.clone(),
        ));
    }
}

fn resolve_style(
    nav: &Navigator,
    h: Handle,
    parent: &ComputedStyle,
    cascade: &Cascade,
    study: &mut StyleCache,
) -> ComputedStyle {
    let element = nav.subject(h);
    let mut cands = Vec::new();
    collect_presentational(element, &mut cands);
    collect_cellpadding(element, nav, h, &mut cands);
    let Some(tag) = indexed_tag(element.tag, study) else {
        collect_rules(cascade, nav, h, &mut cands);
        collect_tokens(element, cascade, &mut cands);
        collect_inline(element, &mut cands);
        return finish_style(element, cands, parent);
    };
    match_indexed_rules(nav, h, cascade, tag, study);
    let eligible = cands.is_empty()
        && element.attrs.get("t:style").is_none()
        && element.attrs.get("style").is_none();
    let paragraph = tag == "p";
    let root = crate::style::root_font_px().to_bits();
    if let Some(prior) = cached_style(study, parent, paragraph, root, eligible) {
        return prior;
    }
    for &(id, spec) in &study.matched {
        let lr = &cascade.rules[id];
        push_layered_decls(
            &lr.rule.declarations,
            lr.level,
            spec,
            lr.order,
            lr.rule.selectors.layer_position,
            true,
            &mut cands,
        );
    }
    collect_tokens(element, cascade, &mut cands);
    collect_inline(element, &mut cands);
    let result = finish_style(element, cands, parent);
    remember_style(study, parent, &result, paragraph, root, eligible);
    result
}

fn finish_style(element: Subject, cands: Vec<Cand>, parent: &ComputedStyle) -> ComputedStyle {
    let inset_variable = has_inset_variable(&cands, parent);
    let flex_variable = has_column_flex_variable(&cands, parent);
    let will_change_uncertain = has_uncertain_will_change_owner(&cands, parent);
    let grid_uncertain = has_uncertain_grid_owner(&cands, parent);
    let flex_gap_uncertain = has_uncertain_flex_gap(&cands, parent);
    let individual_variable = has_individual_transform_variable(&cands, parent);
    let author_border = cands.iter().any(|cand| {
        ![u16::from(UA_LEVEL), u16::from(u8::MAX)].contains(&cand.key.1)
            && is_border_property(&cand.property)
    });
    let (cands, rollback_error) = resolve_custom_reverts(cands, parent);
    let variable_error = rollback_error || variable_computation_failed(&cands, parent);
    let cands = resolve_computed_reverts(
        expand_logical_candidates(expand_quad_candidates(cands, parent), parent),
        parent,
    );
    let mut style = if element.tag == Some("p") {
        resolve_paragraph_style(cands, parent)
    } else {
        inherit(pick_winners(cands), parent)
    };
    style.variable_error |= variable_error;
    let style = mark_uncertain_will_change_owner(style, will_change_uncertain);
    let style = mark_uncertain_grid_owner(style, grid_uncertain);
    let style = mark_uncertain_flex_gap(style, flex_gap_uncertain);
    let style = mark_individual_transform_variable(style, individual_variable);
    mark_column_flex_variable(
        mark_inset_variable(
            mark_author_border(sync_logical_box_values(style), author_border),
            inset_variable,
        ),
        flex_variable,
    )
}

fn has_individual_transform_variable(cands: &[Cand], parent: &ComputedStyle) -> bool {
    parent
        .get("-internal-individual-transform-variable")
        .is_some()
        || cands.iter().any(|cand| {
            matches!(cand.property.as_str(), "translate" | "rotate" | "scale")
                && may_reference_vars(&cand.value)
        })
}

fn mark_individual_transform_variable(mut style: ComputedStyle, present: bool) -> ComputedStyle {
    if present {
        style.set("-internal-individual-transform-variable", "1".to_string());
    }
    style
}

fn has_uncertain_flex_gap(cands: &[Cand], parent: &ComputedStyle) -> bool {
    (parent.get("-internal-flex-gap-uncertain").is_some()
        && cands.iter().any(|cand| {
            matches!(
                cand.property.as_str(),
                "column-gap" | "row-gap" | "gap" | "grid-gap"
            ) && css_trim(&cand.value).eq_ignore_ascii_case("inherit")
        }))
        || cands.iter().any(|cand| {
            (matches!(cand.property.as_str(), "gap" | "grid-gap")
                && (may_reference_vars(&cand.value)
                    || turbo_dom::rtdom::css_shorthand::expand_css("gap", &cand.value).is_none()))
                || (matches!(cand.property.as_str(), "column-gap" | "row-gap")
                    && (may_reference_vars(&cand.value)
                        || cand.value.chars().any(|c| {
                            c.is_whitespace() && !matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c')
                        })))
        })
}

fn mark_uncertain_flex_gap(mut style: ComputedStyle, present: bool) -> ComputedStyle {
    if present {
        style.set("-internal-flex-gap-uncertain", "1".to_string());
    }
    style
}

fn grid_owner_family(name: &str) -> bool {
    name.starts_with("grid-")
        || name.starts_with("margin")
        || name.starts_with("padding")
        || name.starts_with("border")
}

#[derive(Clone, Copy)]
struct GridOwnerConditions {
    shorthand: bool,
    relevant: bool,
    frame: bool,
    bad_space: bool,
}

fn grid_owner_uncertain(cand: &Cand, conditions: GridOwnerConditions) -> bool {
    let GridOwnerConditions {
        shorthand,
        relevant,
        frame,
        bad_space,
    } = conditions;
    shorthand
        || (frame && bad_space)
        || cand.property == "inset"
        || cand.property.starts_with("inset-")
        || (relevant && may_reference_vars(&cand.value))
}

fn has_uncertain_grid_owner(cands: &[Cand], parent: &ComputedStyle) -> bool {
    parent.get("-internal-grid-owner-uncertain").is_some()
        || cands.iter().any(|cand| {
            let name = cand.property.as_str();
            let shorthand = matches!(
                name,
                "grid"
                    | "grid-template"
                    | "grid-area"
                    | "grid-column"
                    | "grid-row"
                    | "place-items"
                    | "place-content"
                    | "place-self"
            );
            let relevant = shorthand
                || grid_owner_family(name)
                || matches!(
                    name,
                    "display"
                        | "width"
                        | "height"
                        | "min-width"
                        | "max-width"
                        | "min-height"
                        | "max-height"
                        | "inline-size"
                        | "block-size"
                        | "position"
                        | "float"
                        | "overflow"
                        | "transform"
                        | "gap"
                        | "row-gap"
                        | "column-gap"
                        | "align-items"
                        | "justify-items"
                        | "align-self"
                        | "justify-self"
                        | "writing-mode"
                        | "direction"
                        | "zoom"
                );
            let frame = name.starts_with("margin")
                || name.starts_with("padding")
                || name.starts_with("border");
            let non_css_whitespace = cand
                .value
                .chars()
                .any(|c| c.is_whitespace() && !matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c'));
            grid_owner_uncertain(
                cand,
                GridOwnerConditions {
                    shorthand,
                    relevant,
                    frame,
                    bad_space: non_css_whitespace,
                },
            )
        })
}

fn mark_uncertain_grid_owner(mut style: ComputedStyle, present: bool) -> ComputedStyle {
    if present {
        style.set("-internal-grid-owner-uncertain", "1".to_string());
    }
    style
}

fn has_uncertain_will_change_owner(cands: &[Cand], parent: &ComputedStyle) -> bool {
    parent
        .get("-internal-will-change-owner-uncertain")
        .is_some()
        || (parent.resolved_element
            && (!parent.cascade_provenance || parent.get("display").is_none()))
        || parent.get("display").is_some_and(|v| {
            v.chars()
                .any(|c| c.is_whitespace() && !matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c'))
                || [
                    "contents",
                    "inline",
                    "inline-block",
                    "inline-flex",
                    "inline-grid",
                ]
                .iter()
                .any(|name| css_trim(v).eq_ignore_ascii_case(name))
        })
        || cands.iter().any(|cand| {
            (matches!(
                cand.property.as_str(),
                "will-change"
                    | "position"
                    | "float"
                    | "display"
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
                    | "transform"
                    | "overflow"
                    | "overflow-x"
                    | "overflow-y"
                    | "clip"
                    | "clip-path"
                    | "box-sizing"
                    | "aspect-ratio"
                    | "contain"
                    | "content-visibility"
                    | "writing-mode"
                    | "direction"
                    | "zoom"
                    | "transform-style"
                    | "translate"
                    | "rotate"
                    | "scale"
            ) || cand.property.starts_with("margin")
                || cand.property.starts_with("padding")
                || cand.property.starts_with("border"))
                && may_reference_vars(&cand.value)
        })
}

fn mark_uncertain_will_change_owner(mut style: ComputedStyle, present: bool) -> ComputedStyle {
    if present {
        style.set("-internal-will-change-owner-uncertain", "1".to_string());
    }
    style
}

fn has_column_flex_variable(cands: &[Cand], parent: &ComputedStyle) -> bool {
    parent.get("-internal-column-flex-variable").is_some()
        || cands.iter().any(|cand| {
            matches!(
                cand.property.as_str(),
                "flex"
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
                    | "flex-direction"
                    | "flex-wrap"
                    | "flex-flow"
                    | "-webkit-flex-flow"
                    | "justify-content"
                    | "align-items"
                    | "position"
                    | "overflow"
                    | "overflow-x"
                    | "overflow-y"
                    | "transform"
                    | "align-self"
            ) && (may_reference_vars(&cand.value)
                || (matches!(
                    cand.property.as_str(),
                    "flex" | "flex-flow" | "-webkit-flex-flow"
                ) && turbo_dom::rtdom::css_shorthand::expand_css(&cand.property, &cand.value)
                    .is_none()))
        })
}

fn mark_column_flex_variable(mut style: ComputedStyle, present: bool) -> ComputedStyle {
    if present {
        style.set("-internal-column-flex-variable", "1".to_string());
    }
    style
}

fn has_inset_variable(cands: &[Cand], parent: &ComputedStyle) -> bool {
    parent.get("-internal-relative-inset-variable").is_some()
        || cands.iter().any(|cand| {
            (matches!(
                cand.property.as_str(),
                "left" | "right" | "top" | "bottom" | "inset"
            ) || cand.property.starts_with("inset-"))
                && may_reference_vars(&cand.value)
        })
}

fn mark_inset_variable(mut style: ComputedStyle, present: bool) -> ComputedStyle {
    if present {
        style.set("-internal-relative-inset-variable", "1".to_string());
    }
    style
}

/// The internal property the cascade sets on an element with an author (non-UA) border
/// declaration — a `border*` shorthand or longhand, radii included: like Chrome 156, it
/// turns a form control's native appearance off (`layout::form_paint`;
/// miaskiewicz/turbo-dom#283), whatever value it sets.
pub(crate) const AUTHOR_BORDER: &str = "-internal-author-border";

/// Whether `property` is a border declaration for [`AUTHOR_BORDER`] (not the table
/// `border-collapse` / `border-spacing`).
fn is_border_property(property: &str) -> bool {
    property.starts_with("border") && !matches!(property, "border-collapse" | "border-spacing")
}

/// `style` with [`AUTHOR_BORDER`] set when `author_border`.
fn mark_author_border(mut style: ComputedStyle, author_border: bool) -> ComputedStyle {
    if author_border {
        style.set(AUTHOR_BORDER, "1".to_string());
    }
    style
}

#[path = "matched.rs"]
mod matched;

#[path = "tree_view.rs"]
mod tree_view;
pub use matched::{
    cascade_matched_tokens, ordered_matched_declarations, presentational_declarations,
    resolve_layered_matched_style, resolve_matched_style, CascadeOrigin, LayeredMatchedDeclaration,
    MatchedDeclaration,
};
pub(crate) use matched::{
    presentational_declarations_of, resolve_layered_paragraph_style,
    resolve_matched_paragraph_style,
};
pub use tree_view::{
    style_input, Navigator, Roots, SiblingPosition, StyleInput, StyleOptions, TreeView,
};

#[cfg(test)]
mod dimension_hint_tests {
    use super::{pick_winners, push_owned_decls, resolve_all_reverts, Declaration, UA_LEVEL};
    #[test]
    fn owned_hints_keep_source_order_below_author_declarations() {
        let mut candidates = Vec::new();
        push_owned_decls(
            super::parse_declarations("width:10px;width:20px"),
            1,
            &mut candidates,
        );
        assert_eq!(candidates.len(), 2);
        assert_eq!(candidates[0].key.2, (0, 0));
        assert_eq!(candidates[0].key.4, 0);
        assert_eq!(candidates[1].key.5, 1);
        assert!(candidates
            .iter()
            .all(|cand| !cand.layer_aware && cand.flow_scope == 0));
        assert_eq!(
            pick_winners(candidates.clone())
                .get("width")
                .map(String::as_str),
            Some("20px")
        );
        push_owned_decls(super::parse_declarations("width:30px"), 2, &mut candidates);
        assert_eq!(
            pick_winners(candidates).get("width").map(String::as_str),
            Some("30px")
        );
    }

    #[test]
    fn general_revert_keywords_trim_css_space_and_ignore_ascii_case() {
        for keyword in ["\tReVeRt\n", "\x0cReVeRt-LaYeR "] {
            let mut candidates = Vec::new();
            push_owned_decls(
                super::parse_declarations("width:11px"),
                UA_LEVEL,
                &mut candidates,
            );
            push_owned_decls(
                [Declaration {
                    property: "width".into(),
                    value: keyword.into(),
                    important: false,
                }],
                2,
                &mut candidates,
            );
            resolve_all_reverts(&mut candidates);
            assert_eq!(
                pick_winners(candidates).get("width").map(String::as_str),
                Some("11px")
            );
        }
    }

    #[test]
    fn presentational_dimensions_ignore_invalid_values_and_preserve_zero_and_percentages() {
        for value in ["-1", "-0.5%", "NaN", "inf", "Infinity%", "*", "2px"] {
            assert_eq!(super::attr_length(value), None, "{value}");
        }
        for (value, expected) in [
            ("0", "0px"),
            (" 12.5 ", "12.5px"),
            ("0%", "0%"),
            ("50%", "50%"),
        ] {
            assert_eq!(
                super::attr_length(value).as_deref(),
                Some(expected),
                "{value}"
            );
        }
    }
}

#[cfg(test)]
mod iteration_tests {
    use super::ComputedStyle;

    #[test]
    fn iteration_yields_every_pair_in_name_order_and_round_trips() {
        let style = ComputedStyle::from_pairs([("width", "10px"), ("--x", "1"), ("color", "red")]);
        let pairs: Vec<_> = style.iter().collect();
        assert_eq!(pairs, [("--x", "1"), ("color", "red"), ("width", "10px")]);
        assert_eq!(ComputedStyle::from_pairs(style.iter()), style);
        assert_eq!(ComputedStyle::default().iter().count(), 0);
    }
}

#[cfg(test)]
mod order_tests {
    use super::{pick_winners, push_decls, Cand, Declaration, UA_LEVEL};

    fn decl(property: &str, value: &str, important: bool) -> Declaration {
        Declaration {
            property: property.to_string(),
            value: value.to_string(),
            important,
        }
    }

    /// One declaration group: its declarations, level, specificity and source order.
    type Group<'d> = (&'d [Declaration], u8, (u32, u32, u32), usize);

    fn winner(groups: &[Group]) -> String {
        let mut cands: Vec<Cand> = Vec::new();
        for &(decls, level, spec, order) in groups {
            push_decls(decls, level, spec, order, &mut cands);
        }
        pick_winners(cands)["color"].clone()
    }

    /// miaskiewicz/turbo-dom#21: the rule's source order decides between equal
    /// specificities, never a declaration's index inside its rule.
    #[test]
    fn a_later_rule_beats_a_longer_earlier_rule_of_equal_specificity() {
        let early = [
            decl("margin-top", "1px", false),
            decl("margin-bottom", "1px", false),
            decl("color", "red", false),
        ];
        let late = [decl("color", "green", false)];
        assert_eq!(
            winner(&[(&early, 1, (0, 0, 1), 7), (&late, 1, (0, 0, 1), 8)]),
            "green"
        );
        // within one rule the last declaration wins
        let twice = [decl("color", "red", false), decl("color", "blue", false)];
        assert_eq!(winner(&[(&twice, 1, (0, 0, 1), 0)]), "blue");
        // specificity still beats order, importance beats specificity
        assert_eq!(
            winner(&[(&early, 1, (0, 1, 0), 1), (&late, 1, (0, 0, 1), 2)]),
            "red"
        );
        let important = [decl("color", "orange", true)];
        assert_eq!(
            winner(&[(&important, 1, (0, 0, 0), 0), (&late, 4, (1, 0, 0), 9)]),
            "orange"
        );
    }

    /// CSS Cascade 4: `!important` user-agent declarations beat `!important` author ones
    /// (normal ones still lose to every author level).
    #[test]
    fn important_user_agent_declarations_beat_important_author_ones() {
        let ua = [decl("color", "ua", true)];
        let author = [decl("color", "author", true)];
        let inline = [decl("color", "inline", true)];
        assert_eq!(
            winner(&[
                (&ua, UA_LEVEL, (0, 0, 1), 0),
                (&author, 1, (1, 0, 0), 5),
                (&inline, 4, (0, 0, 0), 0)
            ]),
            "ua"
        );
        let ua = [decl("color", "ua", false)];
        let author = [decl("color", "author", false)];
        assert_eq!(
            winner(&[(&ua, UA_LEVEL, (1, 0, 0), 0), (&author, 1, (0, 0, 0), 5)]),
            "author"
        );
    }
}

#[cfg(test)]
mod background_shorthand_tests {
    use crate::test_support::cascaded;

    /// A layer whose two position axes are the same length keeps both (`0 0` is the top
    /// left corner; a lone `0px` would centre the y axis).
    #[test]
    fn equal_position_lengths_keep_both_axes() {
        let style = cascaded("background: red 0 0/2px 2px");
        assert_eq!(style.get("background-position"), Some("0px 0px"));
        let style = cascaded("background: url(a.png) 5% 5%, url(b.png) center");
        assert_eq!(style.get("background-position"), Some("5% 5%, center"));
    }

    /// miaskiewicz/turbo-dom#256: the shorthand sets every longhand (omitted ones to
    /// their initial value, which reads as absent) and is not stored itself.
    #[test]
    fn the_shorthand_sets_its_longhands_and_is_not_stored() {
        let style = cascaded(
            "background-size: 1px 2px; background-clip: content-box; \
             background: url(a.png) right 10px bottom 4px / 3px red",
        );
        assert_eq!(style.get("background"), None);
        assert_eq!(style.get("background-image"), Some("url(\"a.png\")"));
        assert_eq!(
            style.get("background-position"),
            Some("right 10px bottom 4px")
        );
        assert_eq!(style.get("background-size"), Some("3px auto"));
        assert_eq!(style.get("background-clip"), None);
        assert_eq!(style.get("background-position-x"), None);
        assert!(style.get("background-color").is_some());
    }

    #[test]
    fn layered_positions_rejoin_per_layer() {
        let style = cascaded("background: url(a.png) 1px 2px, url(b.png) center");
        assert_eq!(style.get("background-position"), Some("1px 2px, center"));
        let style = cascaded("background: url(a.png), url(b.png)");
        assert_eq!(style.get("background-position"), Some("initial, initial"));
    }

    #[test]
    fn an_invalid_shorthand_is_dropped_and_a_failed_var_unsets() {
        let style = cascaded("background-color: red; background: red bogus");
        assert_eq!(style.get("background-color"), Some("red"));
        let style = cascaded("background-color: red; background: var(--missing)");
        assert_eq!(style.get("background-color"), None);
        let style = cascaded("--c: #00ff00; background: var(--c)");
        assert_eq!(style.get("background-color"), Some("rgb(0, 255, 0)"));
    }

    /// html2pdf's print colour: a `cmyk(...)` background colour survives the expansion
    /// when the entry accepts it, and invalidates the shorthand otherwise.
    #[test]
    fn a_print_colour_is_the_background_color_only_when_accepted() {
        let css = "background-color: red; background: url(a.png) cmyk(1, 0, 1, 0)";
        assert_eq!(cascaded(css).get("background-color"), Some("red"));
        let _scope = crate::layout::value::cmyk_scope(true);
        let style = cascaded(css);
        assert_eq!(style.get("background-color"), Some("cmyk(1, 0, 1, 0)"));
        assert_eq!(style.get("background-image"), Some("url(\"a.png\")"));
        let style = cascaded("background: cmyk(bogus)");
        assert_eq!(style.get("background-color"), None);
    }
}

#[cfg(test)]
#[path = "computed_style_cow_tests.rs"]
mod computed_style_cow_tests;

#[cfg(test)]
mod remaining_coverage_tests {
    use super::{
        inherited_logical_value, logical_box_property, resolve_matched_style, CascadeOrigin,
        ComputedStyle, MatchedDeclaration, NativeTopLayerBackdrop,
    };
    use crate::style::parse_declarations;

    fn matched(css: &str, origin: CascadeOrigin, offset: usize) -> Vec<MatchedDeclaration> {
        parse_declarations(css)
            .into_iter()
            .enumerate()
            .map(|(index, declaration)| MatchedDeclaration {
                declaration,
                origin,
                scope_depth: 0,
                inline: false,
                specificity: (0, 0, 1),
                order: offset + index,
            })
            .collect()
    }

    #[test]
    fn clearing_top_layer_order_also_revokes_backdrop_and_internal_marker() {
        let mut style = ComputedStyle::default()
            .with_native_top_layer_backdrop(3, NativeTopLayerBackdrop::ModalDialog);
        assert_eq!(style.native_top_layer_order(), Some(3));
        assert_eq!(
            style.native_top_layer_backdrop(),
            Some(NativeTopLayerBackdrop::ModalDialog)
        );
        assert_eq!(style.get("-internal-top-layer"), Some("native"));
        style.clear_native_top_layer_order();
        assert_eq!(style.native_top_layer_order(), None);
        assert_eq!(style.native_top_layer_backdrop(), None);
        assert_eq!(style.get("-internal-top-layer"), None);
        style.clear_native_top_layer_order();
        assert_eq!(style.native_top_layer_order(), None);
    }

    #[test]
    fn logical_inheritance_keeps_percent_calc_and_initial_semantics() {
        let parent = ComputedStyle::from_pairs([("height", "calc(10% + 2px)"), ("width", "30%")]);
        assert_eq!(
            inherited_logical_value(&parent, "height", "inline-size"),
            "calc(10% + 2px)"
        );
        assert_eq!(
            inherited_logical_value(&parent, "width", "block-size"),
            "30%"
        );
        let empty = ComputedStyle::default();
        assert_eq!(
            inherited_logical_value(&empty, "max-width", "max-inline-size"),
            "none"
        );
        assert_eq!(
            inherited_logical_value(&empty, "width", "inline-size"),
            "auto"
        );
    }

    #[test]
    fn sideways_lr_insets_follow_the_opposite_inline_axis() {
        for (direction, start, end) in [("ltr", "bottom", "top"), ("rtl", "top", "bottom")] {
            let style = ComputedStyle::from_pairs([
                ("writing-mode", "sideways-lr"),
                ("direction", direction),
            ]);
            assert_eq!(
                logical_box_property("inset-inline-start", &style),
                Some(start)
            );
            assert_eq!(logical_box_property("inset-inline-end", &style), Some(end));
            assert_eq!(
                logical_box_property("inset-block-start", &style),
                Some("left")
            );
        }
    }

    #[test]
    fn custom_revert_fallback_rolls_author_origin_back_to_user_agent() {
        for value in ["var(--missing,revert)", "ReVeRt", "blue"] {
            let mut declarations = matched("--tone:red", CascadeOrigin::UserAgent, 0);
            declarations.extend(matched(
                &format!("--tone:{value};color:var(--tone)"),
                CascadeOrigin::Author,
                10,
            ));
            let style = resolve_matched_style(&ComputedStyle::default(), &declarations);
            assert!(!style.has_variable_error());
            assert_eq!(
                style.get("color"),
                Some(if value == "blue" { "blue" } else { "red" })
            );
        }
    }

    #[test]
    fn variable_output_budget_marks_only_oversized_substitution_as_failed() {
        for (repetitions, failed) in [(127, false), (129, true)] {
            let css = format!(
                "--chunk:'{}';content:{}",
                "a".repeat(8190),
                "var(--chunk) ".repeat(repetitions)
            );
            let declarations = matched(&css, CascadeOrigin::Author, 0);
            let style = resolve_matched_style(&ComputedStyle::default(), &declarations);
            assert_eq!(style.has_variable_error(), failed, "{repetitions}");
            if !failed {
                assert!(style
                    .get("content")
                    .is_some_and(|value| value.len() > 1_000_000));
            }
        }
    }

    #[test]
    fn aggregate_variable_work_is_bounded_even_when_each_declaration_fits() {
        for (declarations, failed) in [(512, false), (513, true)] {
            let css = format!(
                "--chunk:'{}';{}",
                "a".repeat(8190),
                "content:var(--chunk);".repeat(declarations)
            );
            let declarations = matched(&css, CascadeOrigin::Author, 0);
            let style = resolve_matched_style(&ComputedStyle::default(), &declarations);
            assert_eq!(style.has_variable_error(), failed);
        }
    }
}

#[cfg(test)]
mod final_custom_revert_tests {
    use super::{resolve_matched_style, CascadeOrigin, ComputedStyle, MatchedDeclaration};
    use crate::style::parse_declarations;

    #[test]
    fn mixed_case_custom_revert_survives_another_variable_declaration() {
        let declarations: Vec<_> = [
            (CascadeOrigin::UserAgent, "--tone:red"),
            (CascadeOrigin::Author, "--tone:ReVeRt;--probe:var(--missing,green);color:var(--tone);background-color:var(--probe)"),
        ]
        .into_iter()
        .flat_map(|(origin, css)| parse_declarations(css).into_iter().map(move |declaration| (origin, declaration)))
        .enumerate()
        .map(|(order, (origin, declaration))| MatchedDeclaration {
            declaration, origin, scope_depth: 0, inline: false, specificity: (0, 0, 1), order,
        })
        .collect();
        let style = resolve_matched_style(&ComputedStyle::default(), &declarations);
        assert!(!style.has_variable_error());
        assert_eq!(style.get("color"), Some("red"));
        assert_eq!(style.get("background-color"), Some("green"));
    }
}

#[cfg(test)]
#[path = "cascade_perf_tests.rs"]
mod cascade_perf_tests;
