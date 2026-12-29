//! Apply declarations selected by an embedder against its actual tree scopes.
use super::{
    collect_presentational, expand_logical_candidates, expand_quad_candidates,
    has_column_flex_variable, has_individual_transform_variable, has_inset_variable,
    has_uncertain_flex_gap, has_uncertain_grid_owner, has_uncertain_will_change_owner, inherit,
    is_border_property, mark_author_border, mark_column_flex_variable,
    mark_individual_transform_variable, mark_inset_variable, mark_uncertain_flex_gap,
    mark_uncertain_grid_owner, mark_uncertain_will_change_owner, origin_rank, pick_winners,
    resolve_computed_reverts, resolve_custom_reverts, resolve_paragraph_style,
    sync_logical_box_values, variable_computation_failed, Attrs, Cand, Subject,
};
use super::{ComputedStyle, Declaration};
use crate::tag::Attr;

/// CSS origin, before encapsulation, specificity and source-order resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CascadeOrigin {
    UserAgent,
    User,
    Author,
    /// Sampled animation/WAAPI contributions, below every important declaration.
    Animation,
    /// Sampled transition contributions, above important declarations.
    Transition,
}
impl CascadeOrigin {
    fn rank(self, important: bool) -> u16 {
        let normal = match self {
            Self::UserAgent => 0,
            Self::User => 1,
            Self::Author => 2,
            Self::Animation => return 4,
            Self::Transition => return 256,
        };
        if important {
            2 - normal
        } else {
            normal
        }
    }
}

/// A declaration whose selector already matched in the original DOM tree.
/// Scope depth is zero for the document, increasing through shadow roots.
/// Inline declarations use their element's own scope, rather than a selector's.
#[derive(Debug, Clone)]
pub struct MatchedDeclaration {
    pub declaration: Declaration,
    pub origin: CascadeOrigin,
    pub scope_depth: u32,
    pub inline: bool,
    pub specificity: (u32, u32, u32),
    pub order: usize,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Rank {
    important: bool,
    origin: u16,
    scope: u32,
    inline: bool,
    layer: (bool, usize),
    specificity: (u32, u32, u32),
    order: usize,
}
impl MatchedDeclaration {
    fn importance(&self) -> bool {
        match self.origin {
            CascadeOrigin::Animation => false,
            CascadeOrigin::Transition => true,
            _ => self.declaration.important,
        }
    }

