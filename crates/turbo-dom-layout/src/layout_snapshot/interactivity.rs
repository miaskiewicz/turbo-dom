//! Per-element effective `disabled` / `inert` evidence for one [`LayoutSnapshot`].
//!
//! This is a bounded provenance seam: it returns the attribute-level rules the HTML
//! specification pins to each element (`inert` propagates to descendants; a modal
//! `<dialog>` makes every non-top-layer document element inert; `disabled` on
//! `<button>`, `<input>`, `<select>`, `<textarea>` and `<fieldset>` propagates to
//! form-associated descendants, except the first `<legend>` of a disabled fieldset).
//! It is not a full focus/tab-order/activation surface, performs no script work,
//! and does not consult live hit testing. A modal dialog is detected via the
//! host-set `-internal-top-layer` marker that boxgen places on top-layer elements
//! (set by `showModal()` in the live surface); `<dialog open>` without the top-layer
//! marker is a non-modal dialog and does not inert its siblings.

use std::collections::BTreeMap;

use crate::layout::value::display_of;
use crate::style::StyledElement;
use crate::{StyledNode, Tag};

use super::{SourceId, SourceIdentity};

/// Why a given source is marked inert for the snapshot. The `ancestor` /
/// `dialog` source ids are present only when the corresponding element is
/// itself in the snapshot identities; an unidentified ancestor still
/// propagates inertness but cannot be named back by id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum InertReason {
    /// The element itself carries the `inert` attribute.
    AttributeOnSelf,
    /// An ancestor element carries the `inert` attribute.
    PropagatedFromAncestor { ancestor: Option<SourceId> },
    /// A modal `<dialog>` is open and this element is not a descendant of any
    /// element in the document's top layer.
    OutsideModalDialog { dialog: Option<SourceId> },
}

/// Why a given source is marked disabled for the snapshot. The owner source
/// id follows the same rule as [`InertReason`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum DisabledReason {
    /// The form control itself carries the `disabled` attribute.
    AttributeOnSelf,
    /// An ancestor `<fieldset>` is disabled (and this element is not inside
    /// that fieldset's first `<legend>` child).
    PropagatedFromFieldset { fieldset: Option<SourceId> },
    /// An ancestor `<select>` or `<optgroup>` is disabled; the form-associated
    /// descendants are `<option>` and `<optgroup>` elements.
    PropagatedFromSelect { owner: Option<SourceId> },
}

/// Effective interactivity of one captured source. `inert` outranks `disabled`
/// when both apply: the HTML spec treats inert content as fully non-interactive,
/// which subsumes disabled-ness for the purpose of this seam.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "state", rename_all = "snake_case"))]
pub enum Interactivity {
    Interactive,
    Inert(InertReason),
    Disabled(DisabledReason),
}

impl Interactivity {
    #[must_use]
    pub fn is_interactive(self) -> bool {
        matches!(self, Interactivity::Interactive)
    }
    #[must_use]
    pub fn is_inert(self) -> bool {
        matches!(self, Interactivity::Inert(_))
    }
    #[must_use]
    pub fn is_disabled(self) -> bool {
        matches!(self, Interactivity::Disabled(_))
    }
}

/// Walk the styled forest and record every non-`Interactive` source. A source
/// absent from the map is `Interactive`.
///
/// Costs are linear in the styled forest's element count; the forest is already
/// visited by every other capture step, so this adds one pass under the shared
/// node budgets (`layout_snapshot::sources::prepare` validates identities).
pub(crate) fn capture(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
) -> BTreeMap<SourceId, Interactivity> {
    if identities.is_empty() {
        return BTreeMap::new();
    }
    let wanted: BTreeMap<Vec<usize>, SourceId> = identities
        .iter()
        .map(|identity| (identity.path.clone(), identity.id))
        .collect();
    let modal_dialog = find_top_layer_modal_dialog(styled, &wanted);
    let mut out = BTreeMap::new();
    let mut state = Ancestors::default();
    walk(
        styled,
        &mut Vec::new(),
        &wanted,
        &mut state,
        modal_dialog,
        &mut out,
    );
    out
}

