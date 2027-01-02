//! Pure predicate: does a `container-type` property value promote the
//! element to a containing block for `position: fixed` descendants?
//!
//! Per CSS Containment 3 §4 `container-type` establishes a query container
//! for `@container` queries. It is distinct from `contain` and does NOT by
//! itself promote the element to a containing block for `position: fixed`
//! descendants — only `contain: layout | paint | strict` (and `transform`,
//! `will-change: transform`, `perspective`, etc.) perform that promotion.
//! Chrome 158 follows the spec: a fixed child of an absolutely-positioned
//! owner with `container-type: inline-size` / `size` / `normal` falls back
//! to the viewport containing block, not the owner.
//!
//! The predicate therefore always returns `false`. It is encoded explicitly
//! (rather than omitted) so the Chrome 158 fixture
//! (`tests/fixtures/fixed-container-queries-chrome158.json`) can pin the
//! behaviour and catch any future regression. Combined ownership
//! (`container-type` + `transform`, `container-type` + `will-change:
//! transform`) still promotes, but that promotion comes from the other
//! property; this helper's domain is `container-type` alone.
//!
//! This stays a pure helper; adoption into `fixed_containing.rs`'s scope
//! machinery is a follow-up slice.

use super::ComputedStyle;

/// Returns `false` for every `container-type` value.
///
/// `container-type` alone does not create a containing block for fixed
/// descendants in Chrome 158, matching CSS Containment 3. The function is
/// a function of the property value alone and ignores other declarations
/// (callers compose it with the other fixed-CB predicates).
#[must_use]
pub fn container_type_creates_fixed_cb(_style: &ComputedStyle) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::container_type_creates_fixed_cb;
    use crate::style::ComputedStyle;

    fn style(pairs: &[(&str, &str)]) -> ComputedStyle {
        ComputedStyle::from_pairs(pairs.iter().copied())
    }

    #[test]
    fn missing_property_rejects() {
        assert!(!container_type_creates_fixed_cb(&style(&[])));
    }

    #[test]
    fn normal_rejects() {
        assert!(!container_type_creates_fixed_cb(&style(&[(
            "container-type",
            "normal",
        )])));
    }

    #[test]
    fn inline_size_rejects() {
        assert!(!container_type_creates_fixed_cb(&style(&[(
            "container-type",
            "inline-size",
        )])));
    }

    #[test]
    fn size_rejects() {
        assert!(!container_type_creates_fixed_cb(&style(&[(
            "container-type",
            "size",
        )])));
    }

    #[test]
    fn uppercase_rejects() {
        assert!(!container_type_creates_fixed_cb(&style(&[(
            "container-type",
            "INLINE-SIZE",
        )])));
    }

    #[test]
    fn whitespace_rejects() {
        assert!(!container_type_creates_fixed_cb(&style(&[(
            "container-type",
            " size ",
        )])));
    }

    #[test]
    fn with_container_name_rejects() {
        // The query-container name is orthogonal to the fixed-CB question.
        assert!(!container_type_creates_fixed_cb(&style(&[
            ("container-type", "inline-size"),
            ("container-name", "card"),
        ])));
    }

    #[test]
    fn other_fixed_cb_properties_do_not_affect_this_predicate() {
        // Transform / will-change promote through other predicates. This
        // helper reports container-type's own contribution, which is zero.
        assert!(!container_type_creates_fixed_cb(&style(&[
            ("container-type", "size"),
            ("transform", "translate(10px,20px)"),
        ])));
        assert!(!container_type_creates_fixed_cb(&style(&[
            ("container-type", "inline-size"),
            ("will-change", "transform"),
        ])));
    }
}
