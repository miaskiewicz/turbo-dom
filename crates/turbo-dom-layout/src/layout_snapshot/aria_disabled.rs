//! Per-element effective `aria-disabled` evidence for one [`LayoutSnapshot`].
//!
//! This is a bounded provenance seam: it reports the nearest-ancestor-or-self
//! `aria-disabled` value for every captured source, matching Chrome 158's
//! DOM-level rule. `aria-disabled="true"` on the element itself yields
//! [`AriaDisabled::DisabledSelf`]; a `"true"` value on an ancestor (with no
//! closer element setting the attribute) yields
//! [`AriaDisabled::DisabledPropagated`] and names that ancestor's `SourceId`
//! when it is itself identified. `aria-disabled="false"` on any element
//! reinstates its subtree (acts as a false-reset for nested descendants). Any
//! other value is treated like a missing attribute per ARIA 1.3 §5.2.2 (the
//! attribute is enumerated with a default of `undefined`, which the
//! accessibility tree treats as absent).
//!
//! Unlike [`super::aria::AriaHidden`], an `aria-disabled` subtree is NOT
//! removed from the accessibility tree: the descendants stay perceivable and
//! this seam does no AX-tree work, focus scoring, or hit testing. The native
//! HTML `disabled` attribute is also out of scope here — it lives on the
//! [`super::interactivity`] interactivity map as [`super::DisabledReason`];
//! this module reports only the ARIA attribute.
//!
//! Costs are linear in the styled forest's element count under the shared
//! `MAX_NODES` budget.

use std::collections::BTreeMap;

use crate::style::StyledElement;
use crate::StyledNode;

use super::{SourceId, SourceIdentity};

/// Effective `aria-disabled` state for one captured source.
///
/// A source absent from the snapshot's map is [`AriaDisabled::Enabled`]. The
/// `ancestor` id of [`AriaDisabled::DisabledPropagated`] is present only when
/// the nearest-ancestor element bearing `aria-disabled="true"` is itself
/// captured in the snapshot identities; an unidentified ancestor still
/// propagates disabledness but cannot be named back by id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "state", rename_all = "snake_case"))]
pub enum AriaDisabled {
    /// Neither the element nor any closer ancestor sets `aria-disabled="true"`.
    Enabled,
    /// The element itself carries `aria-disabled="true"` and is the nearest
    /// such owner (no descendant reset above it reopened the subtree).
    DisabledSelf,
    /// An ancestor carries `aria-disabled="true"` and no closer element reset
    /// the state via `aria-disabled="false"`.
    DisabledPropagated { ancestor: Option<SourceId> },
}

impl AriaDisabled {
    #[must_use]
    pub fn is_enabled(self) -> bool {
        matches!(self, AriaDisabled::Enabled)
    }
    #[must_use]
    pub fn is_disabled(self) -> bool {
        matches!(
            self,
            AriaDisabled::DisabledSelf | AriaDisabled::DisabledPropagated { .. }
        )
    }
}

/// Walk the styled forest and record every non-`Enabled` source. A source
/// absent from the map is `Enabled`.
pub(crate) fn capture(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
) -> BTreeMap<SourceId, AriaDisabled> {
    if identities.is_empty() {
        return BTreeMap::new();
    }
    let wanted: BTreeMap<Vec<usize>, SourceId> = identities
        .iter()
        .map(|identity| (identity.path.clone(), identity.id))
        .collect();
    let mut out = BTreeMap::new();
    let mut state = State::default();
    walk(styled, &mut Vec::new(), &wanted, &mut state, &mut out);
    out
}

#[derive(Default, Clone, Copy)]
struct State {
    /// `true` while the nearest aria-disabled-bearing ancestor is `"true"`;
    /// `false` when the nearest is `"false"` or when no ancestor has set the
    /// attribute. The matching `ancestor` is set alongside it; a `None`
    /// ancestor means the innermost disabled element is itself unidentified.
    disabled: bool,
    ancestor: Option<SourceId>,
}

fn walk(
    nodes: &[StyledNode],
    path: &mut Vec<usize>,
    wanted: &BTreeMap<Vec<usize>, SourceId>,
    state: &mut State,
    out: &mut BTreeMap<SourceId, AriaDisabled>,
) {
    for (index, node) in nodes.iter().enumerate() {
        path.push(index);
        visit(node, path, wanted, state, out);
        path.pop();
    }
}