#[derive(Default, Clone, Copy)]
struct Ancestors {
    /// Any ancestor carries `inert` (identified or not).
    inert_active: bool,
    /// Innermost identified ancestor carrying `inert`, for the reason payload.
    inert_ancestor: Option<SourceId>,
    /// Any ancestor is a disabled `<fieldset>` and we are not currently inside
    /// that fieldset's first `<legend>` child (identified or not).
    fieldset_active: bool,
    /// Innermost identified disabled `<fieldset>` ancestor, for the reason.
    fieldset_ancestor: Option<SourceId>,
    /// A `<select>` or `<optgroup>` ancestor is disabled (option-chain only).
    select_active: bool,
    /// Innermost identified disabled `<select>`/`<optgroup>` ancestor.
    select_ancestor: Option<SourceId>,
    /// `true` while we are inside a modal `<dialog>`'s top-layer subtree.
    inside_modal: bool,
}

fn walk(
    nodes: &[StyledNode],
    path: &mut Vec<usize>,
    wanted: &BTreeMap<Vec<usize>, SourceId>,
    state: &mut Ancestors,
    modal_dialog: Option<SourceId>,
    out: &mut BTreeMap<SourceId, Interactivity>,
) {
    for (index, node) in nodes.iter().enumerate() {
        path.push(index);
        visit(node, path, wanted, state, modal_dialog, out);
        path.pop();
    }
}

fn visit(
    node: &StyledNode,
    path: &mut Vec<usize>,
    wanted: &BTreeMap<Vec<usize>, SourceId>,
    state: &mut Ancestors,
    modal_dialog: Option<SourceId>,
    out: &mut BTreeMap<SourceId, Interactivity>,
) {
    let source = wanted.get(path).copied();
    match node {
        StyledNode::Element(element) => {
            visit_element(element, path, wanted, state, modal_dialog, out, source);
        }
        StyledNode::Text(_) => {
            if let Some(id) = source {
                record_source(
                    id,
                    state,
                    modal_dialog,
                    Flags {
                        inert_attr: false,
                        inside_modal: state.inside_modal,
                        disabled_on_self: false,
                        option_descendant: false,
                        form_associated: false,
                    },
                    out,
                );
            }
        }
    }
}

struct ElementTraits {
    inert_attr: bool,
    has_disabled_attr: bool,
    is_fieldset: bool,
    is_option_owner: bool,
    is_option_descendant: bool,
    is_form_associated: bool,
    is_modal_top_layer: bool,
}

fn classify_element(element: &StyledElement) -> ElementTraits {
    let is_modal_top_layer = is_tag(&element.tag, "dialog")
        && element
            .style
            .get("-internal-top-layer")
            .is_some_and(|value| !value.trim().is_empty())
        && display_of(&element.style) != crate::layout::value::Display::None;
    ElementTraits {
        inert_attr: has_boolean_attribute(element, "inert"),
        has_disabled_attr: has_boolean_attribute(element, "disabled"),
        is_fieldset: is_tag(&element.tag, "fieldset"),
        is_option_owner: is_tag(&element.tag, "select") || is_tag(&element.tag, "optgroup"),
        is_option_descendant: is_tag(&element.tag, "option") || is_tag(&element.tag, "optgroup"),
        is_form_associated: is_disable_bearing_element(&element.tag),
        is_modal_top_layer,
    }
}

fn apply_ancestor_updates(traits: &ElementTraits, source: Option<SourceId>, state: &mut Ancestors) {
    if traits.inert_attr {
        state.inert_active = true;
        state.inert_ancestor = state.inert_ancestor.or(source);
    }
    if traits.is_fieldset && traits.has_disabled_attr {
        state.fieldset_active = true;
        state.fieldset_ancestor = source.or(state.fieldset_ancestor);
    }
    if traits.is_option_owner && traits.has_disabled_attr {
        state.select_active = true;
        state.select_ancestor = source.or(state.select_ancestor);
    }
    if traits.is_modal_top_layer {
        state.inside_modal = true;
    }
}

