//! First proved vertical profile: definite HTML blocks and direct fixed leaves.
//! General in-flow/orthogonal content and projective contexts remain separate.
use super::{
    certify_single_grid_descendants, css_whitespace_only, display_of, finite_explicit_top,
    finite_nonnegative_px, initial_or, supported_containing_block, valid_dimensions,
    CertificateState, CertificateVisit, ComputedStyle, Display, Scope, StyledNode,
    WillChangeCertificate, MAX_ANCESTRY_UNITS,
};

pub(super) fn scope_owner(element: &crate::StyledElement, scope: Scope) -> bool {
    scope.allow_grid && !scope.transformed && !scope.complex_context && owner(element)
}

pub(super) fn scope_box(element: &crate::StyledElement, scope: Scope) -> bool {
    (scope.vertical_child && scope.allow_grid && leaf(element)) || scope_owner(element, scope)
}

fn common(style: &ComputedStyle) -> bool {
    style.has_html_clip_reference()
        && style.has_cascade_provenance()
        && !style.has_variable_error()
        && display_of(style) == Display::Block
        && valid_dimensions(style)
        && ["width", "height"]
            .into_iter()
            .all(|name| style.get(name).is_some_and(finite_nonnegative_px))
}

fn effects(style: &ComputedStyle) -> bool {
    initial_or(style, "transform-style", &["flat"])
        && initial_or(style, "perspective", &["none"])
        && ["translate", "rotate", "scale", "filter", "backdrop-filter"]
            .into_iter()
            .all(|name| initial_or(style, name, &["none"]))
        && initial_or(style, "contain", &["none"])
        && initial_or(style, "content-visibility", &["visible"])
        && initial_or(style, "will-change", &["auto"])
        && overflow_safe(style)
}

fn overflow_safe(style: &ComputedStyle) -> bool {
    ["overflow", "overflow-x", "overflow-y"]
        .into_iter()
        .all(|name| initial_or(style, name, &["visible", "hidden", "clip"]))
}

fn frame(style: &ComputedStyle) -> bool {
    style
        .iter()
        .all(|(name, value)| !frame_property(name) || zero_frame_property(name, value))
        && initial_or(style, "box-sizing", &["content-box", "border-box"])
        && initial_or(style, "float", &["none"])
        && initial_or(style, "zoom", &["1", "normal"])
}

fn frame_property(name: &str) -> bool {
    name.starts_with("margin") || name.starts_with("padding") || name.starts_with("border")
}

fn zero_frame_property(name: &str, value: &str) -> bool {
    if name.starts_with("border") && name.ends_with("-color") {
        return true;
    }
    if !css_whitespace_only(value) {
        return false;
    }
    let mut parts = value.split_ascii_whitespace();
    let count = parts.clone().take(5).count();
    if count == 0 || count > 4 {
        return false;
    }
    if name.starts_with("border") && name.ends_with("-style") {
        return parts.all(|part| matches!(part, "none" | "hidden"));
    }
    parts.all(|part| {
        part.strip_suffix("px")
            .or_else(|| part.strip_suffix('%'))
            .unwrap_or(part)
            .parse::<f64>()
            == Ok(0.0)
    })
}

fn ordinary_box(element: &crate::StyledElement) -> bool {
    matches!(&element.tag, crate::Tag::Html(name) if !matches!(name.as_str(), "br" | "img" | "input" | "button" | "iframe" | "video" | "audio" | "canvas" | "object" | "embed" | "textarea" | "select" | "meter" | "progress"))
}

fn box_profile(element: &crate::StyledElement) -> bool {
    ordinary_box(element)
        && common(&element.style)
        && effects(&element.style)
        && frame(&element.style)
}

fn axis(style: &ComputedStyle, start: &str, end: &str) -> bool {
    if ![start, end]
        .into_iter()
        .all(|name| style.get(name).is_none_or(css_whitespace_only))
    {
        return false;
    }
    let explicit = |name| {
        style
            .get(name)
            .filter(|value| !value.trim().eq_ignore_ascii_case("auto"))
    };
    match (explicit(start), explicit(end)) {
        (Some(value), None) | (None, Some(value)) => finite_explicit_top(value),
        _ => false,
    }
}

pub(super) fn leaf(element: &crate::StyledElement) -> bool {
    box_profile(element)
        && element.children.is_empty()
        && element
            .style
            .get("position")
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("fixed"))
        && axis(&element.style, "left", "right")
        && axis(&element.style, "top", "bottom")
}

pub(super) fn owner(element: &crate::StyledElement) -> bool {
    owner_box(element)
        && !element.children.is_empty()
        && element
            .children
            .iter()
            .all(|node| matches!(node, StyledNode::Element(child) if leaf(child)))
}

fn owner_box(element: &crate::StyledElement) -> bool {
    let style = &element.style;
    style
        .get("writing-mode")
        .is_some_and(|value| matches!(value.trim(), "vertical-rl" | "vertical-lr"))
        && style
            .get("position")
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("absolute"))
        && initial_or(style, "direction", &["ltr", "rtl"])
        && box_profile(element)
        && supported_containing_block(style)
        && axis(style, "left", "right")
        && axis(style, "top", "bottom")
}

pub(super) fn certify(visit: &CertificateVisit, state: &mut CertificateState) -> Option<()> {
    if !owner(visit.element) {
        return Some(());
    }
    if visit.unsafe_ancestor || !visit.complete {
        return None;
    }
    // Complete visits have IDs. Queue/node and work bounds also make
    // usize overflow unreachable here (at most 32,768 + 4,097 units).
    let id = visit.id?;
    let mut chain = visit.ancestors.clone();
    chain.push((id, visit.element.style.clone()));
    *state.units = state.units.checked_add(chain.len())?;
    if *state.units > MAX_ANCESTRY_UNITS {
        return None;
    }
    state.out.insert(
        id,
        WillChangeCertificate {
            chain: chain.clone(),
            siblings: Vec::new(),
        },
    );
    certify_single_grid_descendants(visit.element, visit.path, &chain, state)
}

#[cfg(test)]
#[path = "fixed_vertical_tests.rs"]
mod tests;
