use super::{SnapshotError, SourceId, SourceIdentity, WillChangeCertificate};
use crate::layout::value::{display_of, parse_length_pct, Display, DEFAULT_FONT_SIZE};
use crate::{ComputedStyle, StyledNode};

#[path = "fixed_vertical.rs"]
mod vertical;

#[path = "fixed_flat3d.rs"]
mod flat3d;

#[derive(Clone, Copy, Default)]
struct Scope {
    transformed: bool,
    flat_3d: bool,
    unsupported: bool,
    complex_context: bool,
    preserve_3d: bool,
    auto_direct_only: bool,
    allow_auto: bool,
    allow_will_change: bool,
    allow_grid: bool,
    parent_flex_or_grid: bool,
    parent_simple_flex: bool,
    parent_column: bool,
    parent_grid: bool,
    vertical_child: bool,
    // Set once an owner is admitted by `safe_vertical_rl_transformed_owner`.
    // Propagates to descendants so a `writing-mode: vertical-rl` on a fixed
    // leaf — inherited or explicit — does not re-trip `complex_layout`.
    vertical_rl_owner: bool,
    // Set once an owner is admitted by `safe_vertical_lr_transformed_owner`.
    // Propagates to descendants so a `writing-mode: vertical-lr` on a fixed
    // leaf — inherited or explicit — does not re-trip `complex_layout`.
    vertical_lr_owner: bool,
    // Set once an owner is admitted by `safe_sideways_rl_transformed_owner`.
    // Propagates to descendants so a `writing-mode: sideways-rl` on a fixed
    // leaf — inherited or explicit — does not re-trip `complex_layout`.
    // Chrome collapses `sideways-rl` onto the same block/inline axes as
    // `vertical-rl` for placement (only glyph orientation differs), so the
    // descendant fixed-leaf rects match vertical-rl within 0.001 px.
    sideways_rl_owner: bool,
    // Set once an owner is admitted by `safe_sideways_lr_transformed_owner`.
    // Propagates to descendants so a `writing-mode: sideways-lr` on a fixed
    // leaf — inherited or explicit — does not re-trip `complex_layout`.
    sideways_lr_owner: bool,
    // Set once a `horizontal-tb` transformed fixed owner was admitted while
    // its own `direction: rtl` was recorded. The baseline horizontal-tb path
    // does not need this — logical insets expand into physical left/right
    // by cascade — but a descendant that flips `direction` back to `ltr`
    // would require an unverified bidi placement path at the fixed leaf, so
    // `breaks_horizontal_tb_rtl_owner` rejects it.
    horizontal_tb_rtl_owner: bool,
    // Direction of the admitted transformed fixed owner (true = rtl). Only
    // meaningful when `vertical_rl_owner`, `vertical_lr_owner`,
    // `sideways_rl_owner`, `sideways_lr_owner`, or
    // `horizontal_tb_rtl_owner` is set. A descendant that explicitly flips
    // `direction` away from the owner drops out of the proven profile —
    // its inset frame would no longer match the owner's — and is rejected
    // by the matching `breaks_*_owner` predicate.
    rtl_owner: bool,
    // Set once a single non-containing-block wrapper between the admitted
    // transformed fixed owner and its fixed leaf has changed `writing-mode`
    // and/or declared an explicit `direction: rtl`. The leaf's physical
    // top/left insets still resolve against the outer owner's rect, so the
    // Chrome 158 rect matches within 1/64 px. Once tolerated, the scope
    // may only admit one such wrapper (further orthogonal wm/direction
    // changes on descendants return to the strict `breaks_*_owner` check).
    cross_wm_rtl_wrapper_active: bool,
}

type OwnerCertificates = Option<std::collections::BTreeMap<SourceId, WillChangeCertificate>>;
pub(super) struct ValidationEvidence {
    pub(super) planar_live_enabled: bool,
    pub(super) will_change_owners: OwnerCertificates,
    pub(super) grid_owner_evidence: OwnerCertificates,
    pub(super) flat_3d_projection: bool,
    pub(super) unavailable_3d_paint: bool,
}

fn css_whitespace_node(node: &StyledNode) -> bool {
    matches!(node, StyledNode::Text(text) if text.chars().all(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c')))
}

fn ignored_whitespace(parent: &crate::style::StyledElement, node: &StyledNode) -> bool {
    css_whitespace_node(node)
        && (matches!(
            display_of(&parent.style),
            Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid
        ) || parent.style.get("white-space").is_none_or(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "normal" | "nowrap"
            )
        }))
}

fn formatting_child_count(element: &crate::style::StyledElement) -> usize {
    element
        .children
        .iter()
        .filter(|node| !ignored_whitespace(element, node))
        .count()
}

// Only proof copies drop non-rendering text; captured source paths stay intact.
fn proof_without_whitespace(
    element: &crate::style::StyledElement,
) -> Option<crate::style::StyledElement> {
    fn prune(element: &mut crate::style::StyledElement) {
        let children = std::mem::take(&mut element.children);
        element.children = children
            .into_iter()
            .filter(|node| !ignored_whitespace(element, node))
            .collect();
        for node in &mut element.children {
            if let StyledNode::Element(child) = node {
                prune(child);
            }
        }
    }

    let mut pending = vec![element];
    let mut budget = 4096usize;
    let mut found = false;
    while let Some(element) = pending.pop() {
        budget = budget.checked_sub(element.children.len().checked_add(1)?)?;
        for node in &element.children {
            found |= ignored_whitespace(element, node);
            if let StyledNode::Element(child) = node {
                pending.push(child);
            }
        }
    }
    if !found {
        return None;
    }
    let mut out = element.clone();
    prune(&mut out);
    Some(out)
}

pub(super) fn validate(
    nodes: &[StyledNode],
    identities: &[SourceIdentity],
    transformed: bool,
    allow_auto: bool,
    grid_live_evidence: bool,
) -> Result<ValidationEvidence, SnapshotError> {
    let certificates = will_change_certificates(nodes, identities);
    let will_change_enabled = certificates.is_some();
    let grid_certificates = if allow_auto && grid_live_evidence {
        grid_certificates(nodes, identities)
    } else {
        None
    };
    let grid_enabled = grid_certificates.is_some();
    let mut safe_descendants = std::collections::HashMap::new();
    let mut visible_nodes = 0;
    let mut has_depth = false;
    let mut unavailable_3d_paint = false;
    collect_planar_safety(
        nodes,
        &mut safe_descendants,
        &mut visible_nodes,
        &mut has_depth,
        &mut unavailable_3d_paint,
    );
    let flat_3d = has_depth && flat3d::enabled(nodes, identities);
    // Temporary relabelled boxes may need recursive fallback checks.
    let planar_too_large = visible_nodes > 256;
    validate_nodes(
        nodes,
        Scope {
            transformed,
            flat_3d,
            unsupported: transformed,
            complex_context: false,
            preserve_3d: false,
            auto_direct_only: false,
            allow_auto,
            allow_will_change: will_change_enabled,
            allow_grid: grid_enabled,
            parent_flex_or_grid: false,
            parent_simple_flex: false,
            parent_column: false,
            parent_grid: false,
            vertical_child: false,
            vertical_rl_owner: false,
            vertical_lr_owner: false,
            sideways_rl_owner: false,
            sideways_lr_owner: false,
            horizontal_tb_rtl_owner: false,
            rtl_owner: false,
            cross_wm_rtl_wrapper_active: false,
        },
        &safe_descendants,
        planar_too_large,
    )?;
    Ok(ValidationEvidence {
        planar_live_enabled: !planar_too_large,
        will_change_owners: certificates,
        grid_owner_evidence: grid_certificates,
        flat_3d_projection: flat_3d,
        unavailable_3d_paint,
    })
}

// Bind admitted owners to actual source identities and their complete styled ancestry.
// A missing identity, unsafe ancestor, or budget exhaustion disables the new path.
fn will_change_certificates(
    nodes: &[StyledNode],
    identities: &[SourceIdentity],
) -> Option<std::collections::BTreeMap<SourceId, WillChangeCertificate>> {
    const MAX_NODES: usize = 4096;
    admit_certificate_roots(nodes.len(), identities.len())?;
    let ids: std::collections::BTreeMap<&[usize], SourceId> = identities
        .iter()
        .map(|id| (id.path.as_slice(), id.id))
        .collect();
    let mut pending: Vec<_> = nodes
        .iter()
        .enumerate()
        .map(|(i, node)| {
            (
                node,
                vec![i],
                Vec::<(SourceId, ComputedStyle)>::new(),
                false,
                true,
            )
        })
        .collect();
    let mut certificates = std::collections::BTreeMap::new();
    let mut seen = 0usize;
    let mut ancestry_units = 0usize;
    while let Some((node, path, ancestors, unsafe_ancestor, complete)) = pending.pop() {
        seen += 1;
        if seen > MAX_NODES {
            // tarpaulin::unreachable: initial roots and child queue admission bound seen plus pending nodes
            return None;
        }
        let Some((element, display)) = visible_certificate_element(node) else {
            continue;
        };
        let id = ids.get(path.as_slice()).copied();
        let visit = CertificateVisit {
            element,
            display,
            id,
            path: &path,
            ancestors: &ancestors,
            unsafe_ancestor,
            complete,
            unsafe_multi_ancestor: false,
        };
        let mut state = CertificateState {
            ids: &ids,
            units: &mut ancestry_units,
            out: &mut certificates,
        };
        certify_will_change_owner(&visit, &mut state)?;
        let safe_parent = safe_will_change_certificate_parent(element, display);
        let complete = complete && id.is_some();
        let mut next_ancestors = ancestors;
        if let Some(id) = id {
            next_ancestors.push((id, element.style.clone()));
        }
        admit_certificate_children(
            element.children.len(),
            seen,
            pending.len(),
            next_ancestors.len(),
            &mut ancestry_units,
        )?;
        for (index, child) in element.children.iter().enumerate() {
            let mut child_path = path.clone();
            child_path.push(index);
            pending.push((
                child,
                child_path,
                next_ancestors.clone(),
                unsafe_certificate_parent(unsafe_ancestor, safe_parent),
                complete,
            ));
        }
    }
    Some(certificates)
}

// Prove the real captured grid path and bind owner/leaf styles to source IDs.
fn grid_certificates(
    nodes: &[StyledNode],
    identities: &[SourceIdentity],
) -> Option<std::collections::BTreeMap<SourceId, WillChangeCertificate>> {
    const MAX_NODES: usize = 4096;
    admit_certificate_roots(nodes.len(), identities.len())?;
    let ids: std::collections::BTreeMap<&[usize], SourceId> = identities
        .iter()
        .map(|id| (id.path.as_slice(), id.id))
        .collect();
    let mut pending: Vec<_> = nodes
        .iter()
        .enumerate()
        .map(|(i, node)| {
            (
                node,
                vec![i],
                Vec::<(SourceId, ComputedStyle)>::new(),
                false,
                true,
                nodes.len() > 1,
            )
        })
        .collect();
    let mut out = std::collections::BTreeMap::new();
    let mut seen = 0usize;
    let mut units = 0usize;
    while let Some((node, path, ancestors, unsafe_ancestor, complete, unsafe_multi_ancestor)) =
        pending.pop()
    {
        seen += 1;
        if seen > MAX_NODES {
            // tarpaulin::unreachable: initial roots and child queue admission bound seen plus pending nodes
            return None;
        }
        let Some((element, display)) = visible_certificate_element(node) else {
            continue;
        };
        let id = ids.get(path.as_slice()).copied();
        // The live witness already checked each full document-qualified ID.
        let complete = complete_grid_certificate(complete, id, element);
        let visit = CertificateVisit {
            element,
            display,
            id,
            path: &path,
            ancestors: &ancestors,
            unsafe_ancestor,
            complete,
            unsafe_multi_ancestor,
        };
        let mut state = CertificateState {
            ids: &ids,
            units: &mut units,
            out: &mut out,
        };
        certify_grid_profiles(&visit, &mut state)?;
        let safe_parent = safe_grid_certificate_parent(element, display);
        let mut next = ancestors;
        if let Some(id) = id {
            next.push((id, element.style.clone()));
        }
        admit_certificate_children(
            element.children.len(),
            seen,
            pending.len(),
            next.len(),
            &mut units,
        )?;
        let visible_children = visible_certificate_children(element);
        for (index, child) in element.children.iter().enumerate() {
            let mut child_path = path.clone();
            child_path.push(index);
            pending.push((
                child,
                child_path,
                next.clone(),
                unsafe_certificate_parent(unsafe_ancestor, safe_parent),
                complete,
                unsafe_certificate_multi_parent(unsafe_multi_ancestor, visible_children),
            ));
        }
    }
    Some(out)
}

fn validate_nodes(
    nodes: &[StyledNode],
    scope: Scope,
    safe_descendants: &std::collections::HashMap<usize, bool>,
    planar_too_large: bool,
) -> Result<(), SnapshotError> {
    for node in nodes {
        let StyledNode::Element(element) = node else {
            continue;
        };
        validate_element(element, scope, safe_descendants, planar_too_large)?;
    }
    Ok(())
}

const MAX_ANCESTRY_UNITS: usize = 32768;
type CertificateChain = Vec<(SourceId, ComputedStyle)>;
type CertificateMap = std::collections::BTreeMap<SourceId, WillChangeCertificate>;
type CertificateIds<'a> = std::collections::BTreeMap<&'a [usize], SourceId>;

struct CertificateVisit<'a> {
    element: &'a crate::style::StyledElement,
    display: Display,
    id: Option<SourceId>,
    path: &'a [usize],
    ancestors: &'a CertificateChain,
    unsafe_ancestor: bool,
    complete: bool,
    unsafe_multi_ancestor: bool,
}
struct CertificateState<'a, 'b> {
    ids: &'a CertificateIds<'b>,
    units: &'a mut usize,
    out: &'a mut CertificateMap,
}

fn certify_will_change_owner(visit: &CertificateVisit, state: &mut CertificateState) -> Option<()> {
    let CertificateVisit {
        element,
        display,
        id,
        ancestors,
        unsafe_ancestor,
        complete,
        ..
    } = *visit;

    if supported_will_change_owner(&element.style, display, false) {
        if unsafe_ancestor || !complete {
            return None;
        }
        let id = id?;
        let mut chain = ancestors.clone();
        chain.push((id, element.style.clone()));
        *state.units = state.units.checked_add(chain.len())?;
        if *state.units > MAX_ANCESTRY_UNITS {
            return None;
        }
        state.out.insert(
            id,
            WillChangeCertificate {
                chain,
                siblings: Vec::new(),
            },
        );
    }

    Some(())
}

fn safe_will_change_certificate_parent(
    element: &crate::style::StyledElement,
    display: Display,
) -> bool {
    element.style.has_cascade_provenance()
        && element.style.get("-internal-top-layer").is_none()
        && safe_will_change_ancestor(&element.style)
        && display == Display::Block
        && element
            .style
            .get("display")
            .is_some_and(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("block"))
}

fn certify_single_grid(visit: &CertificateVisit, state: &mut CertificateState) -> Option<()> {
    let CertificateVisit {
        element, display, ..
    } = *visit;

    if display == Display::Grid && safe_single_grid_parent(element) {
        let items: Vec<_> = element
            .children
            .iter()
            .enumerate()
            .filter(|(_, node)| !ignored_whitespace(element, node))
            .collect();
        if let [(owner_index, StyledNode::Element(owner))] = items.as_slice() {
            if single_grid_owner_candidate(owner) {
                certify_single_grid_owner(owner, *owner_index, visit, state)?;
            }
        }
    }

    Some(())
}

fn certify_multi_grid(visit: &CertificateVisit, state: &mut CertificateState) -> Option<()> {
    let CertificateVisit {
        element,
        display,
        id,
        ancestors,
        unsafe_ancestor,
        complete,
        unsafe_multi_ancestor,
        ..
    } = *visit;

    if multi_grid_candidate(element, display) {
        if unsafe_ancestor
            || unsafe_multi_ancestor
            || !complete
            || ancestors
                .iter()
                .any(|(_, style)| !safe_multi_row_ancestor(style))
        {
            return None;
        }
        let parent_id = id?;
        let siblings = collect_grid_siblings(visit, state)?;
        certify_grid_siblings(element, parent_id, &siblings, visit, state)?;
    }

    Some(())
}

fn safe_grid_certificate_parent(element: &crate::style::StyledElement, display: Display) -> bool {
    element.style.has_cascade_provenance()
        && element.style.get("-internal-top-layer").is_none()
        && safe_grid_ancestor(&element.style)
        && display == Display::Block
        && element
            .style
            .get("display")
            .is_some_and(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("block"))
}

fn verify_depth_scope(
    element: &crate::style::StyledElement,
    scope: Scope,
) -> Result<(), SnapshotError> {
    let style = &element.style;
    // A depth transform in a non-flat-3D scope is only an
    // `UnsupportedFixedContainingBlock` hazard when the element itself cannot
    // structurally be a flat-3D owner (e.g. auto size, bad origin, non-owner
    // display). When it *would* qualify as a flat-3D owner but the forest-
    // level `flat3d::enabled` rejected it (budget, source-identity mismatch,
    // non-depth siblings etc.), downstream code handles the depth: either the
    // 2D-equivalent projection applies (translate3d with any finite z folds
    // to the `(x, y)` affine with no visible effect, matching Chrome) or the
    // paint path separately marks the element lossy
    // (`has_unavailable_3d_transform_paint`).
    if !scope.flat_3d
        && flat3d::uses_depth(style)
        && (establishes_transform(style) || flat3d::functions(style))
        && !flat3d::structurally_owner(element)
    {
        return Err(SnapshotError::UnsupportedFixedContainingBlock);
    }
    Ok(())
}

fn verify_fixed_scope(
    style: &ComputedStyle,
    scope: Scope,
    complex: bool,
) -> Result<(), SnapshotError> {
    if is_transformed_fixed(style, scope.transformed) && (scope.unsupported || complex) {
        return Err(SnapshotError::UnsupportedFixedContainingBlock);
    }
    Ok(())
}

fn validate_element(
    element: &crate::style::StyledElement,
    scope: Scope,
    safe_descendants: &std::collections::HashMap<usize, bool>,
    planar_too_large: bool,
) -> Result<(), SnapshotError> {
    let display = display_of(&element.style);
    if display == Display::None {
        return Ok(());
    }
    verify_depth_scope(element, scope)?;
    let scope = top_layer_scope(element, scope);
    let other_owner = has_other_fixed_owner(&element.style, display, scope.parent_flex_or_grid);
    let relative_grid = scope.parent_grid && safe_inferred_grid_item(element);
    let safe_flex = safe_flex_scope(element, scope, relative_grid);
    let contained = contained_scope(element, display, scope, safe_flex);
    let flex_here = matches!(
        display,
        Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid
    );
    let complex_context = complex_scope(element, display, scope, flex_here, other_owner, contained);
    verify_fixed_scope(&element.style, scope, complex_context)?;
    let unsupported_owner =
        unsupported_scope_owner(element, display, scope, other_owner, contained);
    let css_transform = establishes_transform_with_flat_evidence(&element.style, scope.flat_3d);
    let transform = scope_establishes_transform(TransformOwnership {
        css: css_transform,
        other: other_owner,
        unsupported: unsupported_owner,
        contained,
    });
    let preserve_3d = scope.preserve_3d || preserves_3d(&element.style);
    let (unsupported_baseline, unsupported_relative, unsupported_planar) =
        unsupported_scope_geometry(
            element,
            display,
            scope,
            css_transform,
            planar_too_large,
            preserve_3d,
            safe_descendants,
        );
    let (auto_direct, auto_nested) = automatic_scope_proofs(
        element,
        scope,
        css_transform,
        other_owner,
        unsupported_owner,
    );
    let supported_transform = supported_scope_transform(
        element,
        scope,
        TransformOwnership {
            css: css_transform,
            other: other_owner,
            unsupported: unsupported_owner,
            contained,
        },
        safe_flex,
    );
    let vertical_rl_owner = vertical_rl_child_scope(element, display, scope);
    let vertical_lr_owner = vertical_lr_child_scope(element, display, scope);
    let sideways_rl_owner = sideways_rl_child_scope(element, display, scope);
    let sideways_lr_owner = sideways_lr_child_scope(element, display, scope);
    let horizontal_tb_rtl_owner = horizontal_tb_rtl_child_scope(element, display, scope);
    let rtl_owner = rtl_scope_direction(
        element,
        scope,
        AdmittedOwner {
            vertical_rl: vertical_rl_owner,
            vertical_lr: vertical_lr_owner,
            sideways_rl: sideways_rl_owner,
            sideways_lr: sideways_lr_owner,
            horizontal_tb_rtl: horizontal_tb_rtl_owner,
        },
    );
    let cross_wm_rtl_wrapper_active =
        scope.cross_wm_rtl_wrapper_active || tolerated_rtl_cross_wm_wrapper(element, scope);
    validate_nodes(
        &element.children,
        Scope {
            transformed: scope.transformed || transform,
            flat_3d: scope.flat_3d,
            unsupported: unsupported_child_scope(
                scope,
                (
                    unsupported_planar,
                    unsupported_relative,
                    unsupported_baseline,
                ),
                safe_flex,
                (transform, supported_transform, auto_direct, auto_nested),
            ),
            complex_context,
            preserve_3d,
            auto_direct_only: auto_direct && !auto_nested,
            allow_auto: scope.allow_auto,
            allow_will_change: scope.allow_will_change,
            allow_grid: scope.allow_grid,
            parent_flex_or_grid: flex_here,
            parent_simple_flex: simple_flex_scope_parent(element, display, scope),
            parent_grid: matches!(display, Display::Grid | Display::InlineGrid),
            parent_column: column_scope_parent(element, display),
            vertical_child: vertical::scope_owner(element, scope),
            vertical_rl_owner,
            vertical_lr_owner,
            sideways_rl_owner,
            sideways_lr_owner,
            horizontal_tb_rtl_owner,
            rtl_owner,
            cross_wm_rtl_wrapper_active,
        },
        safe_descendants,
        planar_too_large,
    )
}

// Which of the five transformed-fixed-owner admissions is newly electing
// this element — together with the outer scope's own recorded flags, this
// decides whether the direction of the owner is carried forward unchanged
// or re-read from the element's own style.
#[derive(Clone, Copy)]
struct AdmittedOwner {
    vertical_rl: bool,
    vertical_lr: bool,
    sideways_rl: bool,
    sideways_lr: bool,
    horizontal_tb_rtl: bool,
}

// Recorded owner direction for the vertical-rl / vertical-lr /
// sideways-rl / sideways-lr / horizontal-tb-rtl child scope. An inherited
// scope carries the outer owner's direction forward unchanged; a
// newly-admitted owner records the direction present on its own style.
fn rtl_scope_direction(
    element: &crate::style::StyledElement,
    scope: Scope,
    admitted: AdmittedOwner,
) -> bool {
    if is_inside_transformed_owner_scope(scope) {
        return scope.rtl_owner;
    }
    if admitted.horizontal_tb_rtl {
        // Admission above requires the owner itself to be rtl.
        return true;
    }
    if admits_vertical_or_sideways_owner(admitted) {
        return element_direction_rtl(&element.style);
    }
    false
}

// True iff the outer scope already sits inside one of the five admitted
// transformed-fixed-owner profiles. Used to route `rtl_scope_direction`
// away from re-reading `direction` off the descendant's own style — the
// outer owner's recorded direction is authoritative.
fn is_inside_transformed_owner_scope(scope: Scope) -> bool {
    scope.vertical_rl_owner
        || scope.vertical_lr_owner
        || scope.sideways_rl_owner
        || scope.sideways_lr_owner
        || scope.horizontal_tb_rtl_owner
}

// True iff a new admission elected this element as a vertical / sideways
// transformed-fixed owner. The matching path reads `direction` off the
// element's own style to record it in the child scope.
fn admits_vertical_or_sideways_owner(admitted: AdmittedOwner) -> bool {
    admitted.vertical_rl || admitted.vertical_lr || admitted.sideways_rl || admitted.sideways_lr
}

fn safe_flex_scope(
    element: &crate::style::StyledElement,
    scope: Scope,
    relative_grid: bool,
) -> bool {
    scope.parent_simple_flex
        && (simple_flex_item(element) || relative_grid)
        && (!scope.parent_column || safe_column_flex_item(element))
        && (!scope.parent_grid || safe_grid_item(element) || relative_grid)
}
fn contained_scope(
    element: &crate::style::StyledElement,
    display: Display,
    scope: Scope,
    safe_flex: bool,
) -> bool {
    (supported_containment_owner(&element.style, display, safe_flex)
        && (!scope.parent_flex_or_grid || safe_flex))
        || (scope.allow_will_change
            && supported_will_change_owner(&element.style, display, scope.parent_flex_or_grid))
}

fn complex_scope(
    element: &crate::style::StyledElement,
    display: Display,
    scope: Scope,
    flex_here: bool,
    other_owner: bool,
    contained: bool,
) -> bool {
    scope.complex_context
        || layout_complex_here(element, display, scope)
        || (flex_here && scope.transformed && !establishes_transform(&element.style))
        || (other_owner && !contained)
}

fn layout_complex_here(
    element: &crate::style::StyledElement,
    display: Display,
    scope: Scope,
) -> bool {
    // Inside an already-tolerated cross-wm rtl wrapper scope, the cascade
    // propagates the wrapper's writing-mode to every descendant — the
    // fixed leaf's physical insets still resolve against the outer
    // owner's rect, so the wm mismatch no longer makes the descendant
    // "layout-complex". Direction and transform checks still fire
    // through `any_transformed_owner_scope_breaks`.
    any_transformed_owner_scope_breaks(element, scope)
        || (complex_layout(&element.style, display)
            && !vertical::scope_box(element, scope)
            && !admitted_by_any_transformed_owner_profile(element, display, scope)
            && !tolerated_rtl_cross_wm_wrapper(element, scope)
            && !scope.cross_wm_rtl_wrapper_active)
}

// True iff this element breaks out of any of the five transformed-fixed-
// owner scopes it currently inherits (the five profiles reject mixed-mode
// nested or mixed-direction nested descendants as their own `complex_layout`
// equivalents).
fn any_transformed_owner_scope_breaks(element: &crate::style::StyledElement, scope: Scope) -> bool {
    breaks_vertical_rl_owner(element, scope)
        || breaks_vertical_lr_owner(element, scope)
        || breaks_sideways_rl_owner(element, scope)
        || breaks_sideways_lr_owner(element, scope)
        || breaks_horizontal_tb_rtl_owner(element, scope)
}

// True iff this element is either admitted as a new transformed-fixed
// owner by one of the vertical / sideways profiles, or sits inside an
// already-admitted scope matching its own writing-mode / direction.
// Horizontal-tb-rtl does not appear here because the baseline
// `complex_layout` already passes horizontal-tb through — the
// horizontal-tb-rtl scope exists only to reject direction flips later.
fn admitted_by_any_transformed_owner_profile(
    element: &crate::style::StyledElement,
    display: Display,
    scope: Scope,
) -> bool {
    safe_vertical_rl_transformed_owner(element, display)
        || inside_vertical_rl_owner(element, scope)
        || safe_vertical_lr_transformed_owner(element, display)
        || inside_vertical_lr_owner(element, scope)
        || safe_sideways_rl_transformed_owner(element, display)
        || inside_sideways_rl_owner(element, scope)
        || safe_sideways_lr_transformed_owner(element, display)
        || inside_sideways_lr_owner(element, scope)
}

// A `direction: rtl` on an element's style; `ltr` and any other value are
// treated as `ltr` (the UA initial), matching the cascade's resolved
// `direction` property.
fn element_direction_rtl(style: &ComputedStyle) -> bool {
    style
        .get("direction")
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("rtl"))
}

fn vertical_rl_child_scope(
    element: &crate::style::StyledElement,
    display: Display,
    scope: Scope,
) -> bool {
    scope.vertical_rl_owner || safe_vertical_rl_transformed_owner(element, display)
}

// Inside an admitted vertical-rl owner, a descendant that inherits (or
// re-declares) `writing-mode: vertical-rl` with the owner's `direction` is
// NOT what `complex_layout` was guarding against — the physical insets are
// still resolved in the owner's local frame. An explicit different
// writing-mode on a descendant, or a `direction` flip away from the owner's,
// drops out of the scope and is rejected by `breaks_vertical_rl_owner`
// below.
fn inside_vertical_rl_owner(element: &crate::style::StyledElement, scope: Scope) -> bool {
    if !scope.vertical_rl_owner {
        return false;
    }
    let style = &element.style;
    let writing_mode_matches = style
        .get("writing-mode")
        .is_none_or(|mode| mode.trim().eq_ignore_ascii_case("vertical-rl"));
    let direction_matches = style
        .get("direction")
        .is_none_or(|value| element_direction_rtl_literal(value) == scope.rtl_owner);
    writing_mode_matches && direction_matches
}

// An explicit writing-mode that differs from the admitted owner's
// `vertical-rl`, or a `direction` change away from the owner's recorded
// direction, drops the descendant out of the proven profile. The resulting
// mixed-flow layout has not been verified — reject it explicitly.
fn breaks_vertical_rl_owner(element: &crate::style::StyledElement, scope: Scope) -> bool {
    if !scope.vertical_rl_owner {
        return false;
    }
    if tolerated_rtl_cross_wm_wrapper(element, scope) {
        return false;
    }
    let style = &element.style;
    if scope.cross_wm_rtl_wrapper_active {
        // Inside a tolerated cross-wm rtl wrapper scope, the wrapper's
        // writing-mode and effective rtl direction cascade down; the
        // outer owner's recorded rtl state is no longer authoritative.
        // Only an explicit non-rtl direction on a descendant breaks.
        return rtl_cross_wm_descendant_breaks_direction(style);
    }
    let writing_mode_breaks = style
        .get("writing-mode")
        .is_some_and(|mode| !mode.trim().eq_ignore_ascii_case("vertical-rl"));
    let direction_breaks = style
        .get("direction")
        .is_some_and(|value| element_direction_rtl_literal(value) != scope.rtl_owner);
    writing_mode_breaks || direction_breaks
}

// Inside a tolerated cross-wm rtl wrapper scope, the effective direction
// stays rtl across the admitted wrapper; a descendant that cascades a
// non-rtl direction breaks that assumption. Explicit `ltr` on a descendant
// is the one shape that falls out — a direction unset on the descendant
// inherits the wrapper's rtl.
fn rtl_cross_wm_descendant_breaks_direction(style: &ComputedStyle) -> bool {
    style
        .get("direction")
        .is_some_and(|value| !element_direction_rtl_literal(value))
}

fn vertical_lr_child_scope(
    element: &crate::style::StyledElement,
    display: Display,
    scope: Scope,
) -> bool {
    scope.vertical_lr_owner || safe_vertical_lr_transformed_owner(element, display)
}

// Inside an admitted vertical-lr owner, a descendant that inherits (or
// re-declares) `writing-mode: vertical-lr` with the owner's `direction` is
// NOT what `complex_layout` was guarding against — the physical insets are
// still resolved in the owner's local frame. An explicit different
// writing-mode on a descendant, or a `direction` flip away from the owner's,
// drops out of the scope and is rejected by `breaks_vertical_lr_owner`
// below.
fn inside_vertical_lr_owner(element: &crate::style::StyledElement, scope: Scope) -> bool {
    if !scope.vertical_lr_owner {
        return false;
    }
    let style = &element.style;
    let writing_mode_matches = style
        .get("writing-mode")
        .is_none_or(|mode| mode.trim().eq_ignore_ascii_case("vertical-lr"));
    let direction_matches = style
        .get("direction")
        .is_none_or(|value| element_direction_rtl_literal(value) == scope.rtl_owner);
    writing_mode_matches && direction_matches
}

// An explicit writing-mode that differs from the admitted owner's
// `vertical-lr`, or a `direction` change away from the owner's recorded
// direction, drops the descendant out of the proven profile. The resulting
// mixed-flow layout has not been verified — reject it explicitly.
fn breaks_vertical_lr_owner(element: &crate::style::StyledElement, scope: Scope) -> bool {
    if !scope.vertical_lr_owner {
        return false;
    }
    if tolerated_rtl_cross_wm_wrapper(element, scope) {
        return false;
    }
    let style = &element.style;
    if scope.cross_wm_rtl_wrapper_active {
        return rtl_cross_wm_descendant_breaks_direction(style);
    }
    let writing_mode_breaks = style
        .get("writing-mode")
        .is_some_and(|mode| !mode.trim().eq_ignore_ascii_case("vertical-lr"));
    let direction_breaks = style
        .get("direction")
        .is_some_and(|value| element_direction_rtl_literal(value) != scope.rtl_owner);
    writing_mode_breaks || direction_breaks
}

fn sideways_rl_child_scope(
    element: &crate::style::StyledElement,
    display: Display,
    scope: Scope,
) -> bool {
    scope.sideways_rl_owner || safe_sideways_rl_transformed_owner(element, display)
}

// Inside an admitted sideways-rl owner, a descendant that inherits (or
// re-declares) `writing-mode: sideways-rl` with the owner's `direction` is
// NOT what `complex_layout` was guarding against — the physical insets are
// still resolved in the owner's local frame (`sideways-rl` and
// `vertical-rl` share the same block/inline axes in Chrome; only glyph
// orientation differs, and the fixed descendant does not care). An
// explicit different writing-mode on a descendant, or a `direction` flip
// away from the owner's, drops out of the scope and is rejected by
// `breaks_sideways_rl_owner` below.
fn inside_sideways_rl_owner(element: &crate::style::StyledElement, scope: Scope) -> bool {
    if !scope.sideways_rl_owner {
        return false;
    }
    let style = &element.style;
    let writing_mode_matches = style
        .get("writing-mode")
        .is_none_or(|mode| mode.trim().eq_ignore_ascii_case("sideways-rl"));
    let direction_matches = style
        .get("direction")
        .is_none_or(|value| element_direction_rtl_literal(value) == scope.rtl_owner);
    writing_mode_matches && direction_matches
}

// An explicit writing-mode that differs from the admitted owner's
// `sideways-rl`, or a `direction` change away from the owner's recorded
// direction, drops the descendant out of the proven profile. The resulting
// mixed-flow layout has not been verified — reject it explicitly.
fn breaks_sideways_rl_owner(element: &crate::style::StyledElement, scope: Scope) -> bool {
    if !scope.sideways_rl_owner {
        return false;
    }
    if tolerated_rtl_cross_wm_wrapper(element, scope) {
        return false;
    }
    let style = &element.style;
    if scope.cross_wm_rtl_wrapper_active {
        return rtl_cross_wm_descendant_breaks_direction(style);
    }
    let writing_mode_breaks = style
        .get("writing-mode")
        .is_some_and(|mode| !mode.trim().eq_ignore_ascii_case("sideways-rl"));
    let direction_breaks = style
        .get("direction")
        .is_some_and(|value| element_direction_rtl_literal(value) != scope.rtl_owner);
    writing_mode_breaks || direction_breaks
}

fn sideways_lr_child_scope(
    element: &crate::style::StyledElement,
    display: Display,
    scope: Scope,
) -> bool {
    scope.sideways_lr_owner || safe_sideways_lr_transformed_owner(element, display)
}

// Inside an admitted sideways-lr owner, a descendant that inherits (or
// re-declares) `writing-mode: sideways-lr` with the owner's `direction` is
// NOT what `complex_layout` was guarding against — the physical insets are
// still resolved in the owner's local frame (`sideways-lr` and
// `vertical-lr` share the same block/inline axes in Chrome; only glyph
// orientation differs, and the fixed descendant does not care). An
// explicit different writing-mode on a descendant, or a `direction` flip
// away from the owner's, drops out of the scope and is rejected by
// `breaks_sideways_lr_owner` below.
fn inside_sideways_lr_owner(element: &crate::style::StyledElement, scope: Scope) -> bool {
    if !scope.sideways_lr_owner {
        return false;
    }
    let style = &element.style;
    let writing_mode_matches = style
        .get("writing-mode")
        .is_none_or(|mode| mode.trim().eq_ignore_ascii_case("sideways-lr"));
    let direction_matches = style
        .get("direction")
        .is_none_or(|value| element_direction_rtl_literal(value) == scope.rtl_owner);
    writing_mode_matches && direction_matches
}

// An explicit writing-mode that differs from the admitted owner's
// `sideways-lr`, or a `direction` change away from the owner's recorded
// direction, drops the descendant out of the proven profile. The resulting
// mixed-flow layout has not been verified — reject it explicitly.
fn breaks_sideways_lr_owner(element: &crate::style::StyledElement, scope: Scope) -> bool {
    if !scope.sideways_lr_owner {
        return false;
    }
    if tolerated_rtl_cross_wm_wrapper(element, scope) {
        return false;
    }
    let style = &element.style;
    if scope.cross_wm_rtl_wrapper_active {
        return rtl_cross_wm_descendant_breaks_direction(style);
    }
    let writing_mode_breaks = style
        .get("writing-mode")
        .is_some_and(|mode| !mode.trim().eq_ignore_ascii_case("sideways-lr"));
    let direction_breaks = style
        .get("direction")
        .is_some_and(|value| element_direction_rtl_literal(value) != scope.rtl_owner);
    writing_mode_breaks || direction_breaks
}

// A literal `direction` declaration value (not through cascade lookup): `rtl`
// is `true`, any other string is `false`. Mirrors the cascade — unknown
// values are treated as the UA initial `ltr`.
fn element_direction_rtl_literal(value: &str) -> bool {
    value.trim().eq_ignore_ascii_case("rtl")
}

// A single non-containing-block wrapper between the admitted transformed
// fixed owner and its `position:fixed` leaf may re-declare
// `writing-mode: horizontal-tb` + `direction: rtl` across two narrow
// outer shapes, so long as:
//
//   - The outer owner's logical start corner coincides with its physical
//     top-left in viewport coords: either a `vertical-lr` + `direction:
//     ltr` outer (inline-start = top, block-start = left) or a
//     `sideways-lr` + `direction: rtl` outer (direction flips sideways-
//     lr's bottom-up inline back to top). These are the only two
//     admitted transformed-owner profiles for which the current block-
//     fragment positioner anchors the fixed leaf at its outer's physical
//     top-left when the leaf cascades back to horizontal-tb through the
//     wrapper. The other three admitted outer profiles — `vertical-rl`,
//     `sideways-rl`, and `horizontal-tb` + `direction: rtl` — anchor the
//     leaf at a different corner (inline-start = right or bottom), and
//     the positioner still does not map Chrome 158's physical `left` /
//     `top` through the wrapper for them (recorded in the fixture file
//     for the follow-up block-fragment positioner slice to admit),
//   - The wrapper itself declares `writing-mode: horizontal-tb` AND
//     `direction: rtl`. Any other wrapper writing-mode / direction
//     combination keeps the leaf in a non-horizontal-tb cascade and
//     the positioner no longer matches Chrome,
//   - It does NOT itself establish a fixed-containing-block (no
//     `transform`, no containing-block-forming individual transform),
//   - It does NOT re-enter a 3D context (`preserve-3d` is banned so the
//     Chrome 158 rect stays on the planar-2D path),
//   - It is NOT the `position:fixed` leaf itself (the leaf's own wm/dir
//     admission is a separate scope),
//   - The scope has not already tolerated one such wrapper — admit a
//     single intermediate wm/direction turn, not a chain of them.
//
// Chrome 158's `getBoundingClientRect` on the fixed leaf for both
// admitted shapes in `fixed-rtl-writing-mode-nested-chrome158.json` is
// the outer owner's transformed rect shifted by the leaf's physical
// `left` / `top` insets within 0 — the fixture file pins that for both
// cases and, for completeness, for every other cross-wm nested shape
// the positioner cannot yet match (narrowing the predicate rather than
// fudging tolerance per the task's rule).
fn tolerated_rtl_cross_wm_wrapper(element: &crate::style::StyledElement, scope: Scope) -> bool {
    if scope.cross_wm_rtl_wrapper_active {
        return false;
    }
    if !is_top_start_corner_outer_scope(scope) {
        return false;
    }
    let style = &element.style;
    let wm_horizontal_tb = style
        .get("writing-mode")
        .is_some_and(|mode| mode.trim().eq_ignore_ascii_case("horizontal-tb"));
    let direction_rtl = style
        .get("direction")
        .is_some_and(element_direction_rtl_literal);
    if !wm_horizontal_tb || !direction_rtl {
        return false;
    }
    if establishes_transform(style) || has_individual_transform(style) {
        return false;
    }
    if preserves_3d(style) {
        return false;
    }
    if style
        .get("position")
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("fixed"))
    {
        return false;
    }
    true
}

// True iff the outer transformed-fixed-owner scope anchors its logical
// start corner at the physical top-left in viewport coords. Only two of
// the five admitted owner profiles qualify: vertical-lr + ltr direction
// (block-start = left, inline-start = top) and sideways-lr + rtl
// direction (sideways-lr's bottom-up inline is flipped by rtl back to
// top). Used to route `tolerated_rtl_cross_wm_wrapper` away from the
// three owner profiles whose block-fragment positioner leaf rect does
// not yet match Chrome 158 across a cross-wm wrapper.
fn is_top_start_corner_outer_scope(scope: Scope) -> bool {
    (scope.vertical_lr_owner && !scope.rtl_owner) || (scope.sideways_lr_owner && scope.rtl_owner)
}

// Narrow admission: a `horizontal-tb` + `direction: rtl` block owner that
// also establishes a transformed fixed containing block. The baseline
// horizontal-tb path already admits this profile — physical insets expand
// out of logical `inset-inline-*` through the cascade — but a child scope
// has to record the rtl direction so a descendant that flips to `ltr`
// (which would need an unverified bidi placement path at the fixed leaf)
// is rejected explicitly.
fn safe_horizontal_tb_rtl_transformed_owner(
    element: &crate::style::StyledElement,
    display: Display,
) -> bool {
    let style = &element.style;
    let writing_mode_horizontal = style
        .get("writing-mode")
        .is_none_or(|mode| mode.trim().eq_ignore_ascii_case("horizontal-tb"));
    let direction_rtl = element_direction_rtl(style);
    let block_display = matches!(display, Display::Block | Display::Flex | Display::Grid);
    writing_mode_horizontal
        && direction_rtl
        && block_display
        && establishes_transform(style)
        && supported_containing_block(style)
}

fn horizontal_tb_rtl_child_scope(
    element: &crate::style::StyledElement,
    display: Display,
    scope: Scope,
) -> bool {
    scope.horizontal_tb_rtl_owner || safe_horizontal_tb_rtl_transformed_owner(element, display)
}

// A descendant inside an admitted horizontal-tb + rtl owner that flips
// `direction` to `ltr`, or re-declares a non-`horizontal-tb` writing mode,
// drops out of the proven profile. The resulting mixed-flow layout has
// not been verified — reject it explicitly.
fn breaks_horizontal_tb_rtl_owner(element: &crate::style::StyledElement, scope: Scope) -> bool {
    if !scope.horizontal_tb_rtl_owner {
        return false;
    }
    if tolerated_rtl_cross_wm_wrapper(element, scope) {
        return false;
    }
    let style = &element.style;
    if scope.cross_wm_rtl_wrapper_active {
        return rtl_cross_wm_descendant_breaks_direction(style);
    }
    let writing_mode_breaks = style
        .get("writing-mode")
        .is_some_and(|mode| !mode.trim().eq_ignore_ascii_case("horizontal-tb"));
    let direction_breaks = style
        .get("direction")
        .is_some_and(|value| !element_direction_rtl_literal(value));
    writing_mode_breaks || direction_breaks
}

pub(crate) fn vertical_fixed_leaf_owner(element: &crate::StyledElement) -> bool {
    vertical::owner(element)
}

fn certify_grid_profiles(visit: &CertificateVisit, state: &mut CertificateState) -> Option<()> {
    certify_single_grid(visit, state)?;
    certify_multi_grid(visit, state)?;
    vertical::certify(visit, state)
}

fn unsupported_scope_owner(
    element: &crate::style::StyledElement,
    display: Display,
    scope: Scope,
    other_owner: bool,
    contained: bool,
) -> bool {
    let malformed_transform = element
        .style
        .get("transform")
        .is_some_and(|v| !css_whitespace_only(v));
    (has_individual_transform(&element.style)
        && !redundant_individual_transforms(&element.style)
        && !(scope.allow_will_change
            && supported_will_change_owner(&element.style, display, scope.parent_flex_or_grid)))
        || (other_owner && !contained)
        || malformed_transform
}

fn unsupported_scope_geometry(
    element: &crate::style::StyledElement,
    display: Display,
    scope: Scope,
    css_transform: bool,
    planar_too_large: bool,
    preserve_3d: bool,
    safe_descendants: &std::collections::HashMap<usize, bool>,
) -> (bool, bool, bool) {
    // Generated boxes can change the inline-block baseline and its position.
    let unsupported_baseline = css_transform
        && (!scope.allow_auto || planar_too_large)
        && display == Display::InlineBlock
        && element
            .style
            .get("vertical-align")
            .is_none_or(|v| v.trim().eq_ignore_ascii_case("baseline"));
    let unsupported_relative = planar_too_large
        && css_transform
        && safe_inline_block(&element.style)
        && element
            .style
            .get("position")
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("relative"));
    let unsupported_planar =
        unsupported_planar_scope(element, planar_too_large, preserve_3d, safe_descendants);
    (
        unsupported_baseline,
        unsupported_relative,
        unsupported_planar,
    )
}

fn automatic_scope_proofs(
    element: &crate::style::StyledElement,
    scope: Scope,
    css_transform: bool,
    other_owner: bool,
    unsupported_owner: bool,
) -> (bool, bool) {
    let auto_direct = scope.allow_auto
        && css_transform
        && !other_owner
        && !unsupported_owner
        && supported_auto_direct(element);
    let auto_nested = scope.allow_auto
        && css_transform
        && !other_owner
        && !unsupported_owner
        && supported_auto_block_tree(element);

    (auto_direct, auto_nested)
}

fn supported_scope_transform(
    element: &crate::style::StyledElement,
    scope: Scope,
    evidence: TransformOwnership,
    safe_flex: bool,
) -> bool {
    let TransformOwnership {
        css: css_transform,
        unsupported: unsupported_owner,
        contained,
        ..
    } = evidence;
    !unsupported_owner
        && (contained || css_transform)
        && (!css_transform
            || supported_containing_block(&element.style)
            || (scope.flat_3d && flat3d::owner(&element.style))
            || (scope.parent_grid && safe_flex))
}

fn simple_flex_scope_parent(
    element: &crate::style::StyledElement,
    display: Display,
    scope: Scope,
) -> bool {
    (scope.allow_grid
        || !matches!(
            display,
            Display::Grid | Display::InlineGrid | Display::InlineFlex
        ))
        && (!matches!(display, Display::Flex | Display::InlineFlex)
            || formatting_child_count(element) <= 1
            || scope.allow_grid)
        && simple_flex_parent(element, display, scope.allow_auto)
}

fn unsupported_child_scope(
    scope: Scope,
    (unsupported_planar, unsupported_relative, unsupported_baseline): (bool, bool, bool),
    safe_flex: bool,
    (transform, supported_transform, auto_direct, auto_nested): (bool, bool, bool, bool),
) -> bool {
    scope.unsupported
        || scope.auto_direct_only
        || unsupported_planar
        || unsupported_relative
        || unsupported_baseline
        || (scope.parent_flex_or_grid && !safe_flex)
        || unsupported_child_transform(ChildTransformSupport {
            transform,
            supported: supported_transform,
            direct: auto_direct,
            nested: auto_nested,
        })
}

const MAX_NODES: usize = 4096;
fn admit_certificate_children(
    children: usize,
    seen: usize,
    pending: usize,
    ancestors: usize,
    units: &mut usize,
) -> Option<()> {
    if children > MAX_NODES.saturating_sub(seen.saturating_add(pending)) {
        return None;
    }
    *units = units.checked_add(ancestors.checked_mul(children)?)?;
    if *units > MAX_ANCESTRY_UNITS {
        return None;
    }

    Some(())
}

fn visible_certificate_children(element: &crate::style::StyledElement) -> usize {
    element
        .children
        .iter()
        .filter(|child| match child {
            StyledNode::Element(child) => display_of(&child.style) != Display::None,
            StyledNode::Text(_) => !ignored_whitespace(element, child),
        })
        .count()
}

fn admit_certificate_roots(nodes: usize, identities: usize) -> Option<()> {
    if nodes > MAX_NODES || identities > MAX_NODES {
        return None;
    }
    Some(())
}

fn single_grid_owner_candidate(owner: &crate::style::StyledElement) -> bool {
    ((simple_flex_item(owner) && safe_grid_item(owner)) || safe_inferred_grid_item(owner)) && owner.children.iter().any(|node| matches!(node, StyledNode::Element(child) if child.style.get("position").is_some_and(|p| p.trim().eq_ignore_ascii_case("fixed"))))
}

fn certify_single_grid_owner(
    owner: &crate::style::StyledElement,
    owner_index: usize,
    visit: &CertificateVisit,
    state: &mut CertificateState,
) -> Option<()> {
    let CertificateVisit {
        element,
        id,
        path,
        ancestors,
        unsafe_ancestor,
        complete,
        ..
    } = *visit;
    let ids = state.ids;

    if unsafe_ancestor || !complete {
        return None;
    }
    let id = id?;
    let mut owner_path = path.to_vec();
    owner_path.push(owner_index);
    let owner_id = certificate_identity(owner, &owner_path, ids)?;
    let mut chain = ancestors.clone();
    chain.push((id, element.style.clone()));
    chain.push((owner_id, owner.style.clone()));
    *state.units = state.units.checked_add(chain.len())?;
    if *state.units > MAX_ANCESTRY_UNITS {
        return None;
    }
    state.out.insert(
        owner_id,
        WillChangeCertificate {
            chain: chain.clone(),
            siblings: Vec::new(),
        },
    );
    certify_single_grid_descendants(owner, &owner_path, &chain, state)?;

    Some(())
}

fn multi_grid_candidate(element: &crate::style::StyledElement, display: Display) -> bool {
    multi_flex_candidate(element, display)
        || (display == Display::InlineFlex && safe_inline_flex_parent(element))
        || (matches!(display, Display::Grid | Display::InlineGrid)
            && safe_multi_grid_parent(element)
            && (display == Display::InlineGrid || !safe_single_grid_parent(element)))
}

fn collect_grid_siblings(
    visit: &CertificateVisit,
    state: &CertificateState,
) -> Option<Vec<(SourceId, SourceId, ComputedStyle)>> {
    let CertificateVisit { element, path, .. } = *visit;
    let ids = state.ids;

    let parent_id = visit.id?;
    let mut siblings = Vec::new();
    for (index, node) in element.children.iter().enumerate() {
        let CertificateElement::Element(child) = certificate_element(node)? else {
            continue;
        };
        let mut child_path = path.to_vec();
        child_path.push(index);
        let child_id = certificate_identity(child, &child_path, ids)?;
        siblings.push((child_id, parent_id, child.style.clone()));
        if initial_or(&child.style, "transform", &["none"]) {
            for (subindex, node) in child.children.iter().enumerate() {
                let CertificateElement::Element(leaf) = certificate_element(node)? else {
                    continue;
                };
                let mut leaf_path = child_path.clone();
                leaf_path.push(subindex);
                let leaf_id = certificate_identity(leaf, &leaf_path, ids)?;
                siblings.push((leaf_id, child_id, leaf.style.clone()));
            }
        }
    }

    Some(siblings)
}

enum CertificateElement<'a> {
    Element(&'a crate::style::StyledElement),
    Whitespace,
}

fn certificate_element(node: &StyledNode) -> Option<CertificateElement<'_>> {
    match node {
        StyledNode::Element(child) => Some(CertificateElement::Element(child)),
        StyledNode::Text(_) if css_whitespace_node(node) => Some(CertificateElement::Whitespace),
        StyledNode::Text(_) => None,
    }
}
fn certificate_identity(
    child: &crate::style::StyledElement,
    path: &[usize],
    ids: &CertificateIds,
) -> Option<SourceId> {
    let id = *ids.get(path)?;
    if child
        .source
        .is_none_or(|source| id.0 as u32 != source.raw())
    {
        return None;
    }
    Some(id)
}

fn certify_grid_siblings(
    element: &crate::style::StyledElement,
    parent_id: SourceId,
    siblings: &[(SourceId, SourceId, ComputedStyle)],
    visit: &CertificateVisit,
    state: &mut CertificateState,
) -> Option<()> {
    let path = visit.path;
    let ancestors = visit.ancestors;
    let ids = state.ids;
    for (index, node) in element.children.iter().enumerate() {
        let CertificateElement::Element(child) = certificate_element(node)? else {
            continue;
        };
        let mut child_path = path.to_vec();
        child_path.push(index);
        let child_id = certificate_identity(child, &child_path, ids)?;
        let mut chain = ancestors.clone();
        chain.push((parent_id, element.style.clone()));
        chain.push((child_id, child.style.clone()));
        *state.units = state
            .units
            .checked_add(chain.len().checked_add(siblings.len())?)?;
        if *state.units > MAX_ANCESTRY_UNITS {
            return None;
        }
        state.out.insert(
            child_id,
            WillChangeCertificate {
                chain: chain.clone(),
                siblings: siblings.to_vec(),
            },
        );
        certify_grid_descendants(child, &child_path, &chain, siblings, state)?;
    }
    Some(())
}

fn top_layer_scope(element: &crate::style::StyledElement, scope: Scope) -> Scope {
    // Top-layer boxes are hoisted out of their DOM ancestors' containing blocks.
    if element.style.get("-internal-top-layer").is_some() {
        Scope {
            allow_auto: scope.allow_auto,
            allow_will_change: scope.allow_will_change,
            allow_grid: scope.allow_grid,
            flat_3d: scope.flat_3d,
            ..Scope::default()
        }
    } else {
        scope
    }
}

#[derive(Clone, Copy)]
struct TransformOwnership {
    css: bool,
    other: bool,
    unsupported: bool,
    contained: bool,
}

fn scope_establishes_transform(evidence: TransformOwnership) -> bool {
    evidence.css || evidence.other || evidence.unsupported || evidence.contained
}

fn column_scope_parent(element: &crate::style::StyledElement, display: Display) -> bool {
    matches!(display, Display::Flex | Display::InlineFlex)
        && element
            .style
            .get("flex-direction")
            .is_some_and(|v| matches!(v.trim(), "column" | "column-reverse"))
}

fn unsupported_planar_scope(
    element: &crate::style::StyledElement,
    planar_too_large: bool,
    preserve_3d: bool,
    safe_descendants: &std::collections::HashMap<usize, bool>,
) -> bool {
    has_planar_3d(&element.style)
        && (planar_too_large
            || preserve_3d
            || !safe_descendants[&(std::ptr::from_ref(element) as usize)])
}

#[derive(Clone, Copy)]
struct ChildTransformSupport {
    transform: bool,
    supported: bool,
    direct: bool,
    nested: bool,
}

fn unsupported_child_transform(evidence: ChildTransformSupport) -> bool {
    evidence.transform && !evidence.supported && !evidence.direct && !evidence.nested
}

fn visible_certificate_element(
    node: &StyledNode,
) -> Option<(&crate::style::StyledElement, Display)> {
    let StyledNode::Element(element) = node else {
        return None;
    };
    let display = display_of(&element.style);
    (display != Display::None).then_some((element, display))
}
fn complete_grid_certificate(
    complete: bool,
    id: Option<SourceId>,
    element: &crate::style::StyledElement,
) -> bool {
    let valid_source = id.is_some() && element.source.is_some();
    complete && valid_source
}
fn unsafe_certificate_parent(ancestor: bool, parent_safe: bool) -> bool {
    ancestor || !parent_safe
}

fn certify_single_grid_descendants(
    owner: &crate::style::StyledElement,
    owner_path: &[usize],
    chain: &CertificateChain,
    state: &mut CertificateState,
) -> Option<()> {
    let ids = state.ids;
    for (index, node) in owner.children.iter().enumerate() {
        let CertificateElement::Element(child) = certificate_element(node)? else {
            continue;
        };
        let mut child_path = owner_path.to_vec();
        child_path.push(index);
        let child_id = certificate_identity(child, &child_path, ids)?;
        let mut child_chain = chain.clone();
        child_chain.push((child_id, child.style.clone()));
        *state.units = state.units.checked_add(child_chain.len())?;
        if *state.units > MAX_ANCESTRY_UNITS {
            return None;
        }
        state.out.insert(
            child_id,
            WillChangeCertificate {
                chain: child_chain,
                siblings: Vec::new(),
            },
        );
    }

    Some(())
}

fn certify_grid_descendants(
    child: &crate::style::StyledElement,
    child_path: &[usize],
    chain: &CertificateChain,
    siblings: &[(SourceId, SourceId, ComputedStyle)],
    state: &mut CertificateState,
) -> Option<()> {
    let ids = state.ids;
    for (subindex, descendant) in child.children.iter().enumerate() {
        let CertificateElement::Element(descendant) = certificate_element(descendant)? else {
            continue;
        };
        let mut descendant_path = child_path.to_vec();
        descendant_path.push(subindex);
        let descendant_id = certificate_identity(descendant, &descendant_path, ids)?;
        let mut descendant_chain = chain.clone();
        descendant_chain.push((descendant_id, descendant.style.clone()));
        *state.units = state
            .units
            .checked_add(descendant_chain.len().checked_add(siblings.len())?)?;
        if *state.units > MAX_ANCESTRY_UNITS {
            return None;
        }
        state.out.insert(
            descendant_id,
            WillChangeCertificate {
                chain: descendant_chain,
                siblings: siblings.to_vec(),
            },
        );
    }
    Some(())
}

fn multi_flex_candidate(element: &crate::style::StyledElement, display: Display) -> bool {
    display == Display::Flex
        && (safe_multi_row_parent(element)
            || safe_multi_column_parent(element)
            || safe_wrapping_flex_parent(element))
}

fn unsafe_certificate_multi_parent(ancestor: bool, visible: usize) -> bool {
    ancestor || visible > 1
}
// The current positioning pass cannot yet map fixed scopes through orthogonal
// layout or through container types which can alter a box's used height.
fn complex_layout(style: &ComputedStyle, display: Display) -> bool {
    let vertical = style.get("writing-mode").is_some_and(|mode| {
        !matches!(
            mode.trim().to_ascii_lowercase().as_str(),
            "horizontal-tb" | "initial" | "unset"
        )
    });
    let complex_display = matches!(
        display,
        Display::Table
            | Display::InlineTable
            | Display::TableRow
            | Display::TableCell
            | Display::TableRowGroup
            | Display::TableHeaderGroup
            | Display::TableFooterGroup
            | Display::TableColumnGroup
            | Display::TableColumn
    );
    vertical || complex_display
}

// Narrow admission: a block owner that resolves its block axis right-to-left
// across either `direction: ltr` or `direction: rtl`. The cascade resolves
// logical `inset-inline-*` into physical `left` / `right` before the fixed
// descendant reaches this profile, so both directions leave the physical
// `top` / `left` resolution in the owner's local frame unchanged. Used only
// to override `complex_layout` when the owner also establishes a transformed
// fixed containing block.
fn safe_vertical_rl_transformed_owner(
    element: &crate::style::StyledElement,
    display: Display,
) -> bool {
    let style = &element.style;
    let writing_mode = style
        .get("writing-mode")
        .is_some_and(|mode| mode.trim().eq_ignore_ascii_case("vertical-rl"));
    let block_display = matches!(display, Display::Block | Display::Flex | Display::Grid);
    writing_mode
        && block_display
        && establishes_transform(style)
        && supported_containing_block(style)
}

// Narrow admission: a block owner that lays its block axis left-to-right
// in the vertical dimension across either `direction: ltr` or
// `direction: rtl`. The cascade resolves logical `inset-inline-*` into
// physical `left` / `right` before the fixed descendant reaches this
// profile, so both directions leave the physical `top` / `left` resolution
// in the owner's local frame unchanged. Used only to override
// `complex_layout` when the owner also establishes a transformed fixed
// containing block.
fn safe_vertical_lr_transformed_owner(
    element: &crate::style::StyledElement,
    display: Display,
) -> bool {
    let style = &element.style;
    let writing_mode = style
        .get("writing-mode")
        .is_some_and(|mode| mode.trim().eq_ignore_ascii_case("vertical-lr"));
    let block_display = matches!(display, Display::Block | Display::Flex | Display::Grid);
    writing_mode
        && block_display
        && establishes_transform(style)
        && supported_containing_block(style)
}

// Narrow admission: a block owner that lays its block axis right-to-left
// in the vertical dimension under `writing-mode: sideways-rl` across
// either `direction: ltr` or `direction: rtl`. Chrome collapses
// `sideways-rl` onto the same block/inline axes as `vertical-rl` for
// placement (only glyph orientation differs — glyphs are always rotated
// 90° CW, which does not affect `getBoundingClientRect` of a fixed
// descendant). The cascade resolves logical `inset-inline-*` into
// physical `left` / `right` before the fixed descendant reaches this
// profile, so both directions leave the physical `top` / `left`
// resolution in the owner's local frame unchanged. Used only to override
// `complex_layout` when the owner also establishes a transformed fixed
// containing block.
fn safe_sideways_rl_transformed_owner(
    element: &crate::style::StyledElement,
    display: Display,
) -> bool {
    let style = &element.style;
    let writing_mode = style
        .get("writing-mode")
        .is_some_and(|mode| mode.trim().eq_ignore_ascii_case("sideways-rl"));
    let block_display = matches!(display, Display::Block | Display::Flex | Display::Grid);
    writing_mode
        && block_display
        && establishes_transform(style)
        && supported_containing_block(style)
}

// Narrow admission: a block owner that lays its block axis left-to-right
// in the vertical dimension under `writing-mode: sideways-lr` across
// either `direction: ltr` or `direction: rtl`. Chrome collapses
// `sideways-lr` onto the same block/inline axes as `vertical-lr` for
// placement (only glyph orientation differs — glyphs are always rotated
// 90° CCW, which does not affect `getBoundingClientRect` of a fixed
// descendant). The cascade resolves logical `inset-inline-*` into
// physical `left` / `right` before the fixed descendant reaches this
// profile, so both directions leave the physical `top` / `left`
// resolution in the owner's local frame unchanged. Used only to override
// `complex_layout` when the owner also establishes a transformed fixed
// containing block.
fn safe_sideways_lr_transformed_owner(
    element: &crate::style::StyledElement,
    display: Display,
) -> bool {
    let style = &element.style;
    let writing_mode = style
        .get("writing-mode")
        .is_some_and(|mode| mode.trim().eq_ignore_ascii_case("sideways-lr"));
    let block_display = matches!(display, Display::Block | Display::Flex | Display::Grid);
    writing_mode
        && block_display
        && establishes_transform(style)
        && supported_containing_block(style)
}

// Single-item columns need proof that generated content cannot raise the minimum.
fn simple_flex_parent(
    element: &crate::style::StyledElement,
    display: Display,
    no_generated_content: bool,
) -> bool {
    let normalized = proof_without_whitespace(element);
    let element = normalized.as_ref().unwrap_or(element);
    if let Some(grid) = simple_flex_grid_parent(element, display, no_generated_content) {
        return grid;
    }
    if display == Display::InlineFlex {
        return no_generated_content && safe_inline_flex_parent(element);
    }
    if display != Display::Flex {
        return false;
    }
    simple_flex_contents(element, no_generated_content)
}

fn simple_flex_grid_parent(
    element: &crate::style::StyledElement,
    display: Display,
    no_generated_content: bool,
) -> Option<bool> {
    if display == Display::InlineGrid {
        return Some(
            no_generated_content
                && (safe_multi_grid_parent(element) || safe_grid_placement_parent(element)),
        );
    }
    if display == Display::Grid {
        return Some(
            no_generated_content
                && (safe_single_grid_parent(element)
                    || safe_multi_grid_parent(element)
                    || safe_grid_placement_parent(element)),
        );
    }
    None
}

fn simple_flex_contents(element: &crate::style::StyledElement, no_generated_content: bool) -> bool {
    if no_generated_content
        && (safe_multi_column_parent(element) || safe_wrapping_flex_parent(element))
    {
        return true;
    }
    let direction = element.style.get("flex-direction").unwrap_or("row").trim();
    let wrap = element.style.get("flex-wrap").unwrap_or("nowrap").trim();
    simple_flex_direction(element, direction, no_generated_content)
        && ((wrap == "nowrap" && matches!(element.children.as_slice(), [StyledNode::Element(_)]))
            || (no_generated_content && safe_multi_row_parent(element)))
}

fn simple_flex_direction(
    element: &crate::style::StyledElement,
    direction: &str,
    no_generated_content: bool,
) -> bool {
    (matches!(direction, "row" | "row-reverse")
        || (no_generated_content
            && safe_column_parent(&element.style)
            && matches!(direction, "column" | "column-reverse")))
}

fn safe_multi_row_ancestor(style: &ComputedStyle) -> bool {
    if !safe_grid_ancestor(style)
        || style.get("-internal-grid-owner-uncertain").is_some()
        || style.get("-internal-relative-inset-variable").is_some()
        || !initial_or(style, "transform", &["none"])
    {
        return false;
    }
    let aligned = |value: &str| {
        if !css_whitespace_only(value) {
            return false;
        }
        if value.trim().eq_ignore_ascii_case("auto") {
            return true;
        }
        matches!(parse_length_pct(value, DEFAULT_FONT_SIZE), Some(crate::layout::value::LengthPct::Px(v)) if v.is_finite() && v.abs() <= 4096.0 && (f64::from(v) * 64.0).fract() == 0.0)
            && finite_css_signed_length(value, false)
    };
    if ["left", "right", "top", "bottom"]
        .into_iter()
        .any(|name| style.get(name).is_some_and(|v| !aligned(v)))
    {
        return false;
    }
    !style.iter().any(|(name, value)| {
        (name.starts_with("margin") || name.starts_with("padding") || name.starts_with("border"))
            && !["0", "0px", "none"]
                .iter()
                .any(|v| value.trim().eq_ignore_ascii_case(v))
    })
}

fn multi_row_aligned_translate(style: &ComputedStyle) -> bool {
    let Some(value) = style.get("transform") else {
        return false;
    };
    let Some((name, args, rest)) = function(value.trim()) else {
        return false;
    };
    name.eq_ignore_ascii_case("translate") && rest.trim().is_empty() && args.split(',').all(|value| {
        finite_css_signed_length(value, false)
            && matches!(parse_length_pct(value, DEFAULT_FONT_SIZE), Some(crate::layout::value::LengthPct::Px(v)) if v.is_finite() && v.abs() <= 4096.0 && (f64::from(v) * 64.0).fract() == 0.0)
    })
}

// Only literal block items with one transformed fixed owner enter
// the multi-item path. The live witness binds all siblings to the capture.
// Admit equal definite items that each occupy one row, with no free cross-axis
// space. Sibling and ancestor provenance is certified by the shared live path.
fn wrap_parent_style_safe(element: &crate::style::StyledElement) -> bool {
    let style = &element.style;
    if !(2..=3).contains(&element.children.len())
        || !style
            .get("flex-wrap")
            .is_some_and(|v| css_whitespace_only(v) && v.trim() == "wrap")
        || !style
            .get("align-content")
            .is_some_and(|v| css_whitespace_only(v) && v.trim() == "flex-start")
        || !initial_or(style, "flex-direction", &["row"])
        || style.get("justify-content").is_some()
        || style.get("align-items").is_some()
        || style.get("column-gap").is_some()
        || style.get("row-gap").is_some()
    {
        return false;
    }
    true
}

fn wrap_item_size_safe(w: f32, h: f32, width: f32, size: Option<(f32, f32)>) -> bool {
    if w > 4096.0
        || h > 4096.0
        || w.fract() != 0.0
        || h.fract() != 0.0
        || w > width
        || 2.0 * w <= width
        || size.is_some_and(|old| old != (w, h))
    {
        return false;
    }
    true
}

fn safe_wrap_profile(element: &crate::style::StyledElement) -> bool {
    let style = &element.style;
    if !wrap_parent_style_safe(element) {
        return false;
    }
    let Some(width) = style.get("width").and_then(grid_literal_px) else {
        return false;
    };
    let Some(height) = style.get("height").and_then(grid_literal_px) else {
        return false;
    };
    if width > 4096.0 || height > 4096.0 || width.fract() != 0.0 || height.fract() != 0.0 {
        return false;
    }
    safe_wrap_children(element, width, height)
}

fn safe_wrap_children(element: &crate::style::StyledElement, width: f32, height: f32) -> bool {
    let mut size = None;
    let mut owners = 0;
    for node in &element.children {
        let StyledNode::Element(child) = node else {
            return false;
        };
        let Some(w) = child.style.get("width").and_then(grid_literal_px) else {
            return false;
        };
        let Some(h) = child.style.get("height").and_then(grid_literal_px) else {
            return false;
        };
        if !wrap_item_size_safe(w, h, width, size) {
            return false;
        }
        size = Some((w, h));
        if !child.children.is_empty() {
            if child.children.len() != 1
                || !matches!(&child.children[0],StyledNode::Element(fixed) if safe_column_fixed_child(fixed))
            {
                return false;
            }
            owners += 1;
        }
    }
    owners == 1
        && size
            .is_some_and(|(_, h)| f64::from(height) == f64::from(h) * element.children.len() as f64)
}

// Definite empty columns obey the row proof with the physical axes exchanged.
pub(crate) fn safe_multi_column_parent(element: &crate::style::StyledElement) -> bool {
    safe_column_parent_count(element, 2)
}

// Non-wrapping column flex: the proof admits 9..=16 only when every item
// carries a literal flex factor (grow/shrink/basis). `safe_column_parent_count`
// transposes the column to a row and routes to `safe_row_parent_count`, so the
// row proof's existing literal-factor distribution covers the transposed case
// identically. The 2..=8 case continues to admit the legacy auto path. The
// column-wrap, intrinsic-basis and percentage-basis paths keep their own caps;
// only the gated literal-factor profile is widened here.
const COLUMN_FLEX_MAX_ITEMS: usize = 16;
const COLUMN_FLEX_LEGACY_CAP: usize = 8;

fn column_child_has_literal_factor(child: &crate::style::StyledElement) -> bool {
    ["flex-grow", "flex-shrink", "flex-basis"]
        .into_iter()
        .any(|name| child.style.get(name).is_some())
}

fn column_flex_count_safe(element: &crate::style::StyledElement, minimum: usize) -> bool {
    let count = element.children.len();
    if !(minimum..=COLUMN_FLEX_MAX_ITEMS).contains(&count) {
        return false;
    }
    if count <= COLUMN_FLEX_LEGACY_CAP {
        return true;
    }
    element.children.iter().all(
        |node| matches!(node, StyledNode::Element(child) if column_child_has_literal_factor(child)),
    )
}

pub(crate) fn safe_inline_flex_parent(element: &crate::style::StyledElement) -> bool {
    display_of(&element.style) == Display::InlineFlex
        && (safe_row_parent_count(element, 1) || safe_column_parent_count(element, 1))
}

fn swap_style_axes(style: &ComputedStyle, out: &mut ComputedStyle, pairs: &[(&str, &str)]) {
    for &(x, y) in pairs {
        let a = style.get(x).map(str::to_owned);
        let b = style.get(y).map(str::to_owned);
        out.remove(x);
        out.remove(y);
        if let Some(value) = b {
            out.set(x, value);
        }
        if let Some(value) = a {
            out.set(y, value);
        }
    }
}

fn safe_column_parent_count(element: &crate::style::StyledElement, minimum: usize) -> bool {
    fn transpose(element: &crate::style::StyledElement) -> Option<crate::style::StyledElement> {
        let mut out = element.clone();
        swap_style_axes(
            &element.style,
            &mut out.style,
            &[
                ("width", "height"),
                ("min-width", "min-height"),
                ("max-width", "max-height"),
                ("left", "top"),
                ("right", "bottom"),
                ("column-gap", "row-gap"),
            ],
        );
        if let Some(value) = element.style.get("transform") {
            if !value.trim().eq_ignore_ascii_case("none") {
                if !safe_column_translate(&element.style) {
                    return None;
                }
                let (_, args, _) = function(value.trim())?;
                let mut args = args.split(',').map(str::trim);
                let x = args.next()?;
                let y = args.next().unwrap_or("0px");
                out.style.set("transform", format!("translate({y},{x})"));
            }
        }
        out.children = element.children.iter().map(|node| {
            let StyledNode::Element(child) = node else { return None; };
            // No in-flow descendants: column automatic minima stay zero.
            if !child.children.is_empty() && !child.children.iter().all(|node| matches!(node, StyledNode::Element(fixed) if safe_column_fixed_child(fixed))) { return None; }
            Some(StyledNode::Element(transpose(child)?))
        }).collect::<Option<_>>()?;
        Some(out)
    }

    let normalized = proof_without_whitespace(element);
    let element = normalized.as_ref().unwrap_or(element);
    let direction = element.style.get("flex-direction").unwrap_or("row").trim();
    if !column_flex_count_safe(element, minimum)
        || !matches!(direction, "column" | "column-reverse")
        || !initial_or(&element.style, "flex-wrap", &["nowrap"])
    {
        return false;
    }
    let mut column = element.clone();
    let indefinite_main = element
        .style
        .get("height")
        .is_none_or(|value| value.trim().eq_ignore_ascii_case("auto"));
    if indefinite_main {
        for node in &mut column.children {
            let StyledNode::Element(child) = node else {
                return false;
            };
            if child.style.get("flex-basis").is_some_and(zero_percentage) {
                child.style.set("flex-basis", "auto".into());
            }
        }
    }

    if !resolve_column_main_size(element, &mut column) {
        return false;
    }
    let Some(mut row) = transpose(&column) else {
        return false;
    };
    row.style.set(
        "flex-direction",
        if direction == "column" {
            "row"
        } else {
            "row-reverse"
        }
        .to_owned(),
    );
    safe_row_parent_count(&row, minimum)
}

fn resolve_column_main_size(
    element: &crate::style::StyledElement,
    column: &mut crate::style::StyledElement,
) -> bool {
    if element
        .style
        .get("height")
        .is_none_or(|value| value.trim().eq_ignore_ascii_case("auto"))
    {
        let gap = match element.style.get("row-gap") {
            None => 0.0,
            Some(value) => {
                let Some(value) = literal_nonnegative_px(value) else {
                    return false;
                };
                f64::from(value)
            }
        };
        let mut height = gap * element.children.len().saturating_sub(1) as f64;
        for node in &column.children {
            let StyledNode::Element(child) = node else {
                return false;
            };
            let basis = match child.style.get("flex-basis") {
                None => child.style.get("height").and_then(literal_nonnegative_px),
                Some(value) if value.trim().eq_ignore_ascii_case("auto") => {
                    child.style.get("height").and_then(literal_nonnegative_px)
                }
                Some(value) => literal_nonnegative_px(value),
            };
            let Some(basis) = basis else {
                return false;
            };
            height += f64::from(basis);
        }
        if height > 1_000_000.0 {
            return false;
        }
        column.style.set("height", format!("{height}px"));
    }
    true
}

pub(crate) fn safe_multi_row_parent(element: &crate::style::StyledElement) -> bool {
    safe_row_parent_count(element, 2)
}

fn row_axis_aligned(n: f32) -> bool {
    n <= 1_000_000.0 && (f64::from(n) * 64.0).fract() == 0.0
}

fn row_parent_style(element: &crate::style::StyledElement) -> Option<ComputedStyle> {
    let style = &element.style;
    let mut parent_style = style.clone();
    parent_style.remove("column-gap");
    // A nowrap row has no row gutters; wrapping has a separate gap proof.
    parent_style.remove("row-gap");
    parent_style.remove("justify-content");
    parent_style.remove("align-items");
    if style
        .get("height")
        .is_none_or(|value| value.trim().eq_ignore_ascii_case("auto"))
    {
        let mut height = 0.0_f32;
        for node in &element.children {
            let StyledNode::Element(child) = node else {
                return None;
            };
            let child_height = child.style.get("height").and_then(literal_nonnegative_px)?;
            height = height.max(child_height);
        }
        parent_style.set("height", format!("{height}px"));
    }
    Some(parent_style)
}

fn row_alignment_keywords_safe(style: &ComputedStyle, justify: &str, align: &str) -> bool {
    !(!css_whitespace_only(justify)
        || !matches!(
            justify.trim(),
            "normal"
                | "start"
                | "flex-start"
                | "end"
                | "flex-end"
                | "center"
                | "space-between"
                | "space-around"
                | "space-evenly"
        )
        || (style
            .get("flex-direction")
            .is_some_and(|v| v.trim() == "row-reverse")
            && matches!(justify.trim(), "start" | "end"))
        || !css_whitespace_only(align)
        || !matches!(
            align.trim(),
            "normal" | "stretch" | "start" | "flex-start" | "end" | "flex-end" | "center"
        ))
}

fn row_effects_safe(style: &ComputedStyle) -> bool {
    !(!initial_or(style, "transform-style", &["flat"])
        || !initial_or(style, "visibility", &["visible"])
        || [
            "opacity",
            "z-index",
            "isolation",
            "mix-blend-mode",
            "content",
        ]
        .into_iter()
        .any(|name| style.get(name).is_some()))
}

// Non-wrapping row flex: the proof admits 9..=32 only when every item carries a
// literal flex factor (grow/shrink/basis), so the distribution path matches
// Chrome exactly without relying on content-driven sizing. The 2..=8 case
// continues to admit the legacy auto path (shrink-to-fit without explicit
// factors). Row plain-item grandchild count (`safe_row_plain_item`), the
// transposed column path (`safe_multi_column_parent`) and grid paths all keep
// their own caps; the wrapping path (`wrapping_style_safe`) rides the same
// literal-factor extension to 32 as well.
const ROW_FLEX_MAX_ITEMS: usize = 32;
const ROW_FLEX_LEGACY_CAP: usize = 8;

fn row_parent_identity_safe(element: &crate::style::StyledElement, minimum: usize) -> bool {
    (minimum..=ROW_FLEX_MAX_ITEMS).contains(&element.children.len())
        && element.style.has_cascade_provenance()
}

fn row_parent_profile_safe(
    element: &crate::style::StyledElement,
    parent_style: &ComputedStyle,
    minimum: usize,
    justify: &str,
    align: &str,
) -> bool {
    let style = &element.style;
    if !row_parent_identity_safe(element, minimum)
        || !safe_column_parent(parent_style)
        || style.get("-internal-flex-gap-uncertain").is_some()
        || !initial_or(style, "flex-direction", &["row", "row-reverse"])
        || !initial_or(style, "writing-mode", &["horizontal-tb"])
        || style.get("flex-flow").is_some()
        || !row_alignment_keywords_safe(style, justify, align)
        || !row_effects_safe(style)
    {
        return false;
    }
    true
}

fn row_column_gap(style: &ComputedStyle) -> Option<f32> {
    match style.get("column-gap") {
        None => Some(0.0),
        Some(value) => {
            if !css_whitespace_only(value)
                || !finite_css_number(value, true)
                || (!value.trim().ends_with("px") && value.trim() != "0")
            {
                return None;
            }
            let Some(crate::layout::value::LengthPct::Px(gap)) =
                parse_length_pct(value, DEFAULT_FONT_SIZE)
            else {
                return None;
            };
            if !row_axis_aligned(gap) {
                return None;
            }
            Some(gap)
        }
    }
}

fn safe_row_plain_leaf(node: &StyledNode) -> bool {
    let StyledNode::Element(leaf) = node else {
        return false;
    };
    if !matches!(&leaf.tag, crate::Tag::Html(name) if name == "div")
        || !leaf.children.is_empty()
        || ["width", "height"].into_iter().any(|name| {
            !leaf
                .style
                .get(name)
                .and_then(grid_literal_px)
                .is_some_and(row_axis_aligned)
        })
    {
        return false;
    }
    let mut probe = leaf.clone();
    if !initial_or(&probe.style, "transform", &["none"]) {
        return false;
    }
    probe
        .style
        .set("transform", "translate(0px,0px)".to_string());
    safe_grid_item(&probe)
}

fn safe_row_plain_item(child: &crate::style::StyledElement, wrap: bool) -> bool {
    if child.children.len() > 8 || !child.children.iter().all(safe_row_plain_leaf) {
        return false;
    }
    let mut probe = child.clone();
    probe.children.clear();
    if !wrap
        && !child.children.is_empty()
        && probe
            .style
            .get("min-width")
            .is_some_and(|value| css_whitespace_only(value) && matches!(value.trim(), "0" | "0px"))
    {
        probe.style.remove("min-width");
    }
    probe
        .style
        .set("transform", "translate(0px,0px)".to_string());
    // An empty content-basis child has no literal width/height; the downstream
    // grid-item probe rejects the auto axis and the 0-px case, so stamp a
    // placeholder 1x1 on the probe (the real sizes come from `(0, parent_h)`
    // in `row_item_dimensions`) and drop the content basis so its presence
    // doesn't itself trip the filter.
    if empty_content_basis_child(child) {
        probe.style.set("width", "1px".to_string());
        probe.style.set("height", "1px".to_string());
        probe.style.remove("flex-basis");
    }
    if !strip_admitted_flex_order(&mut probe) {
        return false;
    }
    if !safe_grid_item(&probe) {
        return false;
    }
    true
}

fn row_item_owner(child: &crate::style::StyledElement, wrap: bool) -> Option<bool> {
    if initial_or(&child.style, "transform", &["none"]) {
        if !safe_row_plain_item(child, wrap) {
            return None;
        }
    } else {
        let mut probe = child.clone();
        if !strip_admitted_flex_order(&mut probe) {
            return None;
        }
        if !safe_grid_item(&probe)
            || !simple_flex_item(&probe)
            || !multi_row_aligned_translate(&child.style)
        {
            return None;
        }
        return Some(true);
    }
    Some(false)
}

fn row_item_visibility_safe(style: &ComputedStyle) -> bool {
    initial_or(style, "visibility", &["visible"]) && style.get("content").is_none()
}

fn row_item_dimensions(child: &crate::style::StyledElement) -> Option<(f32, f32)> {
    if !row_item_shape_safe(child) {
        return None;
    }
    // Empty content-basis children (flex-basis: content or flex-basis: auto with
    // auto width, no children/text) resolve to a zero main-size basis stretched
    // to the parent height (Chrome 158 renders them at 0 x parent_height when
    // the row owner itself has a definite cross axis). The parent's height
    // literal is already proven by `safe_row_parent_count`.
    if empty_content_basis_child(child) {
        return Some((0.0, 0.0));
    }
    let w = child.style.get("width").and_then(grid_literal_px)?;
    let h = child.style.get("height").and_then(grid_literal_px)?;
    (row_axis_aligned(w) && row_axis_aligned(h)).then_some((w, h))
}

fn row_item_shape_safe(child: &crate::style::StyledElement) -> bool {
    matches!(&child.tag, crate::Tag::Html(name) if name == "div")
        && child.style.get("-internal-column-flex-variable").is_none()
        && child.style.get("flex").is_none()
        && row_item_visibility_safe(&child.style)
}

// A child whose intrinsic main size is zero without any shaping work: no
// element children, no text children, auto width, and either `flex-basis:
// content` or `flex-basis: auto` (with the auto width meaning the basis
// resolves from the empty content, which is 0).
fn empty_content_basis_child(child: &crate::style::StyledElement) -> bool {
    if !child.children.is_empty() {
        return false;
    }
    let width_is_auto = child
        .style
        .get("width")
        .is_none_or(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("auto"));
    let height_is_auto = child
        .style
        .get("height")
        .is_none_or(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("auto"));
    if !(width_is_auto && height_is_auto) {
        return false;
    }
    match child.style.get("flex-basis") {
        Some(v) if css_whitespace_only(v) => {
            matches!(v.trim().to_ascii_lowercase().as_str(), "content" | "auto")
        }
        None => true,
        _ => false,
    }
}

fn row_item_sizes(element: &crate::style::StyledElement, wrap: bool) -> Option<Vec<(f32, f32)>> {
    let mut sizes = Vec::with_capacity(element.children.len());
    let mut owners = 0;
    for node in &element.children {
        let StyledNode::Element(child) = node else {
            return None;
        };
        let (w, h) = row_item_dimensions(child)?;
        sizes.push((w, h));
        owners += usize::from(row_item_owner(child, wrap)?);
    }
    if owners == 0 {
        return None;
    }
    Some(sizes)
}

fn row_automatic_minima(
    element: &crate::style::StyledElement,
    sizes: &[(f32, f32)],
) -> Option<Vec<f64>> {
    let mut minima = Vec::with_capacity(element.children.len());
    for (node, (width, _)) in element.children.iter().zip(sizes) {
        let StyledNode::Element(child) = node else {
            return None;
        };
        let min = if initial_or(&child.style, "transform", &["none"])
            && !child.children.is_empty()
            && child.style.get("min-width").is_none()
        {
            let min = auto_min_leaves(child)?;
            if min > *width {
                // tarpaulin::unreachable: auto minimum is capped by the same immutable parsed child width
                return None;
            }
            f64::from(min)
        } else {
            0.0
        };
        minima.push(min);
    }
    Some(minima)
}

fn row_fixed_descendant_axes(
    owner: &crate::style::StyledElement,
    used_width: f64,
    item_height: f32,
) -> bool {
    for node in &owner.children {
        let StyledNode::Element(child) = node else {
            return false;
        };
        for (name, basis) in [
            ("left", used_width),
            ("width", used_width),
            ("top", f64::from(item_height)),
            ("height", f64::from(item_height)),
        ] {
            let Some(value) = child
                .style
                .get(name)
                .and_then(|v| parse_length_pct(v, DEFAULT_FONT_SIZE))
            else {
                return false;
            };
            let used = match value {
                crate::layout::value::LengthPct::Px(v) => f64::from(v),
                crate::layout::value::LengthPct::Pct(p) => f64::from(p) * basis / 100.0,
                _ => return false,
            };
            if !used.is_finite() || used.abs() > 1_000_000.0 || (used * 64.0).fract() != 0.0 {
                return false;
            }
        }
    }
    true
}

#[derive(Clone, Copy)]
struct RowAxes<'a> {
    available: f64,
    parent_height: f32,
    justify: &'a str,
    align: &'a str,
    wrap: bool,
}

fn row_main_step_aligned(
    count: usize,
    available: f64,
    allocated: f64,
    justify: &str,
    wrap: bool,
) -> bool {
    let free = (available - allocated).max(0.0);
    let main_step = if wrap {
        0.0
    } else {
        match justify.trim() {
            "center" => free / 2.0,
            "end" | "flex-end" => free,
            "space-between" if count == 1 => 0.0,
            "space-between" => free / (count - 1) as f64,
            "space-around" => free / (2 * count) as f64,
            "space-evenly" => free / (count + 1) as f64,
            _ => 0.0,
        }
    };
    if (main_step * 64.0).fract() != 0.0 {
        return false;
    }
    true
}

fn row_item_axes(
    node: &StyledNode,
    item_height: f32,
    used_width: f64,
    parent_height: f32,
    align: &str,
) -> bool {
    let cross_free = f64::from(parent_height) - f64::from(item_height);
    let cross_offset = match align.trim() {
        "center" => cross_free / 2.0,
        "end" | "flex-end" => cross_free,
        _ => 0.0,
    };
    if (cross_offset * 64.0).fract() != 0.0 {
        return false;
    }
    let StyledNode::Element(owner) = node else {
        return false;
    };
    if (used_width * 64.0).fract() != 0.0 {
        return false;
    }
    if initial_or(&owner.style, "transform", &["none"]) {
        return true;
    }
    if !row_fixed_descendant_axes(owner, used_width, item_height) {
        return false;
    }
    true
}

fn row_allocated_axes(
    element: &crate::style::StyledElement,
    sizes: &[(f32, f32)],
    used_widths: Vec<f64>,
    axes: RowAxes<'_>,
    explicit_flex: bool,
) -> bool {
    let RowAxes {
        available,
        parent_height,
        justify,
        align,
        wrap,
    } = axes;
    let allocated = used_widths.iter().sum::<f64>();
    if explicit_flex
        && allocated > available
        && !matches!(justify.trim(), "normal" | "start" | "flex-start")
    {
        return false;
    }
    if !row_main_step_aligned(element.children.len(), available, allocated, justify, wrap) {
        return false;
    }
    for ((node, (_, item_height)), used_width) in element
        .children
        .iter()
        .zip(sizes.iter().copied())
        .zip(used_widths)
    {
        if !row_item_axes(node, item_height, used_width, parent_height, align) {
            return false;
        }
    }
    true
}

fn freeze_row_minimum_round(
    sizes: &[(f32, f32)],
    minima: &[f64],
    ratio: f64,
    frozen: &mut [bool],
    used_widths: &mut [f64],
    remaining: &mut f64,
) -> bool {
    let mut changed = false;
    for i in 0..sizes.len() {
        if !frozen[i] && f64::from(sizes[i].0) * ratio < minima[i] {
            used_widths[i] = minima[i];
            *remaining -= minima[i];
            frozen[i] = true;
            changed = true;
        }
    }
    changed
}

fn freeze_row_minima(
    sizes: &[(f32, f32)],
    minima: &[f64],
    available: f64,
    used_widths: &mut [f64],
) -> Option<bool> {
    let mut froze_any = false;
    let mut frozen = vec![false; sizes.len()];
    let mut remaining = available;
    for _ in 0..sizes.len() {
        let total: f64 = sizes
            .iter()
            .zip(&frozen)
            .filter(|(_, frozen)| !**frozen)
            .map(|((width, _), _)| f64::from(*width))
            .sum();
        if total <= 0.0 || remaining < 0.0 {
            return None;
        }
        let ratio = (remaining / total).min(1.0);
        let changed = freeze_row_minimum_round(
            sizes,
            minima,
            ratio,
            &mut frozen,
            used_widths,
            &mut remaining,
        );
        froze_any |= changed;
        if !changed {
            for i in 0..sizes.len() {
                if !frozen[i] {
                    used_widths[i] = f64::from(sizes[i].0) * ratio;
                }
            }
            break;
        }
    }
    Some(froze_any)
}

fn constrain_row_minima(
    element: &crate::style::StyledElement,
    sizes: &[(f32, f32)],
    available: f64,
    used_widths: &mut [f64],
    shrinking: bool,
) -> Option<()> {
    let mut froze_any = false;
    if shrinking {
        let minima = row_automatic_minima(element, sizes)?;
        froze_any = freeze_row_minima(sizes, &minima, available, used_widths)?;
    }
    if froze_any && used_widths.iter().sum::<f64>() > available {
        return None;
    }
    Some(())
}

fn row_used_widths(
    element: &crate::style::StyledElement,
    sizes: &[(f32, f32)],
    available: f64,
    wrap: bool,
) -> Option<(Vec<f64>, bool)> {
    let total_width: f64 = sizes.iter().map(|(width, _)| f64::from(*width)).sum();
    let ratio = if wrap {
        1.0
    } else {
        (available / total_width).min(1.0)
    };
    let mut used_widths: Vec<f64> = sizes
        .iter()
        .map(|(width, _)| f64::from(*width) * ratio)
        .collect();
    let explicit_flex = element.children.iter().any(|node| matches!(node, StyledNode::Element(child) if ["flex-grow", "flex-shrink", "flex-basis"].into_iter().any(|name| child.style.get(name).is_some())));
    // Beyond the legacy cap only the literal-factor path is proven: without it
    // the shrink-to-fit case has no Chrome oracle in this count range.
    if element.children.len() > ROW_FLEX_LEGACY_CAP && !explicit_flex {
        return None;
    }
    if explicit_flex {
        if wrap {
            return None;
        }
        let allocated = literal_flex_widths(element, available, sizes)?;
        used_widths = allocated;
    }
    constrain_row_minima(
        element,
        sizes,
        available,
        &mut used_widths,
        ratio < 1.0 && !explicit_flex,
    )?;
    Some((used_widths, explicit_flex))
}

fn safe_row_parent_count(element: &crate::style::StyledElement, minimum: usize) -> bool {
    let normalized = proof_without_whitespace(element);
    let element = normalized.as_ref().unwrap_or(element);
    let style = &element.style;
    let Some(mut parent_style) = row_parent_style(element) else {
        return false;
    };
    let justify = style.get("justify-content").unwrap_or("flex-start");
    let align = style.get("align-items").unwrap_or("stretch");
    let wrap = safe_wrap_profile(element);
    if !wrap && !initial_or(style, "flex-wrap", &["nowrap"]) {
        return false;
    }
    if wrap {
        parent_style.set("flex-wrap", "nowrap".to_string());
        parent_style.remove("align-content");
    }

    if !row_parent_profile_safe(element, &parent_style, minimum, justify, align) {
        return false;
    }
    let Some(parent_width) = style.get("width").and_then(literal_nonnegative_px) else {
        return false;
    };
    let Some(parent_height) = parent_style.get("height").and_then(literal_nonnegative_px) else {
        return false;
    };
    if !row_axis_aligned(parent_width) || !row_axis_aligned(parent_height) {
        // tarpaulin::unreachable: parsed dimensions already satisfy the same alignment bounds
        return false;
    }
    let Some(gap) = row_column_gap(style) else {
        return false;
    };
    let gap_total = f64::from(gap) * (element.children.len() - 1) as f64;
    let available = f64::from(parent_width) - gap_total;
    if available < 0.0 {
        return false;
    }
    let Some(sizes) = row_item_sizes(element, wrap) else {
        return false;
    };
    let Some((used_widths, explicit_flex)) = row_used_widths(element, &sizes, available, wrap)
    else {
        return false;
    };
    row_allocated_axes(
        element,
        &sizes,
        used_widths,
        RowAxes {
            available,
            parent_height,
            justify,
            align,
            wrap,
        },
        explicit_flex,
    )
}

// Empty items have zero automatic minima. Allocate literal main-axis factors,
// freezing a shrunken item at zero before distributing the remaining free space.
fn zero_percentage(value: &str) -> bool {
    finite_css_signed_length(value, true)
        && matches!(parse_length_pct(value, DEFAULT_FONT_SIZE), Some(crate::layout::value::LengthPct::Pct(p)) if p == 0.0)
}

fn literal_flex_factor(style: &ComputedStyle, name: &str, default: f64) -> Option<f64> {
    match style.get(name) {
        None => Some(default),
        // Keep native f32 factor weights finite after multiplying by flex_sizes.
        Some(value) if finite_css_number(value, false) => value
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| *v <= 1_000_000.0),
        _ => None,
    }
}

// CSS `order` on a flex item: a plain signed integer. Chrome accepts the full i32
// range; this admission caps at ±100, which keeps the admitted stable sort small
// and keeps unusual authored values out of the bounded fast path. Non-integer or
// out-of-range declarations keep `order` outside the admitted profile.
pub(crate) const FLEX_ORDER_LIMIT: i32 = 100;

pub(crate) fn admitted_flex_order(value: &str) -> bool {
    if !css_whitespace_only(value) {
        return false;
    }
    let trimmed = value.trim();
    let digits = trimmed
        .strip_prefix('-')
        .or_else(|| trimmed.strip_prefix('+'))
        .unwrap_or(trimmed);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    trimmed
        .parse::<i32>()
        .is_ok_and(|v| (-FLEX_ORDER_LIMIT..=FLEX_ORDER_LIMIT).contains(&v))
}

// The downstream `safe_grid_item` probe still rejects any `order` declaration,
// so admitted-order flex items strip `order` from their probe before calling it
// and let the layout pass re-apply the sort from the original item's style.
fn strip_admitted_flex_order(probe: &mut crate::style::StyledElement) -> bool {
    match probe.style.get("order") {
        None => true,
        Some(value) => {
            if !admitted_flex_order(value) {
                return false;
            }
            probe.style.remove("order");
            true
        }
    }
}

// A rounded declaration must not become proof of an exact containing axis.
fn percentage_row_axis(value: &str) -> Option<f32> {
    let used = literal_nonnegative_px(value)?;
    let value = value.trim();
    let exact = value
        .strip_suffix("px")
        .unwrap_or(value)
        .parse::<f64>()
        .ok()?;
    (f64::from(used) == exact).then_some(used)
}

// This row proof has a definite, edge-free main axis. Resolve percentages
// against that whole axis, before subtracting gutters for flex distribution.
fn percentage_row_literal(value: &str) -> Option<f32> {
    if !finite_css_signed_length(value, true) {
        return None;
    }
    let crate::layout::value::LengthPct::Pct(percent) = parse_length_pct(value, DEFAULT_FONT_SIZE)?
    else {
        return None;
    };
    let literal = value.trim().strip_suffix('%')?.parse::<f64>().ok()?;
    (literal == f64::from(percent)).then_some(percent)
}

fn percentage_row_basis(value: &str, parent_width: Option<f32>) -> Option<f32> {
    let percent = percentage_row_literal(value)?;
    let width = parent_width?;
    let exact = f64::from(percent) / 100.0 * f64::from(width);
    let used = percent / 100.0 * width;
    // Match native f32 evaluation and Blink's 1/64px grid without rounding proof.
    (percent >= 0.0
        && exact <= 1_000_000.0
        && (exact * 64.0).fract() == 0.0
        && f64::from(used) == exact)
        .then_some(used)
}

fn literal_flex_basis(
    style: &ComputedStyle,
    width: f32,
    parent_width: Option<f32>,
    empty_content: bool,
) -> Option<f32> {
    match style.get("flex-basis") {
        None => Some(width),
        Some(value) if css_whitespace_only(value) && value.trim().eq_ignore_ascii_case("auto") => {
            Some(width)
        }
        Some(value)
            if empty_content
                && css_whitespace_only(value)
                && value.trim().eq_ignore_ascii_case("content") =>
        {
            Some(0.0)
        }
        Some(value) if zero_percentage(value) => Some(0.0),
        Some(value) if finite_nonnegative_px(value) => {
            match parse_length_pct(value, DEFAULT_FONT_SIZE)? {
                crate::layout::value::LengthPct::Px(value)
                    if value <= 1_000_000.0 && (f64::from(value) * 64.0).fract() == 0.0 =>
                {
                    Some(value)
                }
                _ => None,
            }
        }
        Some(value) => percentage_row_basis(value, parent_width),
    }
}

type LiteralFlexInputs = (Vec<f64>, Vec<f64>, Vec<f64>);

fn literal_flex_inputs(
    element: &crate::style::StyledElement,
    sizes: &[(f32, f32)],
) -> Option<LiteralFlexInputs> {
    let mut flex_sizes = Vec::new();
    let mut grows = Vec::new();
    let mut shrinks = Vec::new();
    let parent_width = element.style.get("width").and_then(percentage_row_axis);
    for (node, (width, _)) in element.children.iter().zip(sizes) {
        let StyledNode::Element(child) = node else {
            return None;
        };
        if child.style.get("-internal-column-flex-variable").is_some() {
            return None;
        }
        if initial_or(&child.style, "transform", &["none"]) && !child.children.is_empty() {
            return None;
        }
        grows.push(literal_flex_factor(&child.style, "flex-grow", 0.0)?);
        shrinks.push(literal_flex_factor(&child.style, "flex-shrink", 1.0)?);
        let basis = literal_flex_basis(
            &child.style,
            *width,
            parent_width,
            empty_content_basis_child(child),
        )?;
        flex_sizes.push(f64::from(basis));
    }
    Some((flex_sizes, grows, shrinks))
}

fn distribute_flex_targets(
    flex_sizes: &[f64],
    used: &mut [f64],
    frozen: &mut [bool],
    free: f64,
    total: f64,
    weight: impl Fn(usize) -> f64,
) -> bool {
    let mut changed = false;
    for i in 0..flex_sizes.len() {
        if frozen[i] {
            continue;
        }
        let proposed = flex_sizes[i] + free * weight(i) / total;
        if proposed < 0.0 {
            used[i] = 0.0;
            frozen[i] = true;
            changed = true;
        } else {
            used[i] = proposed;
        }
    }
    changed
}

fn literal_flex_widths(
    element: &crate::style::StyledElement,
    available: f64,
    sizes: &[(f32, f32)],
) -> Option<Vec<f64>> {
    let (flex_sizes, grows, shrinks) = literal_flex_inputs(element, sizes)?;
    let initial_free = available - flex_sizes.iter().sum::<f64>();
    let grow = initial_free >= 0.0;
    let factors = if grow { grows } else { shrinks };
    let mut used = flex_sizes.clone();
    let mut frozen: Vec<_> = factors.iter().map(|factor| *factor == 0.0).collect();
    for _ in 0..=flex_sizes.len() {
        let mut free = available
            - (0..flex_sizes.len())
                .map(|i| if frozen[i] { used[i] } else { flex_sizes[i] })
                .sum::<f64>();
        let sum: f64 = factors
            .iter()
            .zip(&frozen)
            .filter(|(_, frozen)| !**frozen)
            .map(|(factor, _)| factor)
            .sum();
        if sum < 1.0 && (initial_free * sum).abs() < free.abs() {
            free = initial_free * sum;
        }
        let weight = |i: usize| {
            if grow {
                factors[i]
            } else {
                factors[i] * flex_sizes[i]
            }
        };
        let total: f64 = (0..flex_sizes.len())
            .filter(|i| !frozen[*i])
            .map(weight)
            .sum();
        if total == 0.0 {
            break;
        }
        let changed =
            distribute_flex_targets(&flex_sizes, &mut used, &mut frozen, free, total, weight);
        if !changed {
            break;
        }
    }
    Some(used)
}

fn inferred_grid_axis(
    element: &crate::style::StyledElement,
    name: &str,
    track: f32,
) -> Option<f32> {
    match element.style.get(name) {
        None => Some(track),
        Some(value) if css_whitespace_only(value) && value.trim().eq_ignore_ascii_case("auto") => {
            Some(track)
        }
        Some(value) if finite_css_signed_length(value, true) => {
            match parse_length_pct(value, DEFAULT_FONT_SIZE)? {
                crate::layout::value::LengthPct::Pct(value) if value >= 0.0 => {
                    Some(value * track / 100.0).filter(|size| size.is_finite())
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn relative_grid_width(element: &crate::style::StyledElement, track: f32) -> Option<f32> {
    inferred_grid_axis(element, "width", track)
}

fn relative_grid_height(element: &crate::style::StyledElement, track: f32) -> Option<f32> {
    inferred_grid_axis(element, "height", track)
}

fn safe_inferred_grid_item(element: &crate::style::StyledElement) -> bool {
    let width = relative_grid_width(element, 1.0).is_some();
    let height = relative_grid_height(element, 1.0).is_some();
    if !width && !height {
        return false;
    }
    let mut probe = element.clone();
    if width {
        probe.style.set("width", "1px".to_owned());
    }
    if height {
        probe.style.set("height", "1px".to_owned());
    }
    simple_flex_item(&probe) && safe_grid_item(&probe)
}

fn grid_child_axes_aligned(element: &crate::style::StyledElement, width: f32, height: f32) -> bool {
    element.children.iter().all(|node| {
        if ignored_whitespace(element, node) {
            return true;
        }
        let StyledNode::Element(child) = node else {
            return false;
        };
        [
            ("left", width),
            ("width", width),
            ("top", height),
            ("height", height),
        ]
        .into_iter()
        .all(|(name, basis)| {
            child
                .style
                .get(name)
                .and_then(|value| parse_length_pct(value, DEFAULT_FONT_SIZE))
                .and_then(|value| value.resolve(basis))
                .is_some_and(|value| {
                    value.is_finite()
                        && value.abs() <= 4096.0
                        && (f64::from(value) * 64.0).fract() == 0.0
                })
        })
    })
}

fn safe_single_grid_parent(element: &crate::style::StyledElement) -> bool {
    let normalized = proof_without_whitespace(element);
    let element = normalized.as_ref().unwrap_or(element);
    if !safe_grid_parent(&element.style) {
        return false;
    }
    let [StyledNode::Element(owner)] = element.children.as_slice() else {
        return false;
    };
    if simple_flex_item(owner) && safe_grid_item(owner) {
        return true;
    }
    if !safe_inferred_grid_item(owner) {
        return false;
    }
    let Some(track) = element.style.get("width").and_then(grid_literal_px) else {
        return false;
    };
    let Some(width) = relative_grid_width(owner, track)
        .or_else(|| owner.style.get("width").and_then(grid_literal_px))
    else {
        return false;
    };
    let Some(height) = relative_grid_height(owner, 0.0)
        .or_else(|| owner.style.get("height").and_then(grid_literal_px))
    else {
        return false;
    };
    inferred_grid_axes_safe(owner, width, height)
}

fn inferred_grid_axes_safe(owner: &crate::style::StyledElement, width: f32, height: f32) -> bool {
    width > 0.0
        && width <= 4096.0
        && (f64::from(width) * 64.0).fract() == 0.0
        && (0.0..=4096.0).contains(&height)
        && (f64::from(height) * 64.0).fract() == 0.0
        && grid_child_axes_aligned(owner, width, height)
}

// Wrapping empty items have literal hypothetical sizes and zero automatic minima.
fn wrapping_exact(value: f64) -> bool {
    value.is_finite() && value.abs() <= 32768.0 && (value * 64.0).fract() == 0.0
}

fn wrapping_effects_safe(style: &ComputedStyle) -> bool {
    !(!initial_or(style, "writing-mode", &["horizontal-tb"])
        || !initial_or(style, "transform-style", &["flat"])
        || !initial_or(style, "visibility", &["visible"])
        || [
            "opacity",
            "z-index",
            "isolation",
            "mix-blend-mode",
            "content",
        ]
        .iter()
        .any(|name| style.get(name).is_some()))
}

// Wrapping row flex admits 2..=8 items under the legacy profile and extends to
// 9..=32 only when every child carries a literal flex-grow/flex-shrink/
// flex-basis longhand. The per-line distribution path in `wrapping_line_widths`
// already reuses `literal_flex_widths` on each wrapped row, so a line's
// distribution is independent of how many lines the container holds. The
// column-wrap and intrinsic-basis paths keep their own caps; only the gated
// literal-factor profile is widened here.
const WRAPPING_ROW_FLEX_MAX_ITEMS: usize = 32;
const WRAPPING_ROW_FLEX_LEGACY_CAP: usize = 8;

fn wrapping_child_has_literal_factor(child: &crate::style::StyledElement) -> bool {
    ["flex-grow", "flex-shrink", "flex-basis"]
        .into_iter()
        .any(|name| child.style.get(name).is_some())
}

fn wrapping_count_safe(element: &crate::style::StyledElement) -> bool {
    let count = element.children.len();
    if !(2..=WRAPPING_ROW_FLEX_MAX_ITEMS).contains(&count) {
        return false;
    }
    if count <= WRAPPING_ROW_FLEX_LEGACY_CAP {
        return true;
    }
    element.children.iter().all(|node| {
        matches!(node, StyledNode::Element(child) if wrapping_child_has_literal_factor(child))
    })
}

fn wrapping_style_safe(element: &crate::style::StyledElement) -> bool {
    let style = &element.style;
    if display_of(style) != Display::Flex
        || !wrapping_count_safe(element)
        || !style.has_cascade_provenance()
        || style.get("-internal-flex-gap-uncertain").is_some()
        || style.get("flex-flow").is_some()
        || !initial_or(style, "flex-direction", &["row", "row-reverse"])
        || !wrapping_effects_safe(style)
    {
        return false;
    }
    true
}

fn wrapping_alignment_safe(
    justify: &str,
    align: &str,
    content: &str,
    reverse: bool,
    wrap_reverse: bool,
) -> bool {
    if ![justify, align, content]
        .iter()
        .all(|v| css_whitespace_only(v))
        || (reverse && matches!(justify, "start" | "end"))
        || (wrap_reverse
            && [align, content]
                .iter()
                .any(|v| matches!(*v, "start" | "end")))
        || !matches!(
            align,
            "normal" | "stretch" | "start" | "flex-start" | "end" | "flex-end" | "center"
        )
    {
        return false;
    }
    true
}

fn wrapping_basis(style: &ComputedStyle, w: f32) -> Option<f32> {
    match style.get("flex-basis") {
        None | Some("auto") => Some(w),
        Some(value) if zero_percentage(value) => Some(0.0),
        Some(value) => match literal_nonnegative_px(value) {
            Some(value) if value <= 4096.0 && wrapping_exact(f64::from(value)) => Some(value),
            _ => None,
        },
    }
}

fn wrapping_item_owner(child: &crate::style::StyledElement) -> Option<bool> {
    if initial_or(&child.style, "transform", &["none"]) {
        if !child.children.is_empty() {
            return None;
        }
        let mut probe = child.clone();
        probe.style.set("transform", "translate(0px,0px)".into());
        if !strip_admitted_flex_order(&mut probe) {
            return None;
        }
        if !safe_grid_item(&probe) {
            return None;
        }
    } else {
        let mut probe = child.clone();
        if !strip_admitted_flex_order(&mut probe) {
            return None;
        }
        if !simple_flex_item(&probe)
            || !safe_grid_item(&probe)
            || !multi_row_aligned_translate(&child.style)
        {
            return None;
        }
        return Some(true);
    }
    Some(false)
}

type WrappingSizes = (Vec<(f32, f32)>, Vec<f64>);

fn wrapping_sizes(element: &crate::style::StyledElement) -> Option<WrappingSizes> {
    let mut sizes = Vec::new();
    let mut flex_sizes = Vec::new();
    let mut owners = 0;
    for node in &element.children {
        let StyledNode::Element(child) = node else {
            return None;
        };
        if child.style.get("flex").is_some()
            || child.style.get("-internal-column-flex-variable").is_some()
        {
            return None;
        }
        let (Some(w), Some(h)) = (
            child.style.get("width").and_then(grid_literal_px),
            child.style.get("height").and_then(grid_literal_px),
        ) else {
            return None;
        };
        if [w, h]
            .iter()
            .any(|v| *v > 4096.0 || !wrapping_exact(f64::from(*v)))
        {
            return None;
        }
        owners += usize::from(wrapping_item_owner(child)?);
        let basis = wrapping_basis(&child.style, w)?;
        sizes.push((w, h));
        flex_sizes.push(f64::from(basis));
    }
    if owners == 0 {
        return None;
    }
    Some((sizes, flex_sizes))
}

fn wrapping_lines(
    flex_sizes: &[f64],
    sizes: &[(f32, f32)],
    width: f32,
    column_gap: f32,
) -> (Vec<std::ops::Range<usize>>, Vec<f64>) {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut used = 0.0;
    for (index, basis) in flex_sizes.iter().enumerate() {
        let before = if index > start {
            f64::from(column_gap)
        } else {
            0.0
        };
        let next = used + before + basis;
        if index > start && next > f64::from(width) {
            lines.push(start..index);
            start = index;
            used = *basis;
        } else {
            used = next;
        }
    }
    lines.push(start..flex_sizes.len());
    let heights: Vec<_> = lines
        .iter()
        .map(|line| {
            sizes[line.clone()]
                .iter()
                .map(|(_, h)| f64::from(*h))
                .fold(0.0_f64, f64::max)
        })
        .collect();
    (lines, heights)
}

fn wrapping_parent_safe(style: &ComputedStyle, height: f64) -> bool {
    let mut parent = style.clone();
    for name in [
        "justify-content",
        "align-items",
        "align-content",
        "column-gap",
        "row-gap",
    ] {
        parent.remove(name);
    }
    parent.set("height", format!("{height}px"));
    parent.set("flex-wrap", "nowrap".into());
    if !safe_column_parent(&parent) {
        return false;
    }
    true
}

fn wrapping_cross_space(content: &str, extra: f64, heights: &mut [f64]) -> Option<(f64, f64)> {
    let (y, spacing) = if matches!(content, "normal" | "stretch") {
        let stretch = extra / heights.len() as f64;
        if !wrapping_exact(stretch) {
            return None;
        }
        for height in heights.iter_mut() {
            *height += stretch;
        }
        (0.0, 0.0)
    } else {
        flex_alignment_spaces(content, heights.len(), extra)?
    };
    if !wrapping_exact(y) || !wrapping_exact(spacing) {
        return None;
    }
    Some((y, spacing))
}

fn wrapping_item_cross(
    child: &crate::style::StyledElement,
    align: &str,
    line_height: f64,
    item_height: f64,
    wrap_reverse: bool,
) -> Option<f64> {
    let item_align = match child.style.get("align-self") {
        None | Some("auto") => align,
        Some(value) => value,
    };
    match item_align {
        "center" => Some((line_height - item_height) / 2.0),
        "end" | "flex-end" => {
            if wrap_reverse {
                Some(0.0)
            } else {
                Some(line_height - item_height)
            }
        }
        "normal" | "stretch" | "start" | "flex-start" => {
            if wrap_reverse {
                Some(line_height - item_height)
            } else {
                Some(0.0)
            }
        }
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct WrappingProfile<'a> {
    width: f32,
    column_gap: f32,
    row_gap: f32,
    reverse: bool,
    wrap_reverse: bool,
    justify: &'a str,
    align: &'a str,
    content: &'a str,
}

fn wrapping_profile(style: &ComputedStyle) -> Option<WrappingProfile<'_>> {
    let reverse = style
        .get("flex-direction")
        .is_some_and(|v| v == "row-reverse");
    let wrap_reverse = match style.get("flex-wrap") {
        Some("wrap") => false,
        Some("wrap-reverse") => true,
        _ => return None,
    };
    let justify = style.get("justify-content").unwrap_or("flex-start");
    let align = style.get("align-items").unwrap_or("stretch");
    let content = style.get("align-content").unwrap_or("stretch");
    if !wrapping_alignment_safe(justify, align, content, reverse, wrap_reverse) {
        return None;
    }
    let width = style
        .get("width")
        .and_then(grid_literal_px)
        .filter(|v| *v <= 4096.0 && wrapping_exact(f64::from(*v)))?;
    let gap = |name| match style.get(name) {
        None | Some("normal") => Some(0.0),
        Some(value) => {
            literal_nonnegative_px(value).filter(|v| *v <= 4096.0 && wrapping_exact(f64::from(*v)))
        }
    };
    let (Some(column_gap), Some(row_gap)) = (gap("column-gap"), gap("row-gap")) else {
        return None;
    };
    Some(WrappingProfile {
        width,
        column_gap,
        row_gap,
        reverse,
        wrap_reverse,
        justify,
        align,
        content,
    })
}

fn wrapping_height(style: &ComputedStyle, natural: f64) -> Option<f64> {
    let height = match style.get("height") {
        None | Some("auto") => natural,
        Some(value) => f64::from(literal_nonnegative_px(value)?),
    };
    if !wrapping_exact(height) || height < natural {
        return None;
    }
    Some(height)
}

fn wrapping_item_placed(
    child: &crate::style::StyledElement,
    profile: WrappingProfile<'_>,
    used_width: f64,
    item_height: f64,
    x: f64,
    line_height: f64,
    line_y: f64,
) -> bool {
    let WrappingProfile {
        width,
        reverse,
        wrap_reverse,
        align,
        ..
    } = profile;
    let Some(cross) = wrapping_item_cross(child, align, line_height, item_height, wrap_reverse)
    else {
        return false;
    };
    let item_x = if reverse {
        f64::from(width) - x - used_width
    } else {
        x
    };
    if !wrapping_exact(used_width)
        || used_width < 0.0
        || used_width > 4096.0
        || !wrapping_exact(item_x)
        || !wrapping_exact(line_y + cross)
        || (!initial_or(&child.style, "transform", &["none"])
            && !grid_child_axes_aligned(child, used_width as f32, item_height as f32))
    {
        return false;
    }
    true
}

fn wrapping_line_widths(
    element: &crate::style::StyledElement,
    profile: WrappingProfile<'_>,
    sizes: &[(f32, f32)],
    line: &std::ops::Range<usize>,
) -> Option<(Vec<f64>, f64, f64)> {
    let WrappingProfile {
        width,
        column_gap,
        justify,
        ..
    } = profile;
    let available = f64::from(width) - f64::from(column_gap) * line.len().saturating_sub(1) as f64;
    let mut group = element.clone();
    group.children = element.children[line.clone()].to_vec();
    let widths = literal_flex_widths(&group, available, &sizes[line.clone()])?;
    let free = available - widths.iter().sum::<f64>();
    if free < 0.0 && !matches!(justify, "normal" | "start" | "flex-start") {
        return None;
    }
    let (x, between) = flex_alignment_spaces(justify, line.len(), free.max(0.0))?;
    if !wrapping_exact(x) || !wrapping_exact(between) {
        return None;
    }
    Some((widths, x, between))
}

fn wrapping_place_lines(
    element: &crate::style::StyledElement,
    profile: WrappingProfile<'_>,
    sizes: &[(f32, f32)],
    lines: &[std::ops::Range<usize>],
    mut heights: Vec<f64>,
    height: f64,
    natural: f64,
) -> bool {
    let WrappingProfile {
        column_gap,
        row_gap,
        wrap_reverse,
        content,
        ..
    } = profile;
    let Some((mut y, spacing)) = wrapping_cross_space(content, height - natural, &mut heights)
    else {
        return false;
    };
    for (line, line_height) in lines.iter().zip(heights) {
        let Some((widths, mut x, between)) = wrapping_line_widths(element, profile, sizes, line)
        else {
            return false;
        };
        let line_y = if wrap_reverse {
            height - y - line_height
        } else {
            y
        };
        for (index, used_width) in line.clone().zip(widths) {
            let StyledNode::Element(child) = &element.children[index] else {
                return false;
            };
            let item_height = f64::from(sizes[index].1);
            if !wrapping_item_placed(
                child,
                profile,
                used_width,
                item_height,
                x,
                line_height,
                line_y,
            ) {
                return false;
            }
            x += used_width + f64::from(column_gap) + between;
        }
        y += line_height + f64::from(row_gap) + spacing;
    }
    true
}

pub(crate) fn safe_wrapping_flex_parent(element: &crate::style::StyledElement) -> bool {
    let normalized = proof_without_whitespace(element);
    let element = normalized.as_ref().unwrap_or(element);
    let style = &element.style;
    if !wrapping_style_safe(element) {
        return false;
    }
    let Some(profile) = wrapping_profile(style) else {
        return false;
    };
    let WrappingProfile {
        width,
        column_gap,
        row_gap,
        ..
    } = profile;
    let Some((sizes, flex_sizes)) = wrapping_sizes(element) else {
        return false;
    };
    let (lines, heights) = wrapping_lines(&flex_sizes, &sizes, width, column_gap);
    let natural =
        heights.iter().sum::<f64>() + f64::from(row_gap) * lines.len().saturating_sub(1) as f64;
    let Some(height) = wrapping_height(style, natural) else {
        return false;
    };
    if !wrapping_parent_safe(style, height) {
        return false;
    }
    wrapping_place_lines(element, profile, &sizes, &lines, heights, height, natural)
}

fn flex_alignment_spaces(value: &str, count: usize, free: f64) -> Option<(f64, f64)> {
    Some(match value {
        "normal" | "stretch" | "start" | "flex-start" => (0.0, 0.0),
        "end" | "flex-end" => (free, 0.0),
        "center" => (free / 2.0, 0.0),
        "space-between" if count == 1 => (0.0, 0.0),
        "space-between" => (0.0, free / (count - 1) as f64),
        "space-around" => (free / (2 * count) as f64, free / count as f64),
        "space-evenly" => (free / (count + 1) as f64, free / (count + 1) as f64),
        _ => return None,
    })
}

// Explicit tracks give each item a definite containing-block frame.
// The live certificate binds every sibling and descendant to this layout.
pub(crate) fn safe_multi_grid_parent(element: &crate::style::StyledElement) -> bool {
    fn transpose(element: &crate::style::StyledElement) -> Option<crate::style::StyledElement> {
        let mut out = element.clone();
        swap_style_axes(
            &element.style,
            &mut out.style,
            &[
                ("width", "height"),
                ("min-width", "min-height"),
                ("max-width", "max-height"),
                ("left", "top"),
                ("right", "bottom"),
                ("column-gap", "row-gap"),
                ("grid-template-columns", "grid-template-rows"),
                ("grid-auto-columns", "grid-auto-rows"),
            ],
        );
        if let Some(value) = element.style.get("transform") {
            if !value.eq_ignore_ascii_case("none") {
                if !safe_column_translate(&element.style) {
                    return None;
                }
                let (_, args, _) = function(value.trim())?;
                let mut args = args.split(',').map(str::trim);
                let x = args.next()?;
                let y = args.next().unwrap_or("0px");
                out.style.set("transform", format!("translate({y},{x})"));
            }
        }
        out.children = element.children.iter().map(|node| {
            let StyledNode::Element(child) = node else { return None; };
            if child.children.iter().any(|node| !matches!(node, StyledNode::Element(leaf) if leaf.style.get("position").is_some_and(|v| v == "fixed" || v == "absolute") && leaf.children.is_empty())) { return None; }
            Some(StyledNode::Element(transpose(child)?))
        }).collect::<Option<_>>()?;
        Some(out)
    }

    let normalized = proof_without_whitespace(element);
    let element = normalized.as_ref().unwrap_or(element);
    let flow = element.style.get("grid-auto-flow").unwrap_or("row");
    if !flow
        .split_ascii_whitespace()
        .any(|token| token.eq_ignore_ascii_case("column"))
    {
        return safe_multi_grid_rows(element);
    }
    if !css_whitespace_only(flow) {
        return false;
    }
    let mut flags = 0;
    for token in flow.split_ascii_whitespace() {
        let flag = if token.eq_ignore_ascii_case("column") {
            1
        } else if token.eq_ignore_ascii_case("dense") {
            2
        } else {
            return false;
        };
        if flags & flag != 0 {
            return false;
        }
        flags |= flag;
    }
    let Some(mut rows) = transpose(element) else {
        return false;
    };
    rows.style.set(
        "grid-auto-flow",
        if flags & 2 != 0 { "row dense" } else { "row" }.to_owned(),
    );
    safe_multi_grid_rows(&rows)
}

fn bounded_grid_track_tokens(value: &str) -> Option<Vec<&str>> {
    if value.len() > 128 || !css_whitespace_only(value) {
        return None;
    }
    let mut tracks = Vec::new();
    for token in crate::layout::value::css_value_tokens(value) {
        if token.starts_with("repeat(") {
            expand_grid_repeat(token, &mut tracks)?;
        } else {
            if tracks.len() == 64 {
                return None;
            }
            tracks.push(token);
        }
    }
    (!tracks.is_empty()).then_some(tracks)
}

fn expand_grid_repeat<'a>(token: &'a str, tracks: &mut Vec<&'a str>) -> Option<()> {
    let (name, args, rest) = function(token)?;
    if name != "repeat" || !rest.is_empty() {
        return None;
    }
    let (count, inner) = args.split_once(',')?;
    let count = grid_repeat_count(count)?;
    let inner = admitted_repeat_tracks(inner, count, tracks.len())?;
    for _ in 0..count {
        tracks.extend(inner.iter().copied());
    }
    Some(())
}

fn admitted_repeat_tracks(inner: &str, count: usize, existing: usize) -> Option<Vec<&str>> {
    let inner = crate::layout::value::css_value_tokens(inner);
    if inner.is_empty()
        || inner.iter().any(|v| v.starts_with("repeat("))
        || inner.len().checked_mul(count)?.checked_add(existing)? > 64
    {
        return None;
    }
    Some(inner)
}

fn grid_repeat_count(count: &str) -> Option<usize> {
    let count = count.trim();
    if count.is_empty() || !count.bytes().all(|v| v.is_ascii_digit()) {
        return None;
    }
    let count = count
        .parse::<usize>()
        .ok()
        .filter(|v| (1..=64).contains(v))?;
    Some(count)
}

// Definite axes resolve literal lengths, percentages, and flexible tracks.
fn grid_track_maximum(token: &str) -> Option<&str> {
    if token.starts_with("minmax(") {
        let (name, args, rest) = function(token)?;
        if name != "minmax" || !rest.is_empty() {
            return None;
        }
        let (minimum, maximum) = args.split_once(',')?;
        if literal_nonnegative_px(minimum.trim())? != 0.0 {
            return None;
        }
        let maximum = maximum.trim();
        if !maximum.ends_with("fr") {
            return None;
        }
        Some(maximum)
    } else {
        Some(token)
    }
}

fn grid_track_length(token: &str, size: Option<f32>) -> Option<f64> {
    literal_nonnegative_px(token).map(f64::from).or_else(|| {
        if !finite_css_signed_length(token, true) {
            return None;
        }
        let percent = token.strip_suffix('%')?.parse::<f64>().ok()?;
        (percent.is_finite() && percent >= 0.0).then_some(percent * f64::from(size?) / 100.0)
    })
}

fn resolved_grid_tracks(spec: &str, size: Option<f32>, gap: f32) -> Option<(Vec<f32>, bool)> {
    let mut factors = Vec::new();
    let mut fixed = 0.0_f64;
    let mut flex = 0.0_f64;
    for token in bounded_grid_track_tokens(spec)? {
        let token = grid_track_maximum(token)?;
        let length = grid_track_length(token, size);
        if let Some(value) = length {
            fixed += value;
            factors.push((value, 0.0));
        } else {
            let value = token
                .strip_suffix("fr")?
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.0 && *v <= 4096.0)?;
            flex += value;
            factors.push((0.0, value));
        }
    }
    let available = grid_flexible_space(size, fixed, gap, factors.len(), flex)?;
    let tracks = factors
        .into_iter()
        .map(|(px, fr)| {
            let value = px + available * fr / flex.max(1.0);
            (value > 0.0 && value <= 4096.0 && (value * 64.0).fract() == 0.0)
                .then_some(value as f32)
        })
        .collect::<Option<Vec<_>>>()?;
    Some((tracks, flex > 0.0))
}

fn grid_flexible_space(
    size: Option<f32>,
    fixed: f64,
    gap: f32,
    count: usize,
    flex: f64,
) -> Option<f64> {
    if flex > 0.0 {
        let available = f64::from(size?) - fixed - f64::from(gap) * count.saturating_sub(1) as f64;
        if available < 0.0 {
            return None;
        }
        Some(available)
    } else {
        Some(0.0)
    }
}

fn grid_axis_gap(style: &ComputedStyle, name: &str) -> Option<f32> {
    match style.get(name) {
        None => Some(0.0),
        Some(_) if initial_or(style, name, &["normal"]) => Some(0.0),
        Some(value) if finite_nonnegative_px(value) => {
            match parse_length_pct(value, DEFAULT_FONT_SIZE)? {
                crate::layout::value::LengthPct::Px(v)
                    if v <= 4096.0 && (f64::from(v) * 64.0).fract() == 0.0 =>
                {
                    Some(v)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn grid_explicit_rows(
    style: &ComputedStyle,
    root_height: Option<f32>,
    row_gap: f32,
) -> Option<(Option<Vec<f32>>, bool)> {
    match style.get("grid-template-rows") {
        Some(_) if initial_or(style, "grid-template-rows", &["none"]) => Some((None, false)),
        Some(value) => {
            resolved_grid_tracks(value, root_height, row_gap).map(|(rows, flex)| (Some(rows), flex))
        }
        None => Some((None, false)),
    }
}

fn grid_automatic_rows(style: &ComputedStyle) -> Option<Vec<Option<f32>>> {
    match style.get("grid-auto-rows") {
        None => Some(vec![None]),
        Some(value) if value.len() <= 128 && css_whitespace_only(value) => {
            let parsed: Option<Vec<_>> = value
                .split_ascii_whitespace()
                .map(|token| {
                    if token.eq_ignore_ascii_case("auto") {
                        Some(None)
                    } else {
                        literal_nonnegative_px(token)
                            .filter(|v| *v <= 4096.0 && (f64::from(*v) * 64.0).fract() == 0.0)
                            .map(Some)
                    }
                })
                .collect();
            match parsed {
                Some(values) if !values.is_empty() => Some(values),
                _ => None,
            }
        }
        _ => None,
    }
}

fn grid_row_flow(style: &ComputedStyle) -> bool {
    style.get("grid-auto-flow").is_none_or(|value| {
        if !css_whitespace_only(value) {
            return false;
        }
        let mut flags = 0u8;
        for token in value.split_ascii_whitespace() {
            let flag = if token.eq_ignore_ascii_case("row") {
                1
            } else if token.eq_ignore_ascii_case("dense") {
                2
            } else {
                return false;
            };
            if flags & flag != 0 {
                return false;
            }
            flags |= flag;
        }
        flags != 0
    })
}

fn grid_height_proved(
    style: &ComputedStyle,
    explicit_rows: usize,
    row_count: usize,
    auto_rows: &[Option<f32>],
) -> bool {
    if let Some(height) = style.get("height") {
        if !height.eq_ignore_ascii_case("auto")
            && (literal_nonnegative_px(height)
                .is_none_or(|v| v > 32768.0 || (f64::from(v) * 64.0).fract() != 0.0)
                || (explicit_rows..row_count)
                    .any(|row| auto_rows[(row - explicit_rows) % auto_rows.len()].is_none()))
        {
            return false;
        }
    }
    true
}

fn grid_used_row_heights(
    element: &crate::style::StyledElement,
    tracks: &[f32],
    rows: Option<&Vec<f32>>,
    auto_rows: &[Option<f32>],
    row_count: usize,
) -> Option<Vec<f32>> {
    let explicit_rows = rows.map_or(0, Vec::len);
    let mut row_heights = rows.cloned().unwrap_or_default();
    row_heights.resize(row_count, 0.0_f32);
    for row in explicit_rows..row_count {
        row_heights[row] = auto_rows[(row - explicit_rows) % auto_rows.len()].unwrap_or(0.0);
    }
    for (index, node) in element.children.iter().enumerate() {
        let row = index / tracks.len();
        if row < explicit_rows || auto_rows[(row - explicit_rows) % auto_rows.len()].is_some() {
            continue;
        }
        let StyledNode::Element(child) = node else {
            return None;
        };
        if relative_grid_height(child, 0.0).is_some() {
            if initial_or(&child.style, "transform", &["none"]) && !child.children.is_empty() {
                return None;
            }
        } else {
            let height = child.style.get("height").and_then(grid_literal_px)?;
            row_heights[row] = row_heights[row].max(height);
        }
    }
    Some(row_heights)
}

fn grid_row_child_width(
    child: &crate::style::StyledElement,
    relative_width: Option<f32>,
) -> Option<f32> {
    match relative_width {
        Some(width)
            if width > 0.0 && width <= 4096.0 && (f64::from(width) * 64.0).fract() == 0.0 =>
        {
            Some(width)
        }
        Some(_) => None,
        None => {
            let width = child.style.get("width").and_then(grid_literal_px)?;
            Some(width)
        }
    }
}

fn grid_row_child_size_safe(
    relative_width: Option<f32>,
    w: f32,
    h: f32,
    track: f32,
    row_height: f32,
    row_flex: bool,
) -> bool {
    !((relative_width.is_none() && w != track)
        || (row_flex && h > row_height)
        || !(0.0..=4096.0).contains(&h)
        || (f64::from(h) * 64.0).fract() != 0.0)
}

fn sized_grid_row_child(
    child: &crate::style::StyledElement,
    track: f32,
    row_height: f32,
    row_flex: bool,
) -> Option<(crate::style::StyledElement, f32, f32)> {
    let relative_width = relative_grid_width(child, track);
    let w = grid_row_child_width(child, relative_width)?;

    let relative_height = relative_grid_height(child, row_height);
    let h = if let Some(height) = relative_height {
        height
    } else {
        child.style.get("height").and_then(grid_literal_px)?
    };
    if !grid_row_child_size_safe(relative_width, w, h, track, row_height, row_flex) {
        return None;
    }
    let mut sized = child.clone();
    if relative_width.is_some() {
        sized.style.set("width", format!("{w}px"));
    }
    if relative_height.is_some() {
        sized
            .style
            .set("height", format!("{}px", if h == 0.0 { 1.0 } else { h }));
    }
    Some((sized, w, h))
}

fn safe_grid_row_leaf(node: &StyledNode, w: f32) -> bool {
    let StyledNode::Element(leaf) = node else {
        return false;
    };
    if !matches!(&leaf.tag, crate::Tag::Html(name) if name == "div")
        || !leaf.children.is_empty()
        || ["width", "height"].into_iter().any(|name| {
            !leaf
                .style
                .get(name)
                .and_then(grid_literal_px)
                .is_some_and(|v| v <= 4096.0 && v.fract() == 0.0)
        })
        || !leaf
            .style
            .get("width")
            .and_then(grid_literal_px)
            .is_some_and(|width| width <= w)
        || !initial_or(&leaf.style, "transform", &["none"])
        || leaf.style.get("overflow").is_some()
    {
        return false;
    }
    let mut probe = leaf.clone();
    probe
        .style
        .set("transform", "translate(0px,0px)".to_string());
    safe_grid_item(&probe)
}

fn safe_plain_grid_row_child(child: &crate::style::StyledElement, siblings: usize, w: f32) -> bool {
    if siblings > 2 && !child.children.is_empty() {
        return false;
    }
    if child.children.len() > 1
        || !child
            .children
            .iter()
            .all(|node| safe_grid_row_leaf(node, w))
    {
        return false;
    }
    let mut probe = child.clone();
    probe.children.clear();
    probe
        .style
        .set("transform", "translate(0px,0px)".to_string());
    if !safe_grid_item(&probe) {
        return false;
    }
    true
}

fn grid_row_fixed_axes(child: &crate::style::StyledElement, w: f32, h: f32) -> bool {
    for node in &child.children {
        let StyledNode::Element(fixed) = node else {
            return false;
        };
        for (name, basis) in [
            ("left", f64::from(w)),
            ("width", f64::from(w)),
            ("top", f64::from(h)),
            ("height", f64::from(h)),
        ] {
            let Some(value) = fixed
                .style
                .get(name)
                .and_then(|v| parse_length_pct(v, DEFAULT_FONT_SIZE))
            else {
                return false;
            };
            let value = match value {
                crate::layout::value::LengthPct::Px(v) => f64::from(v),
                crate::layout::value::LengthPct::Pct(p) => f64::from(p) * basis / 100.0,
                _ => return false,
            };
            if !value.is_finite() || value.abs() > 4096.0 || (value * 64.0).fract() != 0.0 {
                return false;
            }
        }
    }
    true
}

fn grid_row_owner_safe(child: &crate::style::StyledElement) -> bool {
    if child.children.len() != 1
        || !matches!(&child.children[0], StyledNode::Element(fixed) if safe_column_fixed_child(fixed))
    {
        return false;
    }
    if !safe_grid_item(child)
        || !simple_flex_item(child)
        || !multi_row_aligned_translate(&child.style)
    {
        return false;
    }
    true
}

fn safe_grid_rows_children(
    element: &crate::style::StyledElement,
    tracks: &[f32],
    row_heights: &[f32],
    row_flex: bool,
) -> bool {
    let mut owners = 0;
    for (index, node) in element.children.iter().enumerate() {
        let track = tracks[index % tracks.len()];
        let StyledNode::Element(child) = node else {
            return false;
        };
        let row_height = row_heights[index / tracks.len()];
        let Some((sized, w, h)) = sized_grid_row_child(child, track, row_height, row_flex) else {
            return false;
        };
        let child = &sized;
        if initial_or(&child.style, "transform", &["none"]) {
            if !safe_plain_grid_row_child(child, element.children.len(), w) {
                return false;
            }
        } else {
            if !grid_row_owner_safe(child) {
                return false;
            }
            owners += 1;
            if !grid_row_fixed_axes(child, w, h) {
                return false;
            }
        }
    }
    owners > 0
}

fn grid_row_parent_safe(style: &ComputedStyle, width: f32) -> bool {
    let mut parent = style.clone();
    parent.set("grid-template-columns", format!("{width}px"));
    for name in ["grid-template-rows", "column-gap", "row-gap"] {
        parent.remove(name);
    }
    parent.remove("grid-auto-rows");
    // Row auto-placement creates no implicit columns in this profile.
    parent.remove("grid-auto-columns");
    let row_flow = grid_row_flow(style);
    if row_flow {
        parent.remove("grid-auto-flow");
    }
    parent.remove("height");
    if !safe_grid_parent(&parent) {
        return false;
    }
    true
}

type GridRowAxes = (Vec<f32>, bool, Option<Vec<f32>>, bool);

fn grid_row_axes(style: &ComputedStyle, width: f32) -> Option<GridRowAxes> {
    let (Some(column_gap), Some(row_gap)) = (
        grid_axis_gap(style, "column-gap"),
        grid_axis_gap(style, "row-gap"),
    ) else {
        return None;
    };
    if style.get("gap").is_some() {
        return None;
    }
    let spec = style.get("grid-template-columns")?;
    let (tracks, column_flex) = resolved_grid_tracks(spec, Some(width), column_gap)?;
    let root_height = style.get("height").and_then(literal_nonnegative_px);
    let (rows, row_flex) = grid_explicit_rows(style, root_height, row_gap)?;
    Some((tracks, column_flex, rows, row_flex))
}

fn grid_root_width_safe(width: f32) -> bool {
    if width > 32768.0 || (f64::from(width) * 64.0).fract() != 0.0 {
        return false;
    }
    true
}

fn safe_multi_grid_rows(element: &crate::style::StyledElement) -> bool {
    let normalized = proof_without_whitespace(element);
    let element = normalized.as_ref().unwrap_or(element);
    let style = &element.style;
    if !(1..=64).contains(&element.children.len()) || !style.has_cascade_provenance() {
        return false;
    }
    let Some(width) = style.get("width").and_then(grid_literal_px) else {
        return false;
    };
    let Some((tracks, column_flex, rows, row_flex)) = grid_row_axes(style, width) else {
        return false;
    };
    // Flexible tracks need zero intrinsic minima in this proof.
    if (column_flex || row_flex) && element.children.iter().any(|node| !matches!(node, StyledNode::Element(child) if child.children.iter().all(|node| matches!(node, StyledNode::Element(leaf) if leaf.style.get("position").is_some_and(|v| v == "fixed" || v == "absolute"))))) { return false; }
    // Fixed tracks and sub-unit fr sums may leave space or overflow the root.
    if !grid_root_width_safe(width) {
        return false;
    }
    let Some(auto_rows) = grid_automatic_rows(style) else {
        return false;
    };
    if !grid_row_parent_safe(style, width) {
        return false;
    }
    let explicit_rows = rows.as_ref().map_or(0, Vec::len);
    let row_count = element
        .children
        .len()
        .div_ceil(tracks.len())
        .max(explicit_rows);
    if !grid_height_proved(style, explicit_rows, row_count, &auto_rows) {
        return false;
    }
    let Some(row_heights) =
        grid_used_row_heights(element, &tracks, rows.as_ref(), &auto_rows, row_count)
    else {
        return false;
    };
    safe_grid_rows_children(element, &tracks, &row_heights, row_flex)
}

// The enclosing guard proves frame-free, definite block leaves. Their
// min-content contribution is the widest leaf.
fn auto_min_leaves(element: &crate::style::StyledElement) -> Option<f32> {
    let normalized = proof_without_whitespace(element);
    let element = normalized.as_ref().unwrap_or(element);
    if element.style.get("min-width").is_some() || !(1..=8).contains(&element.children.len()) {
        return None;
    }
    let mut width = 0.0_f32;
    for node in &element.children {
        let StyledNode::Element(leaf) = node else {
            return None;
        };
        width = width.max(leaf.style.get("width").and_then(grid_literal_px)?);
    }
    // A scroll container uses zero as its automatic flex minimum.
    if element
        .style
        .get("overflow")
        .is_some_and(|value| value.trim() == "hidden")
    {
        return Some(0.0);
    }
    // A definite specified width caps the automatic minimum.
    Some(width.min(element.style.get("width").and_then(grid_literal_px)?))
}

fn row_is_shrinking(element: &crate::style::StyledElement) -> bool {
    element
        .style
        .get("width")
        .and_then(grid_literal_px)
        .is_some_and(|width| {
            let gap = element
                .style
                .get("column-gap")
                .and_then(|value| parse_length_pct(value, DEFAULT_FONT_SIZE))
                .and_then(|value| match value {
                    crate::layout::value::LengthPct::Px(px) => Some(px),
                    _ => None,
                })
                .unwrap_or(0.0);
            let total: f64 = element
                .children
                .iter()
                .filter_map(|node| match node {
                    StyledNode::Element(child) => {
                        child.style.get("width").and_then(grid_literal_px)
                    }
                    StyledNode::Text(_) => None,
                })
                .map(f64::from)
                .sum();
            total + f64::from(gap) * formatting_child_count(element).saturating_sub(1) as f64
                > f64::from(width)
        })
}

pub(super) fn auto_min_keys(
    nodes: &[StyledNode],
    sources: &super::sources::BuildSources,
    accepted: &std::collections::HashSet<(SourceId, SourceId)>,
    out: &mut std::collections::HashMap<usize, f32>,
) {
    for node in nodes {
        if let StyledNode::Element(element) = node {
            let shrinking = row_is_shrinking(element);
            if shrinking
                && initial_or(&element.style, "flex-wrap", &["nowrap"])
                && safe_multi_row_parent(element)
            {
                for child in &element.children {
                    if let StyledNode::Element(child) = child {
                        record_auto_minimum(element, child, sources, accepted, out);
                    }
                }
            }
            auto_min_keys(&element.children, sources, accepted, out);
        }
    }
}

fn record_auto_minimum(
    element: &crate::style::StyledElement,
    child: &crate::style::StyledElement,
    sources: &super::sources::BuildSources,
    accepted: &std::collections::HashSet<(SourceId, SourceId)>,
    out: &mut std::collections::HashMap<usize, f32>,
) {
    if initial_or(&child.style, "transform", &["none"]) {
        if let (Some(width), Some(parent), Some(child_id)) = (
            auto_min_leaves(child),
            sources.element_id(element),
            sources.element_id(child),
        ) {
            if accepted.contains(&(child_id, parent))
                && child.children.iter().all(|node| match node {
                    StyledNode::Element(leaf) => sources
                        .element_id(leaf)
                        .is_some_and(|id| accepted.contains(&(id, child_id))),
                    StyledNode::Text(_) => ignored_whitespace(child, node),
                })
            {
                out.insert(std::ptr::from_ref(child) as usize, width);
            }
        }
    }
}

// A single explicit track with one definite item avoids implicit placement and sizing.
fn grid_literal_px(value: &str) -> Option<f32> {
    if !finite_css_number(value, true) || (!value.trim().ends_with("px") && value.trim() != "0") {
        return None;
    }
    match parse_length_pct(value, DEFAULT_FONT_SIZE)? {
        crate::layout::value::LengthPct::Px(px) if px.is_finite() && px > 0.0 => Some(px),
        _ => None,
    }
}

fn literal_nonnegative_px(value: &str) -> Option<f32> {
    if !finite_nonnegative_px(value) {
        return None;
    }
    match parse_length_pct(value, DEFAULT_FONT_SIZE)? {
        crate::layout::value::LengthPct::Px(value)
            if value <= 1_000_000.0 && (f64::from(value) * 64.0).fract() == 0.0 =>
        {
            Some(value)
        }
        _ => None,
    }
}

fn safe_grid_ancestor(style: &ComputedStyle) -> bool {
    safe_will_change_ancestor(style)
        && initial_or(style, "opacity", &["1"])
        && initial_or(style, "z-index", &["auto"])
        && initial_or(style, "isolation", &["auto"])
        && initial_or(style, "mix-blend-mode", &["normal"])
        && !style
            .iter()
            .any(|(name, _)| name == "mask" || name.starts_with("mask-"))
}

fn grid_parent_flow_safe(style: &ComputedStyle) -> bool {
    style
        .get("position")
        .is_none_or(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("static"))
        && style
            .get("float")
            .is_none_or(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("none"))
        && style
            .get("direction")
            .is_none_or(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("ltr"))
        && style.get("writing-mode").is_none_or(|v| {
            css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("horizontal-tb")
        })
}

fn safe_grid_parent(style: &ComputedStyle) -> bool {
    let width = style.get("width").and_then(grid_literal_px);
    let track = style.get("grid-template-columns").and_then(grid_literal_px);
    style.has_cascade_provenance()
        && width.is_some()
        && width == track
        && style.get("-internal-grid-owner-uncertain").is_none()
        && style.get("display").is_some_and(|v| {
            css_whitespace_only(v)
                && ["grid", "inline-grid"]
                    .iter()
                    .any(|name| v.trim().eq_ignore_ascii_case(name))
        })
        && grid_parent_flow_safe(style)
        && !style.iter().any(|(name, _)| {
            if matches!(
                name,
                "align-items" | "justify-items" | "align-content" | "justify-content"
            ) && initial_or(style, name, &["normal", "stretch"])
            {
                return false;
            }
            name.starts_with("margin")
                || name.starts_with("padding")
                || name.starts_with("border")
                || (name.starts_with("grid-") && name != "grid-template-columns")
                || matches!(
                    name,
                    "grid"
                        | "height"
                        | "min-width"
                        | "max-width"
                        | "min-height"
                        | "max-height"
                        | "aspect-ratio"
                        | "box-sizing"
                        | "gap"
                        | "row-gap"
                        | "column-gap"
                        | "align-items"
                        | "justify-items"
                        | "align-content"
                        | "justify-content"
                        | "place-items"
                        | "place-content"
                        | "overflow"
                        | "overflow-x"
                        | "overflow-y"
                        | "transform"
                        | "translate"
                        | "rotate"
                        | "scale"
                        | "zoom"
                        | "clip"
                        | "clip-path"
                        | "filter"
                        | "backdrop-filter"
                        | "perspective"
                        | "contain"
                        | "content-visibility"
                        | "will-change"
                )
        })
}

fn grid_item_flow_safe(style: &ComputedStyle) -> bool {
    style
        .get("position")
        .is_none_or(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("static"))
        && style
            .get("float")
            .is_none_or(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("none"))
        && style
            .get("overflow")
            .is_none_or(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("hidden"))
        && initial_or(style, "writing-mode", &["horizontal-tb"])
        && initial_or(style, "direction", &["ltr"])
        && initial_or(style, "transform-style", &["flat"])
}

fn safe_grid_item(element: &crate::style::StyledElement) -> bool {
    let normalized = proof_without_whitespace(element);
    let element = normalized.as_ref().unwrap_or(element);
    let style = &element.style;
    style.has_cascade_provenance()
        && style.get("-internal-grid-owner-uncertain").is_none()
        && ["width", "height"]
            .into_iter()
            .all(|name| style.get(name).and_then(grid_literal_px).is_some())
        && style
            .get("display")
            .is_some_and(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("block"))
        && grid_item_flow_safe(style)
        && safe_column_translate(style)
        && element.children.iter().all(
            |node| matches!(node, StyledNode::Element(child) if safe_grid_positioned_child(child)),
        )
        && !style.iter().any(|(name, _)| {
            if matches!(name, "align-self" | "justify-self")
                && initial_or(style, name, &["auto", "normal", "stretch"])
            {
                return false;
            }
            name.starts_with("mask-")
                || name.starts_with("margin")
                || name.starts_with("padding")
                || name.starts_with("border")
                || name.starts_with("grid-")
                || matches!(
                    name,
                    "grid"
                        | "min-width"
                        | "max-width"
                        | "min-height"
                        | "max-height"
                        | "aspect-ratio"
                        | "box-sizing"
                        | "align-self"
                        | "justify-self"
                        | "place-self"
                        | "order"
                        | "overflow-x"
                        | "overflow-y"
                        | "transform-origin"
                        | "opacity"
                        | "z-index"
                        | "isolation"
                        | "mix-blend-mode"
                        | "mask"
                        | "translate"
                        | "rotate"
                        | "scale"
                        | "zoom"
                        | "clip"
                        | "clip-path"
                        | "filter"
                        | "backdrop-filter"
                        | "perspective"
                        | "contain"
                        | "content-visibility"
                        | "will-change"
                )
        })
}

fn safe_grid_positioned_child(child: &crate::style::StyledElement) -> bool {
    if child.style.get("-internal-grid-owner-uncertain").is_some()
        || !initial_or(&child.style, "writing-mode", &["horizontal-tb"])
        || !initial_or(&child.style, "direction", &["ltr"])
        || child.style.iter().any(|(name, _)| {
            name.starts_with("mask-")
                || matches!(
                    name,
                    "filter"
                        | "backdrop-filter"
                        | "perspective"
                        | "clip"
                        | "clip-path"
                        | "overflow"
                        | "overflow-x"
                        | "overflow-y"
                        | "contain"
                        | "content-visibility"
                        | "will-change"
                        | "opacity"
                        | "zoom"
                        | "transform-style"
                        | "z-index"
                        | "isolation"
                        | "mix-blend-mode"
                        | "mask"
                )
        })
    {
        return false;
    }
    if safe_column_fixed_child(child) {
        return true;
    }
    if !child
        .style
        .get("position")
        .is_some_and(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("absolute"))
    {
        return false;
    }
    let mut fixed = child.clone();
    fixed.style.set("position", "fixed".to_string());
    safe_column_fixed_child(&fixed)
}

// Limit the new column path to the parent profile covered by Chrome controls.
fn column_parent_insets_safe(style: &ComputedStyle) -> bool {
    initial_or(style, "position", &["static"])
            || (style.get("-internal-relative-inset-variable").is_none()
                && ["left", "right", "top", "bottom"].into_iter().all(|name| style.get(name).is_none_or(|value| {
                    initial_or(style, name, &["auto"]) || (finite_css_signed_length(value, false)
                        && matches!(parse_length_pct(value, DEFAULT_FONT_SIZE), Some(crate::layout::value::LengthPct::Px(v)) if v.abs() <= 1_000_000.0 && (f64::from(v)*64.0).fract() == 0.0))
                })))
}

fn safe_column_parent(style: &ComputedStyle) -> bool {
    style.get("-internal-column-flex-variable").is_none()
        && ["width", "height"]
            .into_iter()
            .all(|name| style.get(name).is_some_and(|v| finite_css_number(v, true)))
        && [
            "display",
            "flex-direction",
            "flex-wrap",
            "justify-content",
            "align-items",
        ]
        .into_iter()
        .all(|name| style.get(name).is_none_or(css_whitespace_only))
        && ["justify-content", "align-items"].into_iter().all(|name| {
            style
                .get(name)
                .is_none_or(|v| v.trim().eq_ignore_ascii_case("center"))
        })
        && style
            .get("direction")
            .is_none_or(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("ltr"))
        && style.get("position").is_none_or(|v| {
            css_whitespace_only(v)
                && ["static", "relative", "absolute"]
                    .into_iter()
                    .any(|position| v.trim().eq_ignore_ascii_case(position))
        })
        && column_parent_insets_safe(style)
        && !style.iter().any(|(name, _)| {
            name.starts_with("margin")
                || name.starts_with("padding")
                || name.starts_with("border")
                || name.starts_with("mask-")
                || matches!(
                    name,
                    "clip"
                        | "clip-path"
                        | "mask"
                        | "backdrop-filter"
                        | "translate"
                        | "rotate"
                        | "scale"
                        | "zoom"
                        | "min-width"
                        | "max-width"
                        | "min-height"
                        | "max-height"
                        | "aspect-ratio"
                        | "gap"
                        | "row-gap"
                        | "column-gap"
                        | "transform"
                        | "filter"
                        | "perspective"
                        | "contain"
                        | "content-visibility"
                        | "will-change"
                        | "overflow"
                        | "overflow-x"
                        | "overflow-y"
                )
        })
}

// Accept only finite literal factors and a definite pixel or automatic basis.
fn safe_column_flex_item(element: &crate::style::StyledElement) -> bool {
    let normalized = proof_without_whitespace(element);
    let element = normalized.as_ref().unwrap_or(element);
    let style = &element.style;
    column_item_dimensions_safe(style)
        && column_item_flow_safe(style)
        && safe_column_translate(style)
        && element.children.iter().all(
            |node| matches!(node, StyledNode::Element(child) if safe_column_fixed_child(child)),
        )
        && column_item_factors_safe(style)
}

fn column_item_dimensions_safe(style: &ComputedStyle) -> bool {
    valid_dimensions(style)
        && ["width", "height"]
            .into_iter()
            .all(|name| style.get(name).is_some_and(|v| finite_css_number(v, true)))
        && style.get("-internal-column-flex-variable").is_none()
        && style.get("flex").is_none()
        && style.get("align-self").is_none()
        && style.get("box-sizing").is_none()
}

fn column_item_flow_safe(style: &ComputedStyle) -> bool {
    style
        .get("float")
        .is_none_or(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("none"))
        && style
            .get("position")
            .is_none_or(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("static"))
        && style
            .get("overflow")
            .is_none_or(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("hidden"))
        && style.get("overflow-x").is_none()
        && style.get("overflow-y").is_none()
        && ["min-width", "max-width", "max-height", "aspect-ratio"]
            .into_iter()
            .all(|n| style.get(n).is_none())
        && style
            .get("min-height")
            .is_none_or(|v| finite_css_number(v, true))
}

fn column_item_factors_safe(style: &ComputedStyle) -> bool {
    ["flex-grow", "flex-shrink"]
        .into_iter()
        .all(|name| style.get(name).is_none_or(|v| finite_css_number(v, false)))
        && style.get("flex-basis").is_none_or(|v| {
            css_whitespace_only(v)
                && (v.trim().eq_ignore_ascii_case("auto")
                    || finite_css_number(v, true)
                    || zero_percentage(v))
        })
}

fn safe_column_translate(style: &ComputedStyle) -> bool {
    let Some(value) = style.get("transform") else {
        return false;
    };
    if !css_whitespace_only(value) {
        return false;
    }
    let Some((name, args, rest)) = function(value.trim()) else {
        return false;
    };
    name.eq_ignore_ascii_case("translate")
        && rest.trim().is_empty()
        && (1..=2).contains(&args.split(',').count())
        && args
            .split(',')
            .all(|value| finite_css_signed_length(value, false))
}

fn finite_css_signed_length(value: &str, percentage: bool) -> bool {
    if !css_whitespace_only(value) {
        return false;
    }
    let value = value.trim().to_ascii_lowercase();
    let (number, unit) = if let Some(number) = value.strip_suffix("px") {
        (number, true)
    } else if percentage {
        value
            .strip_suffix('%')
            .map_or((value.as_str(), false), |n| (n, true))
    } else {
        (value.as_str(), false)
    };
    if number.split('e').next().unwrap_or(number).ends_with('.') {
        return false;
    }
    number
        .parse::<f32>()
        .is_ok_and(|v| v.is_finite() && (unit || v == 0.0))
}

fn safe_column_fixed_child(child: &crate::style::StyledElement) -> bool {
    let normalized = proof_without_whitespace(child);
    let child = normalized.as_ref().unwrap_or(child);
    matches!(&child.tag, crate::Tag::Html(name) if matches!(name.as_str(), "div" | "span"))
        && child.children.is_empty()
        && child
            .style
            .get("-internal-relative-inset-variable")
            .is_none()
        && child.style.get("-internal-column-flex-variable").is_none()
        && child
            .style
            .get("position")
            .is_some_and(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("fixed"))
        && ["width", "height"].into_iter().all(|name| {
            child.style.get(name).is_some_and(|v| {
                finite_css_signed_length(v, true)
                    && parse_length_pct(v, DEFAULT_FONT_SIZE)
                        .and_then(|v| v.resolve(1.0))
                        .is_some_and(|v| v >= 0.0)
            })
        })
        && ["left", "top"].into_iter().all(|name| {
            child
                .style
                .get(name)
                .is_some_and(|v| finite_css_signed_length(v, true))
        })
        && [
            "right",
            "bottom",
            "min-width",
            "max-width",
            "min-height",
            "max-height",
            "aspect-ratio",
            "box-sizing",
            "transform",
            "translate",
            "rotate",
            "scale",
        ]
        .into_iter()
        .all(|n| child.style.get(n).is_none())
        && !child.style.iter().any(|(name, _)| {
            name.starts_with("margin") || name.starts_with("padding") || name.starts_with("border")
        })
}

fn finite_css_number(value: &str, length: bool) -> bool {
    if !css_whitespace_only(value) {
        return false;
    }
    let value = value.trim().to_ascii_lowercase();
    let number = if length {
        value.strip_suffix("px").unwrap_or(&value)
    } else {
        &value
    };
    if number.split('e').next().unwrap_or(number).ends_with('.') {
        return false;
    }
    number
        .parse::<f32>()
        .is_ok_and(|v| v.is_finite() && v >= 0.0 && (!length || value.ends_with("px") || v == 0.0))
}

fn simple_flex_item(element: &crate::style::StyledElement) -> bool {
    let normalized = proof_without_whitespace(element);
    let element = normalized.as_ref().unwrap_or(element);
    let fixed_px = |property| {
        element
            .style
            .get(property)
            .and_then(|v| parse_length_pct(v, DEFAULT_FONT_SIZE))
            .is_some_and(|v| matches!(v, crate::layout::value::LengthPct::Px(_)))
    };
    if !fixed_px("width")
        || !fixed_px("height")
        || element.style.get("aspect-ratio").is_some()
        || element.style.iter().any(|(name, _)| {
            name.starts_with("padding") || name.starts_with("border") || name.starts_with("margin")
        })
    {
        return false;
    }
    !element.children.is_empty() && element.children.iter().all(|node| {
        matches!(node, StyledNode::Element(child) if child.style.get("position").is_some_and(|v| matches!(v.trim(), "fixed" | "absolute")))
    })
}

// Keep unsupported owners explicit; some values are conservatively rejected
// because this path does not yet have a full CSS containment grammar.
fn non_inline_owner_box(style: &ComputedStyle, display: Display, parent_flex: bool) -> bool {
    display != Display::Inline
        || parent_flex
        || style
            .get("position")
            .is_some_and(|v| !v.trim().eq_ignore_ascii_case("static"))
        || style
            .get("float")
            .is_some_and(|v| !v.trim().eq_ignore_ascii_case("none"))
}

fn has_other_fixed_owner(style: &ComputedStyle, display: Display, parent_flex: bool) -> bool {
    if style
        .get("display")
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("contents"))
    {
        return false;
    }
    let non_initial = |property, initial: &str| {
        style
            .get(property)
            .is_some_and(|value| !value.trim().eq_ignore_ascii_case(initial))
    };
    let non_inline_box = non_inline_owner_box(style, display, parent_flex);
    let containment = non_inline_box
        && style.get("contain").is_some_and(|value| {
            value.split_ascii_whitespace().any(|word| {
                ["layout", "paint", "content", "strict"]
                    .iter()
                    .any(|v| word.eq_ignore_ascii_case(v))
            })
        });
    let visibility = non_inline_box && non_initial("content-visibility", "visible");
    let will_change = style.get("will-change").is_some_and(|value| {
        // A transform already establishes this same containing block and stacking context.
        if css_whitespace_only(value)
            && value.trim().eq_ignore_ascii_case("transform")
            && establishes_transform(style)
        {
            return false;
        }
        value.split(',').map(str::trim).any(|word| {
            [
                "transform",
                "translate",
                "rotate",
                "scale",
                "filter",
                "backdrop-filter",
                "perspective",
                "contain",
                "content-visibility",
            ]
            .iter()
            .any(|v| word.eq_ignore_ascii_case(v))
        })
    });
    containment
        || visibility
        || will_change
        || non_initial("filter", "none")
        || non_initial("backdrop-filter", "none")
        || non_initial("perspective", "none")
}

fn initial_or(style: &ComputedStyle, name: &str, values: &[&str]) -> bool {
    style.get(name).is_none_or(|value| {
        css_whitespace_only(value)
            && values
                .iter()
                .any(|allowed| value.trim().eq_ignore_ascii_case(allowed))
    })
}

fn will_change_ancestor_flow(style: &ComputedStyle) -> bool {
    initial_or(style, "position", &["static", "relative", "absolute"])
        && initial_or(style, "float", &["none"])
        && initial_or(style, "writing-mode", &["horizontal-tb"])
        && initial_or(style, "direction", &["ltr"])
        && initial_or(style, "zoom", &["1", "normal"])
        && initial_or(style, "overflow", &["visible"])
}

fn safe_will_change_ancestor(style: &ComputedStyle) -> bool {
    will_change_ancestor_flow(style)
        && [
            "overflow-x",
            "overflow-y",
            "clip",
            "clip-path",
            "contain",
            "content-visibility",
        ]
        .into_iter()
        .all(|name| style.get(name).is_none())
        && initial_or(style, "transform-style", &["flat"])
        && ["filter", "backdrop-filter", "perspective"]
            .into_iter()
            .all(|name| initial_or(style, name, &["none"]))
        && initial_or(style, "will-change", &["auto"])
        && style.get("transform").is_none_or(|value| {
            initial_or(style, "transform", &["none"])
                || (css_whitespace_only(value)
                    && supported_containing_block(style)
                    && supported_2d(style))
        })
        && ["translate", "rotate", "scale"]
            .into_iter()
            .all(|name| initial_or(style, name, &["none"]))
}

pub(crate) fn supported_will_change_owner(
    style: &ComputedStyle,
    display: Display,
    parent_flex: bool,
) -> bool {
    will_change_owner_box(style, display, parent_flex)
        && will_change_owner_dimensions(style)
        && will_change_owner_effects(style)
        && will_change_owner_transform(style)
}

fn will_change_position_safe(style: &ComputedStyle) -> bool {
    style.get("position").is_none_or(|v| {
            css_whitespace_only(v)
                && (v.trim().eq_ignore_ascii_case("static")
                    || (v.trim().eq_ignore_ascii_case("relative")
                        && relative_inline_insets_safe(style)
                        && ["left", "right", "top", "bottom"].into_iter().all(|name| {
                            style.get(name).is_none_or(|value| {
                                value.trim().eq_ignore_ascii_case("auto")
                                    || matches!(parse_length_pct(value, DEFAULT_FONT_SIZE), Some(crate::layout::value::LengthPct::Px(n)) if n.is_finite() && n.abs() <= 1_000_000.0 && (f64::from(n) * 64.0).fract() == 0.0)
                            })
                        })))
        })
}

fn will_change_owner_dimensions(style: &ComputedStyle) -> bool {
    ["width", "height"]
        .into_iter()
        .all(|name| style.get(name).is_some_and(|v| finite_css_number(v, true)))
        && [
            "min-width",
            "max-width",
            "min-height",
            "max-height",
            "aspect-ratio",
            "box-sizing",
        ]
        .into_iter()
        .all(|name| style.get(name).is_none())
        && style.iter().all(|(name, _)| {
            !name.starts_with("margin")
                && !name.starts_with("padding")
                && !name.starts_with("border")
        })
}

fn will_change_owner_effects(style: &ComputedStyle) -> bool {
    style
        .get("overflow")
        .is_none_or(|v| css_whitespace_only(v) && matches!(v.trim(), "hidden" | "visible"))
        && [
            "overflow-x",
            "overflow-y",
            "clip",
            "clip-path",
            "contain",
            "content-visibility",
        ]
        .into_iter()
        .all(|name| style.get(name).is_none())
        && style
            .get("transform")
            .is_none_or(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("none"))
        && ["filter", "backdrop-filter", "perspective"]
            .into_iter()
            .all(|name| {
                style
                    .get(name)
                    .is_none_or(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("none"))
            })
        && initial_or(style, "writing-mode", &["horizontal-tb"])
        && initial_or(style, "direction", &["ltr"])
        && initial_or(style, "zoom", &["1", "normal"])
        && initial_or(style, "transform-style", &["flat"])
        && style.get("-internal-will-change-owner-uncertain").is_none()
}

fn will_change_owner_transform(style: &ComputedStyle) -> bool {
    (["translate", "rotate", "scale"]
        .into_iter()
        .all(|name| initial_or(style, name, &["none"]))
        && style
            .get("will-change")
            .is_some_and(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("transform")))
        || (style
            .get("-internal-individual-transform-variable")
            .is_none()
            && initial_or(style, "will-change", &["auto"])
            && (literal_individual_identity(style)
                || individual_translate_px(style).is_some()
                || individual_scale(style).is_some()
                || individual_rotate(style).is_some()))
}

fn will_change_owner_box(style: &ComputedStyle, display: Display, parent_flex: bool) -> bool {
    !parent_flex
        && style.has_cascade_provenance()
        && display == Display::Block
        && style
            .get("display")
            .is_some_and(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("block"))
        && will_change_position_safe(style)
        && style
            .get("float")
            .is_none_or(|v| css_whitespace_only(v) && v.trim().eq_ignore_ascii_case("none"))
}

// A definite containment box has a known padding-box frame. Other owner types
// and mixed unsupported effects remain explicit errors.
pub(crate) fn supported_containment_owner(
    style: &ComputedStyle,
    display: Display,
    parent_flex: bool,
) -> bool {
    if style
        .get("display")
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("contents"))
    {
        return false;
    }
    let non_inline = non_inline_owner_box(style, display, parent_flex);
    let containment = non_inline
        && style.get("contain").is_some_and(|value| {
            ["layout", "paint", "content", "strict"]
                .iter()
                .any(|word| value.trim().eq_ignore_ascii_case(word))
        });
    let visibility_auto = non_inline
        && style.get("content-visibility").is_some_and(|value| {
            ["auto", "hidden"]
                .iter()
                .any(|keyword| value.trim().eq_ignore_ascii_case(keyword))
        });
    let definite = style
        .get("height")
        .and_then(|v| parse_length_pct(v, DEFAULT_FONT_SIZE))
        .is_some_and(|v| matches!(v, crate::layout::value::LengthPct::Px(_)));
    let other = [
        ("filter", "none"),
        ("backdrop-filter", "none"),
        ("perspective", "none"),
        ("will-change", "auto"),
    ]
    .into_iter()
    .any(|(name, initial)| {
        style
            .get(name)
            .is_some_and(|value| !value.trim().eq_ignore_ascii_case(initial))
    });
    (containment || visibility_auto) && definite && !other
}

/// A fixed box under a transformed ancestor (whose containing block that ancestor would
/// be), unless it is in the top layer — the fullscreen element is laid out against the
/// viewport whatever its ancestors (miaskiewicz/turbo-dom#82).
fn is_transformed_fixed(style: &ComputedStyle, transformed: bool) -> bool {
    transformed
        && style
            .get("position")
            .is_some_and(|p| p.eq_ignore_ascii_case("fixed"))
        && style.get("-internal-top-layer").is_none()
}

// Admit 2D transforms with a definite height or equal pixel min/max clamps.
// Other auto heights can depend on generated content missing from styled input.
pub(crate) fn supported_containing_block(style: &ComputedStyle) -> bool {
    use crate::layout::value::LengthPct;
    let height = style
        .get("height")
        .and_then(|v| parse_length_pct(v, DEFAULT_FONT_SIZE));
    let fixed_clamp = match (
        style
            .get("min-height")
            .and_then(|v| parse_length_pct(v, DEFAULT_FONT_SIZE)),
        style
            .get("max-height")
            .and_then(|v| parse_length_pct(v, DEFAULT_FONT_SIZE)),
    ) {
        (Some(LengthPct::Px(min)), Some(LengthPct::Px(max))) => {
            min.is_finite() && min >= 0.0 && min == max
        }
        _ => false,
    };
    (matches!(height, Some(LengthPct::Px(value)) if value.is_finite() && value >= 0.0)
        || (height.is_none_or(|v| v == LengthPct::Auto) && fixed_clamp))
        && (matches!(
            display_of(style),
            Display::Block
                | Display::Flex
                | Display::InlineFlex
                | Display::Grid
                | Display::InlineGrid
        ) || safe_inline_block(style))
        && exact_functions(style, true).is_some()
}

// The inline placement pass has separate baseline, float, and shrink-to-fit paths.
// Admit the definite top-aligned and proof-backed baseline profiles covered by Chrome.
fn safe_inline_block(style: &ComputedStyle) -> bool {
    display_of(style) == Display::InlineBlock
        && style.get("width").is_some_and(finite_nonnegative_px)
        && style.get("height").is_some_and(finite_nonnegative_px)
        && relative_inline_insets_safe(style)
        && style
            .get("vertical-align")
            .is_none_or(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "top" | "baseline"))
        && style.get("position").is_none_or(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "static" | "relative"
            )
        })
        && style
            .get("float")
            .is_none_or(|v| v.trim().eq_ignore_ascii_case("none"))
        && style
            .get("box-sizing")
            .is_none_or(|v| v.trim().eq_ignore_ascii_case("content-box"))
        && valid_dimensions(style)
}

fn relative_inline_insets_safe(style: &ComputedStyle) -> bool {
    if style.get("-internal-relative-inset-variable").is_some() {
        return false;
    }
    if !style
        .get("position")
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("relative"))
    {
        return true;
    }
    if style
        .iter()
        .any(|(name, _)| name == "inset" || name.starts_with("inset-"))
    {
        return false;
    }
    ["left", "right", "top", "bottom"]
        .into_iter()
        .all(|name| style.get(name).is_none_or(relative_inline_inset_value))
}

fn relative_inline_inset_value(value: &str) -> bool {
    if !css_whitespace_only(value) {
        return false;
    }
    let value = value.trim().to_ascii_lowercase();
    if value == "auto" {
        return true;
    }
    let number = value.strip_suffix("px").unwrap_or(&value);
    let mantissa = number.split(['e', 'E']).next().unwrap_or(number);
    if mantissa.ends_with('.') {
        return false;
    }
    number
        .parse::<f32>()
        .is_ok_and(|v| v.is_finite() && (value.ends_with("px") || v == 0.0))
}

fn supported_2d(style: &ComputedStyle) -> bool {
    display_of(style) == Display::Block && exact_functions(style, true).is_some()
}

fn supported_auto_2d(style: &ComputedStyle) -> bool {
    matches!(
        display_of(style),
        Display::Block | Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid
    ) && exact_functions(style, true).is_some()
}

// Restrict this path to functions both layout and the native affine evaluator
// understand. The length parser validates supported nested CSS math.
fn exact_2d_functions(style: &ComputedStyle) -> Option<usize> {
    exact_functions(style, false)
}

fn exact_functions(style: &ComputedStyle, allow_planar: bool) -> Option<usize> {
    let value = style.get("transform")?;
    if !css_whitespace_only(value) {
        return None;
    }
    let mut remaining = value.trim();
    let mut count = 0;
    while !remaining.is_empty() {
        let (name, args, tail) = function(remaining)?;
        if !admitted_transform_function(name, args, allow_planar) {
            return None;
        }
        count += 1;
        remaining = tail.trim();
    }
    (count != 0).then_some(count)
}

fn admitted_transform_function(name: &str, args: &str, allow_planar: bool) -> bool {
    !(!matches!(
        name.to_ascii_lowercase().as_str(),
        "translate"
            | "translatex"
            | "translatey"
            | "translate3d"
            | "scale"
            | "scalex"
            | "scaley"
            | "scale3d"
            | "rotate"
            | "rotatez"
            | "rotate3d"
            | "skew"
            | "skewx"
            | "skewy"
            | "matrix"
            | "matrix3d"
    ) || (!allow_planar
        && ["translate3d", "scale3d", "rotatez", "rotate3d", "matrix3d"]
            .iter()
            .any(|v| name.eq_ignore_ascii_case(v)))
        || !valid_function(name, args)
        || !planar_depth(name, args))
}

fn preserves_3d(style: &ComputedStyle) -> bool {
    style.get("transform-style").is_some_and(|value| {
        !matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "flat" | "initial" | "unset"
        )
    })
}

fn has_planar_3d(style: &ComputedStyle) -> bool {
    let Some(mut remaining) = style.get("transform") else {
        return false;
    };
    while let Some((name, _, tail)) = function(remaining.trim()) {
        if ["translate3d", "scale3d", "rotatez", "rotate3d", "matrix3d"]
            .iter()
            .any(|kind| name.eq_ignore_ascii_case(kind))
        {
            return true;
        }
        remaining = tail;
    }
    false
}

// Record descendant safety once per node so nested transforms stay linear.
fn collect_planar_safety(
    nodes: &[StyledNode],
    result: &mut std::collections::HashMap<usize, bool>,
    visible_nodes: &mut usize,
    has_depth: &mut bool,
    unavailable_3d_paint: &mut bool,
) -> bool {
    let mut all_safe = true;
    for node in nodes {
        let StyledNode::Element(element) = node else {
            *visible_nodes += 1;
            continue;
        };
        if display_of(&element.style) == Display::None {
            continue;
        }
        *visible_nodes += 1;
        *has_depth |= flat3d::uses_depth(&element.style);
        *unavailable_3d_paint |= has_unavailable_3d_transform_paint(&element.style);
        let children_safe = collect_planar_safety(
            &element.children,
            result,
            visible_nodes,
            has_depth,
            unavailable_3d_paint,
        );
        result.insert(std::ptr::from_ref(element) as usize, children_safe);
        let perspective = element
            .style
            .get("perspective")
            .is_some_and(|v| !v.trim().eq_ignore_ascii_case("none"));
        let local_safe = !preserves_3d(&element.style)
            && !perspective
            && !has_individual_transform(&element.style)
            && (!establishes_transform(&element.style)
                || exact_functions(&element.style, true).is_some()
                || flat3d::owner(&element.style));
        all_safe &= children_safe && local_safe;
    }
    all_safe
}

// Whole-tree static proof: no depth-bearing style may reach the painter.
pub(crate) fn planar_static_style(style: &ComputedStyle) -> bool {
    !preserves_3d(style)
        && !style.get("perspective").is_some_and(|v| {
            !matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "none" | "initial" | "unset"
            )
        })
        && !has_individual_transform(style)
        && style.get("transform").is_none_or(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "none" | "initial" | "unset"
            ) || exact_functions(style, true).is_some()
        })
}

// Only literal zero translation depth and unit depth scale are 2D-equivalent.
fn planar_depth(name: &str, args: &str) -> bool {
    if name.eq_ignore_ascii_case("matrix3d") {
        let values: Vec<_> = args.split(',').map(str::trim).collect();
        return crate::layout::value::planar_matrix3d(&values).is_some();
    }
    let third = || args.split(',').nth(2).map(str::trim);
    if name.eq_ignore_ascii_case("translate3d") {
        return third().is_some_and(|value| {
            matches!(
                value.to_ascii_lowercase().as_str(),
                "0" | "+0" | "-0" | "0px" | "+0px" | "-0px"
            )
        });
    }
    if name.eq_ignore_ascii_case("scale3d") {
        return third()
            .and_then(|value| value.parse::<f64>().ok())
            .is_some_and(|value| value == 1.0);
    }
    if name.eq_ignore_ascii_case("rotate3d") {
        return planar_z_axis_rotation(args);
    }
    true
}

// A `rotate3d(x, y, z, angle)` projects to the 2D plane only when the
// rotation axis is the z-axis: finite x = 0, finite y = 0, finite z != 0.
// The sign of z selects the direction; the grammar guard separately
// validates the angle argument.
fn planar_z_axis_rotation(args: &str) -> bool {
    let values: Vec<_> = args.split(',').map(str::trim).collect();
    let [x, y, z, _angle] = values[..] else {
        return false;
    };
    let parse = |value: &str| {
        value
            .parse::<f64>()
            .ok()
            .or_else(|| crate::layout::value::parse_calculated_number(value))
            .filter(|number| number.is_finite())
    };
    matches!(parse(x), Some(value) if value == 0.0)
        && matches!(parse(y), Some(value) if value == 0.0)
        && matches!(parse(z), Some(value) if value != 0.0)
}

pub(crate) fn exact_compound_2d(style: &ComputedStyle) -> bool {
    exact_2d_functions(style).is_some_and(|count| count > 1)
}

pub(crate) fn exact_planar_3d(style: &ComputedStyle) -> bool {
    let Some(mut remaining) = style.get("transform") else {
        return false;
    };
    let bytes = remaining.as_bytes();
    let may_be_planar = bytes
        .windows(3)
        .any(|part| part.eq_ignore_ascii_case(b"3d("))
        || bytes
            .windows(8)
            .any(|part| part.eq_ignore_ascii_case(b"rotatez("));
    if !may_be_planar || exact_functions(style, true).is_none() {
        return false;
    }
    while let Some((name, _, tail)) = function(remaining.trim()) {
        if ["translate3d", "scale3d", "rotatez", "rotate3d", "matrix3d"]
            .iter()
            .any(|kind| name.eq_ignore_ascii_case(kind))
        {
            return true;
        }
        remaining = tail;
    }
    false
}

fn unproved_3d_paint_function(name: &str, args: &str) -> bool {
    if [
        "matrix3d",
        "rotatex",
        "rotatey",
        "rotate3d",
        "translatez",
        "scalez",
        "perspective",
    ]
    .iter()
    .any(|kind| name.eq_ignore_ascii_case(kind))
    {
        return true;
    }
    ["translate3d", "scale3d"]
        .iter()
        .any(|kind| name.eq_ignore_ascii_case(kind))
        && (!valid_function(name, args) || !planar_depth(name, args))
}

pub(crate) fn has_unavailable_3d_transform_paint(style: &ComputedStyle) -> bool {
    let Some(mut remaining) = style.get("transform") else {
        return false;
    };
    while let Some((name, args, tail)) = function(remaining.trim()) {
        if unproved_3d_paint_function(name, args) {
            return true;
        }
        remaining = tail;
    }
    false
}

pub(crate) fn uses_flat_3d_projection(style: &ComputedStyle) -> bool {
    flat3d::uses_depth(style)
}
pub(crate) fn flat_3d_context_style(style: &ComputedStyle) -> bool {
    flat3d::context_style(style) && (!flat3d::uses_depth(style) || flat3d::owner(style))
}

pub(crate) fn exact_calculated_2d(style: &ComputedStyle) -> bool {
    style.get("transform").is_some_and(|value| {
        value
            .as_bytes()
            .windows(5)
            .any(|part| part.eq_ignore_ascii_case(b"calc("))
    }) && exact_2d_functions(style).is_some()
}

pub(super) fn contains_transformed_fixed(nodes: &[StyledNode], inherited: bool) -> bool {
    nodes.iter().any(|node| {
        let StyledNode::Element(element) = node else {
            return false;
        };
        if display_of(&element.style) == Display::None {
            return false;
        }
        let active = if element.style.get("-internal-top-layer").is_some() {
            false
        } else {
            inherited
        };
        if active && is_transformed_fixed(&element.style, true) {
            return true;
        }
        contains_transformed_fixed(
            &element.children,
            active || establishes_transform(&element.style),
        )
    })
}

fn finite_nonnegative_px(value: &str) -> bool {
    css_whitespace_only(value)
        && matches!(parse_length_pct(value, DEFAULT_FONT_SIZE), Some(crate::layout::value::LengthPct::Px(v)) if v.is_finite() && v >= 0.0)
}

fn finite_nonnegative_size(value: &str) -> bool {
    css_whitespace_only(value)
        && (matches!(value.trim(), "auto" | "none")
            || matches!(parse_length_pct(value, DEFAULT_FONT_SIZE), Some(crate::layout::value::LengthPct::Px(v) | crate::layout::value::LengthPct::Pct(v)) if v.is_finite() && v >= 0.0))
}

fn valid_dimensions(style: &ComputedStyle) -> bool {
    [
        "width",
        "min-width",
        "max-width",
        "height",
        "min-height",
        "max-height",
    ]
    .into_iter()
    .all(|name| style.get(name).is_none_or(finite_nonnegative_size))
}

// The block flow pass can defer direct fixed children until auto height is known.
// Restrict admission to block-only content: inline runs use a different placement path.
fn supported_auto_direct(element: &crate::style::StyledElement) -> bool {
    let auto = element
        .style
        .get("height")
        .is_none_or(|value| value.trim().eq_ignore_ascii_case("auto"));
    let fixed_limits = ["min-height", "max-height"].into_iter().all(|property| {
        element.style.get(property).is_none_or(|value| {
            matches!(value.trim(), "auto" | "none") || finite_nonnegative_px(value)
        })
    });
    if !auto
        || !fixed_limits
        || !valid_dimensions(&element.style)
        || !supported_auto_2d(&element.style)
    {
        return false;
    }
    let mut in_flow_block = false;
    let mut saw_fixed_without_explicit_top = false;
    for child in &element.children {
        let StyledNode::Element(child) = child else {
            return false;
        };
        match auto_direct_child(child, saw_fixed_without_explicit_top) {
            Some(AutoDirectChild::Hidden) => {}
            Some(AutoDirectChild::Fixed { explicit_top }) => {
                saw_fixed_without_explicit_top |= !explicit_top;
            }
            Some(AutoDirectChild::Flow) => in_flow_block = true,
            None => return false,
        }
    }
    in_flow_block
}

fn finite_explicit_top(value: &str) -> bool {
    css_whitespace_only(value)
        && matches!(parse_length_pct(value, DEFAULT_FONT_SIZE), Some(crate::layout::value::LengthPct::Px(v) | crate::layout::value::LengthPct::Pct(v)) if v.is_finite())
}

enum AutoDirectChild {
    Hidden,
    Fixed { explicit_top: bool },
    Flow,
}

fn auto_direct_child(
    child: &crate::style::StyledElement,
    fixed_before: bool,
) -> Option<AutoDirectChild> {
    let display = display_of(&child.style);
    if display == Display::None {
        return Some(AutoDirectChild::Hidden);
    }
    if display != Display::Block || !valid_dimensions(&child.style) {
        return None;
    }
    if child
        .style
        .get("float")
        .is_some_and(|value| !value.trim().eq_ignore_ascii_case("none"))
    {
        return None;
    }
    let position = child.style.get("position").unwrap_or("static").trim();
    if position.eq_ignore_ascii_case("fixed") {
        let explicit_top = child.style.get("top").is_some_and(finite_explicit_top);
        return Some(AutoDirectChild::Fixed { explicit_top });
    }
    auto_direct_flow(child, position, fixed_before)
}

fn auto_direct_flow(
    child: &crate::style::StyledElement,
    position: &str,
    fixed_before: bool,
) -> Option<AutoDirectChild> {
    if fixed_before || position.eq_ignore_ascii_case("absolute") {
        return None;
    }
    let height = child.style.get("height").is_some_and(finite_nonnegative_px);
    if !child.children.is_empty() || !height {
        return None;
    }
    Some(AutoDirectChild::Flow)
}

// Measure block and inline flow, including independently proved nested owners.
// Out-of-flow fixed subtrees cannot alter their owner's in-flow height.
fn supported_auto_flow_child(child: &crate::style::StyledElement, display: Display) -> bool {
    let formatting_owner =
        matches!(display, Display::Flex | Display::Grid) && establishes_transform(&child.style);
    !((!matches!(display, Display::Block | Display::Inline) && !formatting_owner)
        || (establishes_transform(&child.style)
            && !supported_containing_block(&child.style)
            && !supported_auto_block_tree(child))
        || has_individual_transform(&child.style)
        || has_other_fixed_owner(&child.style, display, false)
        || !valid_dimensions(&child.style))
}

fn supported_auto_block_tree(element: &crate::style::StyledElement) -> bool {
    fn walk(nodes: &[StyledNode], found: &mut bool) -> bool {
        nodes.iter().all(|node| match node {
            StyledNode::Text(_) => true,
            StyledNode::Element(child) => {
                let display = display_of(&child.style);
                if display == Display::None {
                    return true;
                }
                if !supported_auto_flow_child(child, display) {
                    return false;
                }
                match child.style.get("position").unwrap_or("static").trim() {
                    "fixed" => {
                        *found = true;
                        walk(&child.children, found)
                    }
                    "static" | "relative" | "absolute" => walk(&child.children, found),
                    _ => false,
                }
            }
        })
    }
    if !supported_auto_2d(&element.style)
        || !valid_dimensions(&element.style)
        || element
            .style
            .get("height")
            .is_some_and(|h| !h.trim().eq_ignore_ascii_case("auto"))
        || ["min-height", "max-height"].into_iter().any(|name| {
            element
                .style
                .get(name)
                .is_some_and(|v| !matches!(v.trim(), "auto" | "none") && !finite_nonnegative_px(v))
        })
    {
        return false;
    }
    let mut found = false;
    walk(&element.children, &mut found) && found
}

pub(super) fn auto_refinement_keys(
    nodes: &[StyledNode],
    out: &mut std::collections::HashSet<usize>,
) {
    for node in nodes {
        if let StyledNode::Element(element) = node {
            if !supported_containing_block(&element.style) && supported_auto_block_tree(element) {
                out.insert(std::ptr::from_ref(element) as usize);
            }
            auto_refinement_keys(&element.children, out);
        }
    }
}

pub(crate) fn establishes_transform_with_flat_evidence(
    style: &ComputedStyle,
    certified: bool,
) -> bool {
    establishes_transform(style) || (certified && flat3d::owner(style))
}

pub(crate) fn establishes_transform(style: &ComputedStyle) -> bool {
    style
        .get("transform")
        .is_some_and(|value| valid_transform(value) || unparsed_transform_math(value))
}

// These literal individual transforms are identity matrices but still create
// a stacking context and containing block.
fn individual_identity_value(property: &str, value: &str) -> bool {
    if !css_whitespace_only(value) {
        return false;
    }
    let mut parts = value.split_ascii_whitespace();
    let Some(first) = parts.next() else {
        return false;
    };
    let second = parts.next();
    if parts.next().is_some() {
        return false;
    }
    match property {
        "translate" => {
            let zero = |v: &str| {
                ["0", "0px", "0%"]
                    .iter()
                    .any(|id| v.eq_ignore_ascii_case(id))
            };
            zero(first) && second.is_none_or(zero)
        }
        "rotate" => {
            second.is_none()
                && ["0deg", "0rad", "0grad", "0turn"]
                    .iter()
                    .any(|id| first.eq_ignore_ascii_case(id))
        }
        "scale" => first == "1" && second.is_none_or(|v| v == "1"),
        _ => false,
    }
}

// Only bounded literal translations with a known reference box enter this path.
pub(crate) fn individual_translate_px(style: &ComputedStyle) -> Option<[f32; 2]> {
    let value = style.get("translate")?;
    if !css_whitespace_only(value) {
        return None;
    }
    let mut parts = value.split_ascii_whitespace();
    let parse = |value: &str, dimension: &str| {
        if !finite_css_signed_length(value, true) {
            return None;
        }
        let lower = value.to_ascii_lowercase();
        let number = lower
            .strip_suffix("px")
            .or_else(|| lower.strip_suffix('%'))
            .unwrap_or(&lower)
            .parse::<f32>()
            .ok()?;
        if number.abs() > 1_000_000.0 {
            return None;
        }
        let resolved = if lower.ends_with('%') {
            let basis = individual_translation_basis(style, dimension)?;
            (f64::from(number) * f64::from(basis) / 100.0) as f32
        } else {
            number
        };
        (resolved.is_finite() && resolved.abs() <= 1_000_000.0).then_some(resolved)
    };
    let x = parse(parts.next()?, "width")?;
    let y = parts
        .next()
        .map_or(Some(0.0), |value| parse(value, "height"))?;
    if parts.next().is_some() {
        return None;
    }
    for name in ["rotate", "scale"] {
        if style.get(name).is_some_and(|value| {
            !individual_initial_value(value) && !individual_identity_value(name, value)
        }) {
            return None;
        }
    }
    Some([x, y])
}

fn individual_translation_basis(style: &ComputedStyle, dimension: &str) -> Option<f32> {
    // Owners on this path have definite border-box dimensions and no
    // border, padding, box-sizing, min/max or zoom adjustments.
    if style.get("transform-box").is_some() {
        return None;
    }
    let basis = style.get(dimension)?;
    if !finite_css_number(basis, true) {
        return None;
    }
    let crate::layout::value::LengthPct::Px(basis) = parse_length_pct(basis, DEFAULT_FONT_SIZE)?
    else {
        return None;
    };
    // Blink quantizes layout dimensions to 1/64 px before resolving
    // percentages. Keep non-aligned sizes guarded until used-size
    // quantization is shared with this path.
    if !basis.is_finite() || basis > 1_000_000.0 || (f64::from(basis) * 64.0).fract() != 0.0 {
        return None;
    }
    Some(basis)
}

// Reject mixed transforms and unresolved or unquantized reference dimensions.
fn individual_reference_box(style: &ComputedStyle, others: &[&str], max: f32) -> Option<()> {
    for &name in others {
        if style
            .get(name)
            .is_some_and(|v| !individual_initial_value(v) && !individual_identity_value(name, v))
        {
            return None;
        }
    }
    for name in ["width", "height"] {
        individual_reference_axis(style.get(name)?, max)?;
    }
    Some(())
}

fn individual_reference_axis(value: &str, max: f32) -> Option<()> {
    if !finite_css_number(value, true) {
        return None;
    }
    let crate::layout::value::LengthPct::Px(size) = parse_length_pct(value, DEFAULT_FONT_SIZE)?
    else {
        return None;
    };
    (size <= max && (f64::from(size) * 64.0).fract() == 0.0).then_some(())
}

// Admit literal 2D rotations about the default reference-box center.
pub(crate) fn individual_rotate(style: &ComputedStyle) -> Option<[f64; 4]> {
    if style.get("transform-origin").is_some() || style.get("transform-box").is_some() {
        return None;
    }
    individual_reference_box(style, &["translate", "scale"], 4096.0)?;
    let value = style.get("rotate")?;
    if !css_whitespace_only(value) {
        return None;
    }
    let degrees = individual_rotation_degrees(value)?;
    let (sin, cos) = degrees.to_radians().sin_cos();
    Some([cos, sin, -sin, cos])
}

// Scale admission excludes singular matrices and unproved origin/reference boxes.
pub(crate) fn individual_scale(style: &ComputedStyle) -> Option<[f32; 2]> {
    if style.get("transform-origin").is_some() || style.get("transform-box").is_some() {
        return None;
    }
    individual_reference_box(style, &["translate", "rotate"], 1_000_000.0)?;
    individual_scale_pair(style.get("scale")?)
}

fn individual_scale_pair(value: &str) -> Option<[f32; 2]> {
    if !css_whitespace_only(value) {
        return None;
    }
    let mut parts = value.split_ascii_whitespace();
    let x = individual_scale_factor(parts.next()?)?;
    let y = parts.next().map_or(Some(x), individual_scale_factor)?;
    if parts.next().is_some() {
        return None;
    }
    Some([x, y])
}

fn individual_scale_factor(value: &str) -> Option<f32> {
    if value.split(['e', 'E']).next()?.ends_with('.') {
        return None;
    }
    let n = value.parse::<f32>().ok()?;
    (n.is_finite() && (0.125..=8.0).contains(&n.abs())).then_some(n)
}

fn individual_rotation_degrees(value: &str) -> Option<f64> {
    let lower = value.trim().to_ascii_lowercase();
    let number = lower.strip_suffix("deg")?;
    if number.split('e').next()?.ends_with('.') {
        return None;
    }
    let degrees = number.parse::<f64>().ok()?;
    if !degrees.is_finite() || degrees.abs() > 360.0 || degrees % 90.0 != 0.0 {
        return None;
    }
    Some(degrees)
}

fn individual_initial_value(value: &str) -> bool {
    css_whitespace_only(value)
        && ["none", "initial", "unset"]
            .iter()
            .any(|v| value.trim().eq_ignore_ascii_case(v))
}

pub(crate) fn literal_individual_identity(style: &ComputedStyle) -> bool {
    let mut any = false;
    for property in ["translate", "rotate", "scale"] {
        if let Some(value) = style.get(property) {
            if individual_identity_value(property, value) {
                any = true;
            } else if !individual_initial_value(value) {
                return false;
            }
        }
    }
    any
}

// Only accept literal identities when an existing supported transform already
// creates the same containing block and stacking context.
fn redundant_individual_transforms(style: &ComputedStyle) -> bool {
    if !establishes_transform(style)
        || style
            .get("-internal-individual-transform-variable")
            .is_some()
        || !style.has_cascade_provenance()
    {
        return false;
    }
    ["translate", "rotate", "scale"]
        .into_iter()
        .all(|property| {
            style.get(property).is_none_or(|value| {
                individual_initial_value(value) || individual_identity_value(property, value)
            })
        })
}

// Individual transform properties establish a fixed containing block even for
// identity values. Their geometry is not yet implemented in this layout path.
fn has_individual_transform(style: &ComputedStyle) -> bool {
    ["translate", "rotate", "scale"]
        .into_iter()
        .any(|property| {
            style.get(property).is_some_and(|value| {
                !matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "" | "none" | "initial" | "unset"
                )
            })
        })
}

// The grammar below does not evaluate arbitrary CSS math. A recognized transform
// containing a nested function may still establish a containing block. Keep an
// explicit unsupported error instead of silently treating it as `none`.
fn unparsed_transform_math(value: &str) -> bool {
    let mut remaining = value.trim();
    let mut nested = false;
    while !remaining.is_empty() {
        let Some((name, args, tail)) = function(remaining) else {
            return false;
        };
        if !FUNCTIONS
            .iter()
            .any(|entry| entry.0.eq_ignore_ascii_case(name))
        {
            return false;
        }
        nested |= args.contains('(');
        remaining = tail.trim();
    }
    nested
}

// Validate the supported transform grammar rather than treating malformed CSS as
// an identity transform. A valid identity function still establishes a CB.
fn valid_transform(value: &str) -> bool {
    if !css_whitespace_only(value) {
        return false;
    }
    let mut remaining = value.trim();
    let mut found = false;
    while !remaining.is_empty() {
        let Some((name, args, tail)) = function(remaining) else {
            return false;
        };
        if !valid_function(name, args) {
            return false;
        }
        found = true;
        remaining = tail.trim();
    }
    found
}

fn function(value: &str) -> Option<(&str, &str, &str)> {
    let open = value.find('(')?;
    let close = closing_parenthesis(&value[open..])? + open;
    Some((&value[..open], &value[open + 1..close], &value[close + 1..]))
}

fn closing_parenthesis(value: &str) -> Option<usize> {
    let mut depth = 0;
    for (index, ch) in value.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

#[derive(Clone, Copy)]
enum Argument {
    Number,
    Other(fn(&str) -> bool),
}

#[derive(Clone, Copy)]
enum TransformNumbers {
    LegacyFiniteF32,
    CertifiedCssNumber,
}

impl Argument {
    fn accepts(self, value: &str, numbers: TransformNumbers) -> bool {
        match self {
            Self::Number => match numbers {
                TransformNumbers::LegacyFiniteF32 => number(value),
                TransformNumbers::CertifiedCssNumber => {
                    crate::layout::value::flat_css_number(value).is_some()
                }
            },
            Self::Other(check) => check(value),
        }
    }
}

const FUNCTIONS: &[(&str, usize, usize, &[Argument])] = &[
    ("translate", 1, 2, &[Argument::Other(length)]),
    ("translatex", 1, 1, &[Argument::Other(length)]),
    ("translatey", 1, 1, &[Argument::Other(length)]),
    ("translatez", 1, 1, &[Argument::Other(absolute_length)]),
    (
        "translate3d",
        3,
        3,
        &[
            Argument::Other(length),
            Argument::Other(length),
            Argument::Other(absolute_length),
        ],
    ),
    ("scale", 1, 2, &[Argument::Number]),
    ("scalex", 1, 1, &[Argument::Number]),
    ("scaley", 1, 1, &[Argument::Number]),
    ("scalez", 1, 1, &[Argument::Number]),
    ("scale3d", 3, 3, &[Argument::Number]),
    ("rotate", 1, 1, &[Argument::Other(angle)]),
    ("rotatex", 1, 1, &[Argument::Other(angle)]),
    ("rotatey", 1, 1, &[Argument::Other(angle)]),
    ("rotatez", 1, 1, &[Argument::Other(angle)]),
    (
        "rotate3d",
        4,
        4,
        &[
            Argument::Number,
            Argument::Number,
            Argument::Number,
            Argument::Other(angle),
        ],
    ),
    ("skew", 1, 2, &[Argument::Other(angle)]),
    ("skewx", 1, 1, &[Argument::Other(angle)]),
    ("skewy", 1, 1, &[Argument::Other(angle)]),
    ("perspective", 1, 1, &[Argument::Other(perspective)]),
    ("matrix", 6, 6, &[Argument::Number]),
    ("matrix3d", 16, 16, &[Argument::Number]),
];

fn css_whitespace_only(value: &str) -> bool {
    !value
        .chars()
        .any(|c| c.is_whitespace() && !matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c'))
}

fn valid_function(name: &str, arguments: &str) -> bool {
    valid_function_numbers(name, arguments, TransformNumbers::LegacyFiniteF32)
}

fn valid_flat_function(name: &str, arguments: &str) -> bool {
    valid_function_numbers(name, arguments, TransformNumbers::CertifiedCssNumber)
}

fn valid_function_numbers(name: &str, arguments: &str, numbers: TransformNumbers) -> bool {
    if !css_whitespace_only(arguments) {
        return false;
    }
    let Some((_, min, max, kinds)) = FUNCTIONS.iter().find(|f| f.0.eq_ignore_ascii_case(name))
    else {
        return false;
    };
    let args: Vec<_> = arguments.split(',').map(str::trim).collect();
    if !(*min..=*max).contains(&args.len()) {
        return false;
    }
    args.iter().enumerate().all(|(index, arg)| {
        kinds[index.min(kinds.len() - 1)].accepts(&arg.to_ascii_lowercase(), numbers)
    })
}

fn number(value: &str) -> bool {
    value.parse::<f32>().is_ok_and(f32::is_finite)
        || crate::layout::value::parse_calculated_number(value).is_some()
}

fn length(value: &str) -> bool {
    if let Ok(number) = value.parse::<f32>() {
        return number == 0.0;
    }
    parse_length_pct(value, DEFAULT_FONT_SIZE)
        .and_then(|v| v.resolve(1.0))
        .is_some_and(f32::is_finite)
}

fn absolute_length(value: &str) -> bool {
    !value.contains('%') && length(value)
}

fn perspective(value: &str) -> bool {
    absolute_length(value)
        && parse_length_pct(value, DEFAULT_FONT_SIZE)
            .and_then(|v| v.resolve(1.0))
            .is_some_and(|v| v >= 0.0)
}

fn angle(value: &str) -> bool {
    if crate::layout::value::parse_calculated_angle(value).is_some() {
        return true;
    }
    if value.parse::<f32>().is_ok_and(|v| v == 0.0) {
        return true;
    }
    ["deg", "grad", "rad", "turn"]
        .iter()
        .find_map(|unit| crate::layout::value::strip_ascii_case_suffix(value, unit))
        .is_some_and(number)
}

// Static grid placement on a fixed-containing owner: admit a `display: grid`
// container whose explicit `grid-template-columns` and `grid-template-rows`
// (literal track lists; px and fr tracks) together with each child's integer
// `grid-column` / `grid-row` lines fully determine every cell rect. Narrow by
// design: 2..=12 children, fixed `column-gap` / `row-gap`, no auto flow, no
// auto tracks, no `span`, no named lines, no subgrid. Validated against
// Chrome 158 by `scripts/grid-placement-chrome-control.mjs`.
fn grid_placement_cumulative(tracks: &[f32], gap: f32) -> Vec<f32> {
    let mut acc = Vec::with_capacity(tracks.len() + 1);
    acc.push(0.0);
    let mut sum = 0.0_f32;
    for &track in tracks {
        sum += track + gap;
        acc.push(sum);
    }
    acc
}

fn grid_placement_line_index(token: &str, lines: usize) -> Option<usize> {
    let trimmed = token.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("auto")
        || trimmed.starts_with('-')
        || !trimmed.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let parsed: usize = trimmed.parse().ok()?;
    (parsed >= 1 && parsed <= lines).then_some(parsed)
}

fn grid_placement_line_pair(
    style: &ComputedStyle,
    name: &str,
    lines: usize,
) -> Option<(usize, usize)> {
    let value = style.get(name)?;
    if !css_whitespace_only(value) {
        return None;
    }
    let (start, end) = value.split_once('/')?;
    let start = grid_placement_line_index(start, lines)?;
    let end = grid_placement_line_index(end, lines)?;
    (start < end).then_some((start, end))
}

fn grid_placement_parent_props_rejected(name: &str) -> bool {
    name.starts_with("margin")
        || name.starts_with("padding")
        || name.starts_with("border")
        || (name.starts_with("grid-")
            && !matches!(name, "grid-template-columns" | "grid-template-rows"))
        || matches!(
            name,
            "grid"
                | "min-width"
                | "max-width"
                | "min-height"
                | "max-height"
                | "aspect-ratio"
                | "box-sizing"
                | "transform"
                | "translate"
                | "rotate"
                | "scale"
                | "zoom"
                | "clip"
                | "clip-path"
                | "filter"
                | "backdrop-filter"
                | "perspective"
                | "contain"
                | "content-visibility"
                | "will-change"
                | "place-items"
                | "place-content"
                | "mask"
                | "overflow"
                | "overflow-x"
                | "overflow-y"
        )
}

fn grid_placement_parent_props_safe(style: &ComputedStyle) -> bool {
    !style.iter().any(|(name, _)| {
        if matches!(
            name,
            "align-items" | "justify-items" | "align-content" | "justify-content"
        ) && initial_or(style, name, &["normal", "stretch"])
        {
            return false;
        }
        grid_placement_parent_props_rejected(name)
    })
}

fn grid_placement_parent_style_safe(style: &ComputedStyle) -> bool {
    style.has_cascade_provenance()
        && style.get("-internal-grid-owner-uncertain").is_none()
        && style.get("display").is_some_and(|v| {
            css_whitespace_only(v)
                && ["grid", "inline-grid"]
                    .iter()
                    .any(|name| v.trim().eq_ignore_ascii_case(name))
        })
        && grid_parent_flow_safe(style)
        && grid_placement_parent_props_safe(style)
}

fn grid_placement_child_props_rejected(name: &str) -> bool {
    name.starts_with("margin")
        || name.starts_with("padding")
        || name.starts_with("border")
        || (name.starts_with("grid-") && !matches!(name, "grid-column" | "grid-row"))
        || matches!(
            name,
            "width"
                | "height"
                | "min-width"
                | "max-width"
                | "min-height"
                | "max-height"
                | "aspect-ratio"
                | "box-sizing"
                | "order"
                | "float"
                | "position"
                | "left"
                | "right"
                | "top"
                | "bottom"
                | "translate"
                | "rotate"
                | "scale"
                | "zoom"
                | "clip"
                | "clip-path"
                | "filter"
                | "backdrop-filter"
                | "perspective"
                | "contain"
                | "content-visibility"
                | "will-change"
                | "writing-mode"
                | "direction"
                | "mask"
        )
}

fn grid_placement_child_props_safe(style: &ComputedStyle) -> bool {
    !style.iter().any(|(name, _)| {
        if matches!(name, "grid-column" | "grid-row" | "transform" | "overflow") {
            return false;
        }
        if name == "display" {
            return !initial_or(style, "display", &["block"]);
        }
        if matches!(name, "align-self" | "justify-self" | "place-self")
            && initial_or(style, name, &["auto", "normal", "stretch"])
        {
            return false;
        }
        grid_placement_child_props_rejected(name)
    })
}

fn grid_placement_child_style_safe(style: &ComputedStyle) -> bool {
    style.has_cascade_provenance() && grid_placement_child_props_safe(style)
}

fn grid_placement_child_rect(
    child: &crate::style::StyledElement,
    columns: &[f32],
    rows: &[f32],
    col_cum: &[f32],
    row_cum: &[f32],
    gaps: (f32, f32),
) -> Option<[f32; 4]> {
    if !grid_placement_child_style_safe(&child.style) {
        return None;
    }
    let (cs, ce) = grid_placement_line_pair(&child.style, "grid-column", columns.len() + 1)?;
    let (rs, re) = grid_placement_line_pair(&child.style, "grid-row", rows.len() + 1)?;
    let x = col_cum[cs - 1];
    let y = row_cum[rs - 1];
    let width = col_cum[ce - 1] - x - gaps.0;
    let height = row_cum[re - 1] - y - gaps.1;
    (width > 0.0 && height > 0.0).then_some([x, y, width, height])
}

fn grid_placement_container_axes(style: &ComputedStyle) -> Option<(Vec<f32>, Vec<f32>, f32, f32)> {
    let width = style.get("width").and_then(grid_literal_px)?;
    let height = style.get("height").and_then(grid_literal_px)?;
    let column_gap = grid_axis_gap(style, "column-gap")?;
    let row_gap = grid_axis_gap(style, "row-gap")?;
    let (columns, _) =
        resolved_grid_tracks(style.get("grid-template-columns")?, Some(width), column_gap)?;
    let (rows, _) = resolved_grid_tracks(style.get("grid-template-rows")?, Some(height), row_gap)?;
    Some((columns, rows, column_gap, row_gap))
}

pub(crate) fn grid_placement_rects(element: &crate::style::StyledElement) -> Option<Vec<[f32; 4]>> {
    let normalized = proof_without_whitespace(element);
    let element = normalized.as_ref().unwrap_or(element);
    if !(2..=12).contains(&element.children.len()) {
        return None;
    }
    if !grid_placement_parent_style_safe(&element.style) {
        return None;
    }
    let (columns, rows, cg, rg) = grid_placement_container_axes(&element.style)?;
    let col_cum = grid_placement_cumulative(&columns, cg);
    let row_cum = grid_placement_cumulative(&rows, rg);
    let mut out = Vec::with_capacity(element.children.len());
    for node in &element.children {
        let child = match node {
            StyledNode::Element(child) => child,
            StyledNode::Text(_) => return None,
        };
        out.push(grid_placement_child_rect(
            child,
            &columns,
            &rows,
            &col_cum,
            &row_cum,
            (cg, rg),
        )?);
    }
    Some(out)
}

pub(crate) fn safe_grid_placement_parent(element: &crate::style::StyledElement) -> bool {
    grid_placement_rects(element).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focused_row_proof_rejects_nonquantized_parent_axes() {
        let row = certified_row();
        assert!(safe_multi_row_parent(&row));
        for axis in ["width", "height"] {
            let mut fractional = row.clone();
            fractional.style.set(axis, "0.1px".into());
            assert!(!safe_multi_row_parent(&fractional), "{axis}");
        }
    }

    #[test]
    fn percentage_translate_rejects_an_unproved_reference_box() {
        let style = styled(&[
            ("translate", "50% 0px"),
            ("width", "80px"),
            ("height", "40px"),
        ]);
        assert_eq!(individual_translate_px(&style), Some([40.0, 0.0]));
        let mut alternate_box = style;
        alternate_box.set("transform-box", "content-box".into());
        assert_eq!(individual_translate_px(&alternate_box), None);
    }

    #[test]
    fn literal_grid_tracks_need_a_definite_relative_axis_and_exact_units() {
        assert_eq!(
            resolved_grid_tracks("20px 1fr 1.5fr", Some(120.0), 0.0)
                .unwrap()
                .0,
            [20.0, 40.0, 60.0]
        );
        assert_eq!(
            resolved_grid_tracks("25% 75%", Some(80.0), 0.0).unwrap().0,
            [20.0, 60.0]
        );
        assert_eq!(
            resolved_grid_tracks("repeat(2, minmax(0, 1fr))", Some(100.0), 0.0)
                .unwrap()
                .0,
            [50.0, 50.0]
        );
        assert!(resolved_grid_tracks("minmax(10px, 1fr)", Some(100.0), 0.0).is_none());
        assert_eq!(
            resolved_grid_tracks("0.25fr 0.25fr", Some(100.0), 0.0)
                .unwrap()
                .0,
            [25.0, 25.0]
        );
        assert!(resolved_grid_tracks("1fr 2fr", None, 0.0).is_none());
        assert!(resolved_grid_tracks("25% 75%", None, 0.0).is_none());
        assert!(resolved_grid_tracks("1fr 2fr", Some(100.0), 0.0).is_none());
        assert!(resolved_grid_tracks("40.1px 59.9px", Some(100.0), 0.0).is_none());
    }

    #[test]
    fn grid_repeat_proof_has_strict_expansion_bounds() {
        assert_eq!(
            bounded_grid_track_tokens("20px repeat(2, 1fr 30px)").unwrap(),
            ["20px", "1fr", "30px", "1fr", "30px"]
        );
        assert_eq!(
            bounded_grid_track_tokens("repeat(64, 1fr)").unwrap().len(),
            64
        );
        for value in [
            "repeat(0, 1fr)",
            "repeat(65, 1fr)",
            "repeat(33, 1fr 2fr)",
            "repeat(2, repeat(2, 1fr))",
            "repeat(auto-fill, 20px)",
            "repeat(2,)",
            "repeat(2, 20px)\u{a0}",
        ] {
            assert!(bounded_grid_track_tokens(value).is_none(), "{value}");
        }
    }

    #[test]
    fn transform_admission_recognizes_identity_and_ignores_invalid_css() {
        for value in [
            "translateX(0px)",
            "translateX(2PX)",
            "perspective(1px)",
            "perspective(0)",
            "rotate(0.0)",
            "translateY(0)",
            "translateZ(2px)",
            "translate3d(0,0,2px)",
            "translate(2%,3px)",
            "scale(1)",
            "scaleX(1)",
            "scaleY(1)",
            "scaleZ(1)",
            "scale3d(1,1,1)",
            "rotate(0deg)",
            "rotateX(0)",
            "rotateY(1rad)",
            "rotateZ(1turn)",
            "rotate3d(0,0,1,2grad)",
            "skew(1deg,2deg)",
            "skewX(0)",
            "skewY(0)",
            "matrix(1,0,0,1,0,0)",
            "matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1)",
            "translateX(calc(10% + 2px)) scale(1)",
        ] {
            assert!(valid_transform(value), "{value}");
        }
        for value in [
            "",
            "none",
            "bogus(0)",
            "translateX (0px)",
            "translateZ(2%)",
            "perspective(-1px)",
            "perspective(2%)",
            "perspective(foo)",
            "translateX(foo)",
            "translateX(auto)",
            "translateX(2)",
            "translateX(0px) junk",
            "translateX(0px",
            "rotate(foo)",
            "rotate(1)",
            "scale(NaN)",
            "\u{a0}scale(calc(1 + 1))",
            "scale(calc(1 + 1))\x0b",
            "scale(1,2,3)",
            "matrix(1,0,0)",
        ] {
            assert!(!valid_transform(value), "{value}");
        }
    }

    fn styled(pairs: &[(&str, &str)]) -> ComputedStyle {
        ComputedStyle::from_pairs(pairs.iter().copied())
    }

    fn element(style: ComputedStyle, children: Vec<StyledNode>) -> StyledNode {
        StyledNode::Element(crate::style::StyledElement {
            tag: crate::Tag::Html("div".into()),
            attrs: vec![],
            style,
            children,
            source: None,
        })
    }

    fn cascaded(css: &str) -> ComputedStyle {
        let declarations = crate::style::parse_declarations(css)
            .into_iter()
            .enumerate()
            .map(|(order, declaration)| crate::style::MatchedDeclaration {
                declaration,
                origin: crate::style::CascadeOrigin::Author,
                scope_depth: 0,
                inline: false,
                specificity: (0, 0, 1),
                order,
            })
            .collect::<Vec<_>>();
        crate::style::resolve_matched_style(&ComputedStyle::default(), &declarations)
    }

    #[test]
    fn individual_translation_resolves_known_axes_and_rejects_unproved_boxes() {
        let style = |translate| {
            styled(&[
                ("translate", translate),
                ("width", "80px"),
                ("height", "40px"),
            ])
        };
        assert_eq!(
            individual_translate_px(&style("-25% 50%")),
            Some([-20.0, 20.0])
        );
        assert_eq!(individual_translate_px(&style("12px")), Some([12.0, 0.0]));
        assert_eq!(
            individual_translate_px(&style("1000000px -1000000px")),
            Some([1_000_000.0, -1_000_000.0])
        );
        for translate in [
            "1000001px",
            "1px 2px 3px",
            "1px\u{a0}",
            "calc(1px + 1px)",
            "2em",
            "1. px",
        ] {
            assert_eq!(
                individual_translate_px(&style(translate)),
                None,
                "{translate}"
            );
        }
        for (property, value) in [
            ("width", "auto"),
            ("width", "10%"),
            ("width", "0.1px"),
            ("width", "1000001px"),
            ("transform-box", "border-box"),
        ] {
            let mut pairs = vec![("translate", "50%"), ("width", "80px"), ("height", "40px")];
            pairs.retain(|(name, _)| *name != property);
            pairs.push((property, value));
            assert_eq!(
                individual_translate_px(&styled(&pairs)),
                None,
                "{property}: {value}"
            );
        }
        assert_eq!(
            individual_translate_px(&styled(&[("translate", "50% 50%"), ("width", "80px")])),
            None
        );
        assert_eq!(
            individual_translate_px(&styled(&[("translate", "1px"), ("rotate", "90deg")])),
            None
        );
        assert_eq!(
            individual_translate_px(&styled(&[
                ("translate", "1px"),
                ("rotate", "0deg"),
                ("scale", "1 1")
            ])),
            Some([1.0, 0.0])
        );
    }

    #[test]
    fn individual_rotate_and_scale_keep_exact_proof_boundaries() {
        let rotation =
            |rotate| styled(&[("rotate", rotate), ("width", "80px"), ("height", "40px")]);
        let quarter = individual_rotate(&rotation("90deg")).unwrap();
        for (actual, expected) in quarter.into_iter().zip([0.0, 1.0, -1.0, 0.0]) {
            assert!((actual - expected).abs() < 1e-12);
        }
        for rotate in [
            "90.deg",
            "90deg\u{a0}",
            "45deg",
            "450deg",
            "1.570796rad",
            "NaNdeg",
        ] {
            assert_eq!(individual_rotate(&rotation(rotate)), None, "{rotate}");
        }
        for (property, value) in [
            ("width", "4097px"),
            ("height", "0.1px"),
            ("width", "50%"),
            ("scale", "2"),
            ("transform-origin", "center"),
        ] {
            let mut pairs = vec![("rotate", "90deg"), ("width", "80px"), ("height", "40px")];
            pairs.retain(|(name, _)| *name != property);
            pairs.push((property, value));
            assert_eq!(
                individual_rotate(&styled(&pairs)),
                None,
                "{property}: {value}"
            );
        }
        let scale = |scale| styled(&[("scale", scale), ("width", "80px"), ("height", "40px")]);
        assert_eq!(individual_scale(&scale("-0.125 8")), Some([-0.125, 8.0]));
        assert_eq!(individual_scale(&scale("2")), Some([2.0, 2.0]));
        for value in [
            "", "2.", "2.e0", "NaN", "0", "0.124", "8.01", "1 2 3", "1\u{a0}",
        ] {
            assert_eq!(individual_scale(&scale(value)), None, "{value}");
        }
        for (property, value) in [
            ("width", "1000001px"),
            ("height", "0.1px"),
            ("height", "50%"),
            ("translate", "1px"),
            ("transform-box", "border-box"),
        ] {
            let mut pairs = vec![("scale", "2"), ("width", "80px"), ("height", "40px")];
            pairs.retain(|(name, _)| *name != property);
            pairs.push((property, value));
            assert_eq!(
                individual_scale(&styled(&pairs)),
                None,
                "{property}: {value}"
            );
        }
    }

    #[test]
    fn certificate_work_limits_reject_broad_and_deep_input() {
        let text = StyledNode::Text(" ".into());
        let at_limit = vec![text.clone(); 4096];
        assert!(will_change_certificates(&at_limit, &[]).is_some());
        assert!(grid_certificates(&at_limit, &[]).is_some());
        let over_limit = vec![text.clone(); 4097];
        assert!(will_change_certificates(&over_limit, &[]).is_none());
        assert!(grid_certificates(&over_limit, &[]).is_none());
        let over_children = [element(ComputedStyle::default(), vec![text; 4096])];
        assert!(will_change_certificates(&over_children, &[]).is_none());
        assert!(grid_certificates(&over_children, &[]).is_none());
        let extra_ids = vec![
            SourceIdentity {
                id: SourceId(1),
                path: vec![0]
            };
            4097
        ];
        assert!(will_change_certificates(&[], &extra_ids).is_none());
        assert!(grid_certificates(&[], &extra_ids).is_none());

        let mut tree = element(ComputedStyle::default(), vec![]);
        for _ in 1..260 {
            tree = element(ComputedStyle::default(), vec![tree]);
        }
        let ids = (1..=260)
            .map(|depth| SourceIdentity {
                id: SourceId(depth),
                path: vec![0; depth as usize],
            })
            .collect::<Vec<_>>();
        assert!(will_change_certificates(&[tree.clone()], &ids).is_none());
        assert!(grid_certificates(&[tree], &ids).is_none());
    }

    #[test]
    fn owner_certificates_bind_identity_and_reject_incomplete_or_unsafe_ancestry() {
        let owner_style = cascaded("display:block;width:80px;height:40px;will-change:transform");
        assert!(supported_will_change_owner(
            &owner_style,
            Display::Block,
            false
        ));
        let owner = element(owner_style, vec![]);
        let owner_id = SourceIdentity {
            id: SourceId(2),
            path: vec![0],
        };
        let certificates =
            will_change_certificates(std::slice::from_ref(&owner), &[owner_id]).unwrap();
        assert_eq!(certificates[&SourceId(2)].chain.len(), 1);
        assert!(will_change_certificates(std::slice::from_ref(&owner), &[]).is_none());
        let nested_id = SourceIdentity {
            id: SourceId(2),
            path: vec![0, 0],
        };
        let parent_id = SourceIdentity {
            id: SourceId(1),
            path: vec![0],
        };
        let safe_parent = element(cascaded("display:block"), vec![owner.clone()]);
        let valid = will_change_certificates(
            std::slice::from_ref(&safe_parent),
            &[parent_id.clone(), nested_id.clone()],
        )
        .unwrap();
        assert_eq!(
            valid[&SourceId(2)]
                .chain
                .iter()
                .map(|(id, _)| *id)
                .collect::<Vec<_>>(),
            [SourceId(1), SourceId(2)]
        );
        assert!(
            will_change_certificates(&[safe_parent], std::slice::from_ref(&nested_id)).is_none()
        );
        let unsafe_parent = element(cascaded("display:block;overflow:hidden"), vec![owner]);
        assert!(will_change_certificates(&[unsafe_parent], &[parent_id, nested_id]).is_none());
    }

    #[test]
    fn containing_block_admission_excludes_depth_and_unproved_insets() {
        assert!(planar_static_style(&ComputedStyle::default()));
        assert!(planar_static_style(&styled(&[("perspective", "none")])));
        assert!(!planar_static_style(&styled(&[("perspective", "100px")])));
        assert!(!planar_static_style(&styled(&[(
            "transform-style",
            "preserve-3d"
        )])));
        assert!(!planar_static_style(&styled(&[(
            "transform",
            "translate3d(0,0,1px)"
        )])));
        assert!(planar_static_style(&styled(&[(
            "transform",
            "translate3d(2px,3px,0px)"
        )])));
        assert!(!individual_identity_value("translate", ""));
        assert!(!individual_identity_value("unknown", "0"));
        assert!(individual_identity_value("translate", "0% 0px"));
        assert!(relative_inline_insets_safe(&styled(&[
            ("position", "relative"),
            ("left", "auto")
        ])));
        assert!(!relative_inline_insets_safe(&styled(&[
            ("position", "relative"),
            ("left", "1.px")
        ])));
        assert!(safe_multi_row_ancestor(&styled(&[("left", "auto")])));
        assert!(!safe_multi_row_ancestor(&styled(&[("left", "1px\u{a0}")])));
        for transform in [None, Some("broken"), Some("translate(1px,2px) scale(2)")] {
            let pairs = transform
                .map(|value| vec![("transform", value)])
                .unwrap_or_default();
            assert!(!safe_column_translate(&styled(&pairs)));
            assert!(!multi_row_aligned_translate(&styled(&pairs)));
        }
        assert!(safe_column_translate(&styled(&[(
            "transform",
            "translate(1px,-2px)"
        )])));
        assert!(multi_row_aligned_translate(&styled(&[(
            "transform",
            "translate(1px,-2px)"
        )])));
        assert!(!finite_css_signed_length("2px\u{a0}", false));
        assert!(!finite_css_number("2.px", true));
        assert!(!valid_function("translate", "2px\u{a0}"));
    }

    #[test]
    fn grid_track_proof_rejects_bad_suffixes_and_negative_free_space() {
        assert_eq!(
            resolved_grid_tracks("20px 1fr", Some(80.0), 0.0).unwrap().0,
            [20.0, 60.0]
        );
        for value in [
            "repeat(2, 1fr)junk",
            "minmax(0, 1fr)junk",
            "minmax(0, 20px)",
        ] {
            assert!(
                resolved_grid_tracks(value, Some(80.0), 0.0).is_none(),
                "{value}"
            );
        }
        assert!(resolved_grid_tracks("100px 1fr", Some(80.0), 0.0).is_none());
        assert!(bounded_grid_track_tokens(&vec!["1px"; 65].join(" ")).is_none());
    }

    fn styled_box(css: &str, children: Vec<StyledNode>) -> crate::style::StyledElement {
        crate::style::StyledElement {
            tag: crate::Tag::Html("div".into()),
            attrs: vec![],
            style: cascaded(css),
            children,
            source: None,
        }
    }

    fn identify_sources(nodes: &mut [StyledNode]) -> Vec<SourceIdentity> {
        fn walk(nodes: &mut [StyledNode], parent: &[usize], ids: &mut Vec<SourceIdentity>) {
            for (index, node) in nodes.iter_mut().enumerate() {
                let mut path = parent.to_vec();
                path.push(index);
                if let StyledNode::Element(element) = node {
                    let raw = ids.len() as u32 + 1;
                    element.source = Some(turbo_dom::Handle::from_raw(raw));
                    ids.push(SourceIdentity {
                        id: SourceId(u64::from(raw)),
                        path: path.clone(),
                    });
                    walk(&mut element.children, &path, ids);
                }
            }
        }
        let mut ids = Vec::new();
        walk(nodes, &[], &mut ids);
        ids
    }

    fn certified_row() -> crate::style::StyledElement {
        let fixed = StyledNode::Element(styled_box(
            "display:block;position:fixed;left:0px;top:0px;width:10px;height:10px",
            vec![],
        ));
        let owner = StyledNode::Element(styled_box(
            "display:block;width:80px;height:40px;transform:translate(1px,2px)",
            vec![fixed],
        ));
        let leaf = StyledNode::Element(styled_box("display:block;width:10px;height:10px", vec![]));
        let sibling = StyledNode::Element(styled_box(
            "display:block;width:80px;height:40px",
            vec![leaf],
        ));
        styled_box("display:flex;width:160px;height:40px", vec![owner, sibling])
    }

    #[test]
    fn grid_certificates_bind_each_sibling_and_fixed_descendant_to_its_source() {
        let row = certified_row();
        assert!(safe_multi_row_parent(&row));
        let mut nodes = [StyledNode::Element(row)];
        let ids = identify_sources(&mut nodes);
        let valid = grid_certificates(&nodes, &ids).unwrap();
        assert_eq!(valid.len(), 4);
        // Every certified child retains both the parent and sibling styles.
        assert_eq!(valid[&SourceId(2)].chain.len(), 2);
        assert_eq!(valid[&SourceId(3)].chain.len(), 3);
        assert_eq!(valid[&SourceId(2)].siblings.len(), 3);
        for path in [vec![0, 0], vec![0, 1, 0], vec![0, 0, 0]] {
            let mut changed = nodes.clone();
            let mut current = &mut changed[0];
            for &index in &path[1..] {
                let StyledNode::Element(element) = current else {
                    unreachable!()
                };
                current = &mut element.children[index];
            }
            let StyledNode::Element(element) = current else {
                unreachable!()
            };
            element.source = Some(turbo_dom::Handle::from_raw(999));
            assert!(grid_certificates(&changed, &ids).is_none(), "{path:?}");
        }
    }

    #[test]
    fn row_certificates_refuse_unproved_outer_flow_and_clipped_ancestry() {
        let row = certified_row();
        assert!(safe_multi_row_parent(&row));
        for (ancestor, accepted) in [
            ("display:block", true),
            ("display:block;overflow:hidden", false),
            ("display:block;position:sticky", false),
        ] {
            let mut nodes = [element(
                cascaded(ancestor),
                vec![StyledNode::Element(row.clone())],
            )];
            let ids = identify_sources(&mut nodes);
            let result = grid_certificates(&nodes, &ids);
            assert_eq!(result.is_some(), accepted, "{ancestor}");
            if let Some(certificates) = result {
                assert_eq!(certificates.len(), 4);
                assert_eq!(certificates[&ids[2].id].chain.len(), 3);
            }
        }
        // A second visible root leaves the row's outer flow unproved.
        let mut nodes = [
            StyledNode::Element(row),
            element(cascaded("display:block;height:10px"), vec![]),
        ];
        let ids = identify_sources(&mut nodes);
        assert!(grid_certificates(&nodes, &ids).is_none());
    }

    #[test]
    fn certificate_budget_counts_owner_and_descendant_proof_copies() {
        let mut owner = element(
            cascaded("display:block;width:80px;height:40px;will-change:transform"),
            vec![],
        );
        for _ in 1..256 {
            owner = element(cascaded("display:block"), vec![owner]);
        }
        let mut nodes = [owner];
        let ids = identify_sources(&mut nodes);
        assert!(will_change_certificates(&nodes, &ids).is_none());
        for depth in [255, 256] {
            let mut row = StyledNode::Element(certified_row());
            for _ in 1..depth {
                row = element(cascaded("display:block"), vec![row]);
            }
            let mut nodes = [row];
            let ids = identify_sources(&mut nodes);
            assert!(grid_certificates(&nodes, &ids).is_none(), "depth {depth}");
        }
    }

    #[test]
    fn percentage_row_basis_uses_definite_inner_width_before_gap_distribution() {
        let a = StyledNode::Element(styled_box("width:40px;height:20px;flex-basis:25%", vec![]));
        let b = StyledNode::Element(styled_box("width:40px;height:20px;flex-basis:50%", vec![]));
        let row = styled_box("display:flex;width:100px;column-gap:20px", vec![a, b]);
        // The 80px distributable space excludes the gap. Percentage bases do not.
        assert_eq!(
            literal_flex_widths(&row, 80.0, &[(40.0, 20.0); 2]),
            Some(vec![25.0, 50.0])
        );
    }

    #[test]
    fn percentage_row_basis_axis_rejects_lost_literal_precision() {
        for (text, expected) in [
            ("100px", Some(100.0)),
            (" 100PX ", None),
            ("0", Some(0.0)),
            ("1e2px", Some(100.0)),
            ("99.999999999999px", None),
            ("100.000000000001px", None),
            ("1e-100px", None),
            ("100%", None),
            ("auto", None),
        ] {
            assert_eq!(percentage_row_axis(text), expected, "{text}");
        }
    }

    #[test]
    fn percentage_row_basis_requires_literal_exact_bounded_definite_axis() {
        for (value, width, expected) in [
            ("25%", Some(100.0), Some(25.0)),
            ("25%", Some(1.0 / 64.0), None),
            ("150%", Some(80.0), Some(120.0)),
            ("12.5%", Some(128.0), Some(16.0)),
            ("100%", Some(1_000_000.0), Some(1_000_000.0)),
            ("50%", Some(0.0), Some(0.0)),
            ("25%", None, None),
            ("25%\u{b}", Some(100.0), None),
            ("10px", Some(100.0), None),
            ("wat", Some(100.0), None),
            ("-25%", Some(100.0), None),
            ("200%", Some(1_000_000.0), None),
            ("33.333%", Some(100.0), None),
            ("24.999999999999%", Some(100.0), None),
            ("0.1%", Some(1000.0), None),
            ("300%", Some(100_000.0 + 1.0 / 64.0), None),
        ] {
            assert_eq!(
                percentage_row_basis(value, width),
                expected,
                "{value}: {width:?}"
            );
        }
        let mut row = styled_box(
            "display:flex;width:100px",
            vec![
                StyledNode::Element(styled_box("width:40px;height:20px;flex-basis:50%", vec![])),
                StyledNode::Element(styled_box("width:40px;height:20px;flex-basis:50%", vec![])),
            ],
        );
        assert_eq!(
            literal_flex_widths(&row, 80.0, &[(40.0, 20.0); 2]),
            Some(vec![40.0, 40.0])
        );
        row.style.remove("width");
        assert_eq!(literal_flex_widths(&row, 80.0, &[(40.0, 20.0); 2]), None);
    }

    #[test]
    fn literal_flex_allocation_rejects_unproved_factors_and_basis() {
        let a = StyledNode::Element(styled_box("width:20px;height:10px", vec![]));
        let b = StyledNode::Element(styled_box("width:40px;height:10px", vec![]));
        let row = styled_box("display:flex", vec![a, b]);
        let sizes = [(20.0, 10.0), (40.0, 10.0)];
        assert_eq!(
            literal_flex_widths(&row, 60.0, &sizes),
            Some(vec![20.0, 40.0])
        );
        assert_eq!(
            literal_flex_widths(&row, 30.0, &sizes),
            Some(vec![10.0, 20.0])
        );
        for (property, value) in [
            ("-internal-column-flex-variable", "1"),
            ("flex-grow", "-1"),
            ("flex-basis", "10%"),
            ("flex-basis", "0.1px"),
            ("flex-basis", "1000001px"),
        ] {
            let mut bad = row.clone();
            let StyledNode::Element(child) = &mut bad.children[0] else {
                unreachable!()
            };
            child.style.set(property, value.into());
            assert_eq!(
                literal_flex_widths(&bad, 60.0, &sizes),
                None,
                "{property}: {value}"
            );
        }
        let mut in_flow = row.clone();
        let StyledNode::Element(child) = &mut in_flow.children[0] else {
            unreachable!()
        };
        child
            .children
            .push(StyledNode::Element(styled_box("height:10px", vec![])));
        assert_eq!(literal_flex_widths(&in_flow, 60.0, &sizes), None);
        let mut text = row;
        text.children[0] = StyledNode::Text("flow".into());
        assert_eq!(literal_flex_widths(&text, 60.0, &sizes), None);
    }

    #[test]
    fn column_auto_height_proof_uses_gap_and_rejects_oversized_sums() {
        let mut column = certified_row();
        column.style.set("width", "80px".into());
        column.style.set("height", "auto".into());
        column.style.set("flex-direction", "column".into());
        // Column proof permits only out-of-flow descendants.
        let StyledNode::Element(sibling) = &mut column.children[1] else {
            unreachable!()
        };
        sibling.children.clear();
        column.style.set("row-gap", "10px".into());
        assert!(safe_multi_column_parent(&column));
        let mut invalid_gap = column.clone();
        invalid_gap.style.set("row-gap", "10%".into());
        assert!(!safe_multi_column_parent(&invalid_gap));
        let mut invalid_transform = column.clone();
        invalid_transform
            .style
            .set("transform", "rotate(10deg)".into());
        assert!(!safe_multi_column_parent(&invalid_transform));
        let mut overflow = column.clone();
        for child in &mut overflow.children {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("height", "600000px".into());
        }
        assert!(!safe_multi_column_parent(&overflow));
        let mut text = column;
        text.children[0] = StyledNode::Text("flow".into());
        assert!(!safe_multi_column_parent(&text));
    }

    #[test]
    fn auto_block_proof_ignores_hidden_nodes_and_rejects_sticky_descendants() {
        let fixed = StyledNode::Element(styled_box(
            "display:block;position:fixed;left:0px;top:0px;width:10px;height:10px",
            vec![],
        ));
        let hidden = StyledNode::Element(styled_box(
            "display:none",
            vec![StyledNode::Text("ignored".into())],
        ));
        let flow = StyledNode::Element(styled_box("display:block;height:10px", vec![]));
        let auto = styled_box(
            "display:block;transform:translate(1px,2px)",
            vec![hidden, flow, fixed],
        );
        assert!(supported_auto_direct(&auto));
        assert!(supported_auto_block_tree(&auto));
        let mut sticky = auto.clone();
        let StyledNode::Element(flow) = &mut sticky.children[1] else {
            unreachable!()
        };
        flow.style.set("position", "sticky".into());
        assert!(!supported_auto_block_tree(&sticky));
        for position in ["static", "relative", "absolute"] {
            let mut nested = auto.clone();
            let StyledNode::Element(flow) = &mut nested.children[1] else {
                unreachable!()
            };
            flow.style.set("position", position.into());
            assert!(supported_auto_block_tree(&nested));
        }
        assert!(complex_layout(
            &styled(&[("writing-mode", "vertical-rl")]),
            Display::Block
        ));
    }

    #[test]
    fn grid_axes_and_track_expansion_reject_non_element_content_and_hard_overflow() {
        let positioned = StyledNode::Element(styled_box(
            "position:fixed;left:25%;top:0px;width:50%;height:10px",
            vec![],
        ));
        let mut owner = styled_box(
            "display:block",
            vec![StyledNode::Text(" ".into()), positioned],
        );
        assert!(grid_child_axes_aligned(&owner, 80.0, 40.0));
        owner.children[0] = StyledNode::Text("in flow".into());
        assert!(!grid_child_axes_aligned(&owner, 80.0, 40.0));
        let tracks = "repeat(64, 1px) 2px";
        assert!(bounded_grid_track_tokens(tracks).is_none());
        assert!(!safe_multi_grid_rows(&styled_box(
            "display:grid;width:80px",
            vec![]
        )));
        assert!(inferred_grid_axis(&styled_box("width:10px", vec![]), "width", 80.0).is_none());
        assert!(inferred_grid_axis(&styled_box("width:bogus", vec![]), "width", 80.0).is_none());
        let mut grid = styled_box(
            "display:grid;width:80px",
            vec![StyledNode::Element(styled_box(
                "display:block;width:80px;height:10px;transform:translate(0px,0px)",
                vec![],
            ))],
        );
        for flow in ["column \u{a0}", "column bogus", "column column"] {
            grid.style.set("grid-auto-flow", flow.into());
            assert!(!safe_multi_grid_parent(&grid), "{flow}");
        }
    }

    fn wrapping_row() -> crate::style::StyledElement {
        let mut row = certified_row();
        row.style.set("width", "100px".into());
        row.style.set("height", "80px".into());
        row.style.set("flex-wrap", "wrap".into());
        let StyledNode::Element(sibling) = &mut row.children[1] else {
            unreachable!()
        };
        sibling.children.clear();
        row
    }

    #[test]
    fn wrapping_flex_proof_requires_measured_elements_and_literal_basis() {
        let row = wrapping_row();
        assert!(safe_wrapping_flex_parent(&row));
        let mut no_owner = row.clone();
        let StyledNode::Element(owner) = &mut no_owner.children[0] else {
            unreachable!()
        };
        owner.style.remove("transform");
        owner.children.clear();
        assert!(!safe_wrapping_flex_parent(&no_owner));
        for basis in ["10%", "5000px", "0.1px"] {
            let mut bad = row.clone();
            let StyledNode::Element(owner) = &mut bad.children[0] else {
                unreachable!()
            };
            owner.style.set("flex-basis", basis.into());
            assert!(!safe_wrapping_flex_parent(&bad), "{basis}");
        }
        let mut text = row.clone();
        text.children[1] = StyledNode::Text("flow".into());
        assert!(!safe_wrapping_flex_parent(&text));
        let mut transformed_parent = row.clone();
        transformed_parent
            .style
            .set("transform", "translate(0px,0px)".into());
        assert!(!safe_wrapping_flex_parent(&transformed_parent));
        let mut special_wrap = row;
        special_wrap.style.set("align-content", "flex-start".into());
        assert!(safe_wrap_profile(&special_wrap));
        for property in ["width", "height"] {
            let mut missing = special_wrap.clone();
            missing.style.remove(property);
            assert!(!safe_wrap_profile(&missing), "{property}");
        }
        let mut text = special_wrap.clone();
        text.children[1] = StyledNode::Text("flow".into());
        assert!(!safe_wrap_profile(&text));
        let mut missing_width = special_wrap.clone();
        let StyledNode::Element(child) = &mut missing_width.children[1] else {
            unreachable!()
        };
        child.style.remove("width");
        assert!(!safe_wrap_profile(&missing_width));
        let mut extra_fixed = special_wrap;
        let StyledNode::Element(owner) = &mut extra_fixed.children[0] else {
            unreachable!()
        };
        owner.children.push(owner.children[0].clone());
        assert!(!safe_wrap_profile(&extra_fixed));
    }

    #[test]
    fn wrapping_flex_admission_preserves_exact_line_and_item_offsets() {
        let mut row = wrapping_row();
        let third = row.children[1].clone();
        row.children.push(third);
        row.style.set("height", "123px".into());
        assert!(safe_wrapping_flex_parent(&row));
        row.style.set("height", "121px".into());
        assert!(!safe_wrapping_flex_parent(&row));
        let mut center = wrapping_row();
        center.style.set("align-content", "center".into());
        center.style.set("height", "80.03125px".into());
        assert!(safe_wrapping_flex_parent(&center));
        center.style.set("height", "80.015625px".into());
        assert!(!safe_wrapping_flex_parent(&center));
        let mut main = wrapping_row();
        main.style.set("justify-content", "center".into());
        main.style.set("width", "80.03125px".into());
        assert!(safe_wrapping_flex_parent(&main));
        main.style.set("width", "80.015625px".into());
        assert!(!safe_wrapping_flex_parent(&main));
        let mut overflow = wrapping_row();
        overflow.style.set("width", "60px".into());
        for child in &mut overflow.children {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("flex-shrink", "0".into());
        }
        assert!(safe_wrapping_flex_parent(&overflow));
        overflow.style.set("justify-content", "center".into());
        assert!(!safe_wrapping_flex_parent(&overflow));
        let mut reverse = wrapping_row();
        reverse.style.set("flex-wrap", "wrap-reverse".into());
        let StyledNode::Element(owner) = &mut reverse.children[0] else {
            unreachable!()
        };
        owner.style.set("align-self", "normal".into());
        assert!(safe_wrapping_flex_parent(&reverse));
    }

    #[test]
    fn row_profile_rejects_missing_sizes_and_unsupported_explicit_flex() {
        let row = certified_row();
        assert!(safe_multi_row_parent(&row));
        let mut auto_text = row.clone();
        auto_text.style.set("height", "auto".into());
        auto_text.children[1] = StyledNode::Text("flow".into());
        assert!(!safe_multi_row_parent(&auto_text));
        let mut text = row.clone();
        text.children[1] = StyledNode::Text("flow".into());
        assert!(!safe_multi_row_parent(&text));
        for property in ["width", "height"] {
            let mut missing = row.clone();
            let StyledNode::Element(child) = &mut missing.children[1] else {
                unreachable!()
            };
            child.style.set(property, "0px".into());
            assert!(!safe_multi_row_parent(&missing), "{property}");
        }
        let mut huge = row.clone();
        huge.style.set("height", "1000001px".into());
        assert!(!safe_multi_row_parent(&huge));
        let mut factors = row.clone();
        let StyledNode::Element(owner) = &mut factors.children[0] else {
            unreachable!()
        };
        owner.style.set("flex-grow", "-1".into());
        assert!(!safe_multi_row_parent(&factors));
        let mut wrap = wrapping_row();
        wrap.style.set("align-content", "flex-start".into());
        let StyledNode::Element(owner) = &mut wrap.children[0] else {
            unreachable!()
        };
        owner.style.set("flex-grow", "1".into());
        assert!(!safe_multi_row_parent(&wrap));
        let mut overflow = certified_row();
        let StyledNode::Element(sibling) = &mut overflow.children[1] else {
            unreachable!()
        };
        sibling.children.clear();
        for child in &mut overflow.children {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("flex-shrink", "0".into());
        }
        overflow.style.set("width", "100px".into());
        assert!(safe_multi_row_parent(&overflow));
        overflow.style.set("justify-content", "center".into());
        assert!(!safe_multi_row_parent(&overflow));
        assert_eq!(grid_literal_px("0"), None);
        assert_eq!(
            auto_min_leaves(&styled_box(
                "width:10px",
                vec![StyledNode::Text("flow".into())]
            )),
            None
        );
    }

    #[test]
    fn explicit_grid_tracks_reject_invalid_placement_and_unmeasured_children() {
        let mut grid = certified_row();
        grid.style = cascaded(
            "display:grid;width:160px;grid-template-columns:80px 80px;grid-template-rows:40px",
        );
        let StyledNode::Element(sibling) = &mut grid.children[1] else {
            unreachable!()
        };
        sibling.children.clear();
        assert!(safe_multi_grid_parent(&grid));
        for (property, value) in [
            ("column-gap", "0.1px"),
            ("gap", "0"),
            ("grid-auto-flow", "row bogus"),
            ("grid-auto-flow", "row row"),
        ] {
            let mut invalid = grid.clone();
            invalid.style.set(property, value.into());
            assert!(!safe_multi_grid_parent(&invalid), "{property}: {value}");
        }
        for (property, value) in [("width", "0%"), ("width", "bogus"), ("height", "bogus")] {
            let mut invalid = grid.clone();
            let StyledNode::Element(child) = &mut invalid.children[1] else {
                unreachable!()
            };
            child.style.set(property, value.into());
            assert!(
                !safe_multi_grid_parent(&invalid),
                "child {property}: {value}"
            );
        }
        let mut text = grid.clone();
        text.children[1] = StyledNode::Text("flow".into());
        assert!(!safe_multi_grid_parent(&text));
        let mut in_flow_text = grid.clone();
        let StyledNode::Element(child) = &mut in_flow_text.children[1] else {
            unreachable!()
        };
        child.children.push(StyledNode::Text("flow".into()));
        assert!(!safe_multi_grid_parent(&in_flow_text));
        let mut no_fixed = grid.clone();
        let StyledNode::Element(owner) = &mut no_fixed.children[0] else {
            unreachable!()
        };
        owner.children.clear();
        assert!(!safe_multi_grid_parent(&no_fixed));
        let mut automatic_row = grid.clone();
        automatic_row.style.remove("grid-template-rows");
        let StyledNode::Element(child) = &mut automatic_row.children[1] else {
            unreachable!()
        };
        child.style.set("height", "auto".into());
        child.children.push(StyledNode::Element(styled_box(
            "display:block;width:10px;height:10px",
            vec![],
        )));
        assert!(!safe_multi_grid_parent(&automatic_row));
        let mut bad_height = grid.clone();
        bad_height.style.remove("grid-template-rows");
        let StyledNode::Element(child) = &mut bad_height.children[1] else {
            unreachable!()
        };
        child.style.set("height", "bogus".into());
        assert!(!safe_multi_grid_parent(&bad_height));
        let mut column = grid.clone();
        column.style.set("grid-auto-flow", "column".into());
        column.style.set("transform", "rotate(10deg)".into());
        assert!(!safe_multi_grid_parent(&column));
        let mut column_text = grid;
        column_text.style.set("grid-auto-flow", "column".into());
        column_text.children[1] = StyledNode::Text("flow".into());
        assert!(!safe_multi_grid_parent(&column_text));
        assert!(!safe_single_grid_parent(&styled_box(
            "display:grid;width:80px;grid-template-columns:80px",
            vec![]
        )));
    }
    #[test]
    fn planar_compound_admission_finds_depth_neutral_functions_after_2d_prefix() {
        let transform = styled(&[("transform", "translate(1px,2px) translate3d(0px,0px,0px)")]);
        assert!(exact_planar_3d(&transform));
        assert!(exact_planar_3d(&styled(&[(
            "transform",
            "scale(1) rotateZ(90deg)"
        )])));
        assert!(!complex_layout(
            &styled(&[("writing-mode", "horizontal-tb")]),
            Display::Block
        ));
    }

    #[test]
    fn containing_block_proof_rejects_numeric_spellings_the_layout_parser_cannot_read() {
        let mut row = certified_row();
        let set_left = |element: &mut crate::style::StyledElement, value: &str| {
            let StyledNode::Element(owner) = &mut element.children[0] else {
                unreachable!()
            };
            let StyledNode::Element(fixed) = &mut owner.children[0] else {
                unreachable!()
            };
            fixed.style.set("left", value.into());
        };
        set_left(&mut row, "1e1px");
        assert!(safe_multi_row_parent(&row));
        set_left(&mut row, "1E1px");
        assert!(!safe_multi_row_parent(&row));
        let mut gap = certified_row();
        gap.style.set("column-gap", "1e1px".into());
        assert!(safe_multi_row_parent(&gap));
        gap.style.set("column-gap", "1E1px".into());
        assert!(!safe_multi_row_parent(&gap));
        let mut grid = certified_row();
        grid.style = cascaded(
            "display:grid;width:160px;grid-template-columns:80px 80px;grid-template-rows:40px",
        );
        let StyledNode::Element(sibling) = &mut grid.children[1] else {
            unreachable!()
        };
        sibling.children.clear();
        set_left(&mut grid, "1e1px");
        assert!(safe_multi_grid_parent(&grid));
        set_left(&mut grid, "1E1px");
        assert!(!safe_multi_grid_parent(&grid));
    }
    #[test]
    fn gap_row_proof_requires_quantized_parent_axes_and_fitting_auto_minima() {
        let row = certified_row();
        assert!(safe_multi_row_parent(&row));
        for (name, value) in [("width", "160.1px"), ("height", "40.1px")] {
            let mut unaligned = row.clone();
            unaligned.style.set(name, value.into());
            assert!(!safe_multi_row_parent(&unaligned), "{name}");
        }
        let mut squeezed = row;
        let StyledNode::Element(sibling) = &mut squeezed.children[1] else {
            unreachable!()
        };
        let StyledNode::Element(leaf) = &mut sibling.children[0] else {
            unreachable!()
        };
        leaf.style.set("width", "80px".into());
        squeezed.style.set("width", "80px".into());
        assert!(safe_multi_row_parent(&squeezed));
        squeezed.style.set("width", "40px".into());
        assert!(!safe_multi_row_parent(&squeezed));
    }

    #[test]
    fn gap_auto_min_keys_does_not_treat_percentage_gap_as_pixels() {
        let mut row = certified_row();
        row.style.set("width", "80px".into());
        let accepted = std::collections::HashSet::from([
            (SourceId(4), SourceId(1)),
            (SourceId(5), SourceId(4)),
        ]);
        for (gap, expected) in [("0px", vec![10.0]), ("10%", vec![])] {
            row.style.set("column-gap", gap.into());
            let mut nodes = [StyledNode::Element(row.clone())];
            let identities = identify_sources(&mut nodes);
            let (sources, _) =
                super::super::sources::prepare(&nodes, &identities, false, false).unwrap();
            let mut minima = std::collections::HashMap::new();
            auto_min_keys(&nodes, &sources, &accepted, &mut minima);
            assert_eq!(
                minima.values().copied().collect::<Vec<_>>(),
                expected,
                "{gap}"
            );
        }
    }
    #[test]
    fn wrapping_alignment_rejects_unresolved_padded_item_keyword() {
        let mut row = wrapping_row();
        assert!(safe_wrapping_flex_parent(&row));
        let StyledNode::Element(owner) = &mut row.children[0] else {
            unreachable!()
        };
        owner.style.set("align-self", " auto ".into());
        assert!(!safe_wrapping_flex_parent(&row));
        let StyledNode::Element(owner) = &mut row.children[0] else {
            unreachable!()
        };
        owner.style.set("align-self", "auto".into());
        assert!(safe_wrapping_flex_parent(&row));
    }
    #[test]
    fn fixed_guard_contract_counts_the_whole_forest_at_the_work_limit() {
        let branch = || {
            element(
                ComputedStyle::default(),
                vec![StyledNode::Text(" ".into()); 2047],
            )
        };
        let mut nodes = [branch(), branch()];
        // Two branches of 2048 nodes exhaust the shared work budget exactly.
        assert!(will_change_certificates(&nodes, &[]).is_some());
        assert!(grid_certificates(&nodes, &[]).is_some());
        let StyledNode::Element(second) = &mut nodes[1] else {
            unreachable!()
        };
        second.children.push(StyledNode::Text(" ".into()));
        assert!(will_change_certificates(&nodes, &[]).is_none());
        assert!(grid_certificates(&nodes, &[]).is_none());
    }

    #[test]
    fn fixed_guard_contract_zero_reference_boxes_and_nonliteral_axes() {
        for zero in ["0", "0px", "-0px", "+0px"] {
            let mut style = styled(&[("width", zero), ("height", zero), ("translate", "50% 25%")]);
            assert_eq!(individual_translate_px(&style), Some([0.0, 0.0]), "{zero}");
            style.remove("translate");
            style.set("rotate", "90deg".into());
            assert!(individual_rotate(&style).is_some(), "{zero}");
            style.remove("rotate");
            style.set("scale", "2".into());
            assert_eq!(individual_scale(&style), Some([2.0, 2.0]), "{zero}");
        }
        for axis in ["50%", "auto", "1em", "calc(1px + 1px)", "-1px", "NaNpx"] {
            let mut style = styled(&[("width", axis), ("height", "40px"), ("translate", "50%")]);
            assert_eq!(individual_translate_px(&style), None, "{axis}");
            style.remove("translate");
            style.set("rotate", "90deg".into());
            assert_eq!(individual_rotate(&style), None, "{axis}");
            style.remove("rotate");
            style.set("scale", "2".into());
            assert_eq!(individual_scale(&style), None, "{axis}");
        }
    }

    #[test]
    fn fixed_guard_contract_whitespace_keeps_source_paths_but_text_revokes_proof() {
        let mut row = certified_row();
        row.children.insert(0, StyledNode::Text(" ".into()));
        let StyledNode::Element(owner) = &mut row.children[1] else {
            unreachable!()
        };
        owner.children.insert(0, StyledNode::Text("\n".into()));
        let mut nodes = [StyledNode::Element(row)];
        let ids = identify_sources(&mut nodes);
        assert_eq!(ids[1].path, [0, 1]);
        assert_eq!(ids[2].path, [0, 1, 1]);
        let certificates = grid_certificates(&nodes, &ids).unwrap();
        assert_eq!(certificates.len(), 4);
        assert_eq!(certificates[&ids[2].id].chain.last().unwrap().0, ids[2].id);
        let StyledNode::Element(row) = &mut nodes[0] else {
            unreachable!()
        };
        let StyledNode::Element(owner) = &mut row.children[1] else {
            unreachable!()
        };
        owner.children[0] = StyledNode::Text("visible text".into());
        assert!(!safe_multi_row_parent(row));
        assert!(grid_certificates(&nodes, &ids).unwrap().is_empty());
    }
    #[test]
    fn inferred_grid_percentage_must_resolve_at_the_actual_track_size() {
        let fixed = StyledNode::Element(styled_box(
            "display:block;position:fixed;left:0px;top:0px;width:10px;height:10px",
            vec![],
        ));
        let mut owner = styled_box(
            "display:block;width:100%;height:40px;transform:translate(1px,2px)",
            vec![fixed],
        );
        let mut grid = styled_box(
            "display:grid;width:4096px;grid-template-columns:4096px",
            vec![StyledNode::Element(owner.clone())],
        );
        assert!(safe_single_grid_parent(&grid));
        owner
            .style
            .set("width", "1000000000000000000000000000000000000%".into());
        assert!(safe_inferred_grid_item(&owner));
        assert!(relative_grid_width(&owner, 1.0).is_some());
        assert_eq!(relative_grid_width(&owner, 4096.0), None);
        grid.children[0] = StyledNode::Element(owner);
        assert!(!safe_single_grid_parent(&grid));
    }
    #[test]
    fn row_normalization_budget_does_not_hide_unpruned_owner_whitespace() {
        for (spaces, accepted) in [(4087, true), (4090, false)] {
            let mut row = certified_row();
            let StyledNode::Element(owner) = &mut row.children[0] else {
                unreachable!()
            };
            owner
                .children
                .extend(vec![StyledNode::Text(" ".into()); spaces]);
            // The child fits its own pruning budget in both cases.
            assert!(safe_grid_item(owner));
            // Only the smaller whole row fits its separate pruning budget.
            assert_eq!(proof_without_whitespace(&row).is_some(), accepted);
            assert_eq!(safe_multi_row_parent(&row), accepted, "{spaces}");
        }
    }
    #[test]
    fn frozen_flex_minima_reject_a_rounded_sum_over_the_available_width() {
        for (parent_width, owner_width, accepted) in
            [(30, 281, false), (31, 281, true), (30, 280, true)]
        {
            let mut row = certified_row();
            row.style.set("width", format!("{parent_width}px"));
            let StyledNode::Element(owner) = &mut row.children[0] else {
                unreachable!()
            };
            owner.style.set("width", format!("{owner_width}px"));
            // The sibling freezes at its 10px automatic minimum.
            assert_eq!(
                safe_multi_row_parent(&row),
                accepted,
                "parent {parent_width}, owner {owner_width}"
            );
        }
    }
    #[test]
    fn individual_reference_boxes_keep_transform_and_quantization_guards() {
        let base = styled(&[("width", "40px"), ("height", "20px"), ("rotate", "90deg")]);
        assert!(individual_rotate(&base).is_some());
        for (name, value) in [
            ("width", "4096.015625px"),
            ("height", "20.1px"),
            ("width", "50%"),
            ("height", "auto"),
            ("translate", "1px"),
            ("scale", "2"),
            ("rotate", "90.deg"),
            ("rotate", "45deg"),
            ("rotate", "450deg"),
            ("rotate", "NaNdeg"),
        ] {
            let mut invalid = base.clone();
            invalid.set(name, value.into());
            assert_eq!(individual_rotate(&invalid), None, "{name}: {value}");
        }
        let scale = styled(&[
            ("width", "0px"),
            ("height", "1000000px"),
            ("scale", "-2 0.125"),
        ]);
        assert_eq!(individual_scale(&scale), Some([-2.0, 0.125]));
        for value in ["0", "0.124", "8.01", "1 2 3", "1.", "NaN", ""] {
            let mut invalid = scale.clone();
            invalid.set("scale", value.into());
            assert_eq!(individual_scale(&invalid), None, "{value}");
        }
    }

    #[test]
    fn auto_direct_flow_retains_encounter_order_and_explicit_top_rules() {
        let flow = || StyledNode::Element(styled_box("display:block;height:10px", vec![]));
        let fixed = |top: &str| {
            StyledNode::Element(styled_box(
                &format!("display:block;position:fixed;{top}"),
                vec![],
            ))
        };
        let owner = |children| styled_box("display:block;transform:translate(1px,2px)", children);
        assert!(supported_auto_direct(&owner(vec![flow(), fixed("")])));
        assert!(!supported_auto_direct(&owner(vec![fixed(""), flow()])));
        assert!(supported_auto_direct(&owner(vec![
            fixed("top:0px"),
            flow()
        ])));
        assert!(supported_auto_direct(&owner(vec![
            fixed("top:10%"),
            flow()
        ])));
        assert!(!supported_auto_direct(&owner(vec![
            fixed("top:auto"),
            flow()
        ])));
        assert!(supported_auto_direct(&owner(vec![
            StyledNode::Element(styled_box("display:none", vec![])),
            flow(),
        ])));
        assert!(!supported_auto_direct(&owner(vec![StyledNode::Text(
            "flow".into()
        )])));
        assert!(!supported_auto_direct(&owner(vec![StyledNode::Element(
            styled_box("display:block;position:absolute;height:10px", vec![])
        )])));
    }

    #[test]
    fn will_change_owner_phases_preserve_each_style_rejection() {
        let owner = cascaded("display:block;width:40px;height:20px;will-change:transform");
        assert!(supported_will_change_owner(&owner, Display::Block, false));
        assert!(!supported_will_change_owner(&owner, Display::Block, true));
        assert!(!supported_will_change_owner(&owner, Display::Inline, false));
        for (name, value) in [
            ("position", "fixed"),
            ("float", "left"),
            ("width", "auto"),
            ("min-height", "0px"),
            ("margin-left", "0px"),
            ("padding", "0px"),
            ("border", "none"),
            ("overflow", "scroll"),
            ("overflow-x", "visible"),
            ("transform", "translate(1px,2px)"),
            ("filter", "blur(1px)"),
            ("writing-mode", "vertical-rl"),
            ("direction", "rtl"),
            ("zoom", "2"),
            ("transform-style", "preserve-3d"),
            ("-internal-will-change-owner-uncertain", "1"),
        ] {
            let mut invalid = owner.clone();
            invalid.set(name, value.into());
            assert!(
                !supported_will_change_owner(&invalid, Display::Block, false),
                "{name}"
            );
        }
        let mut relative = owner;
        relative.set("position", "relative".into());
        relative.set("left", "1.015625px".into());
        assert!(supported_will_change_owner(
            &relative,
            Display::Block,
            false
        ));
        relative.set("left", "1.01px".into());
        assert!(!supported_will_change_owner(
            &relative,
            Display::Block,
            false
        ));
    }
    #[test]
    fn grid_track_proof_keeps_repeat_and_flexible_axis_limits() {
        assert_eq!(
            resolved_grid_tracks("repeat(2, 20px)", None, 0.0),
            Some((vec![20.0, 20.0], false))
        );
        assert_eq!(
            resolved_grid_tracks("20px minmax(0px,1fr)", Some(60.0), 0.0),
            Some((vec![20.0, 40.0], true))
        );
        assert_eq!(
            resolved_grid_tracks("50% 1fr", Some(80.0), 0.0),
            Some((vec![40.0, 40.0], true))
        );
        for spec in [
            "repeat(0,20px)",
            "repeat(65,20px)",
            "repeat(2,repeat(2,10px))",
            "minmax(1px,1fr)",
            "minmax(0px,20px)",
            "1.1px",
            "",
        ] {
            assert_eq!(resolved_grid_tracks(spec, Some(40.0), 0.0), None, "{spec}");
        }
        assert_eq!(resolved_grid_tracks("1fr", None, 0.0), None);
        assert_eq!(resolved_grid_tracks("50px 1fr", Some(40.0), 0.0), None);
    }
    #[test]
    fn certificate_child_admission_preserves_exact_budgets() {
        let mut units = MAX_ANCESTRY_UNITS - 2;
        assert_eq!(admit_certificate_children(2, 1, 0, 1, &mut units), Some(()));
        assert_eq!(units, MAX_ANCESTRY_UNITS);
        assert_eq!(admit_certificate_children(1, 1, 0, 1, &mut units), None);
        let mut units = 0;
        assert_eq!(
            admit_certificate_children(2, MAX_NODES - 1, 0, 1, &mut units),
            None
        );
        assert_eq!(units, 0);
    }

    #[test]
    fn certificate_identity_requires_matching_live_source_at_path() {
        let mut nodes = [StyledNode::Element(certified_row())];
        let identities = identify_sources(&mut nodes);
        let ids: CertificateIds = identities
            .iter()
            .map(|id| (id.path.as_slice(), id.id))
            .collect();
        let StyledNode::Element(root) = &nodes[0] else {
            panic!("expected root")
        };
        assert_eq!(
            certificate_identity(root, &[0], &ids),
            Some(identities[0].id)
        );
        assert_eq!(certificate_identity(root, &[0, 0], &ids), None);
        assert_eq!(certificate_identity(root, &[99], &ids), None);
    }
    #[test]
    fn reachable_coverage_ancestor_proofs_reject_uncertainty_and_nonzero_edges() {
        assert!(safe_multi_row_ancestor(&styled(&[])));
        for (name, value) in [
            ("-internal-grid-owner-uncertain", "1"),
            ("-internal-relative-inset-variable", "1"),
            ("transform", "translate(0px,0px)"),
            ("opacity", "0.5"),
            ("left", "4097px"),
            ("top", "0.01px"),
            ("margin-left", "1px"),
            ("padding-top", "1px"),
            ("border-left-width", "1px"),
        ] {
            assert!(
                !safe_multi_row_ancestor(&styled(&[(name, value)])),
                "{name}"
            );
        }
        assert!(safe_multi_row_ancestor(&styled(&[("left", "0.015625px")])));
    }

    #[test]
    fn reachable_coverage_translations_require_literal_aligned_bounded_axes() {
        assert!(multi_row_aligned_translate(&styled(&[(
            "transform",
            "translate(1px,0px)"
        )])));
        assert!(!multi_row_aligned_translate(&styled(&[])));
        for value in [
            "scale(1)",
            "translate(1px,0px) scale(1)",
            "translate(4097px,0px)",
            "translate(0.01px,0px)",
            "translate(1em,0px)",
        ] {
            assert!(
                !multi_row_aligned_translate(&styled(&[("transform", value)])),
                "{value}"
            );
        }
    }

    #[test]
    fn reachable_coverage_column_insets_distinguish_auto_grid_and_variable_values() {
        assert!(column_parent_insets_safe(&styled(&[])));
        for value in ["auto", "0px", "0.015625px", "1000000px"] {
            assert!(
                column_parent_insets_safe(&styled(&[("position", "relative"), ("left", value)])),
                "{value}"
            );
        }
        for value in ["1%", "0.01px", "1000001px", "1e40px", "0px\u{b}"] {
            assert!(
                !column_parent_insets_safe(&styled(&[("position", "relative"), ("left", value)])),
                "{value}"
            );
        }
        assert!(!column_parent_insets_safe(&styled(&[
            ("position", "relative"),
            ("-internal-relative-inset-variable", "1")
        ])));
    }

    #[test]
    fn reachable_coverage_gap_literals_reject_units_without_pixel_proof() {
        assert_eq!(row_column_gap(&styled(&[])), Some(0.0));
        assert_eq!(row_column_gap(&styled(&[("column-gap", "0")])), Some(0.0));
        assert_eq!(
            row_column_gap(&styled(&[("column-gap", "1.5px")])),
            Some(1.5)
        );
        for value in ["1", "1%", "-1px", "0.01px", "normal", "0px\u{b}"] {
            assert_eq!(
                row_column_gap(&styled(&[("column-gap", value)])),
                None,
                "{value}"
            );
        }
    }

    #[test]
    fn reachable_coverage_equal_wrap_items_require_one_proved_row() {
        assert!(wrap_item_size_safe(60.0, 10.0, 100.0, None));
        assert!(wrap_item_size_safe(60.0, 10.0, 100.0, Some((60.0, 10.0))));
        for (w, h, width, prior) in [
            (4097.0, 10.0, 5000.0, None),
            (60.0, 4097.0, 100.0, None),
            (60.5, 10.0, 100.0, None),
            (60.0, 10.5, 100.0, None),
            (101.0, 10.0, 100.0, None),
            (50.0, 10.0, 100.0, None),
            (60.0, 10.0, 100.0, Some((61.0, 10.0))),
        ] {
            assert!(!wrap_item_size_safe(w, h, width, prior));
        }
    }

    #[test]
    fn reachable_coverage_flex_basis_keeps_auto_zero_and_alignment_contracts() {
        assert_eq!(wrapping_basis(&styled(&[]), 20.0), Some(20.0));
        assert_eq!(
            wrapping_basis(&styled(&[("flex-basis", "0%")]), 20.0),
            Some(0.0)
        );
        assert_eq!(
            literal_flex_basis(&styled(&[("flex-basis", " AUTO ")]), 20.0, None, false),
            Some(20.0)
        );
        assert_eq!(
            literal_flex_basis(&styled(&[("flex-basis", "0%")]), 20.0, None, false),
            Some(0.0)
        );
        assert_eq!(
            literal_flex_basis(&styled(&[("flex-basis", "content")]), 0.0, None, true),
            Some(0.0)
        );
        assert_eq!(
            literal_flex_basis(&styled(&[("flex-basis", "content")]), 0.0, None, false),
            None
        );
        for value in ["4097px", "0.01px", "1%", "-1px"] {
            assert_eq!(
                wrapping_basis(&styled(&[("flex-basis", value)]), 20.0),
                None,
                "{value}"
            );
        }
        assert_eq!(
            wrapping_basis(&styled(&[("flex-basis", "1em")]), 20.0),
            Some(16.0)
        );
        assert_eq!(
            literal_flex_basis(&styled(&[("flex-basis", "1000001px")]), 20.0, None, false),
            None
        );
    }

    #[test]
    fn reachable_coverage_grid_row_width_rejects_unproved_relative_bounds() {
        let child = styled_box("width:20px;height:10px", vec![]);
        assert_eq!(grid_row_child_width(&child, None), Some(20.0));
        assert_eq!(
            grid_row_child_width(&child, Some(1.0 / 64.0)),
            Some(1.0 / 64.0)
        );
        for value in [0.0, -1.0, 4097.0, 0.01, f32::NAN] {
            assert_eq!(grid_row_child_width(&child, Some(value)), None);
        }
    }

    #[test]
    fn reachable_coverage_grid_row_size_requires_track_and_cross_axis_proof() {
        assert!(grid_row_child_size_safe(
            None, 20.0, 10.0, 20.0, 10.0, false
        ));
        assert!(grid_row_child_size_safe(
            Some(15.0),
            15.0,
            10.0,
            20.0,
            10.0,
            false
        ));
        assert!(!grid_row_child_size_safe(
            None, 19.0, 10.0, 20.0, 10.0, false
        ));
        assert!(!grid_row_child_size_safe(
            None, 20.0, 11.0, 20.0, 10.0, true
        ));
        for height in [-1.0, 4097.0, 0.01] {
            assert!(!grid_row_child_size_safe(
                None, 20.0, height, 20.0, 10.0, false
            ));
        }
    }

    #[test]
    fn reachable_coverage_grid_row_percent_sizes_materialize_owned_dimensions() {
        let child = styled_box("width:50%;height:50%", vec![]);
        let (sized, w, h) = sized_grid_row_child(&child, 20.0, 10.0, true).unwrap();
        assert_eq!((w, h), (10.0, 5.0));
        assert_eq!(sized.style.get("width"), Some("10px"));
        assert_eq!(sized.style.get("height"), Some("5px"));
        assert_eq!(child.style.get("height"), Some("50%"));
        let zero = styled_box("width:100%;height:0%", vec![]);
        let (sized, _, h) = sized_grid_row_child(&zero, 20.0, 10.0, true).unwrap();
        assert_eq!(h, 0.0);
        assert_eq!(sized.style.get("height"), Some("1px"));
    }

    #[test]
    fn reachable_coverage_row_dimensions_reject_tags_effects_and_variable_flex() {
        let child = styled_box("width:20px;height:10px", vec![]);
        assert_eq!(row_item_dimensions(&child), Some((20.0, 10.0)));
        for (name, value) in [
            ("flex", "1"),
            ("-internal-column-flex-variable", "1"),
            ("visibility", "hidden"),
            ("width", "0.01px"),
            ("height", "0.01px"),
        ] {
            let mut bad = child.clone();
            bad.style.set(name, value.into());
            assert_eq!(row_item_dimensions(&bad), None, "{name}");
        }
        let mut bad = child;
        bad.tag = crate::Tag::Html("span".into());
        assert_eq!(row_item_dimensions(&bad), None);
        bad.tag = crate::Tag::Marker(crate::MarkerKind {
            id: 0,
            inline: false,
        });
        assert_eq!(row_item_dimensions(&bad), None);
    }

    #[test]
    fn reachable_coverage_inline_inset_values_keep_css_number_contract() {
        for value in ["auto", "0", "-0", "1px", "1e2px"] {
            assert!(relative_inline_inset_value(value), "{value}");
        }
        for value in ["0\u{b}", "1", "NaNpx", "1e40px", "1.px"] {
            assert!(!relative_inline_inset_value(value), "{value}");
        }
    }

    #[test]
    fn reachable_coverage_grid_parent_flow_requires_literal_initial_keywords() {
        assert!(grid_parent_flow_safe(&styled(&[])));
        assert!(grid_parent_flow_safe(&styled(&[
            ("position", " STATIC "),
            ("float", "none"),
            ("direction", "LTR"),
            ("writing-mode", "horizontal-tb")
        ])));
        for (name, value) in [
            ("position", "relative"),
            ("float", "left"),
            ("float", "none\u{b}"),
            ("direction", "rtl"),
            ("writing-mode", "vertical-rl"),
        ] {
            assert!(!grid_parent_flow_safe(&styled(&[(name, value)])), "{name}");
        }
    }

    #[test]
    fn reachable_coverage_auto_proofs_do_not_cross_other_or_unsupported_owners() {
        let child = styled_box(
            "display:block;transform:translate(0px,0px);width:20px",
            vec![],
        );
        let scope = Scope {
            allow_auto: true,
            ..Scope::default()
        };
        assert_eq!(
            automatic_scope_proofs(&child, scope, true, true, false),
            (false, false)
        );
        assert_eq!(
            automatic_scope_proofs(&child, scope, true, false, true),
            (false, false)
        );
    }
    fn reachable_grid_owner(columns: &str, rows: &str) -> crate::style::StyledElement {
        let fixed = StyledNode::Element(styled_box(
            "display:block;position:fixed;left:0px;top:0px;width:10px;height:10px",
            vec![],
        ));
        let owner = StyledNode::Element(styled_box(
            "display:block;width:100px;height:20px;transform:translate(0px,0px)",
            vec![fixed],
        ));
        let mut grid = styled_box("display:grid;width:100px;height:20px", vec![owner]);
        grid.style.set("grid-template-columns", columns.into());
        grid.style.set("grid-template-rows", rows.into());
        grid
    }

    #[test]
    fn reachable_coverage_flexible_grid_rows_require_out_of_flow_descendants() {
        for (columns, rows) in [("1fr", "20px"), ("100px", "1fr"), ("100px", "20px")] {
            assert!(safe_multi_grid_rows(&reachable_grid_owner(columns, rows)));
        }
        let grid = reachable_grid_owner("1fr", "20px");
        for position in [Some("static"), Some("absolute"), None] {
            let mut bad = grid.clone();
            let StyledNode::Element(owner) = &mut bad.children[0] else {
                panic!("owner")
            };
            let StyledNode::Element(leaf) = &mut owner.children[0] else {
                panic!("leaf")
            };
            leaf.style.remove("position");
            if let Some(position) = position {
                leaf.style.set("position", position.into());
            }
            assert!(!safe_multi_grid_rows(&bad));
        }
        let mut text = grid;
        let StyledNode::Element(owner) = &mut text.children[0] else {
            panic!("owner")
        };
        owner.children = vec![StyledNode::Text("flow".into())];
        assert!(!safe_multi_grid_rows(&text));
    }

    #[test]
    fn reachable_coverage_grid_row_proofs_reject_unqualified_or_excessive_items() {
        let mut grid = reachable_grid_owner("1fr", "20px");
        grid.style = styled(&[
            ("display", "grid"),
            ("width", "100px"),
            ("grid-template-columns", "1fr"),
        ]);
        assert!(!safe_multi_grid_rows(&grid));
        let mut grid = reachable_grid_owner("1fr", "20px");
        grid.children = vec![grid.children[0].clone(); 65];
        assert!(!safe_multi_grid_rows(&grid));
        let mut grid = reachable_grid_owner("1fr", "20px");
        grid.children[0] = StyledNode::Text("flow".into());
        assert!(!safe_multi_grid_rows(&grid));
    }

    #[test]
    fn reachable_coverage_auto_flow_accepts_only_proved_formatting_owners() {
        let leaf = styled_box("display:block;width:20px;height:10px", vec![]);
        assert!(supported_auto_flow_child(&leaf, Display::Block));
        assert!(supported_auto_flow_child(&leaf, Display::Inline));
        assert!(!supported_auto_flow_child(&leaf, Display::InlineBlock));
        assert!(!supported_auto_flow_child(&leaf, Display::Flex));
        let fixed = StyledNode::Element(styled_box(
            "display:block;position:fixed;width:10px;height:10px",
            vec![],
        ));
        let owner = styled_box(
            "display:flex;width:20px;transform:translate(0px,0px)",
            vec![fixed],
        );
        assert!(supported_auto_flow_child(&owner, Display::Flex));
        let mut unknown = owner;
        unknown
            .style
            .set("transform", "translate3d(0px,0px,1px)".into());
        assert!(!supported_auto_flow_child(&unknown, Display::Flex));
    }

    #[test]
    fn reachable_coverage_fixed_grid_axes_reject_unbounded_or_fractional_placement() {
        let fixed = StyledNode::Element(styled_box(
            "position:fixed;left:0px;top:0px;width:50%;height:100%",
            vec![],
        ));
        let owner = styled_box("", vec![fixed]);
        assert!(grid_row_fixed_axes(&owner, 100.0, 20.0));
        for value in ["1e40px", "5000px", "0.01px", "auto"] {
            let mut bad = owner.clone();
            let StyledNode::Element(leaf) = &mut bad.children[0] else {
                panic!("leaf")
            };
            leaf.style.set("left", value.into());
            assert!(!grid_row_fixed_axes(&bad, 100.0, 20.0), "{value}");
        }
        assert!(!grid_row_fixed_axes(
            &styled_box("", vec![StyledNode::Text("flow".into())]),
            100.0,
            20.0
        ));
    }

    #[test]
    fn reachable_coverage_grid_row_leaf_keeps_tag_and_intrinsic_limits() {
        let good = styled_box("display:block;width:20px;height:10px", vec![]);
        assert!(safe_grid_row_leaf(
            &StyledNode::Element(good.clone()),
            100.0
        ));
        for (name, value) in [
            ("width", "5000px"),
            ("height", "5000px"),
            ("width", "100.5px"),
        ] {
            let mut bad = good.clone();
            bad.style.set(name, value.into());
            assert!(!safe_grid_row_leaf(&StyledNode::Element(bad), 100.0));
        }
        let mut bad = good;
        bad.tag = crate::Tag::Html("span".into());
        assert!(!safe_grid_row_leaf(&StyledNode::Element(bad), 100.0));
    }

    #[test]
    fn reachable_coverage_reverse_wrapping_keeps_coordinate_proof_bounds() {
        let child = styled_box("", vec![]);
        let mut profile = WrappingProfile {
            width: 100.0,
            column_gap: 0.0,
            row_gap: 0.0,
            reverse: true,
            wrap_reverse: false,
            justify: "start",
            align: "start",
            content: "start",
        };
        assert!(wrapping_item_placed(
            &child, profile, 60.0, 10.0, 0.0, 10.0, 0.0
        ));
        profile.reverse = false;
        assert!(wrapping_item_placed(
            &child, profile, 60.0, 10.0, 0.0, 10.0, 0.0
        ));
        for width in [-1.0, 5000.0, 0.01] {
            assert!(!wrapping_item_placed(
                &child, profile, width, 10.0, 0.0, 10.0, 0.0
            ));
        }
        assert!(!wrapping_item_placed(
            &child, profile, 60.0, 10.0, 0.01, 10.0, 0.0
        ));
        assert!(!wrapping_item_placed(
            &child, profile, 60.0, 10.0, 0.0, 10.0, 0.01
        ));
    }

    #[test]
    fn reachable_coverage_wrap_profile_requires_bounded_integer_container_sizes() {
        let mut row = wrapping_row();
        row.style.set("align-content", "flex-start".into());
        assert!(safe_wrap_profile(&row));
        for (name, value) in [
            ("width", "4097px"),
            ("height", "4097px"),
            ("width", "100.5px"),
            ("height", "80.5px"),
        ] {
            let mut bad = row.clone();
            bad.style.set(name, value.into());
            assert!(!safe_wrap_profile(&bad));
        }
    }

    #[test]
    fn reachable_coverage_wrap_style_rejects_nonflex_and_unqualified_inputs() {
        let row = wrapping_row();
        assert!(wrapping_style_safe(&row));
        for (name, value) in [("display", "block"), ("flex-flow", "row wrap")] {
            let mut bad = row.clone();
            bad.style.set(name, value.into());
            assert!(!wrapping_style_safe(&bad));
        }
        let mut raw = row;
        raw.style = styled(&[("display", "flex")]);
        assert!(!wrapping_style_safe(&raw));
    }
    #[test]
    fn reachable_coverage_inline_formatting_proofs_require_generated_content_evidence() {
        let mut grid = reachable_grid_owner("1fr", "20px");
        grid.style.set("display", "inline-grid".into());
        assert!(simple_flex_parent(&grid, Display::InlineGrid, true));
        assert!(!simple_flex_parent(&grid, Display::InlineGrid, false));
        assert!(multi_grid_candidate(&grid, Display::InlineGrid));
        grid.style.set("display", "grid".into());
        assert!(simple_flex_parent(&grid, Display::Grid, true));
        assert!(!simple_flex_parent(&grid, Display::Grid, false));
        let mut row = certified_row();
        row.style.set("display", "inline-flex".into());
        assert!(simple_flex_parent(&row, Display::InlineFlex, true));
        assert!(!simple_flex_parent(&row, Display::InlineFlex, false));
        assert!(multi_grid_candidate(&row, Display::InlineFlex));
    }

    #[test]
    fn reachable_coverage_single_grid_owners_keep_fixed_and_inferred_size_identity() {
        let grid = reachable_grid_owner("100px", "20px");
        let StyledNode::Element(owner) = &grid.children[0] else {
            panic!("owner")
        };
        assert!(single_grid_owner_candidate(owner));
        let mut inferred = owner.clone();
        inferred.style.set("width", "100%".into());
        assert!(single_grid_owner_candidate(&inferred));
        let mut absolute = owner.clone();
        let StyledNode::Element(child) = &mut absolute.children[0] else {
            panic!("fixed")
        };
        child.style.set("position", "absolute".into());
        assert!(!single_grid_owner_candidate(&absolute));
        let mut inferred_auto = owner.clone();
        inferred_auto.style.remove("width");
        assert!(single_grid_owner_candidate(&inferred_auto));
        inferred_auto.style.set("width", "bogus".into());
        assert!(!single_grid_owner_candidate(&inferred_auto));
    }

    #[test]
    fn reachable_coverage_flow_keyword_guards_reject_non_css_whitespace() {
        assert!(grid_item_flow_safe(&styled(&[
            ("position", "static"),
            ("float", "none"),
            ("overflow", "hidden")
        ])));
        assert!(column_item_flow_safe(&styled(&[
            ("position", "static"),
            ("float", "none"),
            ("overflow", "hidden")
        ])));
        for (name, value) in [
            ("position", "static\u{b}"),
            ("float", "none\u{b}"),
            ("overflow", "hidden\u{b}"),
        ] {
            assert!(!grid_item_flow_safe(&styled(&[(name, value)])));
            assert!(!column_item_flow_safe(&styled(&[(name, value)])));
        }
        for (name, value) in [
            ("position", "static\u{b}"),
            ("float", "none\u{b}"),
            ("direction", "ltr\u{b}"),
            ("writing-mode", "horizontal-tb\u{b}"),
        ] {
            assert!(!grid_parent_flow_safe(&styled(&[(name, value)])));
        }
    }

    #[test]
    fn reachable_coverage_column_parent_rejects_bad_position_and_relative_insets() {
        let base = styled(&[
            ("display", "flex"),
            ("flex-direction", "column"),
            ("width", "20px"),
            ("height", "40px"),
        ]);
        assert!(safe_column_parent(&base));
        for (name, value) in [
            ("position", "relative\u{b}"),
            ("position", "sticky"),
            ("left", "10%"),
        ] {
            let mut bad = base.clone();
            bad.set("position", "relative".into());
            bad.set(name, value.into());
            assert!(!safe_column_parent(&bad));
        }
    }

    #[test]
    fn reachable_coverage_plain_row_zero_minimum_is_removed_only_without_wrap() {
        let leaf = StyledNode::Element(styled_box("display:block;width:10px;height:10px", vec![]));
        let mut item = styled_box(
            "display:block;width:20px;height:20px;min-width:0px",
            vec![leaf],
        );
        assert!(safe_row_plain_item(&item, false));
        assert!(!safe_row_plain_item(&item, true));
        item.style.set("min-width", "1px".into());
        assert!(!safe_row_plain_item(&item, false));
    }

    #[test]
    fn reachable_coverage_wrapping_owner_rejects_unproved_children_and_translation() {
        let plain = styled_box("display:block;width:20px;height:20px", vec![]);
        assert_eq!(wrapping_item_owner(&plain), Some(false));
        let grid = reachable_grid_owner("100px", "20px");
        let StyledNode::Element(owner) = &grid.children[0] else {
            panic!("owner")
        };
        assert_eq!(wrapping_item_owner(owner), Some(true));
        let mut bad = owner.clone();
        bad.style.remove("transform");
        assert_eq!(wrapping_item_owner(&bad), None);
        bad = owner.clone();
        bad.children.clear();
        assert_eq!(wrapping_item_owner(&bad), None);
        bad = owner.clone();
        bad.style.set("transform", "translate(4097px,0px)".into());
        assert_eq!(wrapping_item_owner(&bad), None);
    }

    #[test]
    fn reachable_coverage_automatic_minimum_rejects_inconsistent_measured_width() {
        let leaf = StyledNode::Element(styled_box("width:20px;height:10px", vec![]));
        let mut child = styled_box("width:20px;height:20px", vec![leaf]);
        let owner = styled_box("", vec![StyledNode::Element(child.clone())]);
        assert_eq!(
            row_automatic_minima(&owner, &[(20.0, 20.0)]),
            Some(vec![20.0])
        );
        assert_eq!(row_automatic_minima(&owner, &[(10.0, 20.0)]), None);
        child.style.set("min-width", "0px".into());
        let explicit = styled_box("", vec![StyledNode::Element(child)]);
        assert_eq!(
            row_automatic_minima(&explicit, &[(20.0, 20.0)]),
            Some(vec![0.0])
        );
        assert_eq!(
            row_automatic_minima(
                &styled_box("", vec![StyledNode::Text("flow".into())]),
                &[(20.0, 20.0)]
            ),
            None
        );
    }

    #[test]
    fn reachable_coverage_flex_distribution_freezes_negative_targets_and_preserves_frozen_items() {
        let mut used = [7.0, 20.0, 30.0];
        let mut frozen = [true, false, false];
        assert!(distribute_flex_targets(
            &[10.0, 20.0, 30.0],
            &mut used,
            &mut frozen,
            -100.0,
            2.0,
            |_| 1.0
        ));
        assert_eq!(used, [7.0, 0.0, 0.0]);
        assert_eq!(frozen, [true, true, true]);
        let mut used = [10.0, 20.0];
        let mut frozen = [false, false];
        assert!(!distribute_flex_targets(
            &[10.0, 20.0],
            &mut used,
            &mut frozen,
            20.0,
            2.0,
            |_| 1.0
        ));
        assert_eq!(used, [20.0, 30.0]);
        assert_eq!(frozen, [false, false]);
    }
    #[test]
    fn embedded_matrix3d_admission_keeps_all_depth_and_list_guards() {
        let identity = "matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1)";
        let style = styled(&[("transform", identity)]);
        assert!(establishes_transform(&style));
        assert!(has_planar_3d(&style));
        assert!(exact_planar_3d(&style));
        assert!(planar_static_style(&style));
        assert_eq!(exact_functions(&style, true), Some(1));
        assert_eq!(exact_functions(&style, false), None);
        assert!(exact_planar_3d(&styled(&[(
            "transform",
            &format!("translate(2px,3px) {identity}")
        )])));
        assert!(!exact_planar_3d(&styled(&[(
            "transform",
            &format!("{identity} perspective(100px)")
        )])));
        let values = [
            "1", "0", "0", "0", "0", "1", "0", "0", "0", "0", "1", "0", "0", "0", "0", "1",
        ];
        for index in [2, 3, 6, 7, 8, 9, 10, 11, 14, 15] {
            let mut bad = values;
            bad[index] = if index == 10 || index == 15 {
                ".99999999999"
            } else {
                ".00000000001"
            };
            let transform = format!("matrix3d({})", bad.join(","));
            let style = styled(&[("transform", &transform)]);
            assert!(establishes_transform(&style));
            assert!(!exact_planar_3d(&style));
            assert!(!planar_static_style(&style));
        }
        assert!(!planar_depth("matrix3d", "1,0"));
        for (name, value) in [
            ("perspective", "100px"),
            ("transform-style", "preserve-3d"),
            ("rotate", "10deg"),
        ] {
            let mut bad = style.clone();
            bad.set(name, value.into());
            assert!(!planar_static_style(&bad));
        }
    }

    #[test]
    fn planar_rotate3d_admits_z_axis_and_rejects_every_other_depth_shape() {
        // Z-axis rotations with a finite non-zero z are the 2D-equivalent
        // form of `rotate3d` and must admit under the transformed fixed-
        // owner profile — the sign of z picks the rotation direction.
        for value in [
            "rotate3d(0,0,1,45deg)",
            "rotate3d(0,0,-1,45deg)",
            "rotate3d(0,0,2,30deg)",
            "rotate3d(0,0,1,0)",
            "rotate3d(0,0,1,calc(45deg))",
        ] {
            let style = styled(&[("transform", value)]);
            assert!(establishes_transform(&style), "{value}");
            assert!(has_planar_3d(&style), "{value}");
            assert!(exact_planar_3d(&style), "{value}");
            assert!(planar_static_style(&style), "{value}");
            assert_eq!(exact_functions(&style, true), Some(1), "{value}");
            assert_eq!(exact_functions(&style, false), None, "{value}");
        }
        // X-axis and y-axis rotations carry real depth and never admit.
        // A zero axis vector or a non-finite axis never admits either.
        for value in [
            "rotate3d(1,0,0,45deg)",
            "rotate3d(0,1,0,45deg)",
            "rotate3d(1,1,0,45deg)",
            "rotate3d(0,0,0,45deg)",
            "rotate3d(0.0001,0,1,45deg)",
            "rotate3d(0,0,NaN,45deg)",
        ] {
            let style = styled(&[("transform", value)]);
            assert!(!exact_planar_3d(&style), "{value}");
            assert!(!planar_static_style(&style), "{value}");
            assert_eq!(exact_functions(&style, true), None, "{value}");
        }
        // `planar_z_axis_rotation` itself rejects malformed grammars.
        for value in ["1,0,0", "0,0,1,45deg,extra", "", ",,,"] {
            assert!(!planar_z_axis_rotation(value), "{value}");
        }
    }

    // Build a row-flex proof with `count` items whose first is the transformed
    // fixed-containing owner. The remaining siblings are empty divs: explicit
    // flex factors require every non-transformed sibling to be childless
    // (otherwise literal_flex_inputs rejects the row).
    fn many_item_row(count: usize, item_width: f32) -> crate::style::StyledElement {
        assert!(count >= 2, "row flex needs at least two items");
        let fixed = StyledNode::Element(styled_box(
            "display:block;position:fixed;left:0px;top:0px;width:10px;height:10px",
            vec![],
        ));
        let owner = StyledNode::Element(styled_box(
            &format!("display:block;width:{item_width}px;height:40px;transform:translate(1px,2px)"),
            vec![fixed],
        ));
        let mut children = vec![owner];
        for _ in 1..count {
            children.push(StyledNode::Element(styled_box(
                &format!("display:block;width:{item_width}px;height:40px"),
                vec![],
            )));
        }
        let main_axis = item_width * count as f32;
        styled_box(
            &format!("display:flex;width:{main_axis}px;height:40px"),
            children,
        )
    }

    #[test]
    fn row_flex_literal_factors_admit_nine_through_thirty_two_items() {
        // Probe the baseline eight-item case first to pin the row shape.
        let mut baseline = many_item_row(8, 20.0);
        for child in &mut baseline.children {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("flex-grow", "1".into());
            child.style.set("flex-basis", "20px".into());
        }
        assert!(
            safe_multi_row_parent(&baseline),
            "eight-item baseline with literal flex factors must stay admitted"
        );
        for count in 9..=ROW_FLEX_MAX_ITEMS {
            let mut row = many_item_row(count, 20.0);
            for child in &mut row.children {
                let StyledNode::Element(child) = child else {
                    unreachable!()
                };
                child.style.set("flex-grow", "1".into());
                child.style.set("flex-basis", "20px".into());
            }
            assert!(
                safe_multi_row_parent(&row),
                "literal flex factors should admit {count} items"
            );
        }
    }

    #[test]
    fn row_flex_rejects_thirty_three_items_even_with_literal_factors() {
        let count = ROW_FLEX_MAX_ITEMS + 1;
        let mut row = many_item_row(count, 20.0);
        for child in &mut row.children {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("flex-grow", "1".into());
            child.style.set("flex-basis", "20px".into());
        }
        assert!(
            !safe_multi_row_parent(&row),
            "{count} items must stay above the admission cap"
        );
    }

    #[test]
    fn row_flex_rejects_nine_through_thirty_two_items_without_literal_factors() {
        // No flex-* declarations: the shrink-to-fit path has no Chrome oracle
        // beyond the legacy eight-item cap. Even a well-formed 9-item row must
        // fall back to the unsupported path.
        for count in (ROW_FLEX_LEGACY_CAP + 1)..=ROW_FLEX_MAX_ITEMS {
            let row = many_item_row(count, 20.0);
            assert!(
                !safe_multi_row_parent(&row),
                "{count} items without literal factors must stay rejected"
            );
        }
    }

    #[test]
    fn row_flex_mixed_literal_grow_factors_match_distribution() {
        // 10 items, mixed grow factors: distributing the free space between
        // non-frozen items uses the factor sum, with 0-grow items frozen at
        // the basis. The main-axis offsets must stay on the 1/64 px grid, so
        // choose a container width where the per-item allocation is exact.
        let mut row = many_item_row(10, 20.0);
        row.style.set("width", "205px".into());
        let grows = [1u32, 0, 1, 0, 1, 0, 1, 0, 1, 0];
        for (child, grow) in row.children.iter_mut().zip(grows) {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("flex-basis", "20px".into());
            child.style.set("flex-grow", format!("{grow}"));
        }
        assert!(safe_multi_row_parent(&row));
        // 205 - 10*20 = 5 free; non-frozen grow sum = 5; each grow-1 gets 21.
        let widths = literal_flex_widths(&row, 205.0, &[(20.0, 40.0); 10]).unwrap();
        for (width, grow) in widths.iter().zip(grows) {
            let expected = if grow == 0 { 20.0 } else { 21.0 };
            assert!(
                (width - expected).abs() < 1e-9,
                "grow {grow} got {width} expected {expected}"
            );
        }
    }

    #[test]
    fn row_flex_literal_factors_admit_thirty_two_items_on_the_grid() {
        // Thirty-two items at a definite main axis that forces shrinking, with
        // a uniform shrink factor so every allocated width stays on the
        // 1/64 px grid. Exercises the widened literal-factor cap at the new
        // upper bound.
        let mut row = many_item_row(32, 20.0);
        row.style.set("width", "512px".into()); // 512 < 32*20 so shrinking.
        for child in &mut row.children {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("flex-basis", "20px".into());
            child.style.set("flex-shrink", "1".into());
        }
        assert!(safe_multi_row_parent(&row));
        // 512 = 32 * 16 — every item shrinks from 20 to 16, aligned.
        let widths = literal_flex_widths(&row, 512.0, &[(20.0, 40.0); 32]).unwrap();
        for width in widths {
            assert!((width - 16.0).abs() < 1e-9, "shrunk width {width}");
        }
    }

    #[test]
    fn row_flex_shrink_factors_admit_thirteen_items() {
        // 13 items at a definite main axis that forces shrinking. Only the
        // explicit-factor path admits this count; the shrunk widths must stay
        // on the 1/64 px grid, so choose a uniform shrink and aligned target.
        let mut row = many_item_row(13, 20.0);
        row.style.set("width", "208px".into()); // 208 < 13*20 so shrinking.
        for child in &mut row.children {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("flex-basis", "20px".into());
            child.style.set("flex-shrink", "1".into());
        }
        assert!(safe_multi_row_parent(&row));
        // 208 = 13 * 16 — every item shrinks from 20 to 16, aligned.
        let widths = literal_flex_widths(&row, 208.0, &[(20.0, 40.0); 13]).unwrap();
        for width in widths {
            assert!((width - 16.0).abs() < 1e-9, "shrunk width {width}");
        }
    }

    #[test]
    fn row_flex_multi_row_parent_wrap_profile_stays_capped() {
        // The `safe_multi_row_parent` wrap profile only admits 2..=3 uniform
        // items stacked vertically (its own narrow proof). Widening the
        // `safe_wrapping_flex_parent` literal-factor cap must not back-door
        // the multi-row-parent wrap profile for 9+ items.
        let mut row = many_item_row(9, 20.0);
        row.style.set("flex-wrap", "wrap".into());
        row.style.set("width", "180px".into());
        for child in &mut row.children {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("flex-grow", "1".into());
            child.style.set("flex-basis", "20px".into());
        }
        assert!(
            !safe_multi_row_parent(&row),
            "multi-row-parent wrap stays unsupported above its own cap"
        );
    }

    fn wrapped_literal_row(count: usize) -> crate::style::StyledElement {
        // flex-wrap row flex with literal factors. Fixed four items per line
        // on a 240 px container, 60 px basis — every partial last line
        // distributes to widths that stay on the 1/64 px grid. Container
        // height fits exactly `count.div_ceil(4)` lines of 40 px.
        const PER_ROW: usize = 4;
        const ITEM_W: f32 = 60.0;
        const ITEM_H: f32 = 40.0;
        const CONTAINER_W: f32 = ITEM_W * PER_ROW as f32;
        let container_h = ITEM_H * count.div_ceil(PER_ROW) as f32;
        let fixed = StyledNode::Element(styled_box(
            "display:block;position:fixed;left:0px;top:0px;width:10px;height:10px",
            vec![],
        ));
        let owner_style = format!(
            "display:block;width:{ITEM_W}px;height:{ITEM_H}px;\
             transform:translate(1px,2px);flex-grow:1;flex-basis:{ITEM_W}px"
        );
        let owner = StyledNode::Element(styled_box(&owner_style, vec![fixed]));
        let child_style = format!(
            "display:block;width:{ITEM_W}px;height:{ITEM_H}px;flex-grow:1;flex-basis:{ITEM_W}px"
        );
        let mut children = vec![owner];
        for _ in 1..count {
            children.push(StyledNode::Element(styled_box(&child_style, vec![])));
        }
        styled_box(
            &format!(
                "display:flex;flex-wrap:wrap;width:{CONTAINER_W}px;height:{container_h}px;\
                 align-content:flex-start"
            ),
            children,
        )
    }

    #[test]
    fn wrapping_flex_literal_factors_admit_nine_through_thirty_two_items() {
        for count in 9..=WRAPPING_ROW_FLEX_MAX_ITEMS {
            let row = wrapped_literal_row(count);
            assert!(
                safe_wrapping_flex_parent(&row),
                "{count} wrapped items with literal flex factors must admit"
            );
        }
    }

    #[test]
    fn wrapping_flex_rejects_thirty_three_items_even_with_literal_factors() {
        let count = WRAPPING_ROW_FLEX_MAX_ITEMS + 1;
        let row = wrapped_literal_row(count);
        assert!(
            !safe_wrapping_flex_parent(&row),
            "{count} wrapped items with literal flex factors must stay rejected"
        );
    }

    #[test]
    fn wrapping_flex_rejects_nine_through_thirty_two_items_without_literal_factors() {
        for count in 9..=WRAPPING_ROW_FLEX_MAX_ITEMS {
            let mut row = wrapped_literal_row(count);
            // Strip every literal flex longhand; counts above the legacy cap
            // require at least one longhand per item.
            for child in &mut row.children {
                let StyledNode::Element(child) = child else {
                    unreachable!()
                };
                child.style.remove("flex-grow");
                child.style.remove("flex-shrink");
                child.style.remove("flex-basis");
            }
            assert!(
                !safe_wrapping_flex_parent(&row),
                "{count} wrapped items without literal factors must stay rejected"
            );
        }
    }

    #[test]
    fn wrapping_flex_legacy_cap_admits_without_literal_factors() {
        // Legacy 2..=8 wrap path still admits without any literal longhand.
        for count in 2..=WRAPPING_ROW_FLEX_LEGACY_CAP {
            let mut row = wrapped_literal_row(count);
            for child in &mut row.children {
                let StyledNode::Element(child) = child else {
                    unreachable!()
                };
                child.style.remove("flex-grow");
                child.style.remove("flex-shrink");
                child.style.remove("flex-basis");
            }
            assert!(
                safe_wrapping_flex_parent(&row),
                "{count} wrapped items under the legacy cap must still admit"
            );
        }
    }

    #[test]
    fn wrapping_flex_single_literal_longhand_admits_above_legacy_cap() {
        // Any one of flex-grow / flex-shrink / flex-basis on each child
        // satisfies the admission gate for counts 9..=32.
        for longhand in ["flex-grow", "flex-shrink", "flex-basis"] {
            let mut row = wrapped_literal_row(10);
            for child in &mut row.children {
                let StyledNode::Element(child) = child else {
                    unreachable!()
                };
                child.style.remove("flex-grow");
                child.style.remove("flex-shrink");
                child.style.remove("flex-basis");
                let value = if longhand == "flex-basis" {
                    "60px".to_string()
                } else {
                    "1".to_string()
                };
                child.style.set(longhand, value);
            }
            assert!(
                safe_wrapping_flex_parent(&row),
                "ten wrapped items with only `{longhand}` set must admit"
            );
        }
    }

    #[test]
    fn wrapping_flex_missing_literal_factor_on_one_item_rejects() {
        // Gate is per-child: a single bare item among nine must reject.
        let mut row = wrapped_literal_row(9);
        let StyledNode::Element(stripped) = &mut row.children[4] else {
            unreachable!()
        };
        stripped.style.remove("flex-grow");
        stripped.style.remove("flex-shrink");
        stripped.style.remove("flex-basis");
        assert!(
            !safe_wrapping_flex_parent(&row),
            "one item without any literal factor must break the admission"
        );
    }

    #[test]
    fn admitted_flex_order_accepts_bounded_integers_only() {
        // Accepted: zero, positive / negative integers within [-100, 100].
        for value in ["0", "1", "-1", "100", "-100", " 42 ", "+7"] {
            assert!(
                admitted_flex_order(value),
                "bounded integer {value:?} must admit"
            );
        }
        // Rejected: out-of-range, non-integer, or whitespace / sign only.
        for value in [
            "101", "-101", "1.0", "1.5", "0.0", "1e2", "", " ", "-", "+", "  1 2", "0xA", "auto",
            "inf",
        ] {
            assert!(
                !admitted_flex_order(value),
                "unsupported order {value:?} must stay rejected"
            );
        }
    }

    #[test]
    fn row_flex_admits_bounded_integer_order_on_every_item() {
        // Four items with mixed orders inside the admitted [-100, 100] range
        // must keep the row profile admitted; a single out-of-range or
        // non-integer `order` breaks the admission.
        let mut row = many_item_row(4, 20.0);
        for (child, order) in row.children.iter_mut().zip([-100, 100, -1, 1]) {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("flex-grow", "1".into());
            child.style.set("flex-basis", "20px".into());
            child.style.set("order", format!("{order}"));
        }
        assert!(
            safe_multi_row_parent(&row),
            "bounded integer orders on every item must admit"
        );
        // Out-of-range on one item breaks admission.
        let mut over_range = row.clone();
        let StyledNode::Element(child) = &mut over_range.children[1] else {
            unreachable!()
        };
        child.style.set("order", "101".into());
        assert!(
            !safe_multi_row_parent(&over_range),
            "out-of-range `order:101` must break admission"
        );
        // Non-integer on one item breaks admission.
        let mut fractional = row.clone();
        let StyledNode::Element(child) = &mut fractional.children[1] else {
            unreachable!()
        };
        child.style.set("order", "1.5".into());
        assert!(
            !safe_multi_row_parent(&fractional),
            "non-integer `order:1.5` must break admission"
        );
    }

    #[test]
    fn column_flex_admits_bounded_integer_order_on_every_item() {
        let mut column = many_item_column(4, 20.0);
        for (child, order) in column.children.iter_mut().zip([2, -1, 0, 1]) {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("flex-grow", "0".into());
            child.style.set("flex-basis", "20px".into());
            child.style.set("order", format!("{order}"));
        }
        assert!(
            safe_multi_column_parent(&column),
            "bounded integer orders on every column item must admit"
        );
        let mut over_range = column.clone();
        let StyledNode::Element(child) = &mut over_range.children[0] else {
            unreachable!()
        };
        child.style.set("order", "-500".into());
        assert!(
            !safe_multi_column_parent(&over_range),
            "out-of-range `order:-500` on a column item must break admission"
        );
    }

    #[test]
    fn wrapping_flex_admits_bounded_integer_order_on_every_item() {
        let mut row = wrapped_literal_row(6);
        for (child, order) in row.children.iter_mut().zip([1, 0, -2, 1, 0, 2]) {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("order", format!("{order}"));
        }
        assert!(
            safe_wrapping_flex_parent(&row),
            "bounded integer orders on every wrap item must admit"
        );
        let mut fractional = row.clone();
        let StyledNode::Element(child) = &mut fractional.children[2] else {
            unreachable!()
        };
        child.style.set("order", "0.5".into());
        assert!(
            !safe_wrapping_flex_parent(&fractional),
            "non-integer `order:0.5` must break the wrap admission"
        );
    }

    #[test]
    fn flex_order_limit_matches_task_bound() {
        // The admitted range is documented at ±100 so a stable sort of the
        // admitted profile stays small; keep both edges inclusive.
        assert_eq!(FLEX_ORDER_LIMIT, 100);
        assert!(admitted_flex_order("100"));
        assert!(admitted_flex_order("-100"));
        assert!(!admitted_flex_order("101"));
        assert!(!admitted_flex_order("-101"));
    }

    // Build a column-flex proof with `count` items whose first is the
    // transformed fixed-containing owner. Siblings are empty divs (literal
    // flex-factor path requires childless non-transformed siblings, mirroring
    // the row probe). The parent height equals `count * item_height` so the
    // main axis is definite.
    fn many_item_column(count: usize, item_height: f32) -> crate::style::StyledElement {
        assert!(count >= 2, "column flex needs at least two items");
        let fixed = StyledNode::Element(styled_box(
            "display:block;position:fixed;left:0px;top:0px;width:10px;height:10px",
            vec![],
        ));
        let owner = StyledNode::Element(styled_box(
            &format!(
                "display:block;width:40px;height:{item_height}px;transform:translate(1px,2px)"
            ),
            vec![fixed],
        ));
        let mut children = vec![owner];
        for _ in 1..count {
            children.push(StyledNode::Element(styled_box(
                &format!("display:block;width:40px;height:{item_height}px"),
                vec![],
            )));
        }
        let main_axis = item_height * count as f32;
        styled_box(
            &format!("display:flex;flex-direction:column;width:80px;height:{main_axis}px"),
            children,
        )
    }

    #[test]
    fn column_flex_literal_factors_admit_nine_through_sixteen_items() {
        // Pin the eight-item baseline first so this test fails loudly if the
        // legacy path regresses.
        let mut baseline = many_item_column(8, 20.0);
        for child in &mut baseline.children {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("flex-grow", "1".into());
            child.style.set("flex-basis", "20px".into());
        }
        assert!(
            safe_multi_column_parent(&baseline),
            "eight-item column baseline with literal flex factors must stay admitted"
        );
        for count in 9..=COLUMN_FLEX_MAX_ITEMS {
            let mut column = many_item_column(count, 20.0);
            for child in &mut column.children {
                let StyledNode::Element(child) = child else {
                    unreachable!()
                };
                child.style.set("flex-grow", "1".into());
                child.style.set("flex-basis", "20px".into());
            }
            assert!(
                safe_multi_column_parent(&column),
                "literal flex factors should admit {count} column items"
            );
        }
    }

    #[test]
    fn column_flex_reverse_direction_admits_with_literal_factors() {
        let mut column = many_item_column(12, 20.0);
        column.style.set("flex-direction", "column-reverse".into());
        for child in &mut column.children {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("flex-grow", "1".into());
            child.style.set("flex-basis", "20px".into());
        }
        assert!(
            safe_multi_column_parent(&column),
            "column-reverse with literal factors must admit at count 12"
        );
    }

    #[test]
    fn column_flex_rejects_seventeen_items_even_with_literal_factors() {
        let mut column = many_item_column(COLUMN_FLEX_MAX_ITEMS + 1, 20.0);
        for child in &mut column.children {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("flex-grow", "1".into());
            child.style.set("flex-basis", "20px".into());
        }
        assert!(
            !safe_multi_column_parent(&column),
            "17 column items must stay above the admission cap"
        );
    }

    #[test]
    fn column_flex_rejects_nine_through_sixteen_items_without_literal_factors() {
        // No flex-* longhands: the shrink-to-fit path has no Chrome oracle
        // beyond the legacy eight-item cap. Even a well-formed 9-item column
        // must fall back to the unsupported path.
        for count in (COLUMN_FLEX_LEGACY_CAP + 1)..=COLUMN_FLEX_MAX_ITEMS {
            let column = many_item_column(count, 20.0);
            assert!(
                !safe_multi_column_parent(&column),
                "{count} column items without literal factors must stay rejected"
            );
        }
    }

    #[test]
    fn column_flex_legacy_cap_admits_without_literal_factors() {
        // Legacy 2..=8 column path still admits without any literal longhand.
        for count in 2..=COLUMN_FLEX_LEGACY_CAP {
            let column = many_item_column(count, 20.0);
            assert!(
                safe_multi_column_parent(&column),
                "{count} column items under the legacy cap must still admit"
            );
        }
    }

    #[test]
    fn column_flex_missing_literal_factor_on_one_item_rejects() {
        // Per-child gate: a single bare item among nine must reject even when
        // every other child carries a literal longhand.
        let mut column = many_item_column(9, 20.0);
        for child in &mut column.children {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("flex-grow", "1".into());
            child.style.set("flex-basis", "20px".into());
        }
        let StyledNode::Element(stripped) = &mut column.children[4] else {
            unreachable!()
        };
        stripped.style.remove("flex-grow");
        stripped.style.remove("flex-shrink");
        stripped.style.remove("flex-basis");
        assert!(
            !safe_multi_column_parent(&column),
            "one column item without any literal factor must break the admission"
        );
    }

    #[test]
    fn column_flex_wrap_stays_rejected_above_legacy_cap() {
        // Column flex-wrap is outside this slice; 9..=16 items plus
        // `flex-wrap: wrap` keep the column proof rejected even when every
        // child carries a literal factor.
        let mut column = many_item_column(10, 20.0);
        column.style.set("flex-wrap", "wrap".into());
        for child in &mut column.children {
            let StyledNode::Element(child) = child else {
                unreachable!()
            };
            child.style.set("flex-grow", "1".into());
            child.style.set("flex-basis", "20px".into());
        }
        assert!(
            !safe_multi_column_parent(&column),
            "column-wrap remains unsupported above the legacy cap"
        );
    }

    #[test]
    fn vertical_rl_transformed_owner_admits_only_block_flex_grid_with_ltr_and_2d_transform() {
        let base = styled_box(
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-rl",
            vec![],
        );
        assert!(safe_vertical_rl_transformed_owner(&base, Display::Block));
        // Different displays: Flex and Grid admitted; InlineBlock/InlineFlex rejected.
        for (css, display, expected) in [
            (
                "display:flex;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-rl",
                Display::Flex,
                true,
            ),
            (
                "display:grid;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-rl",
                Display::Grid,
                true,
            ),
            (
                "display:inline-block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-rl",
                Display::InlineBlock,
                false,
            ),
            (
                "display:inline-flex;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-rl",
                Display::InlineFlex,
                false,
            ),
        ] {
            let el = styled_box(css, vec![]);
            assert_eq!(
                safe_vertical_rl_transformed_owner(&el, display),
                expected,
                "{css}"
            );
        }
        // Accepts the admitted writing-mode across `direction: ltr` and
        // `direction: rtl` — both resolve physical insets in the owner's
        // local frame per the cascade-expanded leaf declarations. Still
        // rejects vertical-lr, sideways-rl, no transform, and missing
        // height (the mixed-direction nested descendant case is covered
        // by `vertical_rl_scope_admits_inheriting_descendants_and_breaks_on_orthogonal_or_direction_mismatch`).
        let rtl = styled_box(
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-rl;direction:rtl",
            vec![],
        );
        assert!(safe_vertical_rl_transformed_owner(&rtl, Display::Block));
        for css in [
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-lr",
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-rl",
            "display:block;width:100px;height:80px;writing-mode:vertical-rl",
            "display:block;width:100px;transform:translate(1px,2px);writing-mode:vertical-rl",
        ] {
            assert!(
                !safe_vertical_rl_transformed_owner(&styled_box(css, vec![]), Display::Block),
                "{css}"
            );
        }
    }

    #[test]
    fn vertical_rl_scope_admits_inheriting_descendants_and_breaks_on_orthogonal_or_direction_mismatch(
    ) {
        let child = styled_box("display:block", vec![]);
        let scope_in = Scope {
            vertical_rl_owner: true,
            ..Scope::default()
        };
        let scope_out = Scope::default();
        assert!(inside_vertical_rl_owner(&child, scope_in));
        assert!(!inside_vertical_rl_owner(&child, scope_out));
        assert!(!breaks_vertical_rl_owner(&child, scope_in));
        assert!(!breaks_vertical_rl_owner(&child, scope_out));
        // Explicit vertical-rl + ltr stays inside.
        let keep = styled_box(
            "display:block;writing-mode:vertical-rl;direction:ltr",
            vec![],
        );
        assert!(inside_vertical_rl_owner(&keep, scope_in));
        assert!(!breaks_vertical_rl_owner(&keep, scope_in));
        // Orthogonal writing-mode or rtl breaks the scope.
        for css in [
            "writing-mode:horizontal-tb",
            "writing-mode:vertical-lr",
            "direction:rtl",
        ] {
            let bad = styled_box(&format!("display:block;{css}"), vec![]);
            assert!(!inside_vertical_rl_owner(&bad, scope_in), "{css}");
            assert!(breaks_vertical_rl_owner(&bad, scope_in), "{css}");
            // Outside the scope the descendant guards are no-ops.
            assert!(!breaks_vertical_rl_owner(&bad, scope_out), "{css} outside");
        }
    }

    #[test]
    fn vertical_rl_child_scope_propagates_scope_or_elects_admitted_owner() {
        let owner_css = "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-rl";
        let owner = styled_box(owner_css, vec![]);
        let plain = styled_box("display:block", vec![]);
        let scope_default = Scope::default();
        let scope_in = Scope {
            vertical_rl_owner: true,
            ..Scope::default()
        };
        assert!(vertical_rl_child_scope(
            &owner,
            Display::Block,
            scope_default
        ));
        assert!(!vertical_rl_child_scope(
            &plain,
            Display::Block,
            scope_default
        ));
        // Inside an already-admitted scope, every element propagates.
        assert!(vertical_rl_child_scope(&plain, Display::Block, scope_in));
    }

    #[test]
    fn vertical_lr_transformed_owner_admits_only_block_flex_grid_with_ltr_and_2d_transform() {
        let base = styled_box(
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-lr",
            vec![],
        );
        assert!(safe_vertical_lr_transformed_owner(&base, Display::Block));
        for (css, display, expected) in [
            (
                "display:flex;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-lr",
                Display::Flex,
                true,
            ),
            (
                "display:grid;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-lr",
                Display::Grid,
                true,
            ),
            (
                "display:inline-block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-lr",
                Display::InlineBlock,
                false,
            ),
            (
                "display:inline-flex;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-lr",
                Display::InlineFlex,
                false,
            ),
        ] {
            let el = styled_box(css, vec![]);
            assert_eq!(
                safe_vertical_lr_transformed_owner(&el, display),
                expected,
                "{css}"
            );
        }
        // Accepts the admitted writing-mode across `direction: ltr` and
        // `direction: rtl`; still rejects vertical-rl, sideways-lr, no
        // transform, and missing height (the mixed-direction nested
        // descendant case is covered by
        // `vertical_lr_scope_admits_inheriting_descendants_and_breaks_on_orthogonal_or_direction_mismatch`).
        let rtl = styled_box(
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-lr;direction:rtl",
            vec![],
        );
        assert!(safe_vertical_lr_transformed_owner(&rtl, Display::Block));
        for css in [
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-rl",
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-lr",
            "display:block;width:100px;height:80px;writing-mode:vertical-lr",
            "display:block;width:100px;transform:translate(1px,2px);writing-mode:vertical-lr",
        ] {
            assert!(
                !safe_vertical_lr_transformed_owner(&styled_box(css, vec![]), Display::Block),
                "{css}"
            );
        }
    }

    #[test]
    fn vertical_lr_scope_admits_inheriting_descendants_and_breaks_on_orthogonal_or_direction_mismatch(
    ) {
        let child = styled_box("display:block", vec![]);
        let scope_in = Scope {
            vertical_lr_owner: true,
            ..Scope::default()
        };
        let scope_out = Scope::default();
        assert!(inside_vertical_lr_owner(&child, scope_in));
        assert!(!inside_vertical_lr_owner(&child, scope_out));
        assert!(!breaks_vertical_lr_owner(&child, scope_in));
        assert!(!breaks_vertical_lr_owner(&child, scope_out));
        let keep = styled_box(
            "display:block;writing-mode:vertical-lr;direction:ltr",
            vec![],
        );
        assert!(inside_vertical_lr_owner(&keep, scope_in));
        assert!(!breaks_vertical_lr_owner(&keep, scope_in));
        for css in [
            "writing-mode:horizontal-tb",
            "writing-mode:vertical-rl",
            "direction:rtl",
        ] {
            let bad = styled_box(&format!("display:block;{css}"), vec![]);
            assert!(!inside_vertical_lr_owner(&bad, scope_in), "{css}");
            assert!(breaks_vertical_lr_owner(&bad, scope_in), "{css}");
            assert!(!breaks_vertical_lr_owner(&bad, scope_out), "{css} outside");
        }
    }

    #[test]
    fn vertical_lr_child_scope_propagates_scope_or_elects_admitted_owner() {
        let owner_css = "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-lr";
        let owner = styled_box(owner_css, vec![]);
        let plain = styled_box("display:block", vec![]);
        let scope_default = Scope::default();
        let scope_in = Scope {
            vertical_lr_owner: true,
            ..Scope::default()
        };
        assert!(vertical_lr_child_scope(
            &owner,
            Display::Block,
            scope_default
        ));
        assert!(!vertical_lr_child_scope(
            &plain,
            Display::Block,
            scope_default
        ));
        assert!(vertical_lr_child_scope(&plain, Display::Block, scope_in));
    }

    #[test]
    fn vertical_rl_rtl_owner_scope_accepts_matching_direction_and_breaks_on_ltr_descendant() {
        // An admitted rtl owner's child scope carries `rtl_owner: true`; a
        // descendant that inherits (empty direction) or re-declares `rtl`
        // stays inside, and an explicit `direction: ltr` drops out.
        let scope_rtl = Scope {
            vertical_rl_owner: true,
            rtl_owner: true,
            ..Scope::default()
        };
        let inherit = styled_box("display:block", vec![]);
        let keep = styled_box(
            "display:block;writing-mode:vertical-rl;direction:rtl",
            vec![],
        );
        let flip = styled_box("display:block;direction:ltr", vec![]);
        assert!(inside_vertical_rl_owner(&inherit, scope_rtl));
        assert!(!breaks_vertical_rl_owner(&inherit, scope_rtl));
        assert!(inside_vertical_rl_owner(&keep, scope_rtl));
        assert!(!breaks_vertical_rl_owner(&keep, scope_rtl));
        assert!(!inside_vertical_rl_owner(&flip, scope_rtl));
        assert!(breaks_vertical_rl_owner(&flip, scope_rtl));
        // The opposite — an ltr owner with an `rtl` descendant — stays rejected.
        let scope_ltr = Scope {
            vertical_rl_owner: true,
            ..Scope::default()
        };
        let flip_other_way = styled_box("display:block;direction:rtl", vec![]);
        assert!(!inside_vertical_rl_owner(&flip_other_way, scope_ltr));
        assert!(breaks_vertical_rl_owner(&flip_other_way, scope_ltr));
    }

    #[test]
    fn vertical_lr_rtl_owner_scope_accepts_matching_direction_and_breaks_on_ltr_descendant() {
        let scope_rtl = Scope {
            vertical_lr_owner: true,
            rtl_owner: true,
            ..Scope::default()
        };
        let inherit = styled_box("display:block", vec![]);
        let keep = styled_box(
            "display:block;writing-mode:vertical-lr;direction:rtl",
            vec![],
        );
        let flip = styled_box("display:block;direction:ltr", vec![]);
        assert!(inside_vertical_lr_owner(&inherit, scope_rtl));
        assert!(!breaks_vertical_lr_owner(&inherit, scope_rtl));
        assert!(inside_vertical_lr_owner(&keep, scope_rtl));
        assert!(!breaks_vertical_lr_owner(&keep, scope_rtl));
        assert!(!inside_vertical_lr_owner(&flip, scope_rtl));
        assert!(breaks_vertical_lr_owner(&flip, scope_rtl));
    }

    #[test]
    fn rtl_scope_direction_records_new_admissions_and_propagates_existing_scope() {
        let rl_rtl = styled_box(
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-rl;direction:rtl",
            vec![],
        );
        let rl_ltr = styled_box(
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-rl",
            vec![],
        );
        let plain = styled_box("display:block", vec![]);
        let vertical_rl_only = AdmittedOwner {
            vertical_rl: true,
            vertical_lr: false,
            sideways_rl: false,
            sideways_lr: false,
            horizontal_tb_rtl: false,
        };
        let horizontal_tb_rtl_only = AdmittedOwner {
            vertical_rl: false,
            vertical_lr: false,
            sideways_rl: false,
            sideways_lr: false,
            horizontal_tb_rtl: true,
        };
        let sideways_rl_only = AdmittedOwner {
            vertical_rl: false,
            vertical_lr: false,
            sideways_rl: true,
            sideways_lr: false,
            horizontal_tb_rtl: false,
        };
        let sideways_lr_only = AdmittedOwner {
            vertical_rl: false,
            vertical_lr: false,
            sideways_rl: false,
            sideways_lr: true,
            horizontal_tb_rtl: false,
        };
        let no_admission = AdmittedOwner {
            vertical_rl: false,
            vertical_lr: false,
            sideways_rl: false,
            sideways_lr: false,
            horizontal_tb_rtl: false,
        };
        // Newly admitted rtl vertical owner records rtl; newly admitted
        // ltr vertical owner records ltr.
        assert!(rtl_scope_direction(
            &rl_rtl,
            Scope::default(),
            vertical_rl_only
        ));
        assert!(!rtl_scope_direction(
            &rl_ltr,
            Scope::default(),
            vertical_rl_only
        ));
        // The horizontal-tb path admits only rtl owners, so any new
        // admission records rtl.
        assert!(rtl_scope_direction(
            &plain,
            Scope::default(),
            horizontal_tb_rtl_only,
        ));
        // Inherited vertical-rl / horizontal-tb-rtl scopes carry the outer
        // owner's direction forward unchanged.
        let inherited_rtl = Scope {
            vertical_rl_owner: true,
            rtl_owner: true,
            ..Scope::default()
        };
        assert!(rtl_scope_direction(&plain, inherited_rtl, vertical_rl_only));
        let inherited_horizontal_rtl = Scope {
            horizontal_tb_rtl_owner: true,
            rtl_owner: true,
            ..Scope::default()
        };
        assert!(rtl_scope_direction(
            &plain,
            inherited_horizontal_rtl,
            horizontal_tb_rtl_only,
        ));
        let inherited_ltr = Scope {
            vertical_rl_owner: true,
            ..Scope::default()
        };
        assert!(!rtl_scope_direction(
            &plain,
            inherited_ltr,
            vertical_rl_only
        ));
        // Outside any admitted scope, there is no recorded direction.
        assert!(!rtl_scope_direction(&plain, Scope::default(), no_admission));
        // Newly admitted rtl sideways-rl / sideways-lr owners record
        // their own direction; the inherited scopes carry it forward.
        let sw_rtl = styled_box(
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-rl;direction:rtl",
            vec![],
        );
        let sw_ltr = styled_box(
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-lr",
            vec![],
        );
        assert!(rtl_scope_direction(
            &sw_rtl,
            Scope::default(),
            sideways_rl_only
        ));
        assert!(!rtl_scope_direction(
            &sw_ltr,
            Scope::default(),
            sideways_lr_only
        ));
        let inherited_sw_rtl = Scope {
            sideways_rl_owner: true,
            rtl_owner: true,
            ..Scope::default()
        };
        assert!(rtl_scope_direction(
            &plain,
            inherited_sw_rtl,
            sideways_rl_only
        ));
        let inherited_sw_ltr = Scope {
            sideways_lr_owner: true,
            ..Scope::default()
        };
        assert!(!rtl_scope_direction(
            &plain,
            inherited_sw_ltr,
            sideways_lr_only,
        ));
    }

    #[test]
    fn horizontal_tb_rtl_transformed_owner_admits_block_flex_grid_and_tracks_scope_breaks() {
        // Admits rtl horizontal-tb + 2D transform with definite height
        // across block / flex / grid displays.
        for (css, display) in [
            (
                "display:block;width:100px;height:80px;transform:translate(1px,2px);direction:rtl",
                Display::Block,
            ),
            (
                "display:flex;width:100px;height:80px;transform:translate(1px,2px);direction:rtl",
                Display::Flex,
            ),
            (
                "display:grid;width:100px;height:80px;transform:translate(1px,2px);direction:rtl",
                Display::Grid,
            ),
        ] {
            let el = styled_box(css, vec![]);
            assert!(
                safe_horizontal_tb_rtl_transformed_owner(&el, display),
                "{css}"
            );
        }
        // Rejects the ltr owner (that path stays the unscoped default),
        // inline displays, no transform, missing height, and an explicit
        // non-horizontal-tb writing mode.
        for (css, display) in [
            (
                "display:block;width:100px;height:80px;transform:translate(1px,2px)",
                Display::Block,
            ),
            (
                "display:inline-block;width:100px;height:80px;transform:translate(1px,2px);direction:rtl",
                Display::InlineBlock,
            ),
            (
                "display:block;width:100px;height:80px;direction:rtl",
                Display::Block,
            ),
            (
                "display:block;width:100px;transform:translate(1px,2px);direction:rtl",
                Display::Block,
            ),
            (
                "display:block;width:100px;height:80px;transform:translate(1px,2px);direction:rtl;writing-mode:vertical-rl",
                Display::Block,
            ),
        ] {
            assert!(
                !safe_horizontal_tb_rtl_transformed_owner(&styled_box(css, vec![]), display),
                "{css}"
            );
        }
        // Scope: an admitted descendant that flips `direction: ltr`
        // triggers `breaks_horizontal_tb_rtl_owner`; outside the scope the
        // predicate is a no-op.
        let scope_in = Scope {
            horizontal_tb_rtl_owner: true,
            rtl_owner: true,
            ..Scope::default()
        };
        let scope_out = Scope::default();
        let inherit = styled_box("display:block", vec![]);
        let flip = styled_box("display:block;direction:ltr", vec![]);
        let orthogonal = styled_box("display:block;writing-mode:vertical-rl", vec![]);
        assert!(!breaks_horizontal_tb_rtl_owner(&inherit, scope_in));
        assert!(breaks_horizontal_tb_rtl_owner(&flip, scope_in));
        assert!(breaks_horizontal_tb_rtl_owner(&orthogonal, scope_in));
        assert!(!breaks_horizontal_tb_rtl_owner(&flip, scope_out));
    }

    #[test]
    fn sideways_rl_transformed_owner_admits_block_flex_grid_across_ltr_and_rtl_with_2d_transform() {
        let base = styled_box(
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-rl",
            vec![],
        );
        assert!(safe_sideways_rl_transformed_owner(&base, Display::Block));
        // Different displays: Block / Flex / Grid admitted;
        // InlineBlock / InlineFlex rejected.
        for (css, display, expected) in [
            (
                "display:flex;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-rl",
                Display::Flex,
                true,
            ),
            (
                "display:grid;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-rl",
                Display::Grid,
                true,
            ),
            (
                "display:inline-block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-rl",
                Display::InlineBlock,
                false,
            ),
            (
                "display:inline-flex;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-rl",
                Display::InlineFlex,
                false,
            ),
        ] {
            let el = styled_box(css, vec![]);
            assert_eq!(
                safe_sideways_rl_transformed_owner(&el, display),
                expected,
                "{css}"
            );
        }
        // Accepts the admitted writing-mode across `direction: ltr` and
        // `direction: rtl`; rejects other writing modes, a missing
        // transform, and a missing height.
        let rtl = styled_box(
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-rl;direction:rtl",
            vec![],
        );
        assert!(safe_sideways_rl_transformed_owner(&rtl, Display::Block));
        for css in [
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-lr",
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-rl",
            "display:block;width:100px;height:80px;transform:translate(1px,2px)",
            "display:block;width:100px;height:80px;writing-mode:sideways-rl",
            "display:block;width:100px;transform:translate(1px,2px);writing-mode:sideways-rl",
        ] {
            assert!(
                !safe_sideways_rl_transformed_owner(&styled_box(css, vec![]), Display::Block),
                "{css}"
            );
        }
    }

    #[test]
    fn sideways_rl_scope_admits_inheriting_descendants_and_breaks_on_orthogonal_or_direction_mismatch(
    ) {
        let child = styled_box("display:block", vec![]);
        let scope_in = Scope {
            sideways_rl_owner: true,
            ..Scope::default()
        };
        let scope_out = Scope::default();
        assert!(inside_sideways_rl_owner(&child, scope_in));
        assert!(!inside_sideways_rl_owner(&child, scope_out));
        assert!(!breaks_sideways_rl_owner(&child, scope_in));
        assert!(!breaks_sideways_rl_owner(&child, scope_out));
        // Explicit sideways-rl + ltr stays inside.
        let keep = styled_box(
            "display:block;writing-mode:sideways-rl;direction:ltr",
            vec![],
        );
        assert!(inside_sideways_rl_owner(&keep, scope_in));
        assert!(!breaks_sideways_rl_owner(&keep, scope_in));
        // Orthogonal / cousin writing-mode or a direction flip breaks.
        for css in [
            "writing-mode:horizontal-tb",
            "writing-mode:vertical-rl",
            "writing-mode:sideways-lr",
            "direction:rtl",
        ] {
            let bad = styled_box(&format!("display:block;{css}"), vec![]);
            assert!(!inside_sideways_rl_owner(&bad, scope_in), "{css}");
            assert!(breaks_sideways_rl_owner(&bad, scope_in), "{css}");
            assert!(!breaks_sideways_rl_owner(&bad, scope_out), "{css} outside");
        }
    }

    #[test]
    fn sideways_rl_child_scope_propagates_scope_or_elects_admitted_owner() {
        let owner_css = "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-rl";
        let owner = styled_box(owner_css, vec![]);
        let plain = styled_box("display:block", vec![]);
        let scope_default = Scope::default();
        let scope_in = Scope {
            sideways_rl_owner: true,
            ..Scope::default()
        };
        assert!(sideways_rl_child_scope(
            &owner,
            Display::Block,
            scope_default
        ));
        assert!(!sideways_rl_child_scope(
            &plain,
            Display::Block,
            scope_default
        ));
        assert!(sideways_rl_child_scope(&plain, Display::Block, scope_in));
    }

    #[test]
    fn sideways_rl_rtl_owner_scope_accepts_matching_direction_and_breaks_on_ltr_descendant() {
        let scope_rtl = Scope {
            sideways_rl_owner: true,
            rtl_owner: true,
            ..Scope::default()
        };
        let inherit = styled_box("display:block", vec![]);
        let keep = styled_box(
            "display:block;writing-mode:sideways-rl;direction:rtl",
            vec![],
        );
        let flip = styled_box("display:block;direction:ltr", vec![]);
        assert!(inside_sideways_rl_owner(&inherit, scope_rtl));
        assert!(!breaks_sideways_rl_owner(&inherit, scope_rtl));
        assert!(inside_sideways_rl_owner(&keep, scope_rtl));
        assert!(!breaks_sideways_rl_owner(&keep, scope_rtl));
        assert!(!inside_sideways_rl_owner(&flip, scope_rtl));
        assert!(breaks_sideways_rl_owner(&flip, scope_rtl));
        // An ltr owner with an `rtl` descendant stays rejected.
        let scope_ltr = Scope {
            sideways_rl_owner: true,
            ..Scope::default()
        };
        let flip_other_way = styled_box("display:block;direction:rtl", vec![]);
        assert!(!inside_sideways_rl_owner(&flip_other_way, scope_ltr));
        assert!(breaks_sideways_rl_owner(&flip_other_way, scope_ltr));
    }

    #[test]
    fn sideways_lr_transformed_owner_admits_block_flex_grid_across_ltr_and_rtl_with_2d_transform() {
        let base = styled_box(
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-lr",
            vec![],
        );
        assert!(safe_sideways_lr_transformed_owner(&base, Display::Block));
        for (css, display, expected) in [
            (
                "display:flex;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-lr",
                Display::Flex,
                true,
            ),
            (
                "display:grid;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-lr",
                Display::Grid,
                true,
            ),
            (
                "display:inline-block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-lr",
                Display::InlineBlock,
                false,
            ),
            (
                "display:inline-flex;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-lr",
                Display::InlineFlex,
                false,
            ),
        ] {
            let el = styled_box(css, vec![]);
            assert_eq!(
                safe_sideways_lr_transformed_owner(&el, display),
                expected,
                "{css}"
            );
        }
        let rtl = styled_box(
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-lr;direction:rtl",
            vec![],
        );
        assert!(safe_sideways_lr_transformed_owner(&rtl, Display::Block));
        for css in [
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-rl",
            "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:vertical-lr",
            "display:block;width:100px;height:80px;writing-mode:sideways-lr",
            "display:block;width:100px;transform:translate(1px,2px);writing-mode:sideways-lr",
        ] {
            assert!(
                !safe_sideways_lr_transformed_owner(&styled_box(css, vec![]), Display::Block),
                "{css}"
            );
        }
    }

    #[test]
    fn sideways_lr_scope_admits_inheriting_descendants_and_breaks_on_orthogonal_or_direction_mismatch(
    ) {
        let child = styled_box("display:block", vec![]);
        let scope_in = Scope {
            sideways_lr_owner: true,
            ..Scope::default()
        };
        let scope_out = Scope::default();
        assert!(inside_sideways_lr_owner(&child, scope_in));
        assert!(!inside_sideways_lr_owner(&child, scope_out));
        assert!(!breaks_sideways_lr_owner(&child, scope_in));
        assert!(!breaks_sideways_lr_owner(&child, scope_out));
        let keep = styled_box(
            "display:block;writing-mode:sideways-lr;direction:ltr",
            vec![],
        );
        assert!(inside_sideways_lr_owner(&keep, scope_in));
        assert!(!breaks_sideways_lr_owner(&keep, scope_in));
        for css in [
            "writing-mode:horizontal-tb",
            "writing-mode:vertical-lr",
            "writing-mode:sideways-rl",
            "direction:rtl",
        ] {
            let bad = styled_box(&format!("display:block;{css}"), vec![]);
            assert!(!inside_sideways_lr_owner(&bad, scope_in), "{css}");
            assert!(breaks_sideways_lr_owner(&bad, scope_in), "{css}");
            assert!(!breaks_sideways_lr_owner(&bad, scope_out), "{css} outside");
        }
    }

    #[test]
    fn sideways_lr_child_scope_propagates_scope_or_elects_admitted_owner() {
        let owner_css = "display:block;width:100px;height:80px;transform:translate(1px,2px);writing-mode:sideways-lr";
        let owner = styled_box(owner_css, vec![]);
        let plain = styled_box("display:block", vec![]);
        let scope_default = Scope::default();
        let scope_in = Scope {
            sideways_lr_owner: true,
            ..Scope::default()
        };
        assert!(sideways_lr_child_scope(
            &owner,
            Display::Block,
            scope_default
        ));
        assert!(!sideways_lr_child_scope(
            &plain,
            Display::Block,
            scope_default
        ));
        assert!(sideways_lr_child_scope(&plain, Display::Block, scope_in));
    }

    #[test]
    fn sideways_lr_rtl_owner_scope_accepts_matching_direction_and_breaks_on_ltr_descendant() {
        let scope_rtl = Scope {
            sideways_lr_owner: true,
            rtl_owner: true,
            ..Scope::default()
        };
        let inherit = styled_box("display:block", vec![]);
        let keep = styled_box(
            "display:block;writing-mode:sideways-lr;direction:rtl",
            vec![],
        );
        let flip = styled_box("display:block;direction:ltr", vec![]);
        assert!(inside_sideways_lr_owner(&inherit, scope_rtl));
        assert!(!breaks_sideways_lr_owner(&inherit, scope_rtl));
        assert!(inside_sideways_lr_owner(&keep, scope_rtl));
        assert!(!breaks_sideways_lr_owner(&keep, scope_rtl));
        assert!(!inside_sideways_lr_owner(&flip, scope_rtl));
        assert!(breaks_sideways_lr_owner(&flip, scope_rtl));
    }

    struct Cap32Spec<'a> {
        count: usize,
        owner: usize,
        main: f32,
        height: f32,
        direction: &'a str,
        wrap: bool,
        align_content: Option<&'a str>,
    }

    // Build a row or wrap row matching one `flex-row-cap32-chrome-control.mjs`
    // probe scenario. The owner slot carries `transform:translate(1px,2px)`
    // and a fixed descendant, exactly as the probe emits.
    fn cap32_probe_row(
        spec: &Cap32Spec<'_>,
        item_style: impl Fn(usize) -> String,
    ) -> crate::style::StyledElement {
        assert!(spec.count >= 2 && spec.owner < spec.count);
        let fixed_leaf = StyledNode::Element(styled_box(
            "display:block;position:fixed;left:0px;top:0px;width:10px;height:10px",
            vec![],
        ));
        let mut children = Vec::with_capacity(spec.count);
        for i in 0..spec.count {
            let base = format!("display:block;width:40px;height:40px;{}", item_style(i));
            if i == spec.owner {
                let styled = format!("{base};transform:translate(1px,2px)");
                children.push(StyledNode::Element(styled_box(
                    &styled,
                    vec![fixed_leaf.clone()],
                )));
            } else {
                children.push(StyledNode::Element(styled_box(&base, vec![])));
            }
        }
        let wrap_css = if spec.wrap { "flex-wrap:wrap;" } else { "" };
        let align_css = spec
            .align_content
            .map(|v| format!("align-content:{v};"))
            .unwrap_or_default();
        let (main, height, direction) = (spec.main, spec.height, spec.direction);
        let parent_css = format!(
            "display:flex;{wrap_css}{align_css}flex-direction:{direction};\
             width:{main}px;height:{height}px"
        );
        styled_box(&parent_css, children)
    }

    // Reconstruct a probe scenario's row from its scenarioIdx. Returns
    // `(row, is_wrap, main_px)`.
    fn cap32_scenario(
        scenario: usize,
        owner: usize,
        direction: &str,
    ) -> (crate::style::StyledElement, bool, f32) {
        match scenario {
            0 => {
                let spec = Cap32Spec {
                    count: 17,
                    owner,
                    main: 340.0,
                    height: 80.0,
                    direction,
                    wrap: false,
                    align_content: None,
                };
                (
                    cap32_probe_row(&spec, |_| "flex:1 1 20px".to_string()),
                    false,
                    340.0,
                )
            }
            1 => {
                let spec = Cap32Spec {
                    count: 20,
                    owner,
                    main: 400.0,
                    height: 80.0,
                    direction,
                    wrap: false,
                    align_content: None,
                };
                (
                    cap32_probe_row(&spec, |_| "flex:1 1 20px".to_string()),
                    false,
                    400.0,
                )
            }
            2 => {
                let spec = Cap32Spec {
                    count: 24,
                    owner,
                    main: 480.0,
                    height: 80.0,
                    direction,
                    wrap: false,
                    align_content: None,
                };
                (
                    cap32_probe_row(&spec, |_| "flex:1 1 20px".to_string()),
                    false,
                    480.0,
                )
            }
            3 => {
                let spec = Cap32Spec {
                    count: 28,
                    owner,
                    main: 560.0,
                    height: 80.0,
                    direction,
                    wrap: false,
                    align_content: None,
                };
                (
                    cap32_probe_row(&spec, |_| "flex:1 1 20px".to_string()),
                    false,
                    560.0,
                )
            }
            4 => {
                let spec = Cap32Spec {
                    count: 32,
                    owner,
                    main: 640.0,
                    height: 80.0,
                    direction,
                    wrap: false,
                    align_content: None,
                };
                (
                    cap32_probe_row(&spec, |_| "flex:1 1 20px".to_string()),
                    false,
                    640.0,
                )
            }
            5 => {
                let spec = Cap32Spec {
                    count: 32,
                    owner,
                    main: 512.0,
                    height: 80.0,
                    direction,
                    wrap: false,
                    align_content: None,
                };
                (
                    cap32_probe_row(&spec, |_| "flex-basis:20px;flex-shrink:1".to_string()),
                    false,
                    512.0,
                )
            }
            6 => {
                let spec = Cap32Spec {
                    count: 20,
                    owner,
                    main: 400.0,
                    height: 80.0,
                    direction,
                    wrap: false,
                    align_content: None,
                };
                (
                    cap32_probe_row(&spec, |i| format!("flex-basis:16px;flex-grow:{}", i % 2)),
                    false,
                    400.0,
                )
            }
            7 => {
                let spec = Cap32Spec {
                    count: 17,
                    owner,
                    main: 240.0,
                    height: 200.0,
                    direction,
                    wrap: true,
                    align_content: Some("flex-start"),
                };
                (
                    cap32_probe_row(&spec, |_| "flex:1 1 60px".to_string()),
                    true,
                    240.0,
                )
            }
            8 => {
                let spec = Cap32Spec {
                    count: 24,
                    owner,
                    main: 240.0,
                    height: 240.0,
                    direction,
                    wrap: true,
                    align_content: Some("flex-start"),
                };
                (
                    cap32_probe_row(&spec, |_| "flex:1 1 60px".to_string()),
                    true,
                    240.0,
                )
            }
            9 => {
                let spec = Cap32Spec {
                    count: 32,
                    owner,
                    main: 240.0,
                    height: 320.0,
                    direction,
                    wrap: true,
                    align_content: Some("flex-start"),
                };
                (
                    cap32_probe_row(&spec, |_| "flex:1 1 60px".to_string()),
                    true,
                    240.0,
                )
            }
            _ => unreachable!("scenario {scenario}"),
        }
    }

    #[test]
    fn row_flex_cap32_matches_chrome158() {
        // Every case the Chrome 158 probe captured — 17..=32 items with
        // literal factors, both `row` and `row-reverse`, non-wrap and wrap —
        // must be admitted and, where non-wrap, allocate the owner's main-axis
        // width to within 1/64 px of Chrome.
        use sha2::Digest;
        let oracle: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/fixed-flex-row-cap32-chrome158.json"
        ))
        .unwrap();
        assert_eq!(oracle["browser"], "158.0.8127.88");
        assert_eq!(
            oracle["executableSha256"],
            "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
        );
        assert_eq!(
            oracle["probeSha256"],
            format!(
                "{:x}",
                sha2::Sha256::digest(include_bytes!(
                    "../../../../scripts/flex-row-cap32-chrome-control.mjs"
                ))
            )
        );
        let cases = oracle["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 60);
        for case in cases {
            let direction = case["direction"].as_str().unwrap();
            let scenario = usize::try_from(case["scenarioIdx"].as_u64().unwrap()).unwrap();
            let owner = usize::try_from(case["owner"].as_u64().unwrap()).unwrap();
            let (row, is_wrap, main) = cap32_scenario(scenario, owner, direction);
            if is_wrap {
                assert!(
                    safe_wrapping_flex_parent(&row),
                    "wrap {direction} scenario {scenario} owner {owner} must admit"
                );
            } else {
                assert!(
                    safe_multi_row_parent(&row),
                    "non-wrap {direction} scenario {scenario} owner {owner} must admit"
                );
                let count = row.children.len();
                let sizes = vec![(40.0f32, 40.0f32); count];
                let widths = literal_flex_widths(&row, f64::from(main), &sizes)
                    .expect("literal_flex_widths admits");
                let chrome_width = case["initial"]["rects"][0][2].as_f64().unwrap();
                let got = widths[owner];
                assert!(
                    (got - chrome_width).abs() <= 1.0 / 64.0 + 1e-9,
                    "non-wrap {direction} scenario {scenario} owner {owner}: \
                     width {got} vs Chrome {chrome_width}"
                );
            }
        }
    }

    // Mirror of `scripts/flex-percentage-basis-chrome-control.mjs`'s scenarios
    // array. Each entry is `(basis%, grow, shrink)` per item; owner is item 0.
    // Kept small by expanding runs through helper constructors below.
    fn percent_basis_scenarios() -> Vec<Vec<(f32, u32, u32)>> {
        fn uniform(count: usize, basis: f32, grow: u32, shrink: u32) -> Vec<(f32, u32, u32)> {
            (0..count).map(|_| (basis, grow, shrink)).collect()
        }
        vec![
            vec![(25.0, 0, 0), (25.0, 0, 0)],
            vec![(25.0, 1, 0), (25.0, 1, 0)],
            vec![(50.0, 0, 0), (50.0, 0, 0)],
            vec![(25.0, 0, 0), (25.0, 0, 0), (25.0, 0, 0)],
            vec![(50.0, 0, 0), (25.0, 0, 0), (25.0, 0, 0)],
            uniform(4, 10.0, 0, 0),
            uniform(4, 25.0, 0, 0),
            uniform(4, 10.0, 1, 0),
            uniform(4, 50.0, 0, 1),
            uniform(5, 20.0, 0, 0),
            uniform(8, 10.0, 0, 0),
            uniform(8, 10.0, 1, 0),
            uniform(8, 25.0, 0, 1),
            uniform(10, 10.0, 0, 0),
            uniform(16, 5.0, 0, 0),
            uniform(16, 5.0, 1, 0),
        ]
    }

    // Reconstruct one probe case: 400 px row, owner is item 0 with
    // `transform:translate(1px,2px)` and a fixed descendant. Siblings are
    // plain divs. Each item carries literal `width:40px;height:40px` plus
    // the scenario's percentage basis / grow / shrink longhands.
    fn percent_basis_row(
        scenario: &[(f32, u32, u32)],
        direction: &str,
    ) -> crate::style::StyledElement {
        let fixed_leaf = StyledNode::Element(styled_box(
            "display:block;position:fixed;left:0px;top:0px;width:10px;height:10px",
            vec![],
        ));
        let mut children = Vec::with_capacity(scenario.len());
        for (i, (basis, grow, shrink)) in scenario.iter().enumerate() {
            let base = format!(
                "display:block;width:40px;height:40px;\
                 flex-basis:{basis}%;flex-grow:{grow};flex-shrink:{shrink}"
            );
            if i == 0 {
                let owned = format!("{base};transform:translate(1px,2px)");
                children.push(StyledNode::Element(styled_box(
                    &owned,
                    vec![fixed_leaf.clone()],
                )));
            } else {
                children.push(StyledNode::Element(styled_box(&base, vec![])));
            }
        }
        let parent_css = format!("display:flex;flex-direction:{direction};width:400px;height:40px");
        styled_box(&parent_css, children)
    }

    #[test]
    fn row_flex_percentage_basis_matches_chrome158() {
        // Every case the Chrome 158 probe captured — 2..=16 items with
        // `flex-basis:<percent>` on both `row` and `row-reverse` — must be
        // admitted, and every per-item allocated width must match Chrome's
        // reported layout rectangle to within 1/64 px.
        use sha2::Digest;
        let oracle: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/fixed-flex-percentage-basis-chrome158.json"
        ))
        .unwrap();
        assert_eq!(oracle["browser"], "158.0.8127.88");
        assert_eq!(
            oracle["executableSha256"],
            "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
        );
        assert_eq!(
            oracle["probeSha256"],
            format!(
                "{:x}",
                sha2::Sha256::digest(include_bytes!(
                    "../../../../scripts/flex-percentage-basis-chrome-control.mjs"
                ))
            )
        );
        let scenarios = percent_basis_scenarios();
        let cases = oracle["cases"].as_array().unwrap();
        assert_eq!(cases.len(), scenarios.len() * 2);
        for case in cases {
            let direction = case["direction"].as_str().unwrap();
            let scenario_idx = usize::try_from(case["scenarioIdx"].as_u64().unwrap()).unwrap();
            let scenario = &scenarios[scenario_idx];
            let row = percent_basis_row(scenario, direction);
            assert!(
                safe_multi_row_parent(&row),
                "{direction} scenario {scenario_idx}: percentage basis must admit"
            );
            let sizes = vec![(40.0f32, 40.0f32); scenario.len()];
            let widths = literal_flex_widths(&row, 400.0, &sizes)
                .expect("literal_flex_widths admits percentage basis");
            let chrome_items = case["initial"]["items"].as_array().unwrap();
            assert_eq!(widths.len(), chrome_items.len());
            for (i, (got, chrome)) in widths.iter().zip(chrome_items).enumerate() {
                let chrome_width = chrome[2].as_f64().unwrap();
                assert!(
                    (got - chrome_width).abs() <= 1.0 / 64.0 + 1e-9,
                    "{direction} scenario {scenario_idx} item {i}: \
                     width {got} vs Chrome {chrome_width}"
                );
            }
        }
    }

    fn mixed_percent_wrap_row(
        count: usize,
        basis_at: impl Fn(usize) -> String,
    ) -> crate::style::StyledElement {
        let fixed_leaf = StyledNode::Element(styled_box(
            "display:block;position:fixed;left:0px;top:0px;width:10px;height:10px",
            vec![],
        ));
        let mut children = Vec::with_capacity(count);
        for i in 0..count {
            let basis = basis_at(i);
            let base =
                format!("display:block;width:40px;height:40px;{basis};flex-grow:0;flex-shrink:0");
            if i == 0 {
                let owned = format!("{base};transform:translate(1px,2px)");
                children.push(StyledNode::Element(styled_box(
                    &owned,
                    vec![fixed_leaf.clone()],
                )));
            } else {
                children.push(StyledNode::Element(styled_box(&base, vec![])));
            }
        }
        styled_box(
            "display:flex;flex-wrap:wrap;flex-direction:row;\
             width:400px;height:80px;align-content:flex-start",
            children,
        )
    }

    #[test]
    fn row_flex_percentage_basis_rejects_wrap_with_mixed_px_and_percent() {
        // Wrap resolves a percentage basis against the first-line main size,
        // which the pure path cannot compute without laying every prior line
        // out: percent 10 of 400 px answers 40 px whether or not it still
        // fits, and Chrome would recompute it against a shorter first line
        // once items wrap. 4..=8 items mixing literal `px` and `%` basis
        // prove the wrapping admission stays narrow; a pure-`px` wrap row
        // of the same count still admits, so the narrowing is deliberate.
        for count in 4..=8 {
            let mixed = mixed_percent_wrap_row(count, |i| {
                if i.is_multiple_of(2) {
                    "flex-basis:20px".to_string()
                } else {
                    "flex-basis:10%".to_string()
                }
            });
            assert!(
                !safe_wrapping_flex_parent(&mixed),
                "wrap row with mixed px + percent basis must stay rejected \
                 ({count} items)"
            );
            // Dropping the percentages leaves every proof input literal px:
            // the wrap admission accepts the same row shape. So the
            // rejection above hinges on the mixed percentage basis, not on
            // the owner, the fixed descendant, or the wrap profile itself.
            let pure_px = mixed_percent_wrap_row(count, |_| "flex-basis:20px".to_string());
            assert!(
                safe_wrapping_flex_parent(&pure_px),
                "wrap row with pure px basis admits the baseline shape \
                 ({count} items)"
            );
        }
    }
    // Mirror of `scripts/flex-wrap-reverse-chrome-control.mjs`'s scenarios
    // array: `(container-width, container-height, per-item (basis, grow))`.
    // Every item carries `width:40px;height:40px` plus the literal flex
    // longhands below. Owner is the probe's `owner` index.
    type WrapReverseScenario = (f32, f32, Vec<(f32, u32)>);

    fn wrap_reverse_scenarios() -> Vec<WrapReverseScenario> {
        fn uniform(count: usize, basis: f32, grow: u32) -> Vec<(f32, u32)> {
            (0..count).map(|_| (basis, grow)).collect()
        }
        vec![
            (120.0, 80.0, uniform(4, 60.0, 1)),
            (180.0, 120.0, uniform(8, 60.0, 1)),
            (240.0, 120.0, uniform(12, 60.0, 1)),
            (240.0, 160.0, uniform(16, 60.0, 1)),
            (
                180.0,
                120.0,
                vec![
                    (60.0, 1),
                    (60.0, 2),
                    (60.0, 3),
                    (60.0, 0),
                    (60.0, 1),
                    (60.0, 1),
                    (60.0, 2),
                    (60.0, 0),
                ],
            ),
        ]
    }

    fn wrap_reverse_row(
        scenario: &WrapReverseScenario,
        direction: &str,
        owner: usize,
    ) -> crate::style::StyledElement {
        let fixed_leaf = StyledNode::Element(styled_box(
            "display:block;position:fixed;left:50%;top:50%;width:25%;height:50%",
            vec![],
        ));
        let (width, height, items) = scenario;
        let mut children = Vec::with_capacity(items.len());
        for (i, (basis, grow)) in items.iter().enumerate() {
            let base = format!(
                "display:block;width:40px;height:40px;\
                 flex-basis:{basis}px;flex-grow:{grow}"
            );
            if i == owner {
                let owner_css = format!("{base};transform:translate(1px,2px)");
                children.push(StyledNode::Element(styled_box(
                    &owner_css,
                    vec![fixed_leaf.clone()],
                )));
            } else {
                children.push(StyledNode::Element(styled_box(&base, vec![])));
            }
        }
        let parent_css = format!(
            "display:flex;flex-wrap:wrap-reverse;flex-direction:{direction};\
             width:{width}px;height:{height}px"
        );
        styled_box(&parent_css, children)
    }

    #[test]
    fn row_flex_wrap_reverse_matches_chrome158() {
        // Every case the Chrome 158 probe captured — 4 / 8 / 12 / 16 items
        // with literal flex factors, `row` and `row-reverse`, flex-wrap:
        // wrap-reverse — must admit and allocate every per-item width to
        // within 1/64 px of Chrome's reported layout rectangle.
        use sha2::Digest;
        let oracle: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/fixed-flex-wrap-reverse-chrome158.json"
        ))
        .unwrap();
        assert_eq!(oracle["browser"], "158.0.8127.88");
        assert_eq!(
            oracle["executableSha256"],
            "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
        );
        assert_eq!(
            oracle["probeSha256"],
            format!(
                "{:x}",
                sha2::Sha256::digest(include_bytes!(
                    "../../../../scripts/flex-wrap-reverse-chrome-control.mjs"
                ))
            )
        );
        let scenarios = wrap_reverse_scenarios();
        let cases = oracle["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 20);
        for case in cases {
            let direction = case["direction"].as_str().unwrap();
            let scenario_idx = usize::try_from(case["scenarioIdx"].as_u64().unwrap()).unwrap();
            let owner = usize::try_from(case["owner"].as_u64().unwrap()).unwrap();
            let scenario = &scenarios[scenario_idx];
            let row = wrap_reverse_row(scenario, direction, owner);
            assert!(
                safe_wrapping_flex_parent(&row),
                "{direction} scenario {scenario_idx} owner {owner}: wrap-reverse must admit"
            );
            // Verify per-item widths against Chrome. Lines distribute left-to-
            // right by `literal_flex_widths` per line; wrap-reverse only
            // reverses the cross-axis line order, so per-item widths are
            // identical to the same shape under `flex-wrap:wrap`.
            let (parent_width, _, items) = scenario;
            let sizes: Vec<(f32, f32)> = items.iter().map(|_| (40.0_f32, 40.0_f32)).collect();
            let basis: Vec<f64> = items.iter().map(|(b, _)| f64::from(*b)).collect();
            let (lines, _heights) = wrapping_lines(&basis, &sizes, *parent_width, 0.0);
            let chrome_items = case["initial"]["items"].as_array().unwrap();
            assert_eq!(chrome_items.len(), items.len());
            for line in &lines {
                let available = f64::from(*parent_width);
                let mut group = row.clone();
                group.children = row.children[line.clone()].to_vec();
                let widths = literal_flex_widths(&group, available, &sizes[line.clone()])
                    .expect("literal_flex_widths admits a wrap-reverse line");
                for (i, got) in line.clone().zip(widths) {
                    let chrome_width = chrome_items[i][2].as_f64().unwrap();
                    assert!(
                        (got - chrome_width).abs() <= 1.0 / 64.0 + 1e-9,
                        "{direction} scenario {scenario_idx} owner {owner} item {i}: \
                         width {got} vs Chrome {chrome_width}"
                    );
                }
            }
        }
    }

    #[test]
    fn row_flex_wrap_reverse_rejects_mixed_px_and_percent_basis() {
        // Same narrowing as the wrap path: a percentage basis in a
        // wrap-reverse row needs per-line Chrome-driven resolution, so
        // mixing literal `px` with `%` basis across 4..=8 items must stay
        // rejected. Pure-`px` wrap-reverse rows of the same count still
        // admit, so the rejection hinges on the mixed basis, not the owner,
        // the fixed descendant or the wrap-reverse profile itself.
        for count in 4..=8 {
            let mut mixed = mixed_percent_wrap_row(count, |i| {
                if i.is_multiple_of(2) {
                    "flex-basis:20px".to_string()
                } else {
                    "flex-basis:10%".to_string()
                }
            });
            mixed.style.set("flex-wrap", "wrap-reverse".into());
            assert!(
                !safe_wrapping_flex_parent(&mixed),
                "wrap-reverse row with mixed px + percent basis must stay rejected \
                 ({count} items)"
            );
            let mut pure_px = mixed_percent_wrap_row(count, |_| "flex-basis:20px".to_string());
            pure_px.style.set("flex-wrap", "wrap-reverse".into());
            assert!(
                safe_wrapping_flex_parent(&pure_px),
                "wrap-reverse row with pure px basis admits the baseline shape \
                 ({count} items)"
            );
        }
    }

    #[test]
    fn rtl_cross_wm_wrapper_admits_only_top_start_outer_with_htb_rtl_wrapper() {
        let wrapper = styled_box(
            "display:block;position:relative;writing-mode:horizontal-tb;direction:rtl",
            vec![],
        );
        // Vertical-lr ltr outer: inline-start = top, block-start = left.
        // Physical top-left = logical start corner.
        let vlr_ltr = Scope {
            vertical_lr_owner: true,
            rtl_owner: false,
            ..Scope::default()
        };
        assert!(tolerated_rtl_cross_wm_wrapper(&wrapper, vlr_ltr));
        // Sideways-lr rtl outer: sideways-lr's bottom-up inline flipped
        // to top by rtl. Physical top-left = logical start corner.
        let slr_rtl = Scope {
            sideways_lr_owner: true,
            rtl_owner: true,
            ..Scope::default()
        };
        assert!(tolerated_rtl_cross_wm_wrapper(&wrapper, slr_rtl));
        // Every other admitted outer shape stays outside the predicate.
        for scope in [
            Scope {
                horizontal_tb_rtl_owner: true,
                rtl_owner: true,
                ..Scope::default()
            },
            Scope {
                vertical_rl_owner: true,
                ..Scope::default()
            },
            Scope {
                vertical_rl_owner: true,
                rtl_owner: true,
                ..Scope::default()
            },
            Scope {
                vertical_lr_owner: true,
                rtl_owner: true,
                ..Scope::default()
            },
            Scope {
                sideways_rl_owner: true,
                ..Scope::default()
            },
            Scope {
                sideways_rl_owner: true,
                rtl_owner: true,
                ..Scope::default()
            },
            Scope {
                sideways_lr_owner: true,
                rtl_owner: false,
                ..Scope::default()
            },
        ] {
            assert!(!tolerated_rtl_cross_wm_wrapper(&wrapper, scope));
        }
    }

    #[test]
    fn rtl_cross_wm_wrapper_rejects_non_htb_or_non_rtl_wrappers() {
        let vlr_ltr = Scope {
            vertical_lr_owner: true,
            rtl_owner: false,
            ..Scope::default()
        };
        for css in [
            "display:block;position:relative;writing-mode:vertical-rl;direction:rtl",
            "display:block;position:relative;writing-mode:horizontal-tb",
            "display:block;position:relative;direction:rtl",
            "display:block;position:relative;writing-mode:horizontal-tb;direction:ltr",
            "display:block;position:relative;writing-mode:sideways-rl;direction:rtl",
        ] {
            assert!(
                !tolerated_rtl_cross_wm_wrapper(&styled_box(css, vec![]), vlr_ltr),
                "{css}"
            );
        }
        let wrapper = styled_box(
            "display:block;position:relative;writing-mode:horizontal-tb;direction:rtl",
            vec![],
        );
        assert!(tolerated_rtl_cross_wm_wrapper(&wrapper, vlr_ltr));
    }

    #[test]
    fn rtl_cross_wm_wrapper_rejects_new_containing_block_or_position_fixed() {
        let vlr_ltr = Scope {
            vertical_lr_owner: true,
            rtl_owner: false,
            ..Scope::default()
        };
        for css in [
            "display:block;position:relative;writing-mode:horizontal-tb;direction:rtl;transform:translate(3px,4px)",
            "display:block;position:relative;writing-mode:horizontal-tb;direction:rtl;translate:3px 4px",
            "display:block;position:relative;writing-mode:horizontal-tb;direction:rtl;transform-style:preserve-3d;transform:translate(1px,2px)",
            "display:block;position:fixed;writing-mode:horizontal-tb;direction:rtl",
        ] {
            assert!(
                !tolerated_rtl_cross_wm_wrapper(&styled_box(css, vec![]), vlr_ltr),
                "{css}"
            );
        }
    }

    #[test]
    fn rtl_cross_wm_wrapper_single_tolerance_per_scope() {
        let wrapper = styled_box(
            "display:block;position:relative;writing-mode:horizontal-tb;direction:rtl",
            vec![],
        );
        let outer_scope = Scope {
            vertical_lr_owner: true,
            rtl_owner: false,
            ..Scope::default()
        };
        assert!(tolerated_rtl_cross_wm_wrapper(&wrapper, outer_scope));
        let inner_scope = Scope {
            vertical_lr_owner: true,
            rtl_owner: false,
            cross_wm_rtl_wrapper_active: true,
            ..Scope::default()
        };
        assert!(!tolerated_rtl_cross_wm_wrapper(&wrapper, inner_scope));
    }

    #[test]
    fn rtl_cross_wm_wrapper_scope_lets_fixed_leaf_cascade_wm_without_breaking() {
        let scope = Scope {
            vertical_lr_owner: true,
            rtl_owner: false,
            cross_wm_rtl_wrapper_active: true,
            ..Scope::default()
        };
        let inheriting_leaf = styled_box("display:block;position:fixed;left:5px;top:7px", vec![]);
        assert!(!breaks_vertical_lr_owner(&inheriting_leaf, scope));
        let explicit_htb_leaf = styled_box(
            "display:block;position:fixed;left:5px;top:7px;writing-mode:horizontal-tb",
            vec![],
        );
        assert!(!breaks_vertical_lr_owner(&explicit_htb_leaf, scope));
        let ltr_flip_leaf = styled_box(
            "display:block;position:fixed;left:5px;top:7px;direction:ltr",
            vec![],
        );
        assert!(breaks_vertical_lr_owner(&ltr_flip_leaf, scope));
    }

    #[test]
    fn is_top_start_corner_outer_scope_matches_two_narrow_shapes() {
        assert!(is_top_start_corner_outer_scope(Scope {
            vertical_lr_owner: true,
            rtl_owner: false,
            ..Scope::default()
        }));
        assert!(is_top_start_corner_outer_scope(Scope {
            sideways_lr_owner: true,
            rtl_owner: true,
            ..Scope::default()
        }));
        for scope in [
            Scope::default(),
            Scope {
                horizontal_tb_rtl_owner: true,
                rtl_owner: true,
                ..Scope::default()
            },
            Scope {
                vertical_rl_owner: true,
                ..Scope::default()
            },
            Scope {
                vertical_rl_owner: true,
                rtl_owner: true,
                ..Scope::default()
            },
            Scope {
                vertical_lr_owner: true,
                rtl_owner: true,
                ..Scope::default()
            },
            Scope {
                sideways_rl_owner: true,
                rtl_owner: true,
                ..Scope::default()
            },
            Scope {
                sideways_lr_owner: true,
                rtl_owner: false,
                ..Scope::default()
            },
        ] {
            assert!(!is_top_start_corner_outer_scope(scope));
        }
    }

    fn grid_placement_container(case: &serde_json::Value) -> crate::style::StyledElement {
        let cols: Vec<&str> = case["cols"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let rows: Vec<&str> = case["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let owner = case["owner"].as_u64().unwrap() as usize;
        let items = case["items"].as_array().unwrap();
        let children: Vec<StyledNode> = items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let p = item.as_array().unwrap();
                let extra = if i == owner {
                    ";overflow:hidden;transform:translate(1px,0)"
                } else {
                    ""
                };
                let css = format!(
                    "grid-column:{}/{};grid-row:{}/{}{extra}",
                    p[0].as_u64().unwrap(),
                    p[1].as_u64().unwrap(),
                    p[2].as_u64().unwrap(),
                    p[3].as_u64().unwrap(),
                );
                StyledNode::Element(styled_box(&css, vec![]))
            })
            .collect();
        let container_css = format!(
            "display:grid;width:{}px;height:{}px;grid-template-columns:{};\
             grid-template-rows:{};column-gap:{}px;row-gap:{}px",
            case["w"].as_f64().unwrap(),
            case["h"].as_f64().unwrap(),
            cols.join(" "),
            rows.join(" "),
            case["cg"].as_f64().unwrap(),
            case["rg"].as_f64().unwrap(),
        );
        styled_box(&container_css, children)
    }

    fn grid_placement_matches_chrome158_case(case: &serde_json::Value) {
        let container = grid_placement_container(case);
        let owner = case["owner"].as_u64().unwrap() as usize;
        assert!(
            safe_grid_placement_parent(&container),
            "must admit case: {case}"
        );
        let rects = grid_placement_rects(&container).expect("rects");
        let grid = case["measured"]["g"].as_array().unwrap();
        let gx = grid[0].as_f64().unwrap();
        let gy = grid[1].as_f64().unwrap();
        let measured = case["measured"]["children"].as_array().unwrap();
        assert_eq!(rects.len(), measured.len());
        for (i, rect) in rects.iter().enumerate() {
            let want = measured[i].as_array().unwrap();
            let dx = if i == owner { 1.0 } else { 0.0 };
            let got = [
                f64::from(rect[0]) + gx + dx,
                f64::from(rect[1]) + gy,
                f64::from(rect[2]),
                f64::from(rect[3]),
            ];
            for (axis, (a, b)) in got.iter().zip(want.iter()).enumerate() {
                let b = b.as_f64().unwrap();
                assert!(
                    (a - b).abs() <= 1.0 / 64.0 + 1e-9,
                    "child {i} axis {axis}: got {a} vs Chrome {b} ({case})"
                );
            }
        }
    }

    #[test]
    fn grid_placement_matches_chrome158() {
        use sha2::Digest;
        let oracle: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/grid-placement-chrome158.json"
        ))
        .unwrap();
        assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
        assert_eq!(
            oracle["executableSha256"],
            "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
        );
        assert_eq!(
            oracle["probeSha256"],
            format!(
                "{:x}",
                sha2::Sha256::digest(include_bytes!(
                    "../../../../scripts/grid-placement-chrome-control.mjs"
                ))
            )
        );
        let cases = oracle["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 20);
        for case in cases {
            grid_placement_matches_chrome158_case(case);
        }
    }

    #[test]
    fn grid_placement_rejects_auto_flow_and_span_and_name() {
        // Base admissible shape: 2 items in a 2x1 explicit grid.
        let admissible = "display:grid;width:100px;height:30px;\
             grid-template-columns:50px 50px;grid-template-rows:30px;\
             column-gap:0px;row-gap:0px";
        let item_a = StyledNode::Element(styled_box("grid-column:1/2;grid-row:1/2", vec![]));
        let item_b = StyledNode::Element(styled_box("grid-column:2/3;grid-row:1/2", vec![]));
        let base = styled_box(admissible, vec![item_a.clone(), item_b.clone()]);
        assert!(safe_grid_placement_parent(&base));
        // Reject auto-flow.
        let mut with_flow = base.clone();
        with_flow.style.set("grid-auto-flow", "column".into());
        assert!(!safe_grid_placement_parent(&with_flow));
        // Reject grid-auto-columns and grid-auto-rows.
        for prop in ["grid-auto-columns", "grid-auto-rows"] {
            let mut with_auto = base.clone();
            with_auto.style.set(prop, "20px".into());
            assert!(!safe_grid_placement_parent(&with_auto), "{prop}");
        }
        // Reject named lines (non-digit tokens).
        for span in ["span 2", "main / end", "col1 / col3"] {
            let item = StyledNode::Element(styled_box(
                &format!("grid-column:{span};grid-row:1/2"),
                vec![],
            ));
            let bad = styled_box(admissible, vec![item, item_b.clone()]);
            assert!(!safe_grid_placement_parent(&bad), "{span}");
        }
        // Reject grid-template-areas.
        let mut with_areas = base.clone();
        with_areas
            .style
            .set("grid-template-areas", "\"a b\"".into());
        assert!(!safe_grid_placement_parent(&with_areas));
        // Reject when child count is outside 2..=12.
        let too_few = styled_box(admissible, vec![item_a.clone()]);
        assert!(!safe_grid_placement_parent(&too_few));
        let too_many: Vec<StyledNode> = (0..13)
            .map(|_| StyledNode::Element(styled_box("grid-column:1/2;grid-row:1/2", vec![])))
            .collect();
        let overflow = styled_box(admissible, too_many);
        assert!(!safe_grid_placement_parent(&overflow));
    }

    #[test]
    fn grid_placement_cumulative_builds_line_positions() {
        assert_eq!(
            grid_placement_cumulative(&[50.0, 50.0], 0.0),
            [0.0, 50.0, 100.0]
        );
        assert_eq!(
            grid_placement_cumulative(&[30.0, 40.0, 50.0], 4.0),
            [0.0, 34.0, 78.0, 132.0]
        );
    }

    #[test]
    fn grid_placement_line_pair_rejects_everything_but_literal_integers() {
        let style = |value: &str| cascaded(&format!("grid-column:{value}"));
        assert_eq!(
            grid_placement_line_pair(&style("1 / 2"), "grid-column", 3),
            Some((1, 2))
        );
        for value in [
            "span 2", "1", "0 / 2", "1 / 0", "1 / 5", "auto / 2", "-1 / 2",
        ] {
            assert!(
                grid_placement_line_pair(&style(value), "grid-column", 3).is_none(),
                "{value}"
            );
        }
    }
}

#[cfg(test)]
mod flat_numeric_policy_tests {
    use super::*;

    #[test]
    fn affine_flat_3d_numeric_policy_does_not_widen_default_2d_grammar() {
        for name in ["scale", "scalez", "matrix3d"] {
            let args = if name == "matrix3d" {
                "1,0,0,0,0,1,0,0,0,0,1e100,0,0,0,0,1"
            } else {
                "1e100"
            };
            assert!(!valid_function(name, args), "{name}");
            assert!(valid_flat_function(name, args), "{name}");
        }
        assert!(valid_function("scale", "1.25"));
        assert!(valid_flat_function("scale", "1.25"));
        assert!(!valid_flat_function("scale", "not-a-number"));
        assert!(!valid_flat_function("scale", "1,2,3"));
        let style = ComputedStyle::from_pairs([("transform", "scaleZ(1e100)")]);
        assert!(!establishes_transform(&style));
        assert!(!establishes_transform_with_flat_evidence(&style, false));
    }
}

#[cfg(test)]
mod final_flat_3d_grammar_gap_tests {
    use super::*;

    #[test]
    fn affine_flat_3d_function_grammar_rejects_non_css_whitespace_and_unknown_names() {
        for numbers in [
            TransformNumbers::LegacyFiniteF32,
            TransformNumbers::CertifiedCssNumber,
        ] {
            assert!(!valid_function_numbers("scale", "1\u{000b}", numbers));
            assert!(!valid_function_numbers("not-a-transform", "1", numbers));
            assert!(valid_function_numbers("ScAlE", "1\t", numbers));
        }
    }
}
