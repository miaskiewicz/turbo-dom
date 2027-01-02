//! Pure style reads for scroll / overscroll propagation decisions
//! (miaskiewicz/turbo-dom#670). An embedder that routes wheel / touch events to
//! the correct scroller needs each identified element's `overscroll-behavior-*`
//! (axis chaining), `scroll-snap-type` (whether the scroller snaps and which
//! axis), `scroll-padding-*` / `scroll-margin-*` (the inset the snap port uses)
//! and `contain` (whether layout / paint / style / size containment makes the
//! element a scroll chain boundary). No layout is involved; the probe is a
//! style projection keyed by [`SourceId`].
//!
//! The Chrome 158 fixture
//! (`tests/fixtures/scroll_containment_chrome158.json`,
//! `scripts/scroll-containment-chrome-control.mjs`) pins the twelve cases the
//! live-tree integration test replays against this probe.
use super::{SourceId, SourceIdentity};
use crate::layout::value::{parse_length_pct, LengthPct, DEFAULT_FONT_SIZE};
use crate::{ComputedStyle, StyledNode};
use std::collections::BTreeMap;

/// `overscroll-behavior-x` / `overscroll-behavior-y` axis values (CSS Overscroll
/// Behavior 1 §3.2). The default is `auto`: the scroller chains to its parent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OverscrollBehavior {
    #[default]
    Auto,
    Contain,
    None,
}

impl OverscrollBehavior {
    fn parse(value: &str) -> OverscrollBehavior {
        match value.trim().to_ascii_lowercase().as_str() {
            "contain" => OverscrollBehavior::Contain,
            "none" => OverscrollBehavior::None,
            _ => OverscrollBehavior::Auto,
        }
    }
}

/// `scroll-snap-type` axis (CSS Scroll Snap 1 §4.1). The optional strictness is
/// kept as authored (`proximity` / `mandatory`) so the embedder may choose a
/// policy without reparsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapAxis {
    X,
    Y,
    Block,
    Inline,
    Both,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SnapStrictness {
    #[default]
    Proximity,
    Mandatory,
}

/// A parsed `scroll-snap-type`. `None` means the authored keyword `none` or an
/// unset value — the scroller does not snap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScrollSnapType {
    pub axis: Option<SnapAxis>,
    pub strictness: SnapStrictness,
}

/// Resolved `scroll-padding-*` / `scroll-margin-*` edges, kept as
/// [`LengthPct`] so the embedder can resolve percentages against its own
/// scroll port. The CSS initial values differ by property: scroll-padding is
/// `auto`, scroll-margin is `0` (CSS Scroll Snap 1 §6, §7); the caller picks
/// the right initial through [`ScrollEdges::initial_padding`] /
/// [`ScrollEdges::initial_margin`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollEdges {
    pub top: LengthPct,
    pub right: LengthPct,
    pub bottom: LengthPct,
    pub left: LengthPct,
}

impl ScrollEdges {
    #[must_use]
    pub fn initial_padding() -> ScrollEdges {
        ScrollEdges {
            top: LengthPct::Auto,
            right: LengthPct::Auto,
            bottom: LengthPct::Auto,
            left: LengthPct::Auto,
        }
    }

    #[must_use]
    pub fn initial_margin() -> ScrollEdges {
        ScrollEdges {
            top: LengthPct::Px(0.0),
            right: LengthPct::Px(0.0),
            bottom: LengthPct::Px(0.0),
            left: LengthPct::Px(0.0),
        }
    }
}

/// Which `contain` axes a scroller enforces (CSS Containment 2 §4). `strict`
/// expands to `size | layout | paint | style`, `content` to
/// `layout | paint | style`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ContainFlags {
    pub layout: bool,
    pub paint: bool,
    pub style: bool,
    pub size: bool,
}

impl ContainFlags {
    fn parse(value: &str) -> ContainFlags {
        let mut flags = ContainFlags::default();
        for token in value.split_ascii_whitespace() {
            match token.to_ascii_lowercase().as_str() {
                "layout" => flags.layout = true,
                "paint" => flags.paint = true,
                "style" => flags.style = true,
                "size" => flags.size = true,
                "strict" => {
                    flags.layout = true;
                    flags.paint = true;
                    flags.style = true;
                    flags.size = true;
                }
                "content" => {
                    flags.layout = true;
                    flags.paint = true;
                    flags.style = true;
                }
                _ => {}
            }
        }
        flags
    }
}

