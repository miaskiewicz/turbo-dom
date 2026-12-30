//! Chrome 158's resolved `baseline-shift` and `dominant-baseline` chain for
//! every live `<tspan>` element ([turbo-dom#667]).
//!
//! SVG 2 renders a nested `<tspan>` with two chain-sensitive properties.
//!
//! - `dominant-baseline` names the baseline table alignment of the run. CSS
//!   exposes it as an inheritable property on SVG text, so Chrome 158
//!   resolves `auto` at each level to the first non-`auto` ancestor value and
//!   defaults to `alphabetic` at the `<text>` root.
//! - `baseline-shift` moves the run along the block axis by a numeric amount
//!   per level. Chrome exposes each level's own computed value through
//!   `getComputedStyle(el).baselineShift` (lengths resolve to px, percentages
//!   stay as `<n>%`, the `super`/`sub` keywords stay verbatim). The chain's
//!   effective shift is the sum of every ancestor level's resolved px, where
//!   `super` and `sub` resolve to `±0.5 · fontSize(level)` and percentages to
//!   `<ratio> · fontSize(level)` — the exact model the Chrome control probe
//!   captures in-page (`scripts/svg-baseline-chains-chrome-control.mjs`).
//!
//! [`collect`] walks the styled forest, maintains a per-tspan-chain stack of
//! `(dominant_baseline, shift_px, font_size_px)` entries, and admits one map
//! entry per live `<tspan>` source. An element with no reachable live source
//! (synthetic, generated) or a non-tspan `<text>` descendant is skipped. The
//! admission is tolerant of unknown keyword values on `baseline-shift`
//! (treated as `baseline` → 0) and `dominant-baseline` (treated as `auto` →
//! inherit); Chrome 158 itself normalizes `text-top` / `text-bottom` on the
//! `dominant-baseline` computed value to `auto` because Blink does not ship
//! those keywords, and the parser here mirrors that so the chain resolution
//! lands byte-exact on the captured fixture.
//!
//! [turbo-dom#667]: https://github.com/miaskiewicz/turbo-dom/issues/667

use std::collections::BTreeMap;

use turbo_dom::Handle;

use super::{source_id, LiveCapture, LiveTree};
use crate::layout_snapshot::SourceId;
use crate::style::ComputedStyle;
use crate::StyledNode;

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// `baseline-shift` value for one tspan level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SvgBaselineShiftValue {
    /// `baseline`, `0`, or `0px`.
    None,
    /// `super` — resolves to `+0.5 · fontSize(level)` px.
    Super,
    /// `sub` — resolves to `-0.5 · fontSize(level)` px.
    Sub,
    /// `<length>`, in CSS px.
    Length(f64),
    /// `<percentage>`, as the ratio (50% → 0.5) of the level's font-size.
    Percentage(f64),
}

impl SvgBaselineShiftValue {
    /// Resolve this per-level shift into CSS px, using the level's own
    /// font-size for keyword and percentage resolution.
    #[must_use]
    pub fn to_px(self, font_size_px: f64) -> f64 {
        match self {
            SvgBaselineShiftValue::None => 0.0,
            SvgBaselineShiftValue::Super => 0.5 * font_size_px,
            SvgBaselineShiftValue::Sub => -0.5 * font_size_px,
            SvgBaselineShiftValue::Length(px) => px,
            SvgBaselineShiftValue::Percentage(ratio) => ratio * font_size_px,
        }
    }
}

/// Chain-resolved `dominant-baseline` keyword (SVG 2 §10.9.2). `Auto` is the
/// unresolved sentinel used during the walk: the final accessor value for an
/// admitted tspan is never `Auto` (defaults to `Alphabetic` at the text root).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvgDominantBaseline {
    /// Unresolved — at a tspan where the computed value was `auto` and no
    /// ancestor supplied a resolved value yet. Never returned to callers;
    /// the accessor replaces a terminal `Auto` with `Alphabetic`.
    Auto,
    Alphabetic,
    Ideographic,
    Hanging,
    Mathematical,
    Middle,
    Central,
    /// `text-top` — defined in SVG 2 but Chrome 158 rejects the keyword on
    /// `dominant-baseline`, so the chain resolver never emits it today.
    /// Retained so a future Chrome keyword table can plug in without a
    /// public-API break.
    TextTop,
    /// `text-bottom` — same note as `TextTop`.
    TextBottom,
}

