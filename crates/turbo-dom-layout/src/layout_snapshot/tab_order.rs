//! Chrome 158 sequential focus navigation order for one [`LayoutSnapshot`]
//! (miaskiewicz/turbo-dom#670).
//!
//! This is a bounded provenance seam, not a focus engine: it reports which of
//! the captured sources would be visited in order by `Tab`/`Shift-Tab` in a
//! headless Chrome 158 under the HTML focus ordering rules. It performs no
//! script work, consults no runtime focus state, and does not emit a
//! `::marker` or shadow-root focus stop.
//!
//! The order matches Chrome's `FocusController`:
//! * Elements with a positive `tabindex` first, sorted by ascending tabindex
//!   then by document order (ties broken by position in the source tree).
//! * Then elements that are naturally focusable or carry `tabindex="0"`, in
//!   document order. `[contenteditable=true]` (or just `contenteditable`)
//!   joins this bucket.
//! * `tabindex="-1"` elements are excluded from Tab traversal (reachable
//!   only via scripted `.focus()`), as are elements the engine already
//!   reports as `Inert` or `Disabled` through [`super::Interactivity`], and
//!   `<input type="hidden">`.
//!
//! What is intentionally out of scope for this wave: iframes' own tab cycles
//! (the frame is reported as one stop, its own document is not walked),
//! scrollable regions under `tabindex=0` promotion, and `<area>` map stops.

use std::collections::BTreeMap;

use crate::style::StyledElement;
use crate::{StyledNode, Tag};

use super::interactivity::Interactivity;
use super::{SourceId, SourceIdentity};

/// One captured focusable source, with the sorting key Chrome uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Candidate {
    id: SourceId,
    /// `0` = zero/natural bucket; `> 0` = explicit positive `tabindex`.
    tabindex: i32,
    /// Monotonic document order position (counter across the walk).
    doc_order: u32,
}

/// Build Chrome's Tab traversal vector for the identified sources.
///
/// `interactivity` carries the existing [`Interactivity`] evidence so this
/// seam shares one truth about inertness and disabled-ness across the
/// snapshot. An element without an entry is treated as interactive.
pub(crate) fn capture(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
    interactivity: &BTreeMap<SourceId, Interactivity>,
) -> Vec<SourceId> {
    if identities.is_empty() {
        return Vec::new();
    }
    let wanted: BTreeMap<Vec<usize>, SourceId> = identities
        .iter()
        .map(|identity| (identity.path.clone(), identity.id))
        .collect();
    let mut candidates: Vec<Candidate> = Vec::new();
    let mut order: u32 = 0;
    walk(
        styled,
        &mut Vec::new(),
        &wanted,
        interactivity,
        &mut candidates,
        &mut order,
    );
    // Stable sort by (bucket, tabindex, doc_order). Positive-tabindex rows
    // come first because their bucket id is 0; natural/zero rows carry
    // bucket id 1.
    candidates.sort_by_key(|c| (bucket(c.tabindex), c.tabindex, c.doc_order));
    candidates.into_iter().map(|c| c.id).collect()
}

fn bucket(tabindex: i32) -> u8 {
    u8::from(tabindex <= 0)
}

fn walk(
    nodes: &[StyledNode],
    path: &mut Vec<usize>,
    wanted: &BTreeMap<Vec<usize>, SourceId>,
    interactivity: &BTreeMap<SourceId, Interactivity>,
    out: &mut Vec<Candidate>,
    order: &mut u32,
) {
    for (index, node) in nodes.iter().enumerate() {
        path.push(index);
        if let StyledNode::Element(element) = node {
            let source = wanted.get(path).copied();
            if let Some(id) = source {
                let non_interactive = interactivity
                    .get(&id)
                    .is_some_and(|state| !state.is_interactive());
                if !non_interactive {
                    if let Some(tabindex) = focus_tabindex(element) {
                        out.push(Candidate {
                            id,
                            tabindex,
                            doc_order: *order,
                        });
                    }
                }
            }
            *order = order.wrapping_add(1);
            walk(&element.children, path, wanted, interactivity, out, order);
        }
        path.pop();
    }
}