    fn rank(&self) -> Rank {
        let important = self.importance();
        Rank {
            important,
            origin: self.origin.rank(important),
            scope: if important {
                self.scope_depth
            } else {
                u32::MAX - self.scope_depth
            },
            inline: self.inline,
            layer: if important { (false, 0) } else { (true, 0) },
            specificity: self.specificity,
            order: self.order,
        }
    }
}

/// A matched declaration with its layer position in normal cascade order.
/// `None` denotes the implicit unlayered position. Positions are local to the
/// declaration's origin and tree scope, and must come from the same layer tree.
#[derive(Debug, Clone)]
pub struct LayeredMatchedDeclaration {
    pub matched: MatchedDeclaration,
    pub layer: Option<usize>,
}

/// Resolve matched rules in cascade-layer order, including layer rollback.
#[must_use]
pub fn resolve_layered_matched_style(
    parent: &ComputedStyle,
    declarations: &[LayeredMatchedDeclaration],
) -> ComputedStyle {
    resolve_layered_matched_style_impl(parent, declarations, false)
}

pub(crate) fn resolve_layered_paragraph_style(
    parent: &ComputedStyle,
    declarations: &[LayeredMatchedDeclaration],
) -> ComputedStyle {
    resolve_layered_matched_style_impl(parent, declarations, true)
}

fn resolve_layered_matched_style_impl(
    parent: &ComputedStyle,
    declarations: &[LayeredMatchedDeclaration],
    paragraph: bool,
) -> ComputedStyle {
    let author_border = declarations.iter().any(|entry| {
        entry.matched.origin != CascadeOrigin::UserAgent
            && is_border_property(&entry.matched.declaration.property)
    });
    let mut ordered: Vec<_> = declarations.iter().collect();
    ordered.sort_by_key(|entry| {
        let mut rank = entry.matched.rank();
        rank.layer = match (entry.matched.importance(), entry.layer) {
            (false, Some(position)) => (false, position),
            (false, None) => (true, 0),
            (true, Some(position)) => (true, usize::MAX - position),
            (true, None) => (false, 0),
        };
        rank
    });
    let candidates: Vec<Cand> = ordered
        .into_iter()
        .enumerate()
        .map(|(order, entry)| {
            let matched = &entry.matched;
            Cand {
                key: (
                    matched.importance(),
                    candidate_origin(matched),
                    (0, 0),
                    (0, 0, 0),
                    order,
                    0,
                ),
                flow_origin: flow_origin(matched.origin),
                flow_inline: matched.inline,
                flow_layer: entry.layer,
                layer_aware: true,
                flow_scope: matched.scope_depth,
                property: matched.declaration.property.clone(),
                value: matched.declaration.value.clone(),
            }
        })
        .collect();
    let inset_variable = has_inset_variable(&candidates, parent);
    let flex_variable = has_column_flex_variable(&candidates, parent);
    let will_change_uncertain = has_uncertain_will_change_owner(&candidates, parent);
    let grid_uncertain = has_uncertain_grid_owner(&candidates, parent);
    let flex_gap_uncertain = has_uncertain_flex_gap(&candidates, parent);
    let individual_variable = has_individual_transform_variable(&candidates, parent);
    let (candidates, rollback_error) = resolve_custom_reverts(candidates, parent);
    let variable_error = rollback_error || variable_computation_failed(&candidates, parent);
    let candidates = resolve_computed_reverts(
        expand_logical_candidates(expand_quad_candidates(candidates, parent), parent),
        parent,
    );
    let mut style = if paragraph {
        resolve_paragraph_style(candidates, parent)
    } else {
        inherit(pick_winners(candidates), parent)
    };
    style.variable_error |= variable_error;
    let style = mark_uncertain_will_change_owner(style, will_change_uncertain);
    let style = mark_uncertain_grid_owner(style, grid_uncertain);
    let style = mark_uncertain_flex_gap(style, flex_gap_uncertain);
    let style = mark_individual_transform_variable(style, individual_variable);
    let style = mark_column_flex_variable(
        mark_inset_variable(
            mark_author_border(sync_logical_box_values(style), author_border),
            inset_variable,
        ),
        flex_variable,
    );
    if declarations
        .iter()
        .any(|entry| presented_context(&entry.matched))
    {
        style.with_stacking_context()
    } else {
        style
    }
}

fn flow_origin(origin: CascadeOrigin) -> u8 {
    match origin {
        CascadeOrigin::UserAgent => 0,
        CascadeOrigin::User => 1,
        CascadeOrigin::Author => 2,
        CascadeOrigin::Animation => 3,
        CascadeOrigin::Transition => 4,
    }
}

/// Resolve pre-matched declarations with CSS origin and shadow encapsulation
/// ordering. The caller supplies UA rules, hints and inline declarations too.
/// This reuses the engine's shorthand, variable, inheritance and font resolution;
/// selectors and tree scope membership remain the caller's responsibility.
#[must_use]
pub fn resolve_matched_style(
    parent: &ComputedStyle,
    declarations: &[MatchedDeclaration],
) -> ComputedStyle {
    resolve_matched_style_impl(parent, declarations, false)
}

/// The paragraph-only resolver keeps the winning UA margin provenance for quirks.
pub(crate) fn resolve_matched_paragraph_style(
    parent: &ComputedStyle,
    declarations: &[MatchedDeclaration],
) -> ComputedStyle {
    resolve_matched_style_impl(parent, declarations, true)
}

fn resolve_matched_style_impl(
    parent: &ComputedStyle,
    declarations: &[MatchedDeclaration],
    paragraph: bool,
) -> ComputedStyle {
    let author_border = declarations.iter().any(|matched| {
        matched.origin != CascadeOrigin::UserAgent
            && is_border_property(&matched.declaration.property)
    });
    let candidates = matched_candidates(declarations);
    let inset_variable = has_inset_variable(&candidates, parent);
    let flex_variable = has_column_flex_variable(&candidates, parent);
    let will_change_uncertain = has_uncertain_will_change_owner(&candidates, parent);
    let grid_uncertain = has_uncertain_grid_owner(&candidates, parent);
    let flex_gap_uncertain = has_uncertain_flex_gap(&candidates, parent);
    let individual_variable = has_individual_transform_variable(&candidates, parent);
    let (candidates, rollback_error) = resolve_custom_reverts(candidates, parent);
    let variable_error = rollback_error || variable_computation_failed(&candidates, parent);
    let candidates = resolve_computed_reverts(
        expand_logical_candidates(expand_quad_candidates(candidates, parent), parent),
        parent,
    );
    let mut style = if paragraph {
        resolve_paragraph_style(candidates, parent)
    } else {
        inherit(pick_winners(candidates), parent)
    };
    style.variable_error |= variable_error;
    let style = mark_uncertain_will_change_owner(style, will_change_uncertain);
    let style = mark_uncertain_grid_owner(style, grid_uncertain);
    let style = mark_uncertain_flex_gap(style, flex_gap_uncertain);
    let style = mark_individual_transform_variable(style, individual_variable);
    let style = mark_column_flex_variable(
        mark_inset_variable(
            mark_author_border(sync_logical_box_values(style), author_border),
            inset_variable,
        ),
        flex_variable,
    );
    if declarations.iter().any(presented_context) {
        style.with_stacking_context()
    } else {
        style
    }
}

// A contributing animation creates its context even when an important rule wins
// the sampled property. Canonical origin inputs already exclude inactive effects.
fn presented_context(matched: &MatchedDeclaration) -> bool {
    matches!(
        matched.origin,
        CascadeOrigin::Animation | CascadeOrigin::Transition
    ) && crate::layout::paint::context_property(&matched.declaration.property)
}

/// Select raw winning declaration tokens with the same origin, encapsulation,
/// specificity and source-order ranking as [`resolve_matched_style`]. This does
/// not expand shorthands, apply inheritance/CSS-wide keywords or substitute vars;
/// specialized adapters must perform those stages with their own property policy.
#[must_use]
pub fn cascade_matched_tokens(
    declarations: &[MatchedDeclaration],
) -> std::collections::BTreeMap<String, String> {
    pick_winners(matched_candidates(declarations))
}

/// Raw matched declarations from lowest to highest native cascade rank.
/// Retains invalid-value fallback candidates and shorthand/longhand source order.
#[must_use]
pub fn ordered_matched_declarations(declarations: &[MatchedDeclaration]) -> Vec<Declaration> {
    ordered_matches(declarations)
        .into_iter()
        .map(|matched| matched.declaration.clone())
        .collect()
}

fn ordered_matches(declarations: &[MatchedDeclaration]) -> Vec<&MatchedDeclaration> {
    let mut ordered: Vec<_> = declarations.iter().collect();
    ordered.sort_by_key(|declaration| declaration.rank());
    ordered
}

fn matched_candidates(declarations: &[MatchedDeclaration]) -> Vec<Cand> {
    ordered_matches(declarations)
        .into_iter()
        .enumerate()
        .map(|(order, matched)| Cand {
            key: (
                matched.importance(),
                candidate_origin(matched),
                (0, 0),
                (0, 0, 0),
                order,
                0,
            ),
            flow_origin: flow_origin(matched.origin),
            flow_inline: matched.inline,
            flow_layer: None,
            layer_aware: false,
            flow_scope: matched.scope_depth,
            property: matched.declaration.property.clone(),
            value: matched.declaration.value.clone(),
        })
        .collect()
}

/// This monotonic remapping retains origin identity without changing the sorted
/// cascade order: UA normal is 0 and UA important uses the ordinary cascade's
/// sentinel; animation sits above normal author rules and transitions above that
/// sentinel. Keeping transition distinct also preserves UA paragraph provenance.
fn candidate_origin(matched: &MatchedDeclaration) -> u16 {
    let important = matched.importance();
    if matched.origin == CascadeOrigin::UserAgent {
        origin_rank(important, 0)
    } else if matches!(
        matched.origin,
        CascadeOrigin::Animation | CascadeOrigin::Transition
    ) {
        matched.origin.rank(important)
    } else {
        matched.origin.rank(important) + 1
    }
}

/// The same legacy attribute hints (`bgcolor`, `width`, `height`, `color`, `align`, a
/// list's `type`) the
/// ordinary tree cascade applies, for an element named `local` (`None` = a marker)
/// with `attrs`. Embedders can assign these the owning element's scope and an early
/// author source order.
#[must_use]
pub fn presentational_declarations(local: Option<&str>, attrs: &[Attr]) -> Vec<Declaration> {
    declarations_of(Subject {
        tag: local,
        attrs: Attrs::List(attrs),
    })
}

/// The attributes [`presentational_declarations`] reads.
const HINT_ATTRIBUTES: [&str; 6] = ["bgcolor", "width", "height", "color", "align", "type"];

/// [`presentational_declarations`] of a live element `h` named `local`, reading its
/// attributes by qualified name (the live-DOM input, [`crate::live`]).
pub(crate) fn presentational_declarations_of(
    tree: &turbo_dom::Tree,
    h: turbo_dom::Handle,
    local: &str,
) -> Vec<Declaration> {
    let attrs: Vec<Attr> = HINT_ATTRIBUTES
        .iter()
        .filter_map(|&name| {
            tree.get_attribute(h, name).map(|value| Attr {
                name: name.to_string(),
                value: value.to_string(),
            })
        })
        .collect();
    let mut declarations = declarations_of(Subject {
        tag: Some(local),
        attrs: Attrs::List(&attrs),
    });
    declarations.extend(dir_auto_declaration(tree, h));
    declarations
}

/// The `direction` an element with `dir=auto` takes: right-to-left when the first
/// strong character of its text is, skipping `<bdi>`, `<script>`, `<style>`,
/// `<textarea>` and descendants with their own valid `dir` (HTML's auto
/// directionality; Chrome 156, miaskiewicz/turbo-dom#238). `None` without `dir=auto`.
pub(crate) fn dir_auto_declaration(
    tree: &turbo_dom::Tree,
    h: turbo_dom::Handle,
) -> Option<Declaration> {
    let auto = tree
        .get_attribute(h, "dir")
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("auto"));
    if !auto {
        return None;
    }
    let rtl = first_strong_in(tree, h).unwrap_or(false);
    Some(Declaration {
        property: "direction".to_string(),
        value: if rtl { "rtl" } else { "ltr" }.to_string(),
        important: false,
    })
}

fn first_strong_in(tree: &turbo_dom::Tree, h: turbo_dom::Handle) -> Option<bool> {
    let mut child = tree.first_child(h);
    while let Some(node) = child {
        let found = match tree.node_type(node) {
            turbo_dom::rtdom::tree::NodeType::Text => tree
                .node_value(node)
                .and_then(|text| crate::layout::inline::bidi::first_strong_rtl(&text)),
            turbo_dom::rtdom::tree::NodeType::Element if !skips_auto_direction(tree, node) => {
                first_strong_in(tree, node)
            }
            _ => None,
        };
        if found.is_some() {
            return found;
        }
        child = tree.next_sibling(node);
    }
    None
}