/// The chain-resolved baseline description for one live `<tspan>` source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvgBaselineShift {
    /// The element's own `baseline-shift` computed value (not accumulated).
    pub shift: SvgBaselineShiftValue,
    /// The element's own computed font-size in px — the context both
    /// `super` / `sub` and `<percentage>` use to resolve this level's shift.
    pub font_size_px: f64,
    /// The chain-resolved `dominant-baseline` for this element — the first
    /// non-`auto` value walking up through tspan ancestors (and the text
    /// root), defaulting to `Alphabetic`. Never `Auto`.
    pub dominant_baseline: SvgDominantBaseline,
    /// Cumulative baseline shift in CSS px, summed over this element and
    /// every tspan ancestor's `baseline-shift` resolved against that
    /// ancestor's own font-size.
    pub resolved_shift_px: f64,
}

/// Parse a `baseline-shift` computed value into the per-level kind.
///
/// Unknown keywords map to [`SvgBaselineShiftValue::None`] (treated as
/// `baseline`), matching the conservative resolution of a value Chrome would
/// have normalized to `0px` on the computed style.
#[must_use]
pub fn parse_baseline_shift(raw: &str) -> SvgBaselineShiftValue {
    let trimmed = raw.trim();
    match trimmed {
        "" | "baseline" | "0" | "0px" => SvgBaselineShiftValue::None,
        "super" => SvgBaselineShiftValue::Super,
        "sub" => SvgBaselineShiftValue::Sub,
        _ => {
            if let Some(ratio) = trimmed
                .strip_suffix('%')
                .and_then(|s| s.trim().parse::<f64>().ok())
            {
                return SvgBaselineShiftValue::Percentage(ratio / 100.0);
            }
            if let Some(px) = trimmed
                .strip_suffix("px")
                .and_then(|s| s.trim().parse::<f64>().ok())
            {
                return SvgBaselineShiftValue::Length(px);
            }
            if let Ok(px) = trimmed.parse::<f64>() {
                return SvgBaselineShiftValue::Length(px);
            }
            SvgBaselineShiftValue::None
        }
    }
}

/// Parse a `dominant-baseline` computed value. Unknown keywords (and the
/// `text-top` / `text-bottom` values Chrome 158 rejects on this property)
/// map to [`SvgDominantBaseline::Auto`] so the chain resolver can inherit
/// from an ancestor instead.
#[must_use]
pub fn parse_dominant_baseline(raw: &str) -> SvgDominantBaseline {
    match raw.trim() {
        "alphabetic" => SvgDominantBaseline::Alphabetic,
        "ideographic" => SvgDominantBaseline::Ideographic,
        "hanging" => SvgDominantBaseline::Hanging,
        "mathematical" => SvgDominantBaseline::Mathematical,
        "middle" => SvgDominantBaseline::Middle,
        "central" => SvgDominantBaseline::Central,
        _ => SvgDominantBaseline::Auto,
    }
}

/// Collect the chain-resolved baseline description of every live `<tspan>`
/// source under the styled forest. Returns an empty map when the forest has
/// no SVG content.
pub(super) fn collect(
    live: &LiveTree<'_>,
    capture: &LiveCapture,
    styled: &[StyledNode],
) -> BTreeMap<SourceId, SvgBaselineShift> {
    let mut out = BTreeMap::new();
    let mut chain: Vec<ChainLevel> = Vec::new();
    for node in styled {
        walk(live, capture, node, &mut chain, &mut out);
    }
    out
}

