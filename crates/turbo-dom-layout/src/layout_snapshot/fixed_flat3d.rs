//! Context witness for homogeneous affine 3D projected at real flat boundaries.
use super::{
    css_whitespace_only, display_of, finite_nonnegative_px, function, initial_or, planar_depth,
    valid_dimensions, valid_flat_function, valid_function, ComputedStyle, Display, SourceId,
    SourceIdentity, StyledNode, DEFAULT_FONT_SIZE,
};

pub(super) fn uses_depth(style: &ComputedStyle) -> bool {
    let Some(mut remaining) = style.get("transform") else {
        return false;
    };
    while let Some((name, args, tail)) = function(remaining.trim()) {
        if ["rotatex", "rotatey", "translatez", "scalez"]
            .iter()
            .any(|kind| name.eq_ignore_ascii_case(kind))
        {
            return true;
        }
        if ["matrix3d", "translate3d", "scale3d", "rotate3d"]
            .iter()
            .any(|kind| name.eq_ignore_ascii_case(kind))
            && !planar_depth(name, args)
        {
            return true;
        }
        remaining = tail;
    }
    false
}

pub(super) fn functions(style: &ComputedStyle) -> bool {
    let Some(mut remaining) = style.get("transform") else {
        return false;
    };
    if !css_whitespace_only(remaining) {
        return false;
    }
    let depth = uses_depth(style);
    let mut any = false;
    while !remaining.trim().is_empty() {
        let Some((name, args, tail)) = function(remaining.trim()) else {
            return false;
        };
        if !function_grammar(name, args, depth) {
            return false;
        }
        let args: Vec<_> = args.split(',').map(str::trim).collect();
        if !crate::layout::value::flat_function_supported(&name.to_ascii_lowercase(), &args) {
            return false;
        }
        any = true;
        remaining = tail;
    }
    any
}

fn function_grammar(name: &str, args: &str, depth: bool) -> bool {
    if depth {
        valid_flat_function(name, args)
    } else {
        valid_function(name, args)
    }
}

fn source_style(style: &ComputedStyle) -> bool {
    style.has_html_clip_reference()
        && style.has_cascade_provenance()
        && !style.has_variable_error()
        && style.get("-internal-top-layer").is_none()
}

fn flat_effects(style: &ComputedStyle) -> bool {
    initial_or(style, "transform-style", &["flat"])
        && initial_or(style, "perspective", &["none"])
        && initial_or(style, "backface-visibility", &["visible"])
        && initial_or(style, "transform-box", &["view-box", "border-box"])
        && ["translate", "rotate", "scale", "filter", "backdrop-filter"]
            .iter()
            .all(|property| initial_or(style, property, &["none"]))
}

fn physical_context(style: &ComputedStyle) -> bool {
    initial_or(style, "writing-mode", &["horizontal-tb"])
        && initial_or(style, "direction", &["ltr"])
        && initial_or(style, "zoom", &["1", "normal"])
}

pub(super) fn context_style(style: &ComputedStyle) -> bool {
    source_style(style)
        && flat_effects(style)
        && physical_context(style)
        && (initial_or(style, "transform", &["none", "initial", "unset"]) || functions(style))
}

fn owner_box(style: &ComputedStyle) -> bool {
    display_of(style) == Display::Block
        && ["width", "height"]
            .iter()
            .all(|name| style.get(name).is_some_and(finite_nonnegative_px))
        && valid_dimensions(style)
}

pub(super) fn owner(style: &ComputedStyle) -> bool {
    context_style(style)
        && uses_depth(style)
        // Non-initial depth already requires functions in context_style.
        && owner_box(style)
        && style
            .get("transform-origin")
            .is_none_or(css_whitespace_only)
        && crate::layout::value::flat_origin_supported(style, DEFAULT_FONT_SIZE)
}

pub(super) fn owner_element(element: &crate::StyledElement) -> bool {
    matches!(&element.tag,crate::Tag::Html(name) if !matches!(name.as_str(),"br"|"img"|"input"|"button"|"iframe"|"video"|"audio"|"canvas"|"object"|"embed"|"textarea"|"select"|"meter"|"progress"))
        && owner(&element.style)
}

// Structural owner candidacy for depth-scope admission: checks only the
// element's own tag + box geometry + transform-origin / flat-origin validity,
// without requiring cascade provenance or the HTML-clip reference a real
// cascade stamps on. Used by `verify_depth_scope` to tell "could have been a
// flat-3D owner but wasn't admitted by the forest-level walk" (admit the
// depth) from "cannot be a flat-3D owner at all" (reject, matching the
// existing clamped / origin flat-3D contracts).
pub(super) fn structurally_owner(element: &crate::StyledElement) -> bool {
    matches!(&element.tag,crate::Tag::Html(name) if !matches!(name.as_str(),"br"|"img"|"input"|"button"|"iframe"|"video"|"audio"|"canvas"|"object"|"embed"|"textarea"|"select"|"meter"|"progress"))
        && owner_box(&element.style)
        && element
            .style
            .get("transform-origin")
            .is_none_or(css_whitespace_only)
        && crate::layout::value::flat_origin_supported(&element.style, DEFAULT_FONT_SIZE)
}

fn input_sizes(roots: usize, identities: usize) -> bool {
    roots <= 256 && identities <= 4096
}