/// Return the effective `tabindex` of an element if Chrome includes it in
/// the Tab traversal cycle; `None` means this element is not a Tab stop
/// (e.g. `tabindex=-1`, an `<a>` without `href`, a `<div>` with no
/// `tabindex`, `<input type="hidden">`, a `<details>` container whose
/// `<summary>` is the actual stop).
fn focus_tabindex(element: &StyledElement) -> Option<i32> {
    // Marker elements (html2pdf's footnotes, page counters, …) are opaque
    // to the HTML focus engine; they are never a Tab stop even if the
    // embedder decorated them with `tabindex`.
    if matches!(element.tag, Tag::Marker(_)) {
        return None;
    }
    // An explicit integer tabindex attribute takes precedence over the
    // element's natural focusability (HTML `tabindex` IDL, Blink's
    // `Element::IsKeyboardFocusable`).
    if let Some(value) = parsed_tabindex(element) {
        return if value < 0 { None } else { Some(value) };
    }
    if is_naturally_focusable(element) {
        Some(0)
    } else {
        None
    }
}

/// Parse the `tabindex` attribute as a signed integer. Returns `None` if the
/// attribute is absent or its value does not parse. Chrome follows the HTML
/// rules for "integers", which allow leading whitespace and a sign; a value
/// like `"12foo"` is rejected (HTML `parseInteger`).
fn parsed_tabindex(element: &StyledElement) -> Option<i32> {
    let raw = element
        .attrs
        .iter()
        .find(|attr| attr.name.eq_ignore_ascii_case("tabindex"))?;
    raw.value.trim().parse::<i32>().ok()
}

/// Chrome's set of naturally-focusable HTML elements that join the
/// zero-tabindex bucket without an explicit attribute.
fn is_naturally_focusable(element: &StyledElement) -> bool {
    match &element.tag {
        Tag::Html(name) => natural_focus_tag(name, element),
        Tag::Marker(_) => false,
    }
}

fn natural_focus_tag(local: &str, element: &StyledElement) -> bool {
    tag_focus_rule(local).map_or_else(
        || is_contenteditable_focusable(element),
        |rule| rule.applies_to(element),
    )
}

#[derive(Clone, Copy)]
enum FocusRule {
    Always,
    IfHref,
    IfControls,
    InputIfNotHidden,
}

impl FocusRule {
    fn applies_to(self, element: &StyledElement) -> bool {
        match self {
            FocusRule::Always => true,
            FocusRule::IfHref => has_attribute(element, "href"),
            FocusRule::IfControls => has_attribute(element, "controls"),
            FocusRule::InputIfNotHidden => !input_is_hidden(element),
        }
    }
}

/// Natural-focusability rule for a plain HTML local name, if there is one;
/// elements the cascade recognizes only through `contenteditable` (any
/// `<div>`, `<span>`, …) are handled by the caller's fallback.
fn tag_focus_rule(local: &str) -> Option<FocusRule> {
    const ALWAYS: &[&str] = &["button", "select", "textarea", "iframe", "summary"];
    const HREF: &[&str] = &["a", "area"];
    const CONTROLS: &[&str] = &["audio", "video"];
    if ALWAYS.iter().any(|name| local.eq_ignore_ascii_case(name)) {
        return Some(FocusRule::Always);
    }
    if HREF.iter().any(|name| local.eq_ignore_ascii_case(name)) {
        return Some(FocusRule::IfHref);
    }
    if CONTROLS.iter().any(|name| local.eq_ignore_ascii_case(name)) {
        return Some(FocusRule::IfControls);
    }
    if local.eq_ignore_ascii_case("input") {
        return Some(FocusRule::InputIfNotHidden);
    }
    None
}

fn has_attribute(element: &StyledElement, name: &str) -> bool {
    element
        .attrs
        .iter()
        .any(|attr| attr.name.eq_ignore_ascii_case(name))
}

/// `<input type="hidden">` is not focusable regardless of its other
/// attributes. Every other input type (including the default text) is.
fn input_is_hidden(element: &StyledElement) -> bool {
    let value = element
        .attrs
        .iter()
        .find(|attr| attr.name.eq_ignore_ascii_case("type"))
        .map(|attr| attr.value.as_str());
    matches!(value, Some(v) if v.trim().eq_ignore_ascii_case("hidden"))
}

/// `contenteditable=""` and `contenteditable="true"` make any element a
/// natural focus stop. `contenteditable="false"` does not.
fn is_contenteditable_focusable(element: &StyledElement) -> bool {
    let Some(attr) = element
        .attrs
        .iter()
        .find(|attr| attr.name.eq_ignore_ascii_case("contenteditable"))
    else {
        return false;
    };
    let trimmed = attr.value.trim();
    trimmed.is_empty() || trimmed.eq_ignore_ascii_case("true")
}

