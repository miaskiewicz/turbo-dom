//! Per-element effective `aria-hidden` evidence for one [`LayoutSnapshot`].
//!
//! This is a bounded provenance seam: it reports the nearest-ancestor-or-self
//! `aria-hidden` value for every captured source, matching Chrome 158's
//! DOM-level rule. `aria-hidden="true"` on the element itself yields
//! [`AriaHidden::Hidden`]; a `"true"` value on an ancestor (with no closer
//! element setting the attribute) yields [`AriaHidden::HiddenPropagated`]
//! and names that ancestor's `SourceId` when it is itself identified.
//! `aria-hidden="false"` on any element reinstates its subtree (acts as a
//! false-reset for nested descendants). Any other value is treated like a
//! missing attribute per ARIA 1.3 §5.2.2 (the attribute is enumerated with a
//! default of `undefined`, which the accessibility tree treats as absent).
//!
//! This seam does no accessibility-tree construction, focus work, or hit
//! testing. Chrome's own AX tree is stricter than the DOM rule — once an
//! ancestor hides a subtree, descendants with `aria-hidden="false"` still
//! carry `ignoredReasons: ["ariaHiddenSubtree"]` in `getFullAXTree`. The
//! fixture records both the DOM-derived state (what this seam matches) and
//! the AX observation side by side so the divergence stays visible.
//!
//! Costs are linear in the styled forest's element count under the shared
//! `MAX_NODES` budget.

use std::collections::BTreeMap;

use crate::style::StyledElement;
use crate::StyledNode;

use super::{SourceId, SourceIdentity};

/// Effective `aria-hidden` state for one captured source.
///
/// A source absent from the snapshot's map is [`AriaHidden::Visible`]. The
/// `ancestor` id of [`AriaHidden::HiddenPropagated`] is present only when the
/// nearest-ancestor element bearing `aria-hidden="true"` is itself captured
/// in the snapshot identities; an unidentified ancestor still propagates
/// hiddenness but cannot be named back by id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "state", rename_all = "snake_case"))]
pub enum AriaHidden {
    /// Neither the element nor any closer ancestor sets `aria-hidden="true"`.
    Visible,
    /// The element itself carries `aria-hidden="true"` and is the nearest
    /// such owner (no descendant reset above it reopened the subtree).
    Hidden,
    /// An ancestor carries `aria-hidden="true"` and no closer element reset
    /// the state via `aria-hidden="false"`.
    HiddenPropagated { ancestor: Option<SourceId> },
}

impl AriaHidden {
    #[must_use]
    pub fn is_visible(self) -> bool {
        matches!(self, AriaHidden::Visible)
    }
    #[must_use]
    pub fn is_hidden(self) -> bool {
        matches!(
            self,
            AriaHidden::Hidden | AriaHidden::HiddenPropagated { .. }
        )
    }
}

/// Walk the styled forest and record every non-`Visible` source. A source
/// absent from the map is `Visible`.
pub(crate) fn capture(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
) -> BTreeMap<SourceId, AriaHidden> {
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
    /// `true` while the nearest aria-hidden-bearing ancestor is `"true"`;
    /// `false` when the nearest is `"false"` or when no ancestor has set the
    /// attribute. The matching `ancestor` is set alongside it; a `None`
    /// ancestor means the innermost hidden element is itself unidentified.
    hidden: bool,
    ancestor: Option<SourceId>,
}