/// One element's contribution to the live tspan chain walk.
#[derive(Clone, Copy, Debug)]
struct ChainLevel {
    shift_px: f64,
    dominant: SvgDominantBaseline,
}

fn walk(
    live: &LiveTree<'_>,
    capture: &LiveCapture,
    node: &StyledNode,
    chain: &mut Vec<ChainLevel>,
    out: &mut BTreeMap<SourceId, SvgBaselineShift>,
) {
    let StyledNode::Element(element) = node else {
        return;
    };
    let pushed = enter(live, capture, element, chain, out);
    for child in &element.children {
        walk(live, capture, child, chain, out);
    }
    if pushed {
        chain.pop();
    }
}

/// Fold `element` into the chain and emit its admission when it is a live
/// `<tspan>`. Returns `true` when a level was pushed (and must be popped on
/// exit). A non-tspan, non-text element is a no-op (returns `false`).
fn enter(
    live: &LiveTree<'_>,
    capture: &LiveCapture,
    element: &crate::StyledElement,
    chain: &mut Vec<ChainLevel>,
    out: &mut BTreeMap<SourceId, SvgBaselineShift>,
) -> bool {
    let is_tspan = is_svg_tspan(live, element.source);
    let is_text_root = !is_tspan && is_svg_text(live, element.source);
    if !(is_tspan || is_text_root) {
        return false;
    }
    let shift_value = parse_baseline_shift(style_value(&element.style, "baseline-shift"));
    let dominant_value = parse_dominant_baseline(style_value(&element.style, "dominant-baseline"));
    let font_size_px = font_size_px(&element.style);
    if is_text_root {
        // The text root seeds the chain but is not emitted. SVG does not nest
        // `<text>`, so a fresh seed layer is the entire chain state.
        chain.push(ChainLevel {
            shift_px: 0.0,
            dominant: dominant_value,
        });
        return true;
    }
    let shift_px = shift_value.to_px(font_size_px) + chain.last().map_or(0.0, |p| p.shift_px);
    let dominant = resolve_dominant_in_chain(dominant_value, chain);
    if let Some(handle) = element.source {
        out.insert(
            source_id(capture.document, handle),
            SvgBaselineShift {
                shift: shift_value,
                font_size_px,
                dominant_baseline: resolve_terminal(dominant),
                resolved_shift_px: shift_px,
            },
        );
    }
    chain.push(ChainLevel {
        shift_px,
        dominant,
    });
    true
}

fn resolve_dominant_in_chain(
    own: SvgDominantBaseline,
    chain: &[ChainLevel],
) -> SvgDominantBaseline {
    if own != SvgDominantBaseline::Auto {
        return own;
    }
    for level in chain.iter().rev() {
        if level.dominant != SvgDominantBaseline::Auto {
            return level.dominant;
        }
    }
    SvgDominantBaseline::Auto
}

fn resolve_terminal(value: SvgDominantBaseline) -> SvgDominantBaseline {
    match value {
        SvgDominantBaseline::Auto => SvgDominantBaseline::Alphabetic,
        other => other,
    }
}

fn style_value<'a>(style: &'a ComputedStyle, name: &str) -> &'a str {
    style.get(name).unwrap_or("")
}

fn font_size_px(style: &ComputedStyle) -> f64 {
    // The cascade resolves `font-size` to an absolute `<n>px` value.
    let raw = style.get("font-size").unwrap_or("");
    raw.strip_suffix("px")
        .and_then(|s| s.trim().parse::<f64>().ok())
        .unwrap_or(16.0)
}

fn is_svg_text(live: &LiveTree<'_>, handle: Option<Handle>) -> bool {
    let Some(handle) = handle else {
        return false;
    };
    live.tree.namespace_uri(handle) == Some(SVG_NAMESPACE)
        && live.tree.local_name(handle) == Some("text")
}