fn visit(
    node: &StyledNode,
    path: &mut Vec<usize>,
    wanted: &BTreeMap<Vec<usize>, SourceId>,
    state: &mut State,
    out: &mut BTreeMap<SourceId, AriaDisabled>,
) {
    let source = wanted.get(path).copied();
    match node {
        StyledNode::Element(element) => {
            let attr = aria_disabled_of(element);
            let saved = *state;
            let self_disabled = matches!(attr, Some(AttrValue::True));
            let self_reset = matches!(attr, Some(AttrValue::False));
            if self_disabled {
                state.disabled = true;
                state.ancestor = source.or(saved.ancestor);
            } else if self_reset {
                state.disabled = false;
                state.ancestor = None;
            }
            if let Some(id) = source {
                record(id, state, self_disabled, out);
            }
            walk(&element.children, path, wanted, state, out);
            *state = saved;
        }
        StyledNode::Text(_) => {
            if let Some(id) = source {
                record(id, state, false, out);
            }
        }
    }
}

fn record(
    id: SourceId,
    state: &State,
    self_disabled: bool,
    out: &mut BTreeMap<SourceId, AriaDisabled>,
) {
    let verdict = if self_disabled {
        AriaDisabled::DisabledSelf
    } else if state.disabled {
        AriaDisabled::DisabledPropagated {
            ancestor: state.ancestor,
        }
    } else {
        return;
    };
    out.insert(id, verdict);
}

#[derive(Clone, Copy)]
enum AttrValue {
    True,
    False,
}