pub(super) fn enabled(nodes: &[StyledNode], identities: &[SourceIdentity]) -> bool {
    const BUDGET: usize = 256;
    if !input_sizes(nodes.len(), identities.len()) {
        return false;
    }
    let ids: std::collections::BTreeMap<_, _> = identities
        .iter()
        .map(|id| (id.path.as_slice(), id.id))
        .collect();
    let mut pending: Vec<_> = nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node, vec![index]))
        .collect();
    let mut seen = 0;
    let mut any = false;
    while let Some((node, path)) = pending.pop() {
        seen += 1;
        let StyledNode::Element(element) = node else {
            continue;
        };
        if display_of(&element.style) == Display::None {
            continue;
        }
        if !qualified(element, &path, &ids) {
            return false;
        }
        let depth = uses_depth(&element.style);
        if depth && !owner_element(element) {
            return false;
        }
        any |= depth;
        if element.children.len() > BUDGET.saturating_sub(seen + pending.len()) {
            return false;
        }
        for (index, child) in element.children.iter().enumerate() {
            let mut next = path.clone();
            next.push(index);
            pending.push((child, next));
        }
    }
    any
}

fn qualified(
    element: &crate::StyledElement,
    path: &[usize],
    ids: &std::collections::BTreeMap<&[usize], SourceId>,
) -> bool {
    context_style(&element.style)
        && element
            .source
            .is_some_and(|source| ids.get(path).is_some_and(|id| id.0 as u32 == source.raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affine_flat_3d_function_guard_rejects_real_css_syntax_and_untrusted_styles() {
        assert!(!functions(&ComputedStyle::default()));
        for value in ["\u{a0}rotateX(0deg)", "rotateX(0deg) trailing", "rotateX()"] {
            let style = ComputedStyle::from_pairs([("transform", value)]);
            assert!(!functions(&style), "{value}");
        }
        for value in ["translate(2px,3px)", "scale3d(1,1,1)"] {
            let style = ComputedStyle::from_pairs([("transform", value)]);
            assert!(functions(&style));
            assert!(!uses_depth(&style));
        }
        assert!(!context_style(&ComputedStyle::default()));
        assert!(!owner(&ComputedStyle::default()));
    }

    #[test]
    fn affine_flat_3d_input_size_guard_checks_both_exact_limits() {
        for (roots, identities, expected) in [
            (0, 0, true),
            (256, 4096, true),
            (257, 0, false),
            (1, 4097, false),
        ] {
            assert_eq!(input_sizes(roots, identities), expected);
        }
    }
}

#[cfg(test)]
mod used_number_policy_tests {
    use super::*;

    #[test]
    fn affine_flat_3d_clamped_numbers_are_scoped_to_depth_transform_styles() {
        let plain = ComputedStyle::from_pairs([("transform", "scale(1e100)")]);
        let depth = ComputedStyle::from_pairs([("transform", "scale(1e100) rotateY(0deg)")]);
        let clamped = ComputedStyle::from_pairs([("transform", "scaleZ(1e100)")]);
        assert!(!functions(&plain));
        assert!(functions(&depth));
        assert!(functions(&clamped));
        assert!(!context_style(&clamped));
    }
}

#[cfg(test)]
mod final_flat_3d_budget_gap_tests {
    use super::*;

    #[test]
    fn affine_flat_3d_enabled_rejects_actual_257_root_forest_before_source_walk() {
        let tree = turbo_dom::Tree::parse(&format!("<body>{}</body>", "<div></div>".repeat(257)));
        let roots = tree.get_elements_by_tag_name("div");
        assert_eq!(roots.len(), 257);
        let input = crate::style::StyleInput {
            view: crate::style::TreeView::new(&tree),
            roots: crate::style::Roots::Detached(&roots),
        };
        let cascade = crate::build_cascade(
            "",
            "div{display:block;width:8px;height:6px;transform:rotateX(0deg)}",
            crate::style::TokenSet::default(),
        );
        let nodes = crate::style_input(&input, &cascade, &crate::style::StyleOptions::default());
        let identities: Vec<_> = roots
            .iter()
            .enumerate()
            .map(|(index, source)| SourceIdentity {
                id: SourceId(u64::from(source.raw())),
                path: vec![index],
            })
            .collect();
        assert_eq!(nodes.len(), 257);
        assert!(!enabled(&nodes, &identities));
    }
}

#[cfg(test)]
mod final_flat_3d_source_gap_tests {
    use super::*;

    #[test]
    fn affine_flat_3d_clip_context_cannot_bless_uncascaded_style() {
        let tree = turbo_dom::Tree::parse("<div></div>");
        let roots = tree.get_elements_by_tag_name("div");
        let input = crate::style::StyleInput {
            view: crate::style::TreeView::new(&tree),
            roots: crate::style::Roots::Detached(&roots),
        };
        let cascade = crate::build_cascade(
            "",
            "div{display:block;width:8px;height:6px;transform:rotateX(0deg)}",
            crate::style::TokenSet::default(),
        );
        let styled = crate::style_input(&input, &cascade, &crate::style::StyleOptions::default());
        let StyledNode::Element(element) = &styled[0] else {
            panic!("real div")
        };
        assert!(context_style(&element.style));
        let borrowed = ComputedStyle::from_pairs([("transform", "rotateX(0deg)")])
            .with_native_clip_context_from(&element.style, 1.);
        assert!(borrowed.has_html_clip_reference());
        assert!(!borrowed.has_cascade_provenance());
        assert!(!context_style(&borrowed));
        let css = format!(
            "div{{--chunk:'{}';{}}}",
            "a".repeat(8190),
            "content:var(--chunk);".repeat(513)
        );
        let cascade = crate::build_cascade("", &css, crate::style::TokenSet::default());
        let failed = crate::style_input(&input, &cascade, &crate::style::StyleOptions::default());
        let StyledNode::Element(element) = &failed[0] else {
            panic!("real div")
        };
        assert!(element.style.has_html_clip_reference());
        assert!(element.style.has_cascade_provenance());
        assert!(element.style.has_variable_error());
        assert!(!context_style(&element.style));
    }
}
