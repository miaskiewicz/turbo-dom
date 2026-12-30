//! A source-bound native allocation witness, never an author capability flag.
use crate::{ComputedStyle, StyledElement, StyledNode};
use std::collections::BTreeMap;

#[derive(Debug)]
pub(crate) struct Witness {
    styles: BTreeMap<u64, ComputedStyle>,
}

pub(super) fn has_flex(element: &StyledElement) -> bool {
    use crate::layout::value::{display_of, Display};
    matches!(
        display_of(&element.style),
        Display::Flex | Display::InlineFlex
    )
}

impl Witness {
    // Only the live producer calls this after its exact, bounded pre/post source
    // witness succeeds. Context marking is trusted native work after that hook.
    // On the admitted live path, private tokens are stamped only on cascade
    // styles; exact pre/post equality prevents a provenance-free replacement.
    // Keep the defensive check; the finite proof is in batch10-674 evidence.
    pub(super) fn from_verified(nodes: &[StyledNode]) -> Option<Self> {
        let mut styles = BTreeMap::new();
        let mut pending: Vec<_> = nodes.iter().collect();
        let mut remaining = super::GRID_WITNESS_MAX_NODES;
        while let Some(node) = pending.pop() {
            remaining = remaining.checked_sub(1)?;
            if let StyledNode::Element(element) = node {
                let (id, _) = element.style.native_source_order()?;
                if !element.style.has_cascade_provenance()
                    || styles.insert(id, element.style.clone()).is_some()
                {
                    return None;
                }
                pending.extend(&element.children);
            }
        }
        Some(Self { styles })
    }

    pub(crate) fn simple_ancestry(&self, style: &ComputedStyle) -> bool {
        let Some((_, owner)) = style.native_source_order() else {
            return false;
        };
        let mut count = 0;
        for ancestor in self.styles.values() {
            // from_verified inserts only stamped styles from the exact forest.
            let (_, path) = ancestor
                .native_source_order()
                .expect("verified native source path");
            if path.len() < owner.len() && owner.starts_with(path) {
                count += 1;
                if !simple_block(ancestor) {
                    return false;
                }
            }
        }
        // Stamped roots have one path component; every parent is an element.
        count == owner.len().saturating_sub(1)
    }

    pub(crate) fn matches_style(&self, style: &ComputedStyle) -> bool {
        style
            .native_source_order()
            .is_some_and(|(id, _)| self.styles.get(&id) == Some(style))
    }
}

// Called only after the same bounded source traversal has succeeded.
pub(super) fn contains_flex(nodes: &[StyledNode]) -> bool {
    let mut pending: Vec<_> = nodes.iter().collect();
    let mut remaining = super::GRID_WITNESS_MAX_NODES;
    while let Some(node) = pending.pop() {
        let Some(next) = remaining.checked_sub(1) else {
            return false;
        };
        remaining = next;
        if let StyledNode::Element(element) = node {
            if has_flex(element) {
                return true;
            }
            pending.extend(&element.children);
        }
    }
    false
}

pub(super) fn unchanged(before: Option<&[StyledNode]>, after: &[StyledNode]) -> bool {
    before.is_some_and(|before| before == after) && contains_flex(after)
}

fn simple_block(style: &ComputedStyle) -> bool {
    crate::layout::value::display_of(style) == crate::layout::value::Display::Block
        && plain_context(style)
        && [
            ("writing-mode", "horizontal-tb"),
            ("direction", "ltr"),
            ("position", "static"),
            ("float", "none"),
            ("visibility", "visible"),
        ]
        .into_iter()
        .all(|(property, expected)| literal_or_absent(style, property, expected))
}

/// The initial allocation profile does not reinterpret existing CB certificates.
pub(crate) fn plain_context(style: &ComputedStyle) -> bool {
    !style.has_stacking_context()
        && [
            ("transform", "none"),
            ("translate", "none"),
            ("rotate", "none"),
            ("scale", "none"),
            ("perspective", "none"),
            ("filter", "none"),
            ("backdrop-filter", "none"),
            ("offset-path", "none"),
            ("transform-style", "flat"),
            ("will-change", "auto"),
            ("contain", "none"),
            ("container-type", "normal"),
            ("content-visibility", "visible"),
        ]
        .into_iter()
        .all(|(property, expected)| literal_or_absent(style, property, expected))
        && style
            .get("zoom")
            .is_none_or(|value| matches!(value.trim(), "1" | "normal"))
}

fn literal_or_absent(style: &ComputedStyle, property: &str, expected: &str) -> bool {
    style
        .get(property)
        .is_none_or(|value| value.trim().eq_ignore_ascii_case(expected))
}
