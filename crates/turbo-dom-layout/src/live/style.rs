//! The style pass: resolve every kept composed source from its pre-matched
//! declarations, presentational hints and inline style, parents before children.
use std::collections::{HashMap, HashSet};

use turbo_dom::rtdom::tree::NodeType;
use turbo_dom::Handle;

use super::capture::MATHML;
use super::{
    source_id, LiveCapture, LiveError, LiveStyle, MatchedTarget, OriginRules, PreMatched,
    MAX_DECLARATIONS,
};
use crate::layout_snapshot::SourceId;
use crate::style::{
    ensure_default_display, presentational_declarations_of, resolve_layered_matched_style,
    resolve_layered_paragraph_style, resolve_matched_paragraph_style, resolve_matched_style,
    CascadeOrigin, ComputedStyle, LayeredMatchedDeclaration, MatchedDeclaration,
};
use crate::tag::{Attr, Tag};
use crate::{StyledElement, StyledNode, StyledText};

type Matched = HashMap<SourceId, Vec<(MatchedDeclaration, Option<usize>)>>;

pub(super) fn style(
    style: &LiveStyle,
    capture: &LiveCapture,
) -> Result<Vec<StyledNode>, LiveError> {
    style_with_layers(style, capture, None)
}

pub(super) fn style_with_layers(
    style: &LiveStyle,
    capture: &LiveCapture,
    layers: Option<&[Vec<Option<usize>>]>,
) -> Result<Vec<StyledNode>, LiveError> {
    let matched = matched(style.origins, layers)?;
    let math_roots: HashSet<SourceId> = capture.math_roots.iter().copied().collect();
    let styler = Styler {
        style,
        capture,
        matched: &matched,
        layered: layers.is_some(),
        math_roots: &math_roots,
    };
    styler.children(style.tree.tree.root(), &ComputedStyle::default())
}

/// Every pre-matched declaration by target, in origin then rule order.
fn matched(
    origins: &[OriginRules],
    layers: Option<&[Vec<Option<usize>>]>,
) -> Result<Matched, LiveError> {
    if let Some(layers) = layers {
        if layers.len() != origins.len()
            || layers.iter().zip(origins).any(|(ranks, origin)| {
                ranks.len() != origin.rules.len()
                    || ranks.iter().flatten().any(|&rank| rank == usize::MAX)
            })
        {
            return Err(LiveError::Embedder(
                "native layer metadata is invalid".into(),
            ));
        }
    }
    let mut matched = Matched::new();
    let mut left = MAX_DECLARATIONS;
    for (origin_index, origin) in origins.iter().enumerate() {
        for (order, rule) in origin.rules.iter().enumerate() {
            let rule = rule.ok_or(LiveError::MissingScope)?;
            let layer = layers
                .and_then(|ranks| ranks[origin_index][order])
                .map(|rank| rank + 1);
            push_targets(&mut matched, &mut left, (origin.origin, order), rule, layer)?;
        }
    }
    Ok(matched)
}

fn push_targets(
    matched: &mut Matched,
    left: &mut usize,
    rank: (CascadeOrigin, usize),
    rule: &PreMatched,
    layer: Option<usize>,
) -> Result<(), LiveError> {
    for target in &rule.targets {
        let entry = matched.entry(target.source).or_default();
        push_rule(entry, left, rank, rule, target, layer)?;
    }
    Ok(())
}

/// One rule's declarations for one target, charged against the budget.
fn push_rule(
    entry: &mut Vec<(MatchedDeclaration, Option<usize>)>,
    left: &mut usize,
    (origin, order): (CascadeOrigin, usize),
    rule: &PreMatched,
    target: &MatchedTarget,
    layer: Option<usize>,
) -> Result<(), LiveError> {
    for declaration in &rule.declarations {
        *left = left.checked_sub(1).ok_or(LiveError::DeclarationBudget)?;
        entry.push((
            MatchedDeclaration {
                declaration: declaration.clone(),
                origin,
                scope_depth: rule.depth,
                inline: false,
                specificity: target.specificity,
                order,
            },
            layer,
        ));
    }
    Ok(())
}

struct Styler<'s, 'a> {
    style: &'s LiveStyle<'a>,
    capture: &'s LiveCapture,
    matched: &'s Matched,
    layered: bool,
    /// The composed `MathML` roots captured for this document; see [`LiveCapture::math_roots`].
    math_roots: &'s HashSet<SourceId>,
}