fn visit_element(
    element: &StyledElement,
    path: &mut Vec<usize>,
    wanted: &BTreeMap<Vec<usize>, SourceId>,
    state: &mut Ancestors,
    modal_dialog: Option<SourceId>,
    out: &mut BTreeMap<SourceId, Interactivity>,
    source: Option<SourceId>,
) {
    let traits = classify_element(element);
    let effective_inside_modal = state.inside_modal || traits.is_modal_top_layer;

    if let Some(id) = source {
        record_source(
            id,
            state,
            modal_dialog,
            Flags {
                inert_attr: traits.inert_attr,
                inside_modal: effective_inside_modal,
                disabled_on_self: traits.has_disabled_attr && traits.is_form_associated,
                option_descendant: traits.is_option_descendant,
                form_associated: traits.is_form_associated,
            },
            out,
        );
    }

    let saved = *state;
    apply_ancestor_updates(&traits, source, state);
    walk_children(element, path, wanted, state, modal_dialog, out);
    *state = saved;
}

fn walk_children(
    element: &StyledElement,
    path: &mut Vec<usize>,
    wanted: &BTreeMap<Vec<usize>, SourceId>,
    state: &mut Ancestors,
    modal_dialog: Option<SourceId>,
    out: &mut BTreeMap<SourceId, Interactivity>,
) {
    // The first <legend> inside a disabled fieldset escapes fieldset propagation,
    // regardless of whether the fieldset is itself the one that opened the
    // propagation on this walk level (it may have been opened above, too; the
    // HTML rule is the FIRST <legend> child of the disabled fieldset ancestor).
    let legend_index = is_tag(&element.tag, "fieldset")
        .then(|| find_first_legend(element))
        .flatten();
    let escapes_fieldset = legend_index.is_some()
        && state.fieldset_active
        && has_boolean_attribute(element, "disabled");
    for (index, child) in element.children.iter().enumerate() {
        path.push(index);
        let saved_active = state.fieldset_active;
        let saved_source = state.fieldset_ancestor;
        if escapes_fieldset && Some(index) == legend_index {
            state.fieldset_active = false;
            state.fieldset_ancestor = None;
        }
        visit(child, path, wanted, state, modal_dialog, out);
        state.fieldset_active = saved_active;
        state.fieldset_ancestor = saved_source;
        path.pop();
    }
}

#[derive(Clone, Copy)]
struct Flags {
    inert_attr: bool,
    inside_modal: bool,
    disabled_on_self: bool,
    option_descendant: bool,
    form_associated: bool,
}

fn inert_verdict(
    state: &Ancestors,
    modal_dialog: Option<SourceId>,
    flags: Flags,
) -> Option<Interactivity> {
    if flags.inert_attr {
        return Some(Interactivity::Inert(InertReason::AttributeOnSelf));
    }
    if state.inert_active {
        return Some(Interactivity::Inert(InertReason::PropagatedFromAncestor {
            ancestor: state.inert_ancestor,
        }));
    }
    if modal_dialog.is_some() && !flags.inside_modal {
        return Some(Interactivity::Inert(InertReason::OutsideModalDialog {
            dialog: modal_dialog,
        }));
    }
    None
}

fn disabled_verdict(state: &Ancestors, flags: Flags) -> Option<Interactivity> {
    if flags.disabled_on_self {
        return Some(Interactivity::Disabled(DisabledReason::AttributeOnSelf));
    }
    if state.fieldset_active && flags.form_associated {
        return Some(Interactivity::Disabled(
            DisabledReason::PropagatedFromFieldset {
                fieldset: state.fieldset_ancestor,
            },
        ));
    }
    if flags.option_descendant && state.select_active {
        return Some(Interactivity::Disabled(
            DisabledReason::PropagatedFromSelect {
                owner: state.select_ancestor,
            },
        ));
    }
    None
}

fn verdict_for(
    state: &Ancestors,
    modal_dialog: Option<SourceId>,
    flags: Flags,
) -> Option<Interactivity> {
    // display:none sources remain in the inventory with `excluded_from_layout`;
    // we still report their effective interactivity so an embedder can mark them
    // outside the layout galley too. inert outranks disabled.
    inert_verdict(state, modal_dialog, flags).or_else(|| disabled_verdict(state, flags))
}

fn record_source(
    id: SourceId,
    state: &Ancestors,
    modal_dialog: Option<SourceId>,
    flags: Flags,
    out: &mut BTreeMap<SourceId, Interactivity>,
) {
    if let Some(v) = verdict_for(state, modal_dialog, flags) {
        out.insert(id, v);
    }
}

