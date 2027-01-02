//! Pure predicate: does a `perspective` property value promote the element to
//! a containing block for `position: fixed` descendants?
//!
//! Per CSS Transforms 2 §6, a positive `<length>` value of `perspective`
//! establishes a new containing block for fixed-position descendants (the
//! same promotion `transform: translateZ(0)` performs). `none`, `0`, and
//! negative values are not promotions — `none` is the keyword fallback,
//! `0` collapses to the identity projection and is treated as `none`, and
//! negative lengths are invalid (fall back to `none`). Percentages are not
//! valid for `perspective`.
//!
//! Depth itself has no effect on the 2D fixed-descendant layout rect, so the
//! admission is a function of the property value alone. This module stays a
//! pure helper; the fixed-containing predicate adoption is a follow-up.

use super::ComputedStyle;
use crate::layout::value::{parse_length_pct, LengthPct, DEFAULT_FONT_SIZE};

/// Returns `true` iff `perspective` parses to a positive finite `<length>`.
///
/// Returns `false` when `perspective` is absent, `none`, a percentage, a
/// `calc()` that resolves to a non-length, zero, negative, or non-finite.
#[must_use]
pub fn creates_fixed_cb_via_perspective(style: &ComputedStyle) -> bool {
    let Some(raw) = style.get("perspective") else {
        return false;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return false;
    }
    // CSS unit identifiers are ASCII case-insensitive. `parse_length_pct`
    // matches lowercase unit suffixes, so fold the whole value before parsing.
    let folded = trimmed.to_ascii_lowercase();
    match parse_length_pct(&folded, DEFAULT_FONT_SIZE) {
        Some(LengthPct::Px(v)) => v.is_finite() && v > 0.0,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::creates_fixed_cb_via_perspective;
    use crate::style::ComputedStyle;

    fn style(value: &str) -> ComputedStyle {
        ComputedStyle::from_pairs([("perspective", value)])
    }

    #[test]
    fn missing_property_rejects() {
        let empty = ComputedStyle::from_pairs(std::iter::empty::<(String, String)>());
        assert!(!creates_fixed_cb_via_perspective(&empty));
    }

    #[test]
    fn none_keyword_rejects() {
        assert!(!creates_fixed_cb_via_perspective(&style("none")));
        assert!(!creates_fixed_cb_via_perspective(&style("  NONE  ")));
    }

    #[test]
    fn zero_rejects() {
        assert!(!creates_fixed_cb_via_perspective(&style("0")));
        assert!(!creates_fixed_cb_via_perspective(&style("0px")));
        assert!(!creates_fixed_cb_via_perspective(&style("0.0px")));
    }

    #[test]
    fn negative_rejects() {
        assert!(!creates_fixed_cb_via_perspective(&style("-10px")));
        assert!(!creates_fixed_cb_via_perspective(&style("-0.5px")));
    }

    #[test]
    fn positive_length_admits() {
        assert!(creates_fixed_cb_via_perspective(&style("10px")));
        assert!(creates_fixed_cb_via_perspective(&style("100px")));
        assert!(creates_fixed_cb_via_perspective(&style("500px")));
        assert!(creates_fixed_cb_via_perspective(&style("1000px")));
    }

    #[test]
    fn case_insensitive_unit_admits() {
        assert!(creates_fixed_cb_via_perspective(&style("10PX")));
    }

    #[test]
    fn calc_positive_admits() {
        assert!(creates_fixed_cb_via_perspective(&style(
            "calc(50px + 50px)"
        )));
    }

    #[test]
    fn percentage_rejects() {
        // `perspective` does not accept percentages; even if the parser were
        // to admit one, the pure-length guard rejects it.
        assert!(!creates_fixed_cb_via_perspective(&style("50%")));
    }

    #[test]
    fn empty_rejects() {
        assert!(!creates_fixed_cb_via_perspective(&style("")));
        assert!(!creates_fixed_cb_via_perspective(&style("   ")));
    }
}
