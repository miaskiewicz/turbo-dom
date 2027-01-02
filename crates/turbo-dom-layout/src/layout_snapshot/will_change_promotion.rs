//! Pure `will-change` fixed-containing-block promotion predicate.
//!
//! CSS Will-Change §2 phrases the rule as "if a non-initial value of the
//! named property would create a fixed containing block, then naming it in
//! `will-change` does the same." Chrome 158 narrows that spec in two ways
//! the predicate must mirror, since the integration test compares its
//! result against Chrome's `getBoundingClientRect` directly:
//!
//! 1. The promoting set is exactly `transform`, `filter`, `perspective`.
//!    `opacity`, `clip-path`, `mask`, and `isolation` create a stacking
//!    context but NOT a fixed containing block, so they never trigger the
//!    promotion through `will-change` alone — see the Chrome 158 fixture
//!    rows `opacity-alone`, `clip-path-alone`, `mask-alone`,
//!    `isolation-alone`.
//! 2. The `auto` keyword poisons the whole list. Chrome treats any value
//!    whose comma-separated list contains `auto` as non-promoting, even if
//!    another element would promote on its own (fixture row
//!    `auto-then-transform`).
//!
//! Scope: a pure predicate, not a style hook. Routing this predicate into
//! the fixed-containing admission in [`super::fixed_containing`] is a
//! separate step; this module only answers the question for one computed
//! style.

use crate::ComputedStyle;

/// Does this element's `will-change` declaration, on its own, create a
/// fixed containing block the way Chrome 158 does?
///
/// Returns `true` iff the computed `will-change` value lists at least one
/// of `transform`, `filter`, `perspective` and does not contain the
/// `auto` keyword. Returns `false` for every other value, including an
/// unset `will-change`, `auto`, `scroll-position`, `contents`, an unknown
/// property name, and any list containing `auto`.
#[must_use]
pub fn will_change_creates_fixed_cb(style: &ComputedStyle) -> bool {
    value_creates_fixed_cb(style.get("will-change").unwrap_or("auto"))
}

/// Parse-level entry point: the same answer, directly from the authored
/// value. An empty value and a missing declaration both return `false`.
#[must_use]
pub fn value_creates_fixed_cb(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return false;
    }
    let mut promotes = false;
    for raw in trimmed.split(',') {
        let ident = raw.trim().to_ascii_lowercase();
        if ident == "auto" {
            return false;
        }
        if ident_promotes(&ident) {
            promotes = true;
        }
    }
    promotes
}

fn ident_promotes(ident: &str) -> bool {
    matches!(ident, "transform" | "filter" | "perspective")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ComputedStyle;

    fn style(value: &str) -> ComputedStyle {
        ComputedStyle::from_pairs([("will-change", value)])
    }

    #[test]
    fn chrome_promoting_values_promote() {
        for v in ["transform", "filter", "perspective"] {
            assert!(
                will_change_creates_fixed_cb(&style(v)),
                "`will-change: {v}` must promote"
            );
        }
    }

    #[test]
    fn stacking_context_only_values_do_not_promote() {
        // These create a stacking context but not a fixed containing block.
        for v in ["opacity", "clip-path", "mask", "isolation"] {
            assert!(
                !will_change_creates_fixed_cb(&style(v)),
                "`will-change: {v}` must not promote in Chrome 158"
            );
        }
    }

    #[test]
    fn keyword_values_do_not_promote() {
        for v in ["auto", "scroll-position", "contents", "foo", ""] {
            assert!(
                !will_change_creates_fixed_cb(&style(v)),
                "`will-change: {v}` must not promote"
            );
        }
    }

    #[test]
    fn list_promotes_on_any_promoting_ident_without_auto() {
        assert!(will_change_creates_fixed_cb(&style("transform, opacity")));
        assert!(will_change_creates_fixed_cb(&style("filter, perspective")));
        assert!(!will_change_creates_fixed_cb(&style(
            "foo, scroll-position"
        )));
    }

    #[test]
    fn auto_in_list_poisons_whole_list() {
        assert!(!will_change_creates_fixed_cb(&style("auto, transform")));
        assert!(!will_change_creates_fixed_cb(&style("transform, auto")));
    }

    #[test]
    fn ascii_case_insensitive() {
        assert!(will_change_creates_fixed_cb(&style("TRANSFORM")));
        assert!(will_change_creates_fixed_cb(&style("Filter")));
    }

    #[test]
    fn missing_declaration_is_auto() {
        let empty = ComputedStyle::default();
        assert!(!will_change_creates_fixed_cb(&empty));
    }
}