impl Styler<'_, '_> {
    fn children(
        &self,
        parent: Handle,
        style: &ComputedStyle,
    ) -> Result<Vec<StyledNode>, LiveError> {
        let tree = self.style.tree.tree;
        let children = (self.style.tree.children)(parent);
        let mut out = Vec::with_capacity(children.len());
        for &child in children {
            match tree.node_type(child) {
                NodeType::Element => out.push(StyledNode::Element(self.element(child, style)?)),
                NodeType::Text => out.push(StyledNode::Text(self.text(child))),
                _ => {}
            }
        }
        Ok(out)
    }

    fn text(&self, node: Handle) -> StyledText {
        let units = self.capture.original_text.get(&self.id(node));
        StyledText {
            text: units.map_or_else(String::new, |units| String::from_utf16_lossy(units)),
            source: Some(node),
        }
    }

    fn id(&self, node: Handle) -> SourceId {
        source_id(self.style.tree.document, node)
    }

    /// Build the ordered declaration list: presentational attrs, quirks /
    /// `MathML` stamps, pre-matched author rules, and finally the parsed inline
    /// `style` attribute.
    fn collect_declarations(
        &self,
        node: Handle,
        local: &str,
        depth: u32,
        inline: Option<&str>,
    ) -> Result<(Vec<crate::style::MatchedDeclaration>, usize), LiveError> {
        let tree = self.style.tree.tree;
        let mut declarations: Vec<_> = presentational_declarations_of(tree, node, local)
            .into_iter()
            .map(|declaration| author(declaration, depth, false, 0))
            .collect();
        // Embedders need not supply HTML's attribute-dependent UA rules. Keep this
        // at the UA origin so an author display override still reveals the element.
        if has_hidden_presentation(tree, node, local) {
            declarations.push(crate::style::hidden_declaration());
        }
        // Chrome's quirks.css (miaskiewicz/turbo-dom#282): a BackCompat document's forms
        // take `margin-block-end: 1em` at the UA level, beneath every embedder rule.
        if self.capture.quirks && local == "form" {
            declarations.extend(crate::style::quirks_form_declarations());
        }
        // Placeholder `MathML` metrics (miaskiewicz/turbo-dom#376): the composed MathML
        // root is an inline-block of 0×0 (matches Chrome 156's empty `<math>` placeholder
        // box); its descendants take `display: none`, so no `MathML` content renders until
        // the native `MathML` layout is implemented.
        if tree.namespace_uri(node) == Some(MATHML) {
            if self.math_roots.contains(&self.id(node)) {
                declarations.extend(crate::style::mathml_root_declarations());
            } else {
                declarations.extend(crate::style::mathml_descendant_declarations());
            }
        }
        let matched_offset = declarations.len();
        declarations.extend(
            self.matched
                .get(&self.id(node))
                .into_iter()
                .flatten()
                .cloned()
                .map(|(mut matched, _)| {
                    matched.order += 1;
                    matched
                }),
        );
        if let Some(inline) = inline {
            let parsed = (self.style.inline_declarations)(inline).map_err(LiveError::Embedder)?;
            declarations.extend(
                parsed
                    .into_iter()
                    .map(|declaration| author(declaration, depth, true, usize::MAX)),
            );
        }
        Ok((declarations, matched_offset))
    }

    fn element(&self, node: Handle, parent: &ComputedStyle) -> Result<StyledElement, LiveError> {
        let tree = self.style.tree.tree;
        let depth = (self.style.scope_depth)(node).map_err(LiveError::Embedder)?;
        let local = tree.local_name(node).unwrap_or("");
        let inline = self.inline_style(node);
        let (declarations, matched_offset) =
            self.collect_declarations(node, local, depth, inline)?;
        let mut style = self.resolved_style(node, local, parent, &declarations, matched_offset);
        // Chrome's `html.css` `display: block` for known block tags
        // (miaskiewicz/turbo-dom#395): the CSS initial `display` is `inline`
        // (#375), so with no UA origin to carry the UA rule an embedder's
        // inline-override `width` on a `<div>` would collapse to a zero-sized
        // inline. Fall back to the HTML default when no declaration set it; a
        // UA rule in the pre-matched origins still wins, and unknown tags stay
        // inline.
        ensure_default_display(&mut style, local);
        // Review R2 layout H1 continuation + R3 M5: Chrome's UA has
        // `input[type=hidden] { display: none }` with specificity
        // (0, 1, 1), which outranks an author `input { display: block }`
        // (0, 0, 1). `ensure_default_display` is attribute-blind, so an
        // `<input type=hidden>` under the live-input path (no UA origin)
        // would otherwise paint its `inline-block` text-field box — and
        // an author rule that sets `display` to anything else (`block` /
        // `flex` / `grid`) would still win over the previous narrow
        // guard. Stamp `display: none` unconditionally when the element
        // is `input` with a `type` attribute whose ASCII-lowercase value
        // is `hidden`: this represents the UA rule, and a Chrome cascade
        // only lets an AUTHOR [type=hidden] rule override it — such a
        // rule would already be in `declarations` as a user-supplied
        // override, which this live-input path sees in `inline_style`
        // (handled separately) but not through a stylesheet match
        // without an embedder UA origin. Attribute match is
        // case-insensitive like Chrome's `i` modifier.
        if local == "input"
            && tree
                .get_attribute(node, "type")
                .is_some_and(|v| v.eq_ignore_ascii_case("hidden"))
        {
            style.set("display", "none".to_string());
        }
        self.mark_quirks(node, local, &mut style);
        if tree.namespace_uri(node) == Some("http://www.w3.org/1999/xhtml") {
            style.certify_html_clip_reference();
        }
        let children = self.children(node, &style)?;
        Ok(StyledElement {
            tag: Tag::Html(local.to_string()),
            attrs: self.attrs(node, inline),
            style,
            children,
            source: Some(node),
        })
    }