fn skips_auto_direction(tree: &turbo_dom::Tree, h: turbo_dom::Handle) -> bool {
    let own_dir = tree.get_attribute(h, "dir").is_some_and(|value| {
        ["ltr", "rtl", "auto"]
            .iter()
            .any(|keyword| value.trim().eq_ignore_ascii_case(keyword))
    });
    own_dir
        || tree
            .local_name(h)
            .is_some_and(|name| matches!(name, "bdi" | "script" | "style" | "textarea"))
}

fn declarations_of(subject: Subject) -> Vec<Declaration> {
    let mut candidates = Vec::new();
    collect_presentational(subject, &mut candidates);
    candidates
        .into_iter()
        .map(|candidate| Declaration {
            property: candidate.property,
            value: candidate.value,
            important: false,
        })
        .collect()
}

#[cfg(test)]
mod paragraph_origin_tests {
    use super::*;
    use crate::style::{parse_declarations, UA_QUIRKY_MARGIN_START};

    fn declarations(origin: CascadeOrigin, css: &str) -> Vec<MatchedDeclaration> {
        parse_declarations(css)
            .into_iter()
            .enumerate()
            .map(|(order, declaration)| MatchedDeclaration {
                declaration,
                origin,
                scope_depth: 0,
                inline: origin == CascadeOrigin::Author,
                specificity: (0, 0, 1),
                order,
            })
            .collect()
    }

    fn margin_mask(style: &ComputedStyle) -> u8 {
        style
            .get(UA_QUIRKY_MARGIN_START)
            .map_or(0, |value| value.parse().unwrap())
    }

    fn assert_provenance(groups: &[(CascadeOrigin, &str)], ua: bool) {
        let declarations: Vec<_> = groups
            .iter()
            .flat_map(|(origin, css)| declarations(*origin, css))
            .collect();
        let parent = ComputedStyle::default();
        let mut paragraph = resolve_matched_paragraph_style(&parent, &declarations);
        assert_eq!(margin_mask(&paragraph) & 1 != 0, ua);
        paragraph.remove(UA_QUIRKY_MARGIN_START);
        assert_eq!(paragraph, resolve_matched_style(&parent, &declarations));
    }

    #[test]
    fn logical_size_rejects_non_css_whitespace() {
        let parent = ComputedStyle::default();
        let decls = declarations(CascadeOrigin::Author, "width:40px;inline-size:1px\u{a0}");
        let style = resolve_matched_style(&parent, &decls);
        assert_eq!(style.get("width"), Some("40px"));
        let decls = declarations(
            CascadeOrigin::Author,
            "--v:1px\u{a0};width:40px;inline-size:var(--v)",
        );
        let style = resolve_matched_style(&parent, &decls);
        assert_eq!(style.get("width"), None);
        let decls = declarations(
            CascadeOrigin::Author,
            "left:40px;inset-inline-start:1px\u{a0}",
        );
        let style = resolve_matched_style(&parent, &decls);
        assert_eq!(style.get("left"), Some("40px"));
        let parent_decls = declarations(CascadeOrigin::Author, "--v:1px\u{a0}");
        let inherited = resolve_matched_style(&parent, &parent_decls);
        let child_decls = declarations(CascadeOrigin::Author, "width:40px;inline-size:var(--v)");
        let child = resolve_matched_style(&inherited, &child_decls);
        assert_eq!(child.get("width"), None);
        let decls = declarations(CascadeOrigin::Author, "direction:rtl;direction:ltr\u{a0};writing-mode:vertical-rl;writing-mode:horizontal-tb\u{a0};inset-inline-start:5px");
        let style = resolve_matched_style(&parent, &decls);
        assert_eq!(style.get("direction"), Some("rtl"));
        assert_eq!(style.get("writing-mode"), Some("vertical-rl"));
        assert_eq!(style.get("bottom"), Some("5px"));
        let decls = declarations(CascadeOrigin::Author, "left:40px;inset-inline:1px\u{a0}");
        let style = resolve_matched_style(&parent, &decls);
        assert_eq!(style.get("left"), Some("40px"));
        let decls = declarations(
            CascadeOrigin::Author,
            "--v:1px\u{a0};left:40px;inset-inline:var(--v)",
        );
        let style = resolve_matched_style(&parent, &decls);
        assert_eq!(style.get("left"), None);
        let decls = declarations(CascadeOrigin::Author, "left:40px;inset:1px\u{a0}");
        let style = resolve_matched_style(&parent, &decls);
        assert_eq!(style.get("left"), Some("40px"));
        let layered: Vec<_> =
            declarations(CascadeOrigin::Author, "width:40px;inline-size:1px\u{a0}")
                .into_iter()
                .enumerate()
                .map(|(index, mut matched)| {
                    matched.inline = false;
                    LayeredMatchedDeclaration {
                        matched,
                        layer: Some(index),
                    }
                })
                .collect();
        let style = resolve_layered_matched_style(&parent, &layered);
        assert_eq!(style.get("width"), Some("40px"));
        let decls = declarations(
            CascadeOrigin::Author,
            "--v\u{a0}:1px;width:40px;inline-size:var(--v)",
        );
        let style = resolve_matched_style(&parent, &decls);
        assert_eq!(style.get("width"), None);
        let decls = declarations(CascadeOrigin::Author, "inline-size:40px;width\u{a0}:1px");
        let style = resolve_matched_style(&parent, &decls);
        assert_eq!(style.get("width"), Some("40px"));
        let parent_decls = declarations(CascadeOrigin::Author, "--v:7px");
        let inherited = resolve_matched_style(&parent, &parent_decls);
        for keyword in ["inherit", "initial", "unset", "revert", "revert-layer"] {
            let css = format!("--v:{keyword}\u{a0};width:40px;inline-size:var(--v)");
            let child_decls = declarations(CascadeOrigin::Author, &css);
            let child = resolve_matched_style(&inherited, &child_decls);
            assert_eq!(child.get("width"), None, "{keyword}");
        }
    }

    #[test]
    fn logical_box_importance_matches_css_token_syntax() {
        let parent = ComputedStyle::default();
        let decls = declarations(CascadeOrigin::Author, "width:40px!important;inline-size:52px !IMPORTANT;direction:rtl!important;direction:ltr ! IMPORTANT");
        let style = resolve_matched_style(&parent, &decls);
        assert_eq!(style.get("width"), Some("52px"));
        assert_eq!(style.get("direction"), Some("ltr"));
    }