/// A scroller's pure-style propagation inputs: the embedder reads this to
/// decide whether a wheel / touch event chains, whether it snaps and where
/// the snap port lives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollContainment {
    pub overscroll_behavior_x: OverscrollBehavior,
    pub overscroll_behavior_y: OverscrollBehavior,
    pub scroll_snap_type: ScrollSnapType,
    pub scroll_padding: ScrollEdges,
    pub scroll_margin: ScrollEdges,
    pub contain: ContainFlags,
}

impl Default for ScrollContainment {
    fn default() -> Self {
        ScrollContainment {
            overscroll_behavior_x: OverscrollBehavior::default(),
            overscroll_behavior_y: OverscrollBehavior::default(),
            scroll_snap_type: ScrollSnapType::default(),
            scroll_padding: ScrollEdges::initial_padding(),
            scroll_margin: ScrollEdges::initial_margin(),
            contain: ContainFlags::default(),
        }
    }
}

impl ScrollContainment {
    /// Whether the scroll chain stops at this element on either axis
    /// (`contain` or `none`). Useful for the embedder's fast-skip.
    #[must_use]
    pub fn chains_from_parent(&self) -> bool {
        matches!(self.overscroll_behavior_x, OverscrollBehavior::Auto)
            && matches!(self.overscroll_behavior_y, OverscrollBehavior::Auto)
    }
}

fn parse_snap_type(value: &str) -> ScrollSnapType {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return ScrollSnapType::default();
    }
    let mut axis: Option<SnapAxis> = None;
    let mut strictness = SnapStrictness::Proximity;
    for token in trimmed.split_ascii_whitespace() {
        match token.to_ascii_lowercase().as_str() {
            "x" => axis = Some(SnapAxis::X),
            "y" => axis = Some(SnapAxis::Y),
            "block" => axis = Some(SnapAxis::Block),
            "inline" => axis = Some(SnapAxis::Inline),
            "both" => axis = Some(SnapAxis::Both),
            "mandatory" => strictness = SnapStrictness::Mandatory,
            "proximity" => strictness = SnapStrictness::Proximity,
            _ => {}
        }
    }
    ScrollSnapType { axis, strictness }
}

fn parse_edge(style: &ComputedStyle, property: &str, initial: LengthPct) -> LengthPct {
    style
        .get(property)
        .and_then(|value| parse_length_pct(value, DEFAULT_FONT_SIZE))
        .unwrap_or(initial)
}

fn scroll_edges(style: &ComputedStyle, prefix: &str, initial: LengthPct) -> ScrollEdges {
    ScrollEdges {
        top: parse_edge(style, &format!("{prefix}-top"), initial),
        right: parse_edge(style, &format!("{prefix}-right"), initial),
        bottom: parse_edge(style, &format!("{prefix}-bottom"), initial),
        left: parse_edge(style, &format!("{prefix}-left"), initial),
    }
}

/// Project [`ScrollContainment`] from an element's [`ComputedStyle`]. Pure —
/// the embedder may use it without a snapshot when it already has styles.
#[must_use]
pub fn from_style(style: &ComputedStyle) -> ScrollContainment {
    ScrollContainment {
        overscroll_behavior_x: style
            .get("overscroll-behavior-x")
            .map(OverscrollBehavior::parse)
            .unwrap_or_default(),
        overscroll_behavior_y: style
            .get("overscroll-behavior-y")
            .map(OverscrollBehavior::parse)
            .unwrap_or_default(),
        scroll_snap_type: style
            .get("scroll-snap-type")
            .map(parse_snap_type)
            .unwrap_or_default(),
        scroll_padding: scroll_edges(style, "scroll-padding", LengthPct::Auto),
        scroll_margin: scroll_edges(style, "scroll-margin", LengthPct::Px(0.0)),
        contain: style
            .get("contain")
            .map(ContainFlags::parse)
            .unwrap_or_default(),
    }
}

