//! Chrome 158's resolved `<pattern patternTransform=...>` matrix computed from
//! the live styled forest ([turbo-dom#667]).
//!
//! `<pattern>` elements contribute a 2D affine that maps the pattern's own
//! coordinate system into user space at paint time. Two pieces compose the
//! final matrix:
//!
//! 1. The `patternTransform` attribute, parsed through the SVG transform
//!    grammar (shared with [`super::svg_ctm`]).
//! 2. The `patternUnits` space mapping. `userSpaceOnUse` (the default) leaves
//!    the matrix alone; `objectBoundingBox` maps the pattern's unit box onto
//!    the referencing element's bounding box via
//!    `translate(bbox_x, bbox_y) · scale(bbox_w, bbox_h)`, left-multiplied with
//!    the parsed `patternTransform`.
//!
//! `patternContentUnits` controls the coordinate system of the pattern's
//! *contents* — not the pattern-to-user-space mapping — so it does not affect
//! the matrix this module exposes.
//!
//! [`collect`] admits one entry per live `<pattern>` element whose
//! `patternTransform` parses (the `patternUnits` cannot be composed without a
//! referencing element's bbox, which depends on the caller, so the stored
//! matrix is the parsed `patternTransform` alone — that is Chrome's
//! `patternTransform.baseVal.consolidate().matrix`). Callers that hold a bbox
//! compose the final pattern-to-user-space matrix through
//! [`compute_pattern_matrix`].
//!
//! [turbo-dom#667]: https://github.com/miaskiewicz/turbo-dom/issues/667

use std::collections::BTreeMap;

use turbo_dom::Handle;

use super::svg_ctm::{multiply, parse_svg_transform_list, Matrix};
use super::{source_id, LiveCapture, LiveTree};
use crate::layout_snapshot::SourceId;
use crate::{StyledElement, StyledNode};

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Collect each `<pattern>` element's parsed `patternTransform` matrix. An
/// absent or empty attribute admits the identity. An unparseable attribute
/// value declines (no entry) so an embedder can fall back to its stub.
pub(super) fn collect(
    live: &LiveTree<'_>,
    capture: &LiveCapture,
    styled: &[StyledNode],
) -> BTreeMap<SourceId, Matrix> {
    let mut out = BTreeMap::new();
    walk(live, capture, styled, &mut out);
    out
}

fn walk(
    live: &LiveTree<'_>,
    capture: &LiveCapture,
    nodes: &[StyledNode],
    out: &mut BTreeMap<SourceId, Matrix>,
) {
    for node in nodes {
        let StyledNode::Element(element) = node else {
            continue;
        };
        if let Some(handle) = element.source {
            if is_svg_pattern(live, handle) {
                if let Some(matrix) = admit_pattern_transform(element) {
                    out.insert(source_id(capture.document, handle), matrix);
                }
            }
        }
        walk(live, capture, &element.children, out);
    }
}

fn admit_pattern_transform(element: &StyledElement) -> Option<Matrix> {
    let raw = attribute(element, "patternTransform").unwrap_or("");
    parse_pattern_transform(raw)
}

/// Parse a `patternTransform` attribute value per the SVG transform grammar.
/// An empty value admits the identity; any syntactically invalid value
/// declines ([`None`]).
#[must_use]
pub fn parse_pattern_transform(raw: &str) -> Option<Matrix> {
    if raw.trim().is_empty() {
        return Some(IDENTITY);
    }
    parse_svg_transform_list(raw)
}

/// Compose the pattern-to-user-space matrix Chrome resolves for a
/// `<pattern patternTransform=`raw`>` with the given `patternUnits` and, for
/// `objectBoundingBox`, the referencing element's bounding box
/// `(x, y, width, height)`. Returns [`None`] if `raw` fails to parse. A
/// missing bbox for `objectBoundingBox` composes with the zero box the SVG
/// spec names for referencing elements without a bounding box
/// (`translate(0 0) · scale(0 0)`), matching Chrome's degenerate case.
#[must_use]
pub fn compute_pattern_matrix(
    raw: &str,
    units: &str,
    bbox: Option<(f64, f64, f64, f64)>,
) -> Option<Matrix> {
    let parsed = parse_pattern_transform(raw)?;
    if units == "objectBoundingBox" {
        let (bx, by, bw, bh) = bbox.unwrap_or((0.0, 0.0, 0.0, 0.0));
        let translate: Matrix = [1.0, 0.0, 0.0, 1.0, bx, by];
        let scale: Matrix = [bw, 0.0, 0.0, bh, 0.0, 0.0];
        return Some(multiply(multiply(translate, scale), parsed));
    }
    Some(parsed)
}

fn is_svg_pattern(live: &LiveTree<'_>, handle: Handle) -> bool {
    live.tree.namespace_uri(handle) == Some(SVG_NAMESPACE)
        && live.tree.local_name(handle) == Some("pattern")
}

fn attribute<'a>(element: &'a StyledElement, name: &str) -> Option<&'a str> {
    element
        .attrs
        .iter()
        .find(|attr| attr.name == name)
        .map(|attr| attr.value.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_pattern_transform_is_identity() {
        assert_eq!(parse_pattern_transform(""), Some(IDENTITY));
        assert_eq!(parse_pattern_transform("   "), Some(IDENTITY));
    }

    #[test]
    fn malformed_pattern_transform_declines() {
        assert_eq!(parse_pattern_transform("rotate("), None);
        assert_eq!(parse_pattern_transform("wobble(1)"), None);
    }

    #[test]
    fn user_space_on_use_leaves_transform_alone() {
        let got = compute_pattern_matrix(
            "matrix(1 0 0 1 10 20)",
            "userSpaceOnUse",
            Some((5.0, 7.0, 100.0, 50.0)),
        );
        assert_eq!(got, Some([1.0, 0.0, 0.0, 1.0, 10.0, 20.0]));
    }

    #[test]
    fn object_bounding_box_composes_scale_then_translate() {
        let got = compute_pattern_matrix(
            "",
            "objectBoundingBox",
            Some((10.0, 20.0, 100.0, 50.0)),
        );
        assert_eq!(got, Some([100.0, 0.0, 0.0, 50.0, 10.0, 20.0]));
    }
}