/// Find the next captured focusable source after `from` in Tab order; wraps
/// around at the end of the list. Returns `None` if the list is empty or
/// `from` is not among the captured focusables.
pub(crate) fn next_after(order: &[SourceId], from: SourceId) -> Option<SourceId> {
    if order.is_empty() {
        return None;
    }
    let index = order.iter().position(|id| *id == from)?;
    let next = (index + 1) % order.len();
    Some(order[next])
}

/// Find the previous captured focusable source before `from` in Tab order;
/// wraps around at the beginning. Returns `None` under the same conditions
/// as [`next_after`].
pub(crate) fn prev_before(order: &[SourceId], from: SourceId) -> Option<SourceId> {
    if order.is_empty() {
        return None;
    }
    let index = order.iter().position(|id| *id == from)?;
    let prev = if index == 0 {
        order.len() - 1
    } else {
        index - 1
    };
    Some(order[prev])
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
    fn empty_identities_returns_empty_vec() {
        let tree = vec![element("button", &[], vec![])];
        let order = capture(&tree, &[], &BTreeMap::new());
        assert!(order.is_empty());
    }

    #[test]
    fn positive_tabindex_sorts_ascending_before_zero_bucket() {
        let tree = vec![
            element("button", &[("tabindex", "3")], vec![]),
            element("button", &[("tabindex", "1")], vec![]),
            element("button", &[("tabindex", "2")], vec![]),
        ];
        let ids = vec![id_at(&[0], 1), id_at(&[1], 2), id_at(&[2], 3)];
        let order = capture(&tree, &ids, &BTreeMap::new());
        assert_eq!(order, vec![SourceId(2), SourceId(3), SourceId(1)]);
    }

    #[test]
    fn negative_tabindex_is_excluded() {
        let tree = vec![
            element("button", &[], vec![]),
            element("button", &[("tabindex", "-1")], vec![]),
            element("button", &[], vec![]),
        ];
        let ids = vec![id_at(&[0], 1), id_at(&[1], 2), id_at(&[2], 3)];
        let order = capture(&tree, &ids, &BTreeMap::new());
        assert_eq!(order, vec![SourceId(1), SourceId(3)]);
    }

    #[test]
    fn disabled_and_inert_sources_are_excluded() {
        let tree = vec![
            element("button", &[], vec![]),
            element("button", &[], vec![]),
            element("button", &[], vec![]),
        ];
        let ids = vec![id_at(&[0], 1), id_at(&[1], 2), id_at(&[2], 3)];
        let mut interactivity = BTreeMap::new();
        interactivity.insert(
            SourceId(2),
            Interactivity::Disabled(super::super::interactivity::DisabledReason::AttributeOnSelf),
        );
        interactivity.insert(
            SourceId(3),
            Interactivity::Inert(super::super::interactivity::InertReason::AttributeOnSelf),
        );
        let order = capture(&tree, &ids, &interactivity);
        assert_eq!(order, vec![SourceId(1)]);
    }

    #[test]
    fn naturally_focusable_mix_is_in_document_order() {
        let tree = vec![
            element("a", &[("href", "#x")], vec![]),
            element("button", &[], vec![]),
            element("input", &[], vec![]),
            element("select", &[], vec![]),
            element("textarea", &[], vec![]),
        ];
        let ids = vec![
            id_at(&[0], 1),
            id_at(&[1], 2),
            id_at(&[2], 3),
            id_at(&[3], 4),
            id_at(&[4], 5),
        ];
        let order = capture(&tree, &ids, &BTreeMap::new());
        assert_eq!(
            order,
            vec![
                SourceId(1),
                SourceId(2),
                SourceId(3),
                SourceId(4),
                SourceId(5)
            ],
        );
    }

    #[test]
    fn anchor_without_href_and_hidden_input_are_excluded() {
        let tree = vec![
            element("a", &[], vec![]),
            element("a", &[("href", "#y")], vec![]),
            element("input", &[("type", "hidden")], vec![]),
            element("button", &[], vec![]),
        ];
        let ids = vec![
            id_at(&[0], 1),
            id_at(&[1], 2),
            id_at(&[2], 3),
            id_at(&[3], 4),
        ];
        let order = capture(&tree, &ids, &BTreeMap::new());
        assert_eq!(order, vec![SourceId(2), SourceId(4)]);
    }

    #[test]
    fn audio_video_require_controls_attribute() {
        let tree = vec![
            element("audio", &[("controls", "")], vec![]),
            element("video", &[("controls", "")], vec![]),
            element("audio", &[], vec![]),
        ];
        let ids = vec![id_at(&[0], 1), id_at(&[1], 2), id_at(&[2], 3)];
        let order = capture(&tree, &ids, &BTreeMap::new());
        assert_eq!(order, vec![SourceId(1), SourceId(2)]);
    }

    #[test]
    fn contenteditable_true_is_focusable_false_is_not() {
        let tree = vec![
            element("div", &[("contenteditable", "true")], vec![]),
            element("div", &[("contenteditable", "")], vec![]),
            element("div", &[("contenteditable", "false")], vec![]),
            element("div", &[], vec![]),
        ];
        let ids = vec![
            id_at(&[0], 1),
            id_at(&[1], 2),
            id_at(&[2], 3),
            id_at(&[3], 4),
        ];
        let order = capture(&tree, &ids, &BTreeMap::new());
        assert_eq!(order, vec![SourceId(1), SourceId(2)]);
    }

    #[test]
    fn positive_tabindex_before_zero_tabindex_regardless_of_doc_order() {
        let tree = vec![
            element("button", &[], vec![]),
            element("button", &[("tabindex", "1")], vec![]),
            element("button", &[], vec![]),
        ];
        let ids = vec![id_at(&[0], 1), id_at(&[1], 2), id_at(&[2], 3)];
        let order = capture(&tree, &ids, &BTreeMap::new());
        assert_eq!(order, vec![SourceId(2), SourceId(1), SourceId(3)]);
    }

    #[test]
    fn equal_positive_tabindex_breaks_ties_in_document_order() {
        let tree = vec![
            element("button", &[("tabindex", "1")], vec![]),
            element("button", &[("tabindex", "1")], vec![]),
            element("button", &[("tabindex", "1")], vec![]),
        ];
        let ids = vec![id_at(&[0], 1), id_at(&[1], 2), id_at(&[2], 3)];
        let order = capture(&tree, &ids, &BTreeMap::new());
        assert_eq!(order, vec![SourceId(1), SourceId(2), SourceId(3)]);
    }

    #[test]
    fn next_and_prev_wrap_around_the_order() {
        let order = vec![SourceId(1), SourceId(2), SourceId(3)];
        assert_eq!(next_after(&order, SourceId(1)), Some(SourceId(2)));
        assert_eq!(next_after(&order, SourceId(3)), Some(SourceId(1)));
        assert_eq!(prev_before(&order, SourceId(1)), Some(SourceId(3)));
        assert_eq!(prev_before(&order, SourceId(2)), Some(SourceId(1)));
    }

    #[test]
    fn next_and_prev_return_none_outside_the_order() {
        let order = vec![SourceId(1), SourceId(2)];
        assert_eq!(next_after(&order, SourceId(99)), None);
        assert_eq!(prev_before(&order, SourceId(99)), None);
        assert_eq!(next_after(&[], SourceId(1)), None);
        assert_eq!(prev_before(&[], SourceId(1)), None);
    }

    #[test]
    fn whitespace_and_non_integer_tabindex_fall_back_to_natural() {
        // "" doesn't parse -> treat as missing -> button is still naturally focusable.
        let tree_a = vec![element("button", &[("tabindex", "")], vec![])];
        let ids_a = vec![id_at(&[0], 1)];
        assert_eq!(
            capture(&tree_a, &ids_a, &BTreeMap::new()),
            vec![SourceId(1)]
        );
        // Leading whitespace with an integer parses after trim.
        let tree_b = vec![element("button", &[("tabindex", "  2  ")], vec![])];
        let ids_b = vec![id_at(&[0], 1)];
        assert_eq!(
            capture(&tree_b, &ids_b, &BTreeMap::new()),
            vec![SourceId(1)]
        );
    }

    #[test]
    fn marker_tag_is_never_focusable_even_with_tabindex() {
        // A marker element is opaque to the HTML focus engine; an embedder's
        // `tabindex` on it is ignored.
        let marker = StyledNode::Element(StyledElement {
            tag: Tag::Marker(crate::tag::MarkerKind {
                id: 1,
                inline: true,
            }),
            attrs: vec![Attr {
                name: "tabindex".into(),
                value: "0".into(),
            }],
            style: ComputedStyle::from_pairs(std::iter::empty::<(&str, &str)>()),
            children: vec![],
            source: None,
        });
        let tree = vec![marker];
        let ids = vec![id_at(&[0], 1)];
        assert!(capture(&tree, &ids, &BTreeMap::new()).is_empty());
    }
}