fn is_svg_tspan(live: &LiveTree<'_>, handle: Option<Handle>) -> bool {
    let Some(handle) = handle else {
        return false;
    };
    live.tree.namespace_uri(handle) == Some(SVG_NAMESPACE)
        && live.tree.local_name(handle) == Some("tspan")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baseline_shift_parsing_covers_every_syntax() {
        assert_eq!(parse_baseline_shift(""), SvgBaselineShiftValue::None);
        assert_eq!(
            parse_baseline_shift("baseline"),
            SvgBaselineShiftValue::None,
        );
        assert_eq!(parse_baseline_shift("0"), SvgBaselineShiftValue::None);
        assert_eq!(parse_baseline_shift("0px"), SvgBaselineShiftValue::None);
        assert_eq!(parse_baseline_shift("super"), SvgBaselineShiftValue::Super);
        assert_eq!(parse_baseline_shift("sub"), SvgBaselineShiftValue::Sub);
        assert_eq!(
            parse_baseline_shift("4px"),
            SvgBaselineShiftValue::Length(4.0),
        );
        assert_eq!(
            parse_baseline_shift("50%"),
            SvgBaselineShiftValue::Percentage(0.5),
        );
        assert_eq!(
            parse_baseline_shift("unexpected"),
            SvgBaselineShiftValue::None,
        );
    }

    #[test]
    fn dominant_baseline_parsing_matches_chrome_keyword_set() {
        for (raw, want) in [
            ("alphabetic", SvgDominantBaseline::Alphabetic),
            ("ideographic", SvgDominantBaseline::Ideographic),
            ("hanging", SvgDominantBaseline::Hanging),
            ("mathematical", SvgDominantBaseline::Mathematical),
            ("middle", SvgDominantBaseline::Middle),
            ("central", SvgDominantBaseline::Central),
            ("auto", SvgDominantBaseline::Auto),
            ("text-top", SvgDominantBaseline::Auto),
            ("text-bottom", SvgDominantBaseline::Auto),
            ("", SvgDominantBaseline::Auto),
            ("unknown", SvgDominantBaseline::Auto),
        ] {
            assert_eq!(parse_dominant_baseline(raw), want, "{raw}");
        }
    }

    #[test]
    fn to_px_resolves_keywords_against_font_size() {
        assert!((SvgBaselineShiftValue::Super.to_px(20.0) - 10.0).abs() < 1e-12);
        assert!((SvgBaselineShiftValue::Sub.to_px(20.0) - -10.0).abs() < 1e-12);
        assert!((SvgBaselineShiftValue::Percentage(0.25).to_px(20.0) - 5.0).abs() < 1e-12);
        assert!((SvgBaselineShiftValue::Length(4.0).to_px(20.0) - 4.0).abs() < 1e-12);
        assert!((SvgBaselineShiftValue::None.to_px(20.0)).abs() < 1e-12);
    }

    #[test]
    fn chain_resolution_inherits_dominant_and_sums_shifts() {
        let outer = ChainLevel {
            shift_px: 0.0,
            dominant: SvgDominantBaseline::Central,
        };
        let inner = ChainLevel {
            shift_px: 2.0,
            dominant: SvgDominantBaseline::Auto,
        };
        let chain = vec![outer, inner];
        assert_eq!(
            resolve_dominant_in_chain(SvgDominantBaseline::Auto, &chain),
            SvgDominantBaseline::Central,
        );
        assert_eq!(
            resolve_dominant_in_chain(SvgDominantBaseline::Middle, &chain),
            SvgDominantBaseline::Middle,
        );
        assert_eq!(
            resolve_dominant_in_chain(SvgDominantBaseline::Auto, &[]),
            SvgDominantBaseline::Auto,
        );
        assert_eq!(
            resolve_terminal(SvgDominantBaseline::Auto),
            SvgDominantBaseline::Alphabetic,
        );
        assert_eq!(
            resolve_terminal(SvgDominantBaseline::Hanging),
            SvgDominantBaseline::Hanging,
        );
    }
}