    #[test]
    fn logical_variables_distinguish_empty_missing_and_cycles() {
        let parent = ComputedStyle::default();
        for (css, expected) in [
            ("--v:var(--missing);inline-size:var(--v,7px)", Some("7px")),
            ("--v:var(--v);inline-size:var(--v,7px)", Some("7px")),
            ("--a:;--b:var(--a);inline-size:var(--b,7px)", None),
            (
                "--a:var(--b,1px);--b:var(--a);inline-size:var(--a,7px)",
                Some("7px"),
            ),
            (
                "--b:var(--b);--a:var(--b,10px);inline-size:var(--a,20px)",
                Some("10px"),
            ),
            (
                "--a:var(--b,var(--a));--b:1px;inline-size:var(--a,7px)",
                Some("1px"),
            ),
            ("--Foo:11px;--foo:13px;inline-size:var(--Foo)", Some("11px")),
            ("--a:var(--missing,);inline-size:var(--a,7px)", None),
            (
                "--a:var(--missing, initial);inline-size:var(--a,7px)",
                Some("7px"),
            ),
            (r"--\66 oo:13px;inline-size:var(--\66 oo)", Some("13px")),
            (r"--\66 oo:13px;inline-size:v\61 r(--\66 oo)", Some("13px")),
            (
                r"--a:v\61 r(--missing,initial);inline-size:var(--a,7px)",
                Some("7px"),
            ),
            ("--v:7px;--v: ! IMPORTANT;inline-size:var(--v,7px)", None),
        ] {
            let decls = declarations(CascadeOrigin::Author, css);
            let style = resolve_matched_style(&parent, &decls);
            assert_eq!(style.get("width"), expected, "{css}");
        }
    }

    #[test]
    fn quoted_and_commented_variable_text_is_not_a_reference() {
        let parent = ComputedStyle::default();
        for css in [
            r"--x:'var(';content:var(--x);inline-size:12px",
            "--x:/*var(*/12px;inline-size:var(--x)",
            r"content:'a\';b';inline-size:12px",
            "/*:*/inline-size:12px",
        ] {
            let style = resolve_matched_style(&parent, &declarations(CascadeOrigin::Author, css));
            assert!(!style.has_variable_error(), "{css}");
            assert_eq!(style.get("width"), Some("12px"), "{css}");
        }
        let mut entries = declarations(CascadeOrigin::Author, "--x:12px;inline-size:var(--x)");
        entries[0].declaration.value = "/*var(*/12px".to_string();
        let style = resolve_matched_style(&parent, &entries);
        assert!(!style.has_variable_error());
        assert_eq!(style.get("width"), Some("12px"));
        entries[0].declaration.value = "1/**/px".to_string();
        let style = resolve_matched_style(&parent, &entries);
        assert_eq!(style.get("width"), None);
    }

    #[test]
    fn logical_variables_preserve_inherited_computed_values_and_names() {
        let parent = resolve_matched_style(
            &ComputedStyle::default(),
            &declarations(CascadeOrigin::Author, "--a:1px;--b:var(--a)"),
        );
        let child = resolve_matched_style(
            &parent,
            &declarations(CascadeOrigin::Author, "--a:2px;inline-size:var(--b)"),
        );
        assert_eq!(child.get("width"), Some("1px"));
        let parent = resolve_matched_style(
            &ComputedStyle::default(),
            &declarations(CascadeOrigin::Author, "--a:19px"),
        );
        let child = resolve_matched_style(
            &parent,
            &declarations(
                CascadeOrigin::Author,
                r"--a:v\61 r(--missing,inherit);inline-size:var(--a)",
            ),
        );
        assert_eq!(child.get("width"), Some("19px"));
        let child = resolve_matched_style(
            &ComputedStyle::default(),
            &declarations(
                CascadeOrigin::Author,
                r"--\66 oo:13px;inline-size:var(--foo)",
            ),
        );
        assert_eq!(child.get("width"), Some("13px"));
    }

    #[test]
    fn custom_rollback_chain_is_bounded() {
        let mut entries = Vec::new();
        for layer in 0..100 {
            let mut matched =
                declarations(CascadeOrigin::Author, "--x:var(--missing,revert-layer)").remove(0);
            matched.inline = false;
            matched.order = layer;
            entries.push(LayeredMatchedDeclaration {
                matched,
                layer: Some(layer),
            });
        }
        let mut matched = declarations(CascadeOrigin::Author, "inline-size:var(--x)").remove(0);
        matched.order = 101;
        entries.push(LayeredMatchedDeclaration {
            matched,
            layer: None,
        });
        let style = resolve_layered_matched_style(&ComputedStyle::default(), &entries);
        assert!(style.has_variable_error());
    }

    #[test]
    fn logical_box_properties_follow_cascade_and_flow() {
        use CascadeOrigin::Author;
        let parent = ComputedStyle::default();
        for (css, property, expected) in [
            (
                "writing-mode:VERTICAL-RL;inline-size:52px",
                "height",
                "52px",
            ),
            (
                "writing-mode:vertical-rl;writing-mode:bogus;inline-size:52px",
                "height",
                "52px",
            ),
            (
                "direction:rtl;direction:bogus;inset-inline-start:8px",
                "right",
                "8px",
            ),
            ("inline-size:52px;block-size:20px", "width", "52px"),
            ("inline-size:52px;block-size:20px", "height", "20px"),
            ("width:40px;inline-size:invalid", "width", "40px"),
            ("inline-size:52px;width:invalid", "width", "52px"),
            ("inline-size:52px;width:40px", "width", "40px"),
            ("width:40px;inline-size:52px", "width", "52px"),
            ("width:40px!important;inline-size:52px", "width", "40px"),
            ("direction:rtl;inset-inline-start:7px", "right", "7px"),
            (
                "writing-mode:vertical-rl;inline-size:52px;block-size:20px",
                "height",
                "52px",
            ),
            (
                "writing-mode:vertical-rl;inline-size:52px;block-size:20px",
                "width",
                "20px",
            ),
            (
                "writing-mode:vertical-rl;inset-block-start:5px",
                "right",
                "5px",
            ),
            (
                "writing-mode:vertical-lr;direction:rtl;inset-inline-start:8px",
                "bottom",
                "8px",
            ),
            (
                "writing-mode:vertical-lr;min-inline-size:4px;max-block-size:9px",
                "min-height",
                "4px",
            ),
            (
                "writing-mode:vertical-lr;min-inline-size:4px;max-block-size:9px",
                "max-width",
                "9px",
            ),
            ("inset-inline:3px 4px;left:8px", "left", "8px"),
            ("inset-inline:3px 4px;left:8px", "right", "4px"),
            (
                "--flow:vertical-rl;writing-mode:var(--flow);block-size:30px",
                "width",
                "30px",
            ),
        ] {
            let style = resolve_matched_style(&parent, &declarations(Author, css));
            assert_eq!(style.get(property), Some(expected), "{css}: {property}");
        }
        let style = resolve_matched_style(
            &parent,
            &declarations(Author, "inline-size:52px;width:40px"),
        );
        assert_eq!(style.get("inline-size"), Some("40px"));
        let parent = resolve_matched_style(&parent, &declarations(Author, "inline-size:17px"));
        let child = resolve_matched_style(
            &parent,
            &declarations(Author, "writing-mode:vertical-rl;inline-size:inherit"),
        );
        assert_eq!(child.get("height"), Some("17px"));
        let parent = resolve_matched_style(
            &ComputedStyle::default(),
            &declarations(Author, "writing-mode:vertical-rl;direction:rtl"),
        );
        let child = resolve_matched_style(&parent, &declarations(Author, "writing-mode:var(--missing);direction:var(--missing);inline-size:52px;inset-inline-start:8px"));
        assert_eq!(child.get("height"), Some("52px"));
        assert_eq!(child.get("bottom"), Some("8px"));
        let child = resolve_matched_style(
            &parent,
            &declarations(
                Author,
                "writing-mode:INITIAL;direction:INITIAL;inline-size:52px;inset-inline-start:8px",
            ),
        );
        assert_eq!(child.get("width"), Some("52px"));
        assert_eq!(child.get("left"), Some("8px"));
        let child = resolve_matched_style(
            &parent,
            &declarations(
                Author,
                "writing-mode:InHeRiT;direction:UnSeT;inline-size:52px;inset-inline-start:8px",
            ),
        );
        assert_eq!(child.get("height"), Some("52px"));
        assert_eq!(child.get("bottom"), Some("8px"));
        let parent = resolve_matched_style(
            &ComputedStyle::default(),
            &declarations(Author, "font-size:10px;inline-size:10em"),
        );
        let child = resolve_matched_style(
            &parent,
            &declarations(Author, "font-size:20px;inline-size:inherit"),
        );
        assert_eq!(child.get("width"), Some("100px"));
    }