fn walk(
    nodes: &[StyledNode],
    path: &mut Vec<usize>,
    wanted: &BTreeMap<Vec<usize>, SourceId>,
    state: &mut State,
    out: &mut BTreeMap<SourceId, AriaHidden>,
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
    out: &mut BTreeMap<SourceId, AriaHidden>,
) {
    let source = wanted.get(path).copied();
    match node {
        StyledNode::Element(element) => {
            let attr = aria_hidden_of(element);
            let saved = *state;
            let self_hidden = matches!(attr, Some(AttrValue::True));
            let self_reset = matches!(attr, Some(AttrValue::False));
            if self_hidden {
                state.hidden = true;
                state.ancestor = source.or(saved.ancestor);
            } else if self_reset {
                state.hidden = false;
                state.ancestor = None;
            }
            if let Some(id) = source {
                record(id, state, self_hidden, out);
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
    self_hidden: bool,
    out: &mut BTreeMap<SourceId, AriaHidden>,
) {
    let verdict = if self_hidden {
        AriaHidden::Hidden
    } else if state.hidden {
        AriaHidden::HiddenPropagated {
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

fn aria_hidden_of(element: &StyledElement) -> Option<AttrValue> {
    element
        .attrs
        .iter()
        .find(|attr| attr.name.eq_ignore_ascii_case("aria-hidden"))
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
    fn self_aria_hidden_true_is_hidden() {
        let tree = vec![element("div", &[("aria-hidden", "true")], vec![])];
        let ids = vec![id_at(&[0], 1)];
        let map = capture(&tree, &ids);
        assert_eq!(map.get(&SourceId(1)).copied(), Some(AriaHidden::Hidden));
    }

    #[test]
    fn self_aria_hidden_false_is_visible() {
        let tree = vec![element("div", &[("aria-hidden", "false")], vec![])];
        let ids = vec![id_at(&[0], 1)];
        let map = capture(&tree, &ids);
        assert_eq!(map.get(&SourceId(1)), None);
    }

    #[test]
    fn missing_attribute_is_visible() {
        let tree = vec![element("div", &[], vec![])];
        let ids = vec![id_at(&[0], 1)];
        assert_eq!(capture(&tree, &ids).get(&SourceId(1)), None);
    }

    #[test]
    fn unknown_value_is_visible() {
        let tree = vec![element("div", &[("aria-hidden", "yes")], vec![])];
        let ids = vec![id_at(&[0], 1)];
        assert_eq!(capture(&tree, &ids).get(&SourceId(1)), None);
    }

    #[test]
    fn ancestor_propagates_to_descendant() {
        let tree = vec![element(
            "section",
            &[("aria-hidden", "true")],
            vec![element("button", &[], vec![])],
        )];
        let ids = vec![id_at(&[0], 1), id_at(&[0, 0], 2)];
        let map = capture(&tree, &ids);
        assert_eq!(map.get(&SourceId(1)).copied(), Some(AriaHidden::Hidden));
        assert_eq!(
            map.get(&SourceId(2)).copied(),
            Some(AriaHidden::HiddenPropagated {
                ancestor: Some(SourceId(1)),
            })
        );
    }

    #[test]
    fn unidentified_ancestor_still_propagates() {
        let tree = vec![element(
            "section",
            &[("aria-hidden", "true")],
            vec![element("button", &[], vec![])],
        )];
        // Only identify the descendant.
        let ids = vec![id_at(&[0, 0], 2)];
        let map = capture(&tree, &ids);
        assert_eq!(
            map.get(&SourceId(2)).copied(),
            Some(AriaHidden::HiddenPropagated { ancestor: None })
        );
    }

    #[test]
    fn middle_false_resets_subtree() {
        let tree = vec![element(
            "section",
            &[("aria-hidden", "true")],
            vec![element(
                "div",
                &[("aria-hidden", "false")],
                vec![element("button", &[], vec![])],
            )],
        )];
        let ids = vec![id_at(&[0], 1), id_at(&[0, 0], 2), id_at(&[0, 0, 0], 3)];
        let map = capture(&tree, &ids);
        assert_eq!(map.get(&SourceId(1)).copied(), Some(AriaHidden::Hidden));
        assert_eq!(map.get(&SourceId(2)), None);
        assert_eq!(map.get(&SourceId(3)), None);
    }

    #[test]
    fn leaf_false_under_hidden_ancestor_is_visible() {
        let tree = vec![element(
            "section",
            &[("aria-hidden", "true")],
            vec![element("button", &[("aria-hidden", "false")], vec![])],
        )];
        let ids = vec![id_at(&[0], 1), id_at(&[0, 0], 2)];
        let map = capture(&tree, &ids);
        assert_eq!(map.get(&SourceId(1)).copied(), Some(AriaHidden::Hidden));
        assert_eq!(map.get(&SourceId(2)), None);
    }

    #[test]
    fn deep_propagation_names_innermost_true_ancestor() {
        // Outer true, inner true, two levels deeper: the HiddenPropagated
        // owner names the INNERMOST true ancestor (the first one encountered
        // on the walk down to the descendant).
        let tree = vec![element(
            "outer",
            &[("aria-hidden", "true")],
            vec![element(
                "inner",
                &[("aria-hidden", "true")],
                vec![element("leaf", &[], vec![])],
            )],
        )];
        let ids = vec![id_at(&[0], 1), id_at(&[0, 0], 2), id_at(&[0, 0, 0], 3)];
        let map = capture(&tree, &ids);
        assert_eq!(map.get(&SourceId(1)).copied(), Some(AriaHidden::Hidden));
        assert_eq!(map.get(&SourceId(2)).copied(), Some(AriaHidden::Hidden));
        assert_eq!(
            map.get(&SourceId(3)).copied(),
            Some(AriaHidden::HiddenPropagated {
                ancestor: Some(SourceId(2)),
            })
        );
    }

    #[test]
    fn text_descendants_report_propagation() {
        let tree = vec![element(
            "section",
            &[("aria-hidden", "true")],
            vec![StyledNode::Text(crate::StyledText {
                text: "x".into(),
                source: None,
            })],
        )];
        let ids = vec![id_at(&[0], 1), id_at(&[0, 0], 2)];
        let map = capture(&tree, &ids);
        assert_eq!(map.get(&SourceId(1)).copied(), Some(AriaHidden::Hidden));
        assert_eq!(
            map.get(&SourceId(2)).copied(),
            Some(AriaHidden::HiddenPropagated {
                ancestor: Some(SourceId(1)),
            })
        );
    }

    #[test]
    fn predicates_cover_every_variant() {
        assert!(AriaHidden::Visible.is_visible());
        assert!(!AriaHidden::Visible.is_hidden());
        assert!(!AriaHidden::Hidden.is_visible());
        assert!(AriaHidden::Hidden.is_hidden());
        let p = AriaHidden::HiddenPropagated { ancestor: None };
        assert!(!p.is_visible());
        assert!(p.is_hidden());
    }

    #[test]
    fn empty_identities_returns_empty_map() {
        let tree = vec![element("div", &[("aria-hidden", "true")], vec![])];
        assert!(capture(&tree, &[]).is_empty());
    }

    #[test]
    fn name_is_case_insensitive() {
        let tree = vec![element("div", &[("ARIA-Hidden", "TRUE")], vec![])];
        let ids = vec![id_at(&[0], 1)];
        assert_eq!(
            capture(&tree, &ids).get(&SourceId(1)).copied(),
            Some(AriaHidden::Hidden)
        );
    }

    #[test]
    fn value_trims_whitespace() {
        let tree = vec![element("div", &[("aria-hidden", "  true  ")], vec![])];
        let ids = vec![id_at(&[0], 1)];
        assert_eq!(
            capture(&tree, &ids).get(&SourceId(1)).copied(),
            Some(AriaHidden::Hidden)
        );
    }
}