    fn resolved_style(
        &self,
        node: Handle,
        local: &str,
        parent: &ComputedStyle,
        declarations: &[MatchedDeclaration],
        matched_offset: usize,
    ) -> ComputedStyle {
        if self.layered {
            let mut entries: Vec<_> = declarations
                .iter()
                .enumerate()
                .map(|(index, matched)| {
                    LayeredMatchedDeclaration {
                        matched: matched.clone(),
                        // Presentational hints precede all author layers.
                        layer: (index < matched_offset && matched.origin == CascadeOrigin::Author)
                            .then_some(0),
                    }
                })
                .collect();
            if let Some(rules) = self.matched.get(&self.id(node)) {
                for (entry, (_, layer)) in entries[matched_offset..].iter_mut().zip(rules) {
                    entry.layer = *layer;
                }
            }
            return if self.capture.quirks && local == "p" {
                resolve_layered_paragraph_style(parent, &entries)
            } else {
                resolve_layered_matched_style(parent, &entries)
            };
        }
        if self.capture.quirks && local == "p" {
            resolve_matched_paragraph_style(parent, declarations)
        } else {
            resolve_matched_style(parent, declarations)
        }
    }

    fn mark_quirks(&self, node: Handle, local: &str, style: &mut ComputedStyle) {
        if !self.capture.quirks {
            return;
        }
        style.set(crate::style::QUIRKS_LINE_HEIGHT, "1".to_string());
        if self.capture.body == Some(self.id(node)) {
            style.set(crate::style::QUIRKS_DOCUMENT_BODY, "1".to_string());
        }
        if matches!(local, "body" | "td" | "th") {
            style.set(crate::style::QUIRKY_CONTAINER, "1".to_string());
        }
    }

    /// The inline style layout sees: the CSSOM override when the element has a `style`
    /// attribute, else that attribute's value.
    fn inline_style(&self, node: Handle) -> Option<&str> {
        let original = self.style.tree.tree.get_attribute(node, "style")?;
        Some((self.style.inline_override)(node).unwrap_or(original))
    }

    /// The attributes by qualified name, the first `style` carrying `inline`.
    fn attrs(&self, node: Handle, inline: Option<&str>) -> Vec<Attr> {
        let mut attrs = Vec::new();
        let mut inline = inline;
        self.style.tree.tree.for_each_attr(node, |name, value| {
            let value = match inline.filter(|_| name == "style") {
                Some(replaced) => {
                    inline = None;
                    replaced
                }
                None => value,
            };
            attrs.push(Attr {
                name: name.to_string(),
                value: value.to_string(),
            });
        });
        attrs
    }
}

fn author(
    declaration: crate::style::Declaration,
    scope_depth: u32,
    inline: bool,
    order: usize,
) -> MatchedDeclaration {
    MatchedDeclaration {
        declaration,
        origin: CascadeOrigin::Author,
        scope_depth,
        inline,
        specificity: (0, 0, 0),
        order,
    }
}

fn has_hidden_presentation(tree: &turbo_dom::Tree, node: Handle, local: &str) -> bool {
    tree.namespace_uri(node) == Some("http://www.w3.org/1999/xhtml")
        && local != "embed"
        && tree
            .get_attribute(node, "hidden")
            .is_some_and(|value| !value.eq_ignore_ascii_case("until-found"))
}