    #[test]
    fn logical_box_and_flow_revert_to_lower_origin() {
        use CascadeOrigin::{Author, User};
        let parent =
            ComputedStyle::from_pairs([("direction", "rtl"), ("writing-mode", "vertical-rl")]);
        let mut decls = declarations(User, "width:80px;right:13px");
        decls.extend(declarations(
            Author,
            "inline-size:revert;inset-inline-start:revert;direction:revert;writing-mode:revert",
        ));
        let style = resolve_matched_style(&parent, &decls);
        assert_eq!(style.get("direction"), Some("rtl"));
        assert_eq!(style.get("writing-mode"), Some("vertical-rl"));
        // In vertical RTL, block-size maps to width and inline-start maps to bottom.
        let mut decls = declarations(User, "width:80px;bottom:13px");
        decls.extend(declarations(
            Author,
            "block-size:ReVeRt;inset-inline-start:REVERT;direction:ReVeRt;writing-mode:REVERT",
        ));
        let style = resolve_matched_style(&parent, &decls);
        assert_eq!(style.get("width"), Some("80px"));
        assert_eq!(style.get("bottom"), Some("13px"));
        let mut sheet = declarations(Author, "direction:ltr;width:80px");
        for declaration in &mut sheet {
            declaration.inline = false;
        }
        sheet.extend(declarations(
            Author,
            "direction:revert-layer;inline-size:revert-layer",
        ));
        let style = resolve_matched_style(&parent, &sheet);
        assert_eq!(style.get("direction"), Some("ltr"));
        // vertical inherited flow maps block size to width
        let mut sheet = declarations(Author, "direction:ltr;width:80px");
        for declaration in &mut sheet {
            declaration.inline = false;
        }
        sheet.extend(declarations(
            Author,
            "direction:ReVeRt-LaYeR;block-size:REVERT-LAYER",
        ));
        let style = resolve_matched_style(&parent, &sheet);
        assert_eq!(style.get("width"), Some("80px"));
        let mut decls = declarations(CascadeOrigin::UserAgent, "width:35px;direction:ltr");
        decls.extend(declarations(Author, "width:70px;direction:ltr"));
        decls.extend(declarations(
            User,
            "width:revert!important;direction:revert!important",
        ));
        let style = resolve_matched_style(&parent, &decls);
        assert_eq!(style.get("width"), Some("35px"));
        assert_eq!(style.get("direction"), Some("ltr"));
        let mut decls = declarations(Author, "width:70px;direction:ltr");
        decls.extend(declarations(
            CascadeOrigin::UserAgent,
            "width:revert!important;direction:revert!important",
        ));
        let style = resolve_matched_style(&parent, &decls);
        assert_eq!(style.get("width"), None);
        assert_eq!(style.get("direction"), Some("rtl"));
    }

    #[test]
    fn layered_paragraph_keeps_ua_margin_provenance_and_animation_context() {
        let mut entries: Vec<_> = declarations(CascadeOrigin::UserAgent, "margin-top:1em")
            .into_iter()
            .map(|matched| LayeredMatchedDeclaration {
                matched,
                layer: Some(0),
            })
            .collect();
        let parent = ComputedStyle::default();
        let paragraph = resolve_layered_paragraph_style(&parent, &entries);
        assert_eq!(
            paragraph.get(crate::style::UA_QUIRKY_MARGIN_START),
            Some("1")
        );
        assert!(!paragraph.has_stacking_context());
        entries.extend(
            declarations(CascadeOrigin::Animation, "opacity:1")
                .into_iter()
                .map(|matched| LayeredMatchedDeclaration {
                    matched,
                    layer: None,
                }),
        );
        let animated = resolve_layered_paragraph_style(&parent, &entries);
        assert_eq!(animated.get("opacity"), Some("1"));
        assert!(animated.has_stacking_context());
        assert_eq!(
            animated.get(crate::style::UA_QUIRKY_MARGIN_START),
            Some("1")
        );
        entries.extend(
            declarations(CascadeOrigin::Author, "margin-top:1em")
                .into_iter()
                .map(|matched| LayeredMatchedDeclaration {
                    matched,
                    layer: Some(1),
                }),
        );
        assert_eq!(
            resolve_layered_paragraph_style(&parent, &entries)
                .get(crate::style::UA_QUIRKY_MARGIN_START),
            None
        );
    }

    #[test]
    fn ua_paragraph_margin_provenance_tracks_origin_not_equal_computed_values() {
        use CascadeOrigin::{Author, User, UserAgent};
        assert_provenance(&[(UserAgent, "margin:1em 0")], true);
        for css in ["margin:1em 0", "margin-top:1em", "margin-block-start:1em"] {
            assert_provenance(&[(UserAgent, "margin:1em 0"), (Author, css)], false);
        }
        assert_provenance(
            &[(UserAgent, "margin:1em 0"), (Author, "margin-bottom:2em")],
            true,
        );
        assert_provenance(
            &[
                (UserAgent, "margin:1em 0"),
                (User, "margin-top:1em !important"),
            ],
            false,
        );
        assert_provenance(
            &[
                (UserAgent, "margin-top:1em !important"),
                (Author, "margin-top:2em !important"),
            ],
            true,
        );
    }

    #[test]
    fn physical_side_origins_survive_vertical_writing_and_logical_overrides() {
        use CascadeOrigin::{Author, UserAgent};
        for (mode, css, expected) in [
            ("vertical-rl", "margin-right:10px", 13),
            ("vertical-lr", "margin-left:10px", 7),
            ("vertical-rl", "margin-block-start:1em", 13),
            ("vertical-lr", "margin-block-start:1em", 7),
            (
                "vertical-rl",
                "writing-mode:horizontal-tb;margin-block-start:1em",
                14,
            ),
            ("vertical-lr", "writing-mode:inherit;margin-left:10px", 7),
            (
                "vertical-rl",
                "writing-mode:initial;margin-block-start:1em",
                14,
            ),
            (
                "vertical-rl",
                "writing-mode:unset;margin-block-start:1em",
                13,
            ),
            (
                "vertical-rl",
                "--flow:horizontal-tb;writing-mode:var(--flow);margin-block-start:1em",
                14,
            ),
        ] {
            let parent = ComputedStyle::from_pairs([("writing-mode", mode)]);
            let mut matched = declarations(UserAgent, "margin:1em 0");
            matched.extend(declarations(Author, css));
            let style = resolve_matched_paragraph_style(&parent, &matched);
            assert_eq!(margin_mask(&style), expected, "{mode}: {css}");
        }
        for direction in ["rtl", " RTL "] {
            let parent = ComputedStyle::from_pairs([
                ("writing-mode", "vertical-rl"),
                ("direction", direction),
            ]);
            let mut matched = declarations(UserAgent, "margin:1em 0");
            matched.extend(declarations(Author, "margin-inline-start:10px"));
            assert_eq!(
                margin_mask(&resolve_matched_paragraph_style(&parent, &matched)),
                11
            );
        }
    }