/// Scan one pass for a modal `<dialog>` captured in the identities, so we know
/// what to treat as inert siblings. Only top-layer dialogs count; the host sets
/// `-internal-top-layer` via `showModal()` (or layout's own `<dialog open>`
/// hoist). Non-modal `<dialog open>` is ignored.
fn find_top_layer_modal_dialog(
    styled: &[StyledNode],
    wanted: &BTreeMap<Vec<usize>, SourceId>,
) -> Option<SourceId> {
    fn walk(
        nodes: &[StyledNode],
        path: &mut Vec<usize>,
        wanted: &BTreeMap<Vec<usize>, SourceId>,
    ) -> Option<SourceId> {
        for (index, node) in nodes.iter().enumerate() {
            path.push(index);
            if let StyledNode::Element(element) = node {
                if is_tag(&element.tag, "dialog")
                    && element
                        .style
                        .get("-internal-top-layer")
                        .is_some_and(|value| !value.trim().is_empty())
                    && display_of(&element.style) != crate::layout::value::Display::None
                {
                    if let Some(id) = wanted.get(path) {
                        return Some(*id);
                    }
                }
                if let Some(found) = walk(&element.children, path, wanted) {
                    return Some(found);
                }
            }
            path.pop();
        }
        None
    }
    walk(styled, &mut Vec::new(), wanted)
}

fn has_boolean_attribute(element: &StyledElement, name: &str) -> bool {
    element
        .attrs
        .iter()
        .any(|attr| attr.name.eq_ignore_ascii_case(name))
}

fn is_tag(tag: &Tag, local_name: &str) -> bool {
    matches!(tag, Tag::Html(name) if name.eq_ignore_ascii_case(local_name))
}

fn is_disable_bearing_element(tag: &Tag) -> bool {
    is_disableable_form_control(tag) || is_tag(tag, "fieldset")
}

fn is_disableable_form_control(tag: &Tag) -> bool {
    const CONTROLS: &[&str] = &[
        "button", "input", "select", "textarea", "optgroup", "option",
    ];
    CONTROLS.iter().any(|name| is_tag(tag, name))
}