fn aria_disabled_of(element: &StyledElement) -> Option<AttrValue> {
    element
        .attrs
        .iter()
        .find(|attr| attr.name.eq_ignore_ascii_case("aria-disabled"))
        .and_then(|attr| {
            let trimmed = attr.value.trim();
            if trimmed.eq_ignore_ascii_case("true") {
                Some(AttrValue::True)
            } else if trimmed.eq_ignore_ascii_case("false") {
                Some(AttrValue::False)
            } else {
                // Any other value (empty, "yes", "foo") is `undefined` per
                // ARIA 1.3: treat as unset.
                None
            }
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

    fn id_at(path: &[usize], id: u64) -> SourceIdentity {
        SourceIdentity {
            id: SourceId(id),
            path: path.to_vec(),
        }
    }

    #[test]
    fn self_aria_disabled_true_is_disabled() {
        let tree = vec![element("button", &[("aria-disabled", "true")], vec![])];
        let ids = vec![id_at(&[0], 1)];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(AriaDisabled::DisabledSelf)
        );
    }

    #[test]
    fn self_aria_disabled_false_is_enabled() {
        let tree = vec![element("button", &[("aria-disabled", "false")], vec![])];
        let ids = vec![id_at(&[0], 1)];
        let map = capture(&tree, &ids);
        assert_eq!(map.get(&SourceId(1)), None);
    }

    #[test]
    fn missing_attribute_is_enabled() {
        let tree = vec![element("button", &[], vec![])];
        let ids = vec![id_at(&[0], 1)];
        assert_eq!(capture(&tree, &ids).get(&SourceId(1)), None);
    }

    #[test]
    fn unknown_value_is_enabled() {
        let tree = vec![element("button", &[("aria-disabled", "yes")], vec![])];
        let ids = vec![id_at(&[0], 1)];
        assert_eq!(capture(&tree, &ids).get(&SourceId(1)), None);
    }

    #[test]
    fn ancestor_propagates_to_descendant() {
        let tree = vec![element(
            "section",
            &[("aria-disabled", "true")],
            vec![element("button", &[], vec![])],
        )];
        let ids = vec![id_at(&[0], 1), id_at(&[0, 0], 2)];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(AriaDisabled::DisabledSelf)
        );
        assert_eq!(
            map.get(&SourceId(2)).copied(),
            Some(AriaDisabled::DisabledPropagated {
                ancestor: Some(SourceId(1)),
            })
        );
    }

    #[test]
    fn unidentified_ancestor_still_propagates() {
        let tree = vec![element(
            "section",
            &[("aria-disabled", "true")],
            vec![element("button", &[], vec![])],
        )];
        // Only identify the descendant.
        let ids = vec![id_at(&[0, 0], 2)];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(2)).copied(),
            Some(AriaDisabled::DisabledPropagated { ancestor: None })
        );
    }

    #[test]
    fn middle_false_resets_subtree() {
        let tree = vec![element(
            "section",
            &[("aria-disabled", "true")],
            vec![element(
                "div",
                &[("aria-disabled", "false")],
                vec![element("button", &[], vec![])],
            )],
        )];
        let ids = vec![id_at(&[0], 1), id_at(&[0, 0], 2), id_at(&[0, 0, 0], 3)];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(AriaDisabled::DisabledSelf)
        );
        assert_eq!(map.get(&SourceId(2)), None);
        assert_eq!(map.get(&SourceId(3)), None);
    }

    #[test]
    fn leaf_false_under_disabled_ancestor_is_enabled() {
        let tree = vec![element(
            "section",
            &[("aria-disabled", "true")],
            vec![element("button", &[("aria-disabled", "false")], vec![])],
        )];
        let ids = vec![id_at(&[0], 1), id_at(&[0, 0], 2)];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(AriaDisabled::DisabledSelf)
        );
        assert_eq!(map.get(&SourceId(2)), None);
    }

    #[test]
    fn deep_propagation_names_innermost_true_ancestor() {
        // Outer true, inner true, two levels deeper: the DisabledPropagated
        // owner names the INNERMOST true ancestor (the first one encountered
        // on the walk down to the descendant).
        let tree = vec![element(
            "outer",
            &[("aria-disabled", "true")],
            vec![element(
                "inner",
                &[("aria-disabled", "true")],
                vec![element("leaf", &[], vec![])],
            )],
        )];
        let ids = vec![id_at(&[0], 1), id_at(&[0, 0], 2), id_at(&[0, 0, 0], 3)];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(AriaDisabled::DisabledSelf)
        );
        assert_eq!(
            map.get(&SourceId(2)).copied(),
            Some(AriaDisabled::DisabledSelf)
        );
        assert_eq!(
            map.get(&SourceId(3)).copied(),
            Some(AriaDisabled::DisabledPropagated {
                ancestor: Some(SourceId(2)),
            })
        );
    }

    #[test]
    fn text_descendants_report_propagation() {
        let tree = vec![element(
            "section",
            &[("aria-disabled", "true")],
            vec![StyledNode::Text(crate::StyledText {
                text: "x".into(),
                source: None,
            })],
        )];
        let ids = vec![id_at(&[0], 1), id_at(&[0, 0], 2)];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(AriaDisabled::DisabledSelf)
        );
        assert_eq!(
            map.get(&SourceId(2)).copied(),
            Some(AriaDisabled::DisabledPropagated {
                ancestor: Some(SourceId(1)),
            })
        );
    }

    #[test]
    fn predicates_cover_every_variant() {
        assert!(AriaDisabled::Enabled.is_enabled());
        assert!(!AriaDisabled::Enabled.is_disabled());
        assert!(!AriaDisabled::DisabledSelf.is_enabled());
        assert!(AriaDisabled::DisabledSelf.is_disabled());
        let p = AriaDisabled::DisabledPropagated { ancestor: None };
        assert!(!p.is_enabled());
        assert!(p.is_disabled());
    }

    #[test]
    fn empty_identities_returns_empty_map() {
        let tree = vec![element("button", &[("aria-disabled", "true")], vec![])];
        assert!(capture(&tree, &[]).is_empty());
    }

    #[test]
    fn name_is_case_insensitive() {
        let tree = vec![element("button", &[("ARIA-Disabled", "TRUE")], vec![])];
        let ids = vec![id_at(&[0], 1)];
        assert_eq!(
            capture(&tree, &ids).get(&SourceId(1)).copied(),
            Some(AriaDisabled::DisabledSelf),
        );
    }

    #[test]
    fn value_trims_whitespace() {
        let tree = vec![element("button", &[("aria-disabled", "  true  ")], vec![])];
        let ids = vec![id_at(&[0], 1)];
        assert_eq!(
            capture(&tree, &ids).get(&SourceId(1)).copied(),
            Some(AriaDisabled::DisabledSelf),
        );
    }

    #[test]
    fn group_role_still_propagates() {
        // ARIA's DOM-level rule doesn't special-case container roles: the
        // nearest-ancestor-or-self with aria-disabled=true wins regardless of
        // `role`. (Chrome's AX tree may vary — the fixture records both.)
        let tree = vec![element(
            "div",
            &[("role", "group"), ("aria-disabled", "true")],
            vec![
                element("button", &[], vec![]),
                element("button", &[], vec![]),
            ],
        )];
        let ids = vec![id_at(&[0], 1), id_at(&[0, 0], 2), id_at(&[0, 1], 3)];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(1)).copied(),
            Some(AriaDisabled::DisabledSelf)
        );
        assert_eq!(
            map.get(&SourceId(2)).copied(),
            Some(AriaDisabled::DisabledPropagated {
                ancestor: Some(SourceId(1)),
            })
        );
        assert_eq!(
            map.get(&SourceId(3)).copied(),
            Some(AriaDisabled::DisabledPropagated {
                ancestor: Some(SourceId(1)),
            })
        );
    }

    #[test]
    fn html_disabled_attribute_is_out_of_scope() {
        // The native HTML `disabled` attribute is a separate seam
        // (interactivity::DisabledReason). This capture reports only
        // `aria-disabled`.
        let tree = vec![element(
            "fieldset",
            &[("disabled", "")],
            vec![element("button", &[], vec![])],
        )];
        let ids = vec![id_at(&[0], 1), id_at(&[0, 0], 2)];
        let map = capture(&tree, &ids);
        assert_eq!(map.get(&SourceId(1)), None);
        assert_eq!(map.get(&SourceId(2)), None);
    }
}