    #[test]
    fn invalid_computed_author_margin_does_not_restore_ua_provenance() {
        use CascadeOrigin::{Author, UserAgent};
        assert_provenance(
            &[
                (UserAgent, "margin:1em 0"),
                (Author, "margin:var(--missing)"),
            ],
            false,
        );
        assert_provenance(
            &[(UserAgent, "margin:1em 0"), (Author, "margin:inherit")],
            false,
        );
    }
    #[test]
    fn many_layer_rollbacks_reach_lower_origin() {
        let mut ua = declarations(CascadeOrigin::UserAgent, "width:3px").remove(0);
        ua.inline = false;
        let mut entries = vec![LayeredMatchedDeclaration {
            matched: ua,
            layer: None,
        }];
        let mut author = declarations(CascadeOrigin::Author, "width:revert-layer").remove(0);
        author.inline = false;
        for layer in 0..10_000 {
            entries.push(LayeredMatchedDeclaration {
                matched: author.clone(),
                layer: Some(layer),
            });
        }
        let result = resolve_layered_matched_style(&ComputedStyle::default(), &entries);
        assert_eq!(result.get("width"), Some("3px"));
    }

    #[test]
    fn layered_matched_order_and_logical_rollback() {
        fn entry(css: &str, layer: Option<usize>, order: usize) -> LayeredMatchedDeclaration {
            let mut matched = declarations(CascadeOrigin::Author, css).remove(0);
            matched.inline = false;
            matched.order = order;
            LayeredMatchedDeclaration { matched, layer }
        }
        fn width(entries: &[LayeredMatchedDeclaration]) -> String {
            resolve_layered_matched_style(&ComputedStyle::default(), entries)
                .get("width")
                .unwrap()
                .to_owned()
        }
        assert_eq!(
            width(&[
                entry("--x:10px", Some(0), 0),
                entry(r"--x:v\61 r(--missing,revert-layer)", Some(1), 1),
                entry("inline-size:var(--x)", Some(1), 2),
            ]),
            "10px"
        );
        assert_eq!(
            width(&[
                entry("width:10px", Some(1), 0),
                entry("width:20px", Some(0), 1)
            ]),
            "10px"
        );
        assert_eq!(
            width(&[
                entry("width:10px!important", Some(1), 0),
                entry("width:20px!important", Some(0), 1)
            ]),
            "20px"
        );
        assert_eq!(
            width(&[
                entry("width:10px", Some(0), 0),
                entry("inline-size:20px", Some(1), 1),
                entry("inline-size:revert-layer", Some(1), 2)
            ]),
            "10px"
        );
        assert_eq!(
            width(&[
                entry("width:10px", Some(0), 0),
                entry("inline-size:revert-layer", None, 1)
            ]),
            "10px"
        );
        assert_eq!(
            width(&[
                entry("width:10px!important", Some(1), 0),
                entry("inline-size:revert-layer!important", Some(0), 1)
            ]),
            "10px"
        );
        let mut inline = entry("width:42px!important", None, 1);
        inline.matched.inline = true;
        assert_eq!(
            width(&[entry("width:10px!important", Some(0), 0), inline]),
            "42px"
        );
        let mut animation = entry("width:90px", None, 0);
        animation.matched.origin = CascadeOrigin::Animation;
        let mut ua_for_animation = entry("width:3px", None, 0);
        ua_for_animation.matched.origin = CascadeOrigin::UserAgent;
        assert_eq!(
            width(&[
                ua_for_animation,
                animation,
                entry("inline-size:revert-layer!important", Some(0), 1)
            ]),
            "3px"
        );
        let mut user_revert = entry("width:revert-layer!important", Some(0), 0);
        user_revert.matched.origin = CascadeOrigin::User;
        let mut user_agent = entry("width:3px", None, 0);
        user_agent.matched.origin = CascadeOrigin::UserAgent;
        assert_eq!(
            width(&[
                user_agent,
                entry("width:20px!important", Some(0), 0),
                user_revert
            ]),
            "3px"
        );
        let mut ua = entry("width:3px", None, 0);
        ua.matched.origin = CascadeOrigin::UserAgent;
        assert_eq!(
            width(&[
                ua,
                entry("width:10px", Some(1), 0),
                entry("inline-size:revert-layer!important", Some(0), 1)
            ]),
            "3px"
        );
    }
    #[test]
    fn individual_transform_variable_provenance_survives_layers_and_inheritance() {
        let parent = ComputedStyle::default();
        for css in ["translate:var(--x)", "rotate:var(--x)", "scale:var(--x)"] {
            let raw = declarations(CascadeOrigin::Author, css);
            let layered: Vec<_> = raw
                .iter()
                .cloned()
                .map(|matched| LayeredMatchedDeclaration {
                    matched,
                    layer: Some(0),
                })
                .collect();
            for style in [
                resolve_matched_style(&parent, &raw),
                resolve_layered_matched_style(&parent, &layered),
            ] {
                assert!(
                    style
                        .get("-internal-individual-transform-variable")
                        .is_some(),
                    "{css}"
                );
                let child = resolve_matched_style(
                    &style,
                    &declarations(CascadeOrigin::Author, "translate:inherit"),
                );
                assert!(
                    child
                        .get("-internal-individual-transform-variable")
                        .is_some(),
                    "{css}"
                );
            }
        }
    }
    #[test]
    fn gap_longhands_keep_cascade_order_importance_variables_and_rollback() {
        let parent = ComputedStyle::from_pairs([
            ("row-gap".to_owned(), "12px".to_owned()),
            ("column-gap".to_owned(), "16px".to_owned()),
        ]);
        for (css, row, column) in [
            ("gap:4px", "4px", "4px"),
            ("column-gap:8px;gap:4px\u{a0}", "normal", "8px"),
            ("column-gap:8px;grid-gap:4px\u{a0}", "normal", "8px"),
            ("--g:4px\u{a0};gap:var(--g)", "normal", "normal"),
            ("gap:4px 8px", "4px", "8px"),
            ("column-gap:8px;gap:4px", "4px", "4px"),
            ("gap:4px;column-gap:8px", "4px", "8px"),
            ("row-gap:6px;gap:4px 8px", "4px", "8px"),
            ("gap:4px 8px;row-gap:6px", "6px", "8px"),
            ("column-gap:8px!important;gap:4px", "4px", "8px"),
            ("gap:4px!important;column-gap:8px", "4px", "4px"),
            ("gap:inherit", "12px", "16px"),
            ("gap:initial", "normal", "normal"),
            ("gap:unset", "normal", "normal"),
            ("column-gap:8px;row-gap:6px;gap:revert", "normal", "normal"),
            ("column-gap:8px;gap:4px 8px 12px", "normal", "8px"),
            ("grid-gap:4px 8px", "4px", "8px"),
            ("--g:4px 8px;gap:var(--g)", "4px", "8px"),
            ("gap:var(--missing,4px 8px)", "4px", "8px"),
            ("--g:4px 8px 12px;gap:var(--g)", "normal", "normal"),
        ] {
            let raw = declarations(CascadeOrigin::Author, css);
            let layered: Vec<_> = raw
                .iter()
                .cloned()
                .map(|matched| LayeredMatchedDeclaration {
                    matched,
                    layer: Some(0),
                })
                .collect();
            for style in [
                resolve_matched_style(&parent, &raw),
                resolve_layered_matched_style(&parent, &layered),
            ] {
                assert_eq!(style.get("row-gap").unwrap_or("normal"), row, "{css}");
                assert_eq!(style.get("column-gap").unwrap_or("normal"), column, "{css}");
                assert!(
                    style.get("gap").is_none() && style.get("grid-gap").is_none(),
                    "{css}"
                );
            }
        }
        let raw = declarations(
            CascadeOrigin::Author,
            "column-gap:10px;gap:4px;gap:revert-layer",
        );
        let layered: Vec<_> = raw
            .into_iter()
            .enumerate()
            .map(|(index, mut matched)| {
                matched.inline = false;
                LayeredMatchedDeclaration {
                    matched,
                    layer: Some(usize::from(index != 0)),
                }
            })
            .collect();
        let style = resolve_layered_matched_style(&parent, &layered);
        assert_eq!(style.get("row-gap").unwrap_or("normal"), "normal");
        assert_eq!(style.get("column-gap"), Some("10px"));
    }