fn find_first_legend(element: &StyledElement) -> Option<usize> {
    element
        .children
        .iter()
        .enumerate()
        .find_map(|(index, child)| match child {
            StyledNode::Element(child_element) if is_tag(&child_element.tag, "legend") => {
                Some(index)
            }
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{ComputedStyle, StyledElement};
    use crate::tag::Attr;
    use crate::Tag;

    fn element(local: &str, attrs: &[(&str, &str)], children: Vec<StyledNode>) -> StyledNode {
        StyledNode::Element(StyledElement {
            tag: Tag::Html(local.to_string()),
            attrs: attrs
                .iter()
                .map(|(name, value)| Attr {
                    name: (*name).to_string(),
                    value: (*value).to_string(),
                })
                .collect(),
            style: ComputedStyle::from_pairs(std::iter::empty::<(&str, &str)>()),
            children,
            source: None,
        })
    }

    fn element_with_style(
        local: &str,
        attrs: &[(&str, &str)],
        style: &[(&str, &str)],
        children: Vec<StyledNode>,
    ) -> StyledNode {
        StyledNode::Element(StyledElement {
            tag: Tag::Html(local.to_string()),
            attrs: attrs
                .iter()
                .map(|(name, value)| Attr {
                    name: (*name).to_string(),
                    value: (*value).to_string(),
                })
                .collect(),
            style: ComputedStyle::from_pairs(style.iter().copied()),
            children,
            source: None,
        })
    }

    fn id_at(path: &[usize], id: u64) -> SourceIdentity {
        SourceIdentity {
            id: SourceId(id),
            path: path.to_vec(),
        }
    }

    #[test]
    fn element_with_inert_attribute_is_inert_on_self() {
        let tree = vec![element("div", &[("inert", "")], vec![])];
        let ids = vec![id_at(&[0], 1)];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(Interactivity::Inert(InertReason::AttributeOnSelf))
        );
    }

    #[test]
    fn inert_propagates_to_descendants() {
        let tree = vec![element(
            "section",
            &[("inert", "")],
            vec![element(
                "button",
                &[],
                vec![StyledNode::Text(crate::StyledText {
                    text: "x".into(),
                    source: None,
                })],
            )],
        )];
        let ids = vec![id_at(&[0], 1), id_at(&[0, 0], 2), id_at(&[0, 0, 0], 3)];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(Interactivity::Inert(InertReason::AttributeOnSelf))
        );
        assert_eq!(
            map.get(&SourceId(2)).copied(),
            Some(Interactivity::Inert(InertReason::PropagatedFromAncestor {
                ancestor: Some(SourceId(1)),
            }))
        );
        // Text descendant also reports inert.
        assert_eq!(
            map.get(&SourceId(3)).copied(),
            Some(Interactivity::Inert(InertReason::PropagatedFromAncestor {
                ancestor: Some(SourceId(1)),
            }))
        );
    }

    #[test]
    fn disabled_button_is_disabled_on_self() {
        let tree = vec![element("button", &[("disabled", "")], vec![])];
        let ids = vec![id_at(&[0], 1)];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(Interactivity::Disabled(DisabledReason::AttributeOnSelf))
        );
    }

    #[test]
    fn disabled_attribute_on_non_form_element_is_ignored() {
        let tree = vec![element("div", &[("disabled", "")], vec![])];
        let ids = vec![id_at(&[0], 1)];
        let map = capture(&tree, &ids);
        assert_eq!(map.get(&SourceId(1)), None);
    }

    #[test]
    fn disabled_fieldset_propagates_to_form_descendants_except_legend_controls() {
        let tree = vec![element(
            "fieldset",
            &[("disabled", "")],
            vec![
                element("legend", &[], vec![element("button", &[], vec![])]),
                element("input", &[], vec![]),
                element("div", &[], vec![element("select", &[], vec![])]),
            ],
        )];
        let ids = vec![
            id_at(&[0], 1),       // fieldset
            id_at(&[0, 0], 2),    // legend
            id_at(&[0, 0, 0], 3), // button inside legend
            id_at(&[0, 1], 4),    // input outside legend
            id_at(&[0, 2, 0], 5), // nested select
        ];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(Interactivity::Disabled(DisabledReason::AttributeOnSelf))
        );
        // Inside the first legend, the control is NOT disabled by the fieldset.
        assert_eq!(map.get(&SourceId(3)), None);
        // Outside the legend, form descendants are disabled.
        assert_eq!(
            map.get(&SourceId(4)).copied(),
            Some(Interactivity::Disabled(
                DisabledReason::PropagatedFromFieldset {
                    fieldset: Some(SourceId(1)),
                }
            ))
        );
        assert_eq!(
            map.get(&SourceId(5)).copied(),
            Some(Interactivity::Disabled(
                DisabledReason::PropagatedFromFieldset {
                    fieldset: Some(SourceId(1)),
                }
            ))
        );
    }

    #[test]
    fn modal_dialog_inerts_siblings_but_not_itself_or_descendants() {
        let tree = vec![
            element("header", &[], vec![]),
            element_with_style(
                "dialog",
                &[("open", "")],
                &[("-internal-top-layer", "native")],
                vec![element("button", &[], vec![])],
            ),
            element("footer", &[], vec![]),
        ];
        let ids = vec![
            id_at(&[0], 1),
            id_at(&[1], 2),
            id_at(&[1, 0], 3),
            id_at(&[2], 4),
        ];
        let map = capture(&tree, &ids);
        // Dialog itself is inside the top layer -> interactive (not outside).
        assert_eq!(map.get(&SourceId(2)), None);
        assert_eq!(map.get(&SourceId(3)), None);
        // Siblings outside the dialog's top-layer subtree are inert.
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(Interactivity::Inert(InertReason::OutsideModalDialog {
                dialog: Some(SourceId(2)),
            }))
        );
        assert_eq!(
            map.get(&SourceId(4)).copied(),
            Some(Interactivity::Inert(InertReason::OutsideModalDialog {
                dialog: Some(SourceId(2)),
            }))
        );
    }

    #[test]
    fn non_modal_dialog_does_not_inert_siblings() {
        let tree = vec![
            element("header", &[], vec![]),
            element("dialog", &[("open", "")], vec![]),
        ];
        let ids = vec![id_at(&[0], 1), id_at(&[1], 2)];
        let map = capture(&tree, &ids);
        assert_eq!(map.get(&SourceId(1)), None);
        assert_eq!(map.get(&SourceId(2)), None);
    }

    #[test]
    fn inert_outranks_disabled_even_with_unidentified_ancestor() {
        let tree = vec![element(
            "div",
            &[("inert", "")],
            vec![element("button", &[("disabled", "")], vec![])],
        )];
        let ids = vec![id_at(&[0, 0], 1)];
        let map = capture(&tree, &ids);
        // Ancestor is not in identities -> ancestor field is None, but inert still
        // propagates, and outranks the self-disabled attribute.
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(Interactivity::Inert(InertReason::PropagatedFromAncestor {
                ancestor: None,
            }))
        );
    }

    #[test]
    fn inert_with_identified_ancestor_carries_ancestor_id() {
        let tree = vec![element(
            "div",
            &[("inert", "")],
            vec![element("button", &[], vec![])],
        )];
        let ids = vec![id_at(&[0], 99), id_at(&[0, 0], 1)];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(Interactivity::Inert(InertReason::PropagatedFromAncestor {
                ancestor: Some(SourceId(99)),
            }))
        );
    }

    #[test]
    fn empty_identities_returns_empty_map() {
        let tree = vec![element(
            "div",
            &[("inert", "")],
            vec![element("button", &[("disabled", "")], vec![])],
        )];
        let map = capture(&tree, &[]);
        assert!(map.is_empty());
    }

    #[test]
    fn display_none_modal_dialog_does_not_inert_siblings() {
        let tree = vec![
            element("header", &[], vec![]),
            element_with_style(
                "dialog",
                &[("open", "")],
                &[("-internal-top-layer", "native"), ("display", "none")],
                vec![],
            ),
        ];
        let ids = vec![id_at(&[0], 1), id_at(&[1], 2)];
        let map = capture(&tree, &ids);
        assert_eq!(map.get(&SourceId(1)), None);
        assert_eq!(map.get(&SourceId(2)), None);
    }

    #[test]
    fn disabled_select_propagates_to_optgroup_and_option_only() {
        let tree = vec![element(
            "select",
            &[("disabled", "")],
            vec![
                element("optgroup", &[], vec![element("option", &[], vec![])]),
                element("div", &[], vec![element("button", &[], vec![])]),
            ],
        )];
        let ids = vec![
            id_at(&[0], 1),       // select
            id_at(&[0, 0], 2),    // optgroup
            id_at(&[0, 0, 0], 3), // option
            id_at(&[0, 1, 0], 4), // unrelated button inside select
        ];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(Interactivity::Disabled(DisabledReason::AttributeOnSelf))
        );
        assert_eq!(
            map.get(&SourceId(2)).copied(),
            Some(Interactivity::Disabled(
                DisabledReason::PropagatedFromSelect {
                    owner: Some(SourceId(1)),
                }
            ))
        );
        assert_eq!(
            map.get(&SourceId(3)).copied(),
            Some(Interactivity::Disabled(
                DisabledReason::PropagatedFromSelect {
                    owner: Some(SourceId(1)),
                }
            ))
        );
        // A non-option/optgroup descendant of a <select disabled> is not touched
        // by option-chain propagation.
        assert_eq!(map.get(&SourceId(4)), None);
    }

    #[test]
    fn disabled_optgroup_propagates_to_its_options() {
        let tree = vec![element(
            "select",
            &[],
            vec![element(
                "optgroup",
                &[("disabled", "")],
                vec![element("option", &[], vec![])],
            )],
        )];
        let ids = vec![id_at(&[0, 0], 1), id_at(&[0, 0, 0], 2)];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(Interactivity::Disabled(DisabledReason::AttributeOnSelf))
        );
        assert_eq!(
            map.get(&SourceId(2)).copied(),
            Some(Interactivity::Disabled(
                DisabledReason::PropagatedFromSelect {
                    owner: Some(SourceId(1)),
                }
            ))
        );
    }

    #[test]
    fn interactivity_predicates() {
        assert!(Interactivity::Interactive.is_interactive());
        assert!(!Interactivity::Interactive.is_inert());
        assert!(!Interactivity::Interactive.is_disabled());
        let inert = Interactivity::Inert(InertReason::AttributeOnSelf);
        assert!(!inert.is_interactive());
        assert!(inert.is_inert());
        assert!(!inert.is_disabled());
        let disabled = Interactivity::Disabled(DisabledReason::AttributeOnSelf);
        assert!(!disabled.is_interactive());
        assert!(!disabled.is_inert());
        assert!(disabled.is_disabled());
    }
}