fn walk(
    nodes: &[StyledNode],
    path: &mut Vec<usize>,
    ids: &BTreeMap<&[usize], SourceId>,
    out: &mut BTreeMap<SourceId, ScrollContainment>,
    budget: &mut usize,
) -> bool {
    for (index, node) in nodes.iter().enumerate() {
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        path.push(index);
        if let StyledNode::Element(element) = node {
            if let Some(&id) = ids.get(path.as_slice()) {
                out.insert(id, from_style(&element.style));
            }
            if !walk(&element.children, path, ids, out, budget) {
                return false;
            }
        }
        path.pop();
    }
    true
}

/// Collect scroll-containment style for each caller identity. Returns an empty
/// map once the walk exceeds its 4096-node budget — the probe is a pure style
/// read, so partial evidence would mislead an embedder.
pub(crate) fn collect(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
) -> BTreeMap<SourceId, ScrollContainment> {
    if identities.is_empty() {
        return BTreeMap::new();
    }
    let ids: BTreeMap<&[usize], SourceId> = identities
        .iter()
        .map(|identity| (identity.path.as_slice(), identity.id))
        .collect();
    let mut out = BTreeMap::new();
    let mut budget = 4096usize;
    if !walk(styled, &mut Vec::new(), &ids, &mut out, &mut budget) {
        return BTreeMap::new();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(declarations: &[(&str, &str)]) -> ComputedStyle {
        ComputedStyle::from_pairs(declarations.iter().copied())
    }

    #[test]
    fn overscroll_behavior_parses_each_axis_independently() {
        let style = pairs(&[
            ("overscroll-behavior-x", "contain"),
            ("overscroll-behavior-y", "none"),
        ]);
        let got = from_style(&style);
        assert_eq!(got.overscroll_behavior_x, OverscrollBehavior::Contain);
        assert_eq!(got.overscroll_behavior_y, OverscrollBehavior::None);
    }

    #[test]
    fn missing_overscroll_behavior_is_auto() {
        let got = from_style(&pairs(&[]));
        assert_eq!(got.overscroll_behavior_x, OverscrollBehavior::Auto);
        assert_eq!(got.overscroll_behavior_y, OverscrollBehavior::Auto);
        assert!(got.chains_from_parent());
    }

    #[test]
    fn unknown_overscroll_token_falls_back_to_auto() {
        let got = from_style(&pairs(&[("overscroll-behavior-x", "banana")]));
        assert_eq!(got.overscroll_behavior_x, OverscrollBehavior::Auto);
    }

    #[test]
    fn scroll_snap_type_reads_axis_and_strictness() {
        let got = from_style(&pairs(&[("scroll-snap-type", "y mandatory")]));
        assert_eq!(got.scroll_snap_type.axis, Some(SnapAxis::Y));
        assert_eq!(got.scroll_snap_type.strictness, SnapStrictness::Mandatory);
    }

    #[test]
    fn scroll_snap_type_none_is_axisless() {
        let got = from_style(&pairs(&[("scroll-snap-type", "none")]));
        assert!(got.scroll_snap_type.axis.is_none());
    }

    #[test]
    fn scroll_snap_type_block_inline_both_axes() {
        assert_eq!(
            from_style(&pairs(&[("scroll-snap-type", "block")]))
                .scroll_snap_type
                .axis,
            Some(SnapAxis::Block)
        );
        assert_eq!(
            from_style(&pairs(&[("scroll-snap-type", "inline proximity")]))
                .scroll_snap_type
                .axis,
            Some(SnapAxis::Inline)
        );
        assert_eq!(
            from_style(&pairs(&[("scroll-snap-type", "both mandatory")]))
                .scroll_snap_type
                .axis,
            Some(SnapAxis::Both)
        );
    }

    #[test]
    fn scroll_padding_resolves_four_edges() {
        let style = pairs(&[
            ("scroll-padding-top", "10px"),
            ("scroll-padding-right", "20%"),
            ("scroll-padding-bottom", "0"),
            ("scroll-padding-left", "auto"),
        ]);
        let edges = from_style(&style).scroll_padding;
        assert_eq!(edges.top, LengthPct::Px(10.0));
        assert_eq!(edges.right, LengthPct::Pct(20.0));
        assert_eq!(edges.bottom, LengthPct::Px(0.0));
        assert_eq!(edges.left, LengthPct::Auto);
    }

    #[test]
    fn scroll_margin_defaults_to_zero() {
        let edges = from_style(&pairs(&[])).scroll_margin;
        assert_eq!(edges.top, LengthPct::Px(0.0));
        assert_eq!(edges.right, LengthPct::Px(0.0));
        assert_eq!(edges.bottom, LengthPct::Px(0.0));
        assert_eq!(edges.left, LengthPct::Px(0.0));
    }

    #[test]
    fn scroll_padding_defaults_to_auto() {
        let edges = from_style(&pairs(&[])).scroll_padding;
        assert_eq!(edges.top, LengthPct::Auto);
        assert_eq!(edges.right, LengthPct::Auto);
        assert_eq!(edges.bottom, LengthPct::Auto);
        assert_eq!(edges.left, LengthPct::Auto);
    }

    #[test]
    fn contain_strict_sets_all_axes() {
        let flags = from_style(&pairs(&[("contain", "strict")])).contain;
        assert!(flags.layout && flags.paint && flags.style && flags.size);
    }

    #[test]
    fn contain_content_sets_layout_paint_style() {
        let flags = from_style(&pairs(&[("contain", "content")])).contain;
        assert!(flags.layout && flags.paint && flags.style);
        assert!(!flags.size);
    }

    #[test]
    fn contain_mixed_tokens() {
        let flags = from_style(&pairs(&[("contain", "layout paint")])).contain;
        assert!(flags.layout && flags.paint);
        assert!(!flags.style && !flags.size);
    }

    #[test]
    fn contain_unknown_token_is_ignored() {
        let flags = from_style(&pairs(&[("contain", "banana size")])).contain;
        assert!(flags.size);
        assert!(!flags.layout && !flags.paint && !flags.style);
    }

    #[test]
    fn collect_walks_only_identified_elements() {
        use crate::style::StyledElement;
        let child = StyledNode::Element(StyledElement {
            tag: crate::Tag::Html("div".into()),
            attrs: vec![],
            style: pairs(&[("contain", "layout")]),
            children: vec![],
            source: None,
        });
        let root = StyledNode::Element(StyledElement {
            tag: crate::Tag::Html("section".into()),
            attrs: vec![],
            style: pairs(&[("overscroll-behavior-y", "none")]),
            children: vec![child],
            source: None,
        });
        let identities = vec![
            SourceIdentity {
                id: SourceId(1),
                path: vec![0],
            },
            SourceIdentity {
                id: SourceId(2),
                path: vec![0, 0],
            },
        ];
        let got = collect(&[root], &identities);
        assert_eq!(
            got.get(&SourceId(1)).unwrap().overscroll_behavior_y,
            OverscrollBehavior::None
        );
        assert!(got.get(&SourceId(2)).unwrap().contain.layout);
    }

    #[test]
    fn collect_is_empty_when_no_identities() {
        let root = StyledNode::Element(crate::style::StyledElement {
            tag: crate::Tag::Html("div".into()),
            attrs: vec![],
            style: pairs(&[]),
            children: vec![],
            source: None,
        });
        assert!(collect(&[root], &[]).is_empty());
    }

    #[test]
    fn collect_budget_exhaustion_clears_results() {
        use crate::style::StyledElement;
        let empty: [(&str, &str); 0] = [];
        let leaf = StyledNode::Element(StyledElement {
            tag: crate::Tag::Html("div".into()),
            attrs: vec![],
            style: ComputedStyle::from_pairs(empty),
            children: vec![],
            source: None,
        });
        let wide = (0..5000).map(|_| leaf.clone()).collect::<Vec<_>>();
        let identities = vec![SourceIdentity {
            id: SourceId(1),
            path: vec![0],
        }];
        assert!(collect(&wide, &identities).is_empty());
    }
}