    #[test]
    fn flex_invalid_literals_preserve_prior_values_but_invalid_vars_unset() {
        let parent = ComputedStyle::default();
        for (property, prior, invalid, initial) in [
            ("flex-grow", "2", "-1", "0"),
            ("flex-shrink", "3", "-2", "1"),
            ("flex-basis", "30px", "-50px", "auto"),
        ] {
            for (tail, expected) in [
                (invalid.to_string(), prior),
                ("var(--bad)".to_string(), initial),
                ("var(--missing)".to_string(), initial),
                (format!("var(--missing,{prior})"), prior),
            ] {
                let css = format!("--bad:{invalid};{property}:{prior};{property}:{tail}");
                let raw = declarations(CascadeOrigin::Author, &css);
                let layered: Vec<_> = raw
                    .iter()
                    .cloned()
                    .map(|matched| LayeredMatchedDeclaration {
                        matched,
                        layer: Some(0),
                    })
                    .collect();
                for style in [
                    resolve_matched_style(&parent, &raw),
                    resolve_layered_matched_style(&parent, &layered),
                ] {
                    assert_eq!(style.get(property), Some(expected), "{css}");
                }
            }
        }
        let raw = declarations(
            CascadeOrigin::Author,
            "flex:2 3 30px;flex-grow:-1;flex-shrink:-2;flex-basis:-50px",
        );
        let style = resolve_matched_style(&parent, &raw);
        assert_eq!(style.get("flex-grow"), Some("2"));
        assert_eq!(style.get("flex-shrink"), Some("3"));
        assert_eq!(style.get("flex-basis"), Some("30px"));
    }

    #[test]
    fn literal_flex_shorthands_cascade_with_longhands() {
        let parent = ComputedStyle::default();
        for (css, grow, shrink, basis) in [
            ("flex:2 3 20px;flex-basis:auto", "2", "3", "auto"),
            ("flex-basis:30px;flex:2 3 20px", "2", "3", "20px"),
            ("flex:2 3 20px;flex-grow:4!important", "4", "3", "20px"),
            ("flex:1;flex:none", "0", "0", "auto"),
            ("flex:1;flex:initial", "0", "1", "auto"),
            ("flex:1", "1", "1", "0%"),
        ] {
            let raw = declarations(CascadeOrigin::Author, css);
            let layered: Vec<_> = raw
                .iter()
                .cloned()
                .map(|matched| LayeredMatchedDeclaration {
                    matched,
                    layer: Some(0),
                })
                .collect();
            for style in [
                resolve_matched_style(&parent, &raw),
                resolve_layered_matched_style(&parent, &layered),
            ] {
                assert_eq!(style.get("flex-grow"), Some(grow), "{css}");
                assert_eq!(style.get("flex-shrink"), Some(shrink), "{css}");
                assert_eq!(style.get("flex-basis"), Some(basis), "{css}");
                assert!(style.get("flex").is_none(), "{css}");
                assert!(
                    style.get("-internal-column-flex-variable").is_none(),
                    "{css}"
                );
            }
        }
        let parent = resolve_matched_style(
            &parent,
            &declarations(CascadeOrigin::Author, "flex:2 3 20px"),
        );
        let child = resolve_matched_style(
            &parent,
            &declarations(CascadeOrigin::Author, "flex:inherit"),
        );
        assert_eq!(child.get("flex-grow"), Some("2"));
        assert_eq!(child.get("flex-shrink"), Some("3"));
        assert_eq!(child.get("flex-basis"), Some("20px"));
        let mut layered = Vec::new();
        for (css, layer) in [("flex:2 3 20px", 0), ("flex-grow:9;flex:revert-layer", 1)] {
            for mut matched in declarations(CascadeOrigin::Author, css) {
                matched.inline = false;
                layered.push(LayeredMatchedDeclaration {
                    matched,
                    layer: Some(layer),
                });
            }
        }
        let reverted = resolve_layered_matched_style(&ComputedStyle::default(), &layered);
        assert_eq!(reverted.get("flex-grow"), Some("2"));
        assert_eq!(reverted.get("flex-shrink"), Some("3"));
        assert_eq!(reverted.get("flex-basis"), Some("20px"));
        for css in [
            "--x:1;flex:var(--x)",
            "flex:var(--missing)",
            "flex:1 1 1 1",
            "flex:1\u{a0}",
        ] {
            let style = resolve_matched_style(
                &ComputedStyle::default(),
                &declarations(CascadeOrigin::Author, css),
            );
            assert!(
                style.get("-internal-column-flex-variable").is_some(),
                "{css}"
            );
            assert!(style.get("flex").is_none(), "{css}");
        }
    }

    #[test]
    fn literal_flex_flow_shorthands_keep_cascade_order_and_token_boundaries() {
        let parent = ComputedStyle::default();
        for (css, direction, wrap) in [
            ("flex-flow:row wrap;flex-direction:column", "column", "wrap"),
            (
                "flex-direction:column;flex-flow:row nowrap",
                "row",
                "nowrap",
            ),
            (
                "-webkit-flex-flow:column-reverse wrap",
                "column-reverse",
                "wrap",
            ),
            (
                "flex-flow:column-reverse wrap;flex-flow:initial",
                "row",
                "nowrap",
            ),
        ] {
            let raw = declarations(CascadeOrigin::Author, css);
            let layered: Vec<_> = raw
                .iter()
                .cloned()
                .map(|matched| LayeredMatchedDeclaration {
                    matched,
                    layer: Some(0),
                })
                .collect();
            for style in [
                resolve_matched_style(&parent, &raw),
                resolve_layered_matched_style(&parent, &layered),
            ] {
                assert_eq!(style.get("flex-direction"), Some(direction), "{css}");
                assert_eq!(style.get("flex-wrap"), Some(wrap), "{css}");
                assert!(style.get("flex-flow").is_none());
                assert!(
                    style.get("-internal-column-flex-variable").is_none(),
                    "{css}"
                );
            }
        }
        for css in [
            "flex-flow:row\u{a0}",
            "--x:row;flex-flow:var(--x)",
            "flex-flow:row column",
        ] {
            let style = resolve_matched_style(&parent, &declarations(CascadeOrigin::Author, css));
            assert!(
                style.get("-internal-column-flex-variable").is_some(),
                "{css}"
            );
            assert!(style.get("flex-flow").is_none());
        }
    }

    #[test]
    fn literal_gap_shorthands_keep_canonical_axes_without_uncertainty() {
        let parent = ComputedStyle::default();
        let raw = declarations(
            CascadeOrigin::Author,
            "column-gap:9px;gap:4px 8px;row-gap:2px!important",
        );
        let layered: Vec<_> = raw
            .iter()
            .cloned()
            .map(|matched| LayeredMatchedDeclaration {
                matched,
                layer: Some(0),
            })
            .collect();
        for style in [
            resolve_matched_style(&parent, &raw),
            resolve_layered_matched_style(&parent, &layered),
        ] {
            assert_eq!(style.get("row-gap"), Some("2px"));
            assert_eq!(style.get("column-gap"), Some("8px"));
            assert!(style.get("-internal-flex-gap-uncertain").is_none());
        }
        let uncertain = resolve_matched_style(
            &parent,
            &declarations(CascadeOrigin::Author, "--x:4px;gap:var(--x)"),
        );
        for property in ["gap", "grid-gap", "row-gap", "column-gap"] {
            let child = resolve_matched_style(
                &uncertain,
                &declarations(CascadeOrigin::Author, &format!("{property}:inherit")),
            );
            assert!(child.get("-internal-flex-gap-uncertain").is_some());
        }
    }

    #[test]
    fn flex_gap_uncertainty_does_not_inherit_implicitly() {
        let parent = resolve_matched_style(
            &ComputedStyle::default(),
            &declarations(CascadeOrigin::Author, "--x:5px;gap:var(--x)"),
        );
        assert!(parent.get("-internal-flex-gap-uncertain").is_some());
        let child = resolve_matched_style(
            &parent,
            &declarations(CascadeOrigin::Author, "display:block"),
        );
        assert!(child.get("-internal-flex-gap-uncertain").is_none());
        let explicit = resolve_matched_style(
            &parent,
            &declarations(CascadeOrigin::Author, "column-gap:inherit"),
        );
        assert!(explicit.get("-internal-flex-gap-uncertain").is_some());
    }
    #[test]
    fn flex_gap_uncertainty_survives_matched_layers_and_inheritance() {
        let parent = ComputedStyle::default();
        for css in [
            "column-gap:1px\u{a0}",
            "column-gap:1px\u{b}",
            "--x:1px;column-gap:var(--x)",
            "gap:1px\u{a0}",
            "gap:1px 2px 3px",
            "--x:1px;gap:var(--x)",
            "--x:1px;row-gap:var(--x)",
            "row-gap:1px\u{a0}",
        ] {
            let raw = declarations(CascadeOrigin::Author, css);
            let layered: Vec<_> = raw
                .iter()
                .cloned()
                .map(|matched| LayeredMatchedDeclaration {
                    matched,
                    layer: Some(0),
                })
                .collect();
            for style in [
                resolve_matched_style(&parent, &raw),
                resolve_layered_matched_style(&parent, &layered),
            ] {
                assert!(style.get("-internal-flex-gap-uncertain").is_some(), "{css}");
                let child = resolve_matched_style(
                    &style,
                    &declarations(CascadeOrigin::Author, "column-gap:inherit"),
                );
                assert!(child.get("-internal-flex-gap-uncertain").is_some(), "{css}");
            }
        }
    }
    #[test]
    fn grid_ancestor_frame_uncertainty_survives_matched_layers_and_inheritance() {
        let parent = ComputedStyle::default();
        for property in [
            "margin",
            "margin-left",
            "padding",
            "padding-left",
            "border-width",
            "border-left-width",
        ] {
            for space in ['\u{a0}', '\u{b}'] {
                let raw = declarations(
                    CascadeOrigin::Author,
                    &format!("{property}:10px;{property}:0px{space}"),
                );
                let layered: Vec<_> = raw
                    .iter()
                    .cloned()
                    .map(|matched| LayeredMatchedDeclaration {
                        matched,
                        layer: Some(0),
                    })
                    .collect();
                for style in [
                    resolve_matched_style(&parent, &raw),
                    resolve_layered_matched_style(&parent, &layered),
                ] {
                    assert!(
                        style.get("-internal-grid-owner-uncertain").is_some(),
                        "{property}"
                    );
                    let child = resolve_matched_style(
                        &style,
                        &declarations(CascadeOrigin::Author, "display:block"),
                    );
                    assert!(
                        child.get("-internal-grid-owner-uncertain").is_some(),
                        "{property}"
                    );
                }
            }
        }
    }
    #[test]
    fn inset_variable_provenance_survives_matched_layers_and_inheritance() {
        let parent = ComputedStyle::default();
        for css in [
            "left:var(--x)",
            "inset:var(--x)",
            "inset-inline-start:var(--missing, 1px)",
        ] {
            let raw = declarations(CascadeOrigin::Author, css);
            let layered: Vec<_> = raw
                .iter()
                .cloned()
                .map(|matched| LayeredMatchedDeclaration {
                    matched,
                    layer: Some(0),
                })
                .collect();
            for style in [
                resolve_matched_style(&parent, &raw),
                resolve_layered_matched_style(&parent, &layered),
            ] {
                assert!(
                    style.get("-internal-relative-inset-variable").is_some(),
                    "{css}"
                );
                let child = resolve_matched_style(
                    &style,
                    &declarations(CascadeOrigin::Author, "left:inherit"),
                );
                assert!(
                    child.get("-internal-relative-inset-variable").is_some(),
                    "{css}"
                );
            }
        }
    }
    #[test]
    fn will_change_owner_provenance_survives_layers_and_inheritance() {
        let parent = ComputedStyle::default();
        for css in [
            "will-change:var(--w)",
            "position:var(--p)",
            "float:var(--f)",
            "display:var(--d)",
            "width:var(--w)",
            "block-size:var(--h)",
        ] {
            let raw = declarations(CascadeOrigin::Author, css);
            let layered: Vec<_> = raw
                .iter()
                .cloned()
                .map(|matched| LayeredMatchedDeclaration {
                    matched,
                    layer: Some(0),
                })
                .collect();
            for style in [
                resolve_matched_style(&parent, &raw),
                resolve_layered_matched_style(&parent, &layered),
            ] {
                assert!(
                    style.get("-internal-will-change-owner-uncertain").is_some(),
                    "{css}"
                );
                let child = resolve_matched_style(
                    &style,
                    &declarations(CascadeOrigin::Author, "will-change:inherit"),
                );
                assert!(
                    child.get("-internal-will-change-owner-uncertain").is_some(),
                    "{css}"
                );
            }
        }
    }

    #[test]
    fn will_change_owner_rejects_uncertified_parent_style() {
        let parent = ComputedStyle::from_pairs([("display", "block")]);
        let style = resolve_matched_style(
            &parent,
            &declarations(
                CascadeOrigin::Author,
                "will-change:transform;width:100px;height:80px",
            ),
        );
        assert!(style.get("-internal-will-change-owner-uncertain").is_some());
    }

    #[test]
    fn flex_variable_provenance_survives_matched_layers_and_inheritance() {
        let parent = ComputedStyle::default();
        for css in [
            "flex-grow:var(--x)",
            "flex-shrink:var(--x)",
            "flex-basis:var(--missing,1px)",
            "flex:var(--x)",
            "width:var(--x)",
            "inline-size:var(--x)",
            "min-block-size:var(--x)",
            "flex-direction:var(--x)",
            "align-items:var(--x)",
        ] {
            let raw = declarations(CascadeOrigin::Author, css);
            let layered: Vec<_> = raw
                .iter()
                .cloned()
                .map(|matched| LayeredMatchedDeclaration {
                    matched,
                    layer: Some(0),
                })
                .collect();
            for style in [
                resolve_matched_style(&parent, &raw),
                resolve_layered_matched_style(&parent, &layered),
            ] {
                assert!(
                    style.get("-internal-column-flex-variable").is_some(),
                    "{css}"
                );
                let child = resolve_matched_style(
                    &style,
                    &declarations(CascadeOrigin::Author, "flex-grow:inherit"),
                );
                assert!(
                    child.get("-internal-column-flex-variable").is_some(),
                    "{css}"
                );
            }
        }
    }
}

#[cfg(test)]
mod presented_origin_tests;
