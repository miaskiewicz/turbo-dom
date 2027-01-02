//! Scrollable overflow from real native border fragments and resolved styles.
//! Clipping and scroll state remain separate from immutable layout provenance.
use crate::layout::value::{Display, Position};
use crate::layout_snapshot::{GeometryKind, LayoutSnapshot, SourceId};
use crate::ComputedStyle;
use std::collections::BTreeMap;

type ProjectedExtent = ([f32; 2], f32);
type ProjectionResult = Result<ProjectedExtent, String>;

/// One element's used style as the embedder collected it after the cascade: its
/// style, nearest source ancestor in the flat tree, local name and effective zoom.
pub struct SourceStyle {
    pub style: ComputedStyle,
    pub parent: Option<SourceId>,
    pub tag: String,
    /// Effective CSS zoom: the product of computed factors along the flat tree.
    pub zoom: f32,
}
/// Every element's [`SourceStyle`] by source. A snapshot and its styles describe
/// one captured tree; hosts must invalidate both after live-tree mutation.
pub type SourceStyles = BTreeMap<SourceId, SourceStyle>;

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ScrollMetrics {
    pub width: i32,
    pub height: i32,
    pub scroll_x: bool,
    pub scroll_y: bool,
    pub max_x: f64,
    pub max_y: f64,
    /// The smallest horizontal offset: `0` in an LTR box, `-(scrollWidth -
    /// clientWidth)` in an RTL one, whose content overflows to the left and whose
    /// offsets run `min_x..=0` like Chrome 156 (miaskiewicz/turbo-dom#190).
    pub min_x: f64,
}
fn overflow_value(value: &str) -> Option<&'static str> {
    ["visible", "clip", "hidden", "scroll", "auto"]
        .into_iter()
        .find(|keyword| value.eq_ignore_ascii_case(keyword))
}
fn raw_overflow(style: &ComputedStyle, axis: &str) -> &'static str {
    if let Some(value) = style.get(axis).and_then(overflow_value) {
        return value;
    }
    let mut shorthand = style
        .get("overflow")
        .unwrap_or("visible")
        .split_ascii_whitespace();
    let first = shorthand
        .next()
        .and_then(overflow_value)
        .unwrap_or("visible");
    if axis == "overflow-y" {
        shorthand.next().and_then(overflow_value).unwrap_or(first)
    } else {
        first
    }
}
#[must_use]
pub fn overflow(style: &ComputedStyle, axis: &str) -> &'static str {
    let value = raw_overflow(style, axis);
    let other = raw_overflow(
        style,
        if axis == "overflow-x" {
            "overflow-y"
        } else {
            "overflow-x"
        },
    );
    // Chrome 156 pairs `visible` with a scrollable axis as `auto`, but keeps `clip`
    // (that axis clips without scrolling; miaskiewicz/turbo-dom#124).
    if value == "visible" && !matches!(other, "visible" | "clip") {
        "auto"
    } else {
        value
    }
}
fn permits_scroll(value: &str) -> bool {
    matches!(value, "auto" | "scroll" | "hidden")
}
fn clips(value: &str) -> bool {
    value != "visible"
}
fn rounded(value: f32) -> Result<i32, String> {
    if !value.is_finite() || value < 0.0 || f64::from(value) > f64::from(i32::MAX) {
        return Err("native scroll extent exceeds integer range".into());
    }
    Ok(value.round() as i32)
}
/// Whether `source`'s first border box is an ordinary inline box's fragment.
fn inline_box(snapshot: &LayoutSnapshot, source: &crate::layout_snapshot::SnapshotSource) -> bool {
    source.fragment_indices.iter().any(|&i| {
        let fragment = &snapshot.fragments()[i];
        fragment.kind == GeometryKind::BorderBox
            && fragment.used_box.is_some_and(|used| used.inline_fragment)
    })
}

/// A vertical-rl box's block flow, like an RTL box's inline flow, starts at its
/// right edge (miaskiewicz/turbo-dom#234).
fn block_starts_right(style: &crate::ComputedStyle) -> bool {
    match crate::layout::writing::WritingMode::of(style) {
        crate::layout::writing::WritingMode::HorizontalTb => style.get("direction") == Some("rtl"),
        crate::layout::writing::WritingMode::VerticalRl => true,
        crate::layout::writing::WritingMode::VerticalLr
        | crate::layout::writing::WritingMode::SidewaysLr => false,
    }
}

fn zero_scroll_metrics() -> ScrollMetrics {
    ScrollMetrics {
        width: 0,
        height: 0,
        scroll_x: false,
        scroll_y: false,
        max_x: 0.0,
        max_y: 0.0,
        min_x: 0.0,
    }
}

fn is_zero_scroll_source(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
    source: &crate::layout_snapshot::SnapshotSource,
) -> bool {
    source.excluded_from_layout
        || snapshot.svg_without_css_box(id)
        || inline_box(snapshot, source)
        || styles
            .get(&id)
            .is_some_and(|entry| entry.style.get("display") == Some("contents"))
}

fn is_scroll_fragment(
    snapshot: &LayoutSnapshot,
    fragment: &crate::layout_snapshot::SnapshotFragment,
    styles: &SourceStyles,
    id: SourceId,
) -> bool {
    matches!(
        fragment.kind,
        GeometryKind::BorderBox | GeometryKind::TextLineContainer
    ) && contained(snapshot, styles, fragment, id)
}

fn clip_blockers(
    fragment: &crate::layout_snapshot::SnapshotFragment,
    styles: &SourceStyles,
    id: SourceId,
) -> (bool, bool) {
    let mut blocked_x = false;
    let mut blocked_y = false;
    for ancestor in &fragment.source_ancestors {
        if *ancestor == id {
            blocked_x = false;
            blocked_y = false;
            continue;
        }
        if *ancestor == fragment.source_id.unwrap_or(id)
            || is_root(styles, *ancestor)
            || propagated_body(styles, *ancestor)
        {
            continue;
        }
        if let Some(ancestor) = styles.get(ancestor) {
            if ancestor.style.get("display") == Some("contents") {
                continue;
            }
            blocked_x |= clips(overflow(&ancestor.style, "overflow-x"));
            blocked_y |= clips(overflow(&ancestor.style, "overflow-y"));
        }
    }
    (blocked_x, blocked_y)
}

fn apply_in_flow_margins(
    fragment: &crate::layout_snapshot::SnapshotFragment,
    used: crate::layout_snapshot::UsedBoxMetrics,
    blocked_x: bool,
    blocked_y: bool,
    right: &mut f32,
    left: &mut f32,
    bottom: &mut f32,
) {
    let Some(metrics) = fragment.used_box else {
        return;
    };
    if metrics.position == Position::Absolute || metrics.position == Position::Fixed {
        return;
    }
    let rect = fragment.rect;
    if !blocked_x {
        *right = right.max(rect.x + rect.width + metrics.margin.right + used.padding.right);
        *left = left.min(rect.x - metrics.margin.left - used.padding.left);
    }
    if !blocked_y {
        *bottom = bottom.max(rect.y + rect.height + metrics.margin.bottom + used.padding.bottom);
    }
}

#[allow(clippy::too_many_arguments)]
fn extend_scroll_bounds(
    _snapshot: &LayoutSnapshot,
    fragment: &crate::layout_snapshot::SnapshotFragment,
    id: SourceId,
    used: crate::layout_snapshot::UsedBoxMetrics,
    projected: &dyn Fn(&crate::layout_snapshot::SnapshotFragment) -> ProjectionResult,
    scroll_container: bool,
    blocked_x: bool,
    blocked_y: bool,
    right: &mut f32,
    left: &mut f32,
    bottom: &mut f32,
) -> Result<(), String> {
    let (transformed, leftmost) = projected(fragment)?;
    let rect = fragment.rect;
    let out_of_flow = fragment
        .used_box
        .is_some_and(|metrics| matches!(metrics.position, Position::Absolute | Position::Fixed));
    let (untransformed, untransformed_left) = if out_of_flow {
        ([f32::NEG_INFINITY; 2], f32::INFINITY)
    } else {
        ([rect.x + rect.width, rect.y + rect.height], rect.x)
    };
    if !blocked_x {
        *right = right.max(transformed[0]).max(untransformed[0]);
        *left = left.min(leftmost).min(untransformed_left);
    }
    if !blocked_y {
        *bottom = bottom.max(transformed[1]).max(untransformed[1]);
    }
    [*right, *bottom] = own_line_extent((fragment, id, used), scroll_container, [*right, *bottom]);
    if scroll_container {
        apply_in_flow_margins(fragment, used, blocked_x, blocked_y, right, left, bottom);
    }
    Ok(())
}

fn scroll_metrics_preconditions<'a>(
    snapshot: &'a LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
) -> Result<
    (
        &'a crate::layout_snapshot::SnapshotSource,
        &'a crate::layout_snapshot::SnapshotFragment,
        crate::layout_snapshot::UsedBoxMetrics,
    ),
    Result<ScrollMetrics, String>,
> {
    let Some(source) = snapshot.source(id) else {
        return Err(Err("native scroll source missing".into()));
    };
    if is_zero_scroll_source(snapshot, styles, id, source) {
        return Err(Ok(zero_scroll_metrics()));
    }
    if snapshot.unsupported_svg_source_geometry(id) {
        return Err(Err(
            "native SVG descendant scroll geometry is unsupported".into()
        ));
    }
    let Some(first) = source
        .fragment_indices
        .iter()
        .map(|&i| &snapshot.fragments()[i])
        .find(|fragment| fragment.kind == GeometryKind::BorderBox)
    else {
        return Err(Err("native scroll requires inline border provenance".into()));
    };
    let Some(used) = first.used_box else {
        return Err(Err("native scroll used box missing".into()));
    };
    Ok((source, first, used))
}

pub fn scroll_metrics(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
) -> Result<ScrollMetrics, String> {
    verify_will_change_chain(snapshot, styles, snapshot.will_change_owner_ids())?;
    let (source, first, used) = match scroll_metrics_preconditions(snapshot, styles, id) {
        Ok(tuple) => tuple,
        Err(result) => return result,
    };
    let padding = used.padding_rect(first.rect);
    let own = styles
        .get(&id)
        .ok_or("native scroll computed style missing")?;
    let x = overflow(&own.style, "overflow-x");
    let y = overflow(&own.style, "overflow-y");
    let rtl = block_starts_right(&own.style);
    let matrix = snapshot
        .native_world_transform(first.index)
        .ok_or("native scroll transform unavailable")?;
    let projected = projector(snapshot, first.index, matrix)?;
    let scroll_container = permits_scroll(x) || permits_scroll(y);
    let (left, right, bottom) = sweep_descendant_bounds(
        snapshot,
        styles,
        id,
        source,
        used,
        padding,
        &projected,
        scroll_container,
    )?;
    build_scroll_metrics(rtl, left, right, bottom, padding, x, y)
}

/// Walk `source`'s scroll-eligible descendants and accumulate the scrollable
/// `[left, right, bottom]` extent in the container's own space.
#[allow(clippy::too_many_arguments)]
fn sweep_descendant_bounds<F>(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
    source: &crate::layout_snapshot::SnapshotSource,
    used: crate::layout_snapshot::UsedBoxMetrics,
    padding: crate::layout_snapshot::Rect,
    projected: &F,
    scroll_container: bool,
) -> Result<(f32, f32, f32), String>
where
    F: Fn(&crate::layout_snapshot::SnapshotFragment) -> ProjectionResult,
{
    let mut right = padding.x + padding.width;
    let mut left = padding.x;
    let mut bottom = padding.y + padding.height;
    for &index in &source.descendant_fragment_indices {
        let fragment = &snapshot.fragments()[index];
        if !is_scroll_fragment(snapshot, fragment, styles, id) {
            continue;
        }
        let (blocked_x, blocked_y) = clip_blockers(fragment, styles, id);
        extend_scroll_bounds(
            snapshot,
            fragment,
            id,
            used,
            projected,
            scroll_container,
            blocked_x,
            blocked_y,
            &mut right,
            &mut left,
            &mut bottom,
        )?;
    }
    Ok((left, right, bottom))
}

fn projector(
    snapshot: &LayoutSnapshot,
    container: usize,
    matrix: [f64; 6],
) -> Result<impl Fn(&crate::layout_snapshot::SnapshotFragment) -> ProjectionResult + '_, String> {
    let determinant = matrix[0] * matrix[3] - matrix[1] * matrix[2];
    if !determinant.is_finite() || !matrix.iter().all(|value| value.is_finite()) {
        return Err(
            "native scroll degenerate-container relative transform provenance pending".into(),
        );
    }
    let world = projector_in_container_space(matrix, determinant);
    Ok(move |fragment: &crate::layout_snapshot::SnapshotFragment| {
        if determinant != 0.0 {
            return Ok(world(fragment));
        }
        let quad = snapshot
            .native_quad_relative_to(fragment.index, container)
            .ok_or("native scroll descendant relative transform provenance unavailable")?;
        Ok(projected_extents(quad.map(|point| [point.x, point.y])))
    })
}

fn projected_extents(points: [[f32; 2]; 4]) -> ProjectedExtent {
    (
        [
            points
                .iter()
                .map(|point| point[0])
                .fold(f32::NEG_INFINITY, f32::max),
            points
                .iter()
                .map(|point| point[1])
                .fold(f32::NEG_INFINITY, f32::max),
        ],
        points
            .iter()
            .map(|point| point[0])
            .fold(f32::INFINITY, f32::min),
    )
}

/// Return a closure that projects a fragment's world-space quad into the
/// container's own coordinate space via the inverse of `matrix` and reports
/// its `[max_x, max_y]` corner plus `min_x` corner.
fn projector_in_container_space(
    matrix: [f64; 6],
    determinant: f64,
) -> impl Fn(&crate::layout_snapshot::SnapshotFragment) -> ProjectedExtent {
    move |fragment: &crate::layout_snapshot::SnapshotFragment| {
        let points = fragment.quad.map(|point| {
            let x = f64::from(point.x) - matrix[4];
            let y = f64::from(point.y) - matrix[5];
            [
                ((matrix[3] * x - matrix[2] * y) / determinant) as f32,
                ((-matrix[1] * x + matrix[0] * y) / determinant) as f32,
            ]
        });
        projected_extents(points)
    }
}

fn build_scroll_metrics(
    rtl: bool,
    left: f32,
    right: f32,
    bottom: f32,
    padding: crate::layout_snapshot::Rect,
    x: &str,
    y: &str,
) -> Result<ScrollMetrics, String> {
    let (start, end) = if rtl {
        (left, padding.x + padding.width)
    } else {
        (padding.x, right)
    };
    Ok(ScrollMetrics {
        width: rounded(end - start)?,
        height: rounded(bottom - padding.y)?,
        scroll_x: permits_scroll(x),
        scroll_y: permits_scroll(y),
        max_x: f64::from((end - padding.x - padding.width).max(0.0)),
        max_y: f64::from((bottom - padding.y - padding.height).max(0.0)),
        min_x: f64::from((start - padding.x).min(0.0)),
    })
}

/// The scrollable extent `[right, bottom]` grown by `fragment` when it is one of scroll
/// container `id`'s own line boxes (not a nested block's): its edges plus the
/// container's end padding count (Chrome 156: `sticky-inline-left-cb-scroller-*`,
/// miaskiewicz/turbo-dom#295). No clipping box sits between a container and its own
/// line boxes (`id` is the line's last source ancestor), so neither axis is blocked.
fn own_line_extent(
    (fragment, id, used): (
        &crate::layout_snapshot::SnapshotFragment,
        SourceId,
        crate::layout_snapshot::UsedBoxMetrics,
    ),
    scroll_container: bool,
    [right, bottom]: [f32; 2],
) -> [f32; 2] {
    if !scroll_container
        || fragment.kind != GeometryKind::TextLineContainer
        || fragment.source_ancestors.last() != Some(&id)
    {
        return [right, bottom];
    }
    let rect = fragment.rect;
    [
        right.max(rect.x + rect.width + used.padding.right),
        bottom.max(rect.y + rect.height + used.padding.bottom),
    ]
}

/// Whether a fragment belongs to the element's scrollable overflow: every
/// absolute/fixed box between them (including the fragment's own box) must find
/// its containing block at or inside the element, never an outer block or the
/// viewport.
fn contained(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    fragment: &crate::layout_snapshot::SnapshotFragment,
    id: SourceId,
) -> bool {
    // Only called on the element's `descendant_fragment_indices`, which
    // `layout_snapshot::sources::index_fragments` fills with exactly the fragments
    // listing the element among their `source_ancestors`.
    let start = fragment
        .source_ancestors
        .iter()
        .position(|ancestor| *ancestor == id)
        .expect("a descendant fragment lists its scroller among its source ancestors");
    let own = fragment
        .source_id
        .filter(|own| fragment.source_ancestors.last() != Some(own));
    let chain = fragment.source_ancestors[start..].iter().chain(own.iter());
    let (mut absolute, mut fixed) = (false, false);
    for (index, source) in chain.enumerate() {
        let Some(entry) = styles
            .get(source)
            .filter(|entry| !has_value(&entry.style, "display", "contents"))
        else {
            continue;
        };
        if escapes_scroll_containment(index, &entry.style, absolute, fixed) {
            return false;
        }
        let transformed = entry
            .style
            .get("transform")
            .is_some_and(|value| !value.trim().eq_ignore_ascii_case("none"))
            || will_change_owner(snapshot, *source);
        absolute |= transformed
            || !has_value(&entry.style, "position", "static")
                && entry.style.get("position").is_some();
        fixed |= transformed;
    }
    true
}

fn escapes_scroll_containment(
    index: usize,
    style: &ComputedStyle,
    absolute: bool,
    fixed: bool,
) -> bool {
    index > 0
        && (has_value(style, "position", "absolute") && !absolute
            || has_value(style, "position", "fixed") && !fixed)
}

pub fn scroll_translation(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
) -> Result<[f32; 2], String> {
    scroll_translation_impl(snapshot, styles, id, offsets, false)
}

pub(super) fn scroll_translation_verified(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
) -> Result<[f32; 2], String> {
    scroll_translation_impl(snapshot, styles, id, offsets, true)
}

fn scroll_translation_impl(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    verified: bool,
) -> Result<[f32; 2], String> {
    let source = snapshot.source(id).ok_or("native scroll source missing")?;
    if source.excluded_from_layout {
        return Ok([0.0; 2]);
    }
    let fragment = scroll_source_fragment(snapshot, source, id)?;
    if !verified {
        verify_will_change_chain(
            snapshot,
            styles,
            fragment
                .source_ancestors
                .iter()
                .copied()
                .chain(std::iter::once(id)),
        )?;
    }
    let position = fragment
        .used_box
        .map_or(Position::Static, |used| used.position);
    let fixed_cb = scroll_fixed_container(snapshot, styles, id, fragment, position);
    if position == Position::Fixed && fixed_cb.is_none() {
        return Ok([0.0; 2]);
    }
    let viewport = if fixed_ancestor(snapshot, styles, &fragment.source_ancestors, id) {
        [0.0; 2]
    } else {
        offsets.get(&VIEWPORT).copied().unwrap_or([0.0; 2])
    };
    let containing = scroll_containing_index(snapshot, styles, fragment, position, fixed_cb);
    scroll_fragment_translation(
        snapshot, styles, id, fragment, offsets, containing, viewport,
    )
}

fn scroll_fragment_translation(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
    fragment: &crate::layout_snapshot::SnapshotFragment,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    containing: Option<usize>,
    viewport: [f64; 2],
) -> Result<[f32; 2], String> {
    let mut translation =
        accumulate_ancestor_scroll(snapshot, offsets, &fragment.source_ancestors, containing)?;
    // The initial containing block scrolls with the identity viewport matrix.
    translation[0] += viewport[0] as f32;
    translation[1] += viewport[1] as f32;
    // Sticky boxes move against the scroll (#295).
    let [x, y] = sticky_translation(
        snapshot,
        styles,
        (id, &fragment.source_ancestors, containing),
        offsets,
    )?;
    Ok([translation[0] - x, translation[1] - y])
}

fn scroll_fixed_container(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
    fragment: &crate::layout_snapshot::SnapshotFragment,
    position: Position,
) -> Option<usize> {
    if position == Position::Fixed
        && styles
            .get(&id)
            .is_none_or(|entry| entry.style.get("-internal-top-layer").is_none())
    {
        transformed_fixed_container(snapshot, styles, &fragment.source_ancestors)
    } else {
        None
    }
}

fn scroll_source_fragment<'a>(
    snapshot: &'a LayoutSnapshot,
    source: &crate::layout_snapshot::SnapshotSource,
    id: SourceId,
) -> Result<&'a crate::layout_snapshot::SnapshotFragment, String> {
    let fragment = source
        .fragment_indices
        .iter()
        .map(|&i| &snapshot.fragments()[i])
        .find(|fragment| fragment.kind == GeometryKind::BorderBox)
        .or_else(|| {
            snapshot
                .text_runs()
                .iter()
                .find(|run| run.source_id == Some(id) || run.source_ancestors.contains(&id))
                .map(|run| &snapshot.fragments()[run.fragment_index])
        })
        .ok_or("native scroll requires placed source provenance")?;
    Ok(fragment)
}

fn scroll_containing_index(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    fragment: &crate::layout_snapshot::SnapshotFragment,
    position: Position,
    fixed_cb: Option<usize>,
) -> Option<usize> {
    if position == Position::Fixed {
        fixed_cb
    } else if position == Position::Absolute {
        fragment.source_ancestors.iter().rposition(|ancestor| {
            styles.get(ancestor).is_some_and(|style| {
                style.style.get("display") != Some("contents")
                    && (style
                        .style
                        .get("position")
                        .is_some_and(|value| value != "static")
                        || crate::layout_snapshot::fixed_containing::establishes_transform(
                            &style.style,
                        )
                        || will_change_owner(snapshot, *ancestor)
                        || crate::layout_snapshot::fixed_containing::supported_containment_owner(
                            &style.style,
                            crate::layout::value::display_of(&style.style),
                            style
                                .parent
                                .and_then(|id| styles.get(&id))
                                .is_some_and(|parent| has_value(&parent.style, "display", "flex")),
                        ))
            })
        })
    } else {
        Some(fragment.source_ancestors.len())
    }
}

/// Accumulate scroll offsets from each eligible source ancestor, transformed
/// through that ancestor's own border-box world matrix. `containing` bounds the
/// walk: ancestors past it don't contribute (they sit outside the containing
/// block's scroll chain).
fn accumulate_ancestor_scroll(
    snapshot: &LayoutSnapshot,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    source_ancestors: &[SourceId],
    containing: Option<usize>,
) -> Result<[f32; 2], String> {
    let mut translation = [0.0_f32; 2];
    for (i, ancestor) in source_ancestors.iter().enumerate() {
        if containing.is_none_or(|index| i > index) {
            continue;
        }
        let Some(offset) = offsets.get(ancestor) else {
            continue;
        };
        if offset == &[0.0; 2] {
            continue;
        }
        let ancestor = snapshot
            .source(*ancestor)
            .ok_or("native scroll ancestor source missing")?;
        let box_ = ancestor
            .fragment_indices
            .iter()
            .map(|&index| &snapshot.fragments()[index])
            .find(|fragment| fragment.kind == GeometryKind::BorderBox)
            .ok_or("native scroll ancestor box missing")?;
        let matrix = box_.world_transform;
        translation[0] += matrix[0] * offset[0] as f32 + matrix[2] * offset[1] as f32;
        translation[1] += matrix[1] * offset[0] as f32 + matrix[3] * offset[1] as f32;
    }
    Ok(translation)
}

/// How far `id`'s own `position: sticky` offset (CSS Position 3 §3.4) under the scroll
/// `offsets` moves its `offsetLeft` / `offsetTop` from the unscrolled ones
/// [`super::metrics::offset_position`] answers (miaskiewicz/turbo-dom#295): what an
/// embedder adds to them (whole pixels: the snapped scrolled position less the snapped
/// unscrolled one, like Chrome 156). `[0, 0]` for a box that is not sticky.
pub fn sticky_offset(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
) -> Result<[f32; 2], String> {
    let [dx, dy] = sticky_shift(snapshot, styles, id, offsets)?;
    if dx == 0.0 && dy == 0.0 {
        return Ok([0.0; 2]);
    }
    let (x, y) = super::metrics::offset_origin(snapshot, styles, id)?;
    let snap = |v: f32| (v + 0.5).floor();
    Ok([snap(x + dx) - snap(x), snap(y + dy) - snap(y)])
}

/// How far `id`'s own sticky shift under the scroll `offsets` differs from the
/// unscrolled one layout applied (CSS pixels; `[0, 0]` for a box that is not sticky).
fn sticky_shift(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
) -> Result<[f32; 2], String> {
    let Some(&(node, constraint)) = snapshot.sticky_constraint(id) else {
        return Ok([0.0; 2]);
    };
    // Its border box (an inline's fragments' union) as laid out, less layout's shift.
    let [dx, dy] = constraint.applied;
    let rect = snapshot
        .fragments()
        .iter()
        .filter(|fragment| fragment.layout_node_id == node)
        .map(|fragment| fragment.rect)
        .fold(None, |union: Option<[f32; 4]>, r| {
            let own = [r.x, r.y, r.x + r.width, r.y + r.height];
            Some(union.map_or(own, |u| {
                [
                    u[0].min(own[0]),
                    u[1].min(own[1]),
                    u[2].max(own[2]),
                    u[3].max(own[3]),
                ]
            }))
        })
        .ok_or("native sticky fragment missing")?;
    let rect = [rect[0] - dx, rect[1] - dy, rect[2] - dx, rect[3] - dy];
    let cb = sticky_containing_block(snapshot, styles, &constraint)?;
    // The scrollport: the scroll container's content box, else the viewport.
    let (view, scrolled) = if let Some(scroller) = constraint.scroller {
        let (box_, source) = layout_box(snapshot, scroller)?;
        (content_edges(box_), source)
    } else {
        let (width, height) = snapshot.viewport();
        ([0.0, 0.0, width, height], VIEWPORT)
    };
    let [x, y] = offsets.get(&scrolled).copied().unwrap_or([0.0; 2]);
    let view = shifted(view, x as f32, y as f32);
    let [x, y] = constraint.shift(rect, cb, view);
    Ok([x - dx, y - dy])
}

/// The border-box fragment of layout node `node` and its source.
fn layout_box(
    snapshot: &LayoutSnapshot,
    node: crate::layout::fragment::NodeId,
) -> Result<(&crate::layout_snapshot::SnapshotFragment, SourceId), String> {
    snapshot
        .fragments()
        .iter()
        .find(|fragment| {
            fragment.layout_node_id == node && fragment.kind == GeometryKind::BorderBox
        })
        .map(|fragment| (fragment, fragment.source_id.unwrap_or(VIEWPORT)))
        .ok_or_else(|| "native sticky containing box missing".to_string())
}

/// A box's content box `[x0, y0, x1, y1]` (an anonymous box's own rect).
fn content_edges(fragment: &crate::layout_snapshot::SnapshotFragment) -> [f32; 4] {
    let r = fragment
        .used_box
        .map_or(fragment.rect, |used| used.content_rect(fragment.rect));
    [r.x, r.y, r.x + r.width, r.y + r.height]
}

fn shifted(edges: [f32; 4], x: f32, y: f32) -> [f32; 4] {
    [edges[0] + x, edges[1] + y, edges[2] + x, edges[3] + y]
}

/// The content box a sticky box stays inside: its containing block's; when that is
/// its scroll container, the box's whole scrollable content (Chrome 156:
/// `sticky-inline-left-cb-scroller-*`).
fn sticky_containing_block(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    constraint: &crate::layout::sticky::StickyConstraint,
) -> Result<[f32; 4], String> {
    let (box_, source) = layout_box(snapshot, constraint.containing_block)?;
    let mut cb = content_edges(box_);
    if constraint.scroller == Some(constraint.containing_block) {
        let scroll = scroll_metrics(snapshot, styles, source)?;
        let padding = box_.used_box.map_or(0.0, |used| used.padding.horizontal());
        let padding_v = box_.used_box.map_or(0.0, |used| used.padding.vertical());
        cb[2] = cb[2].max(cb[0] + scroll.width as f32 - padding);
        cb[3] = cb[3].max(cb[1] + scroll.height as f32 - padding_v);
    }
    Ok(cb)
}

/// The sticky offsets `fragment`'s box moves by under the scroll `offsets`: its own
/// (`id`'s) and its sticky ancestors' up to its containing one (`containing`).
fn sticky_translation(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    (id, ancestors, containing): (SourceId, &[SourceId], Option<usize>),
    offsets: &BTreeMap<SourceId, [f64; 2]>,
) -> Result<[f32; 2], String> {
    let mut total = [0.0; 2];
    let reached = ancestors
        .iter()
        .enumerate()
        .filter(|(i, _)| containing.is_none_or(|index| *i <= index))
        .map(|(_, ancestor)| *ancestor);
    for source in reached.chain([id]) {
        let [x, y] = sticky_shift(snapshot, styles, source, offsets)?;
        total[0] += x;
        total[1] += y;
    }
    Ok(total)
}

/// Scroll state key for the document viewport; real sources use document-qualified
/// handles and can never reach the all-ones identity.
pub const VIEWPORT: SourceId = SourceId(u64::MAX);

/// The root element has no flat-tree parent; its scrolling box is the viewport.
#[must_use]
pub fn is_root(styles: &SourceStyles, id: SourceId) -> bool {
    styles.get(&id).is_some_and(|entry| entry.parent.is_none())
}

fn has_value(style: &ComputedStyle, property: &str, value: &str) -> bool {
    style
        .get(property)
        .is_some_and(|actual| actual.trim().eq_ignore_ascii_case(value))
}

// A transform establishes the fixed containing block; such descendants scroll
// with that block rather than staying attached to the viewport.
pub(super) fn verify_will_change_chain(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    ancestors: impl IntoIterator<Item = SourceId>,
) -> Result<(), String> {
    snapshot.verify_flat_3d_styles(styles)?;
    for id in ancestors {
        let Some(certificate) = snapshot
            .will_change_owner_certificate(id)
            .or_else(|| snapshot.grid_owner_certificate(id))
        else {
            continue;
        };
        verify_owner_chain(styles, &certificate.chain, !certificate.siblings.is_empty())?;
        verify_owner_siblings(styles, &certificate.siblings)?;
    }
    Ok(())
}

fn verify_owner_chain(
    styles: &SourceStyles,
    chain: &[(SourceId, ComputedStyle)],
    has_siblings: bool,
) -> Result<(), String> {
    let mut parent = None;
    for (source, expected) in chain {
        let entry = styles
            .get(source)
            .ok_or("native will-change source evidence missing")?;
        if entry.parent != parent
            || (has_siblings
                && (expected.native_source_order().is_none()
                    || entry.style.native_source_order() != expected.native_source_order()))
            || !entry.style.has_cascade_provenance()
            || !entry.style.iter().eq(expected.iter())
        {
            return Err("native will-change source evidence changed".into());
        }
        parent = Some(*source);
    }
    Ok(())
}

fn verify_owner_siblings(
    styles: &SourceStyles,
    siblings: &[(SourceId, SourceId, ComputedStyle)],
) -> Result<(), String> {
    for (source, expected_parent, expected) in siblings {
        let entry = styles
            .get(source)
            .ok_or("native flex sibling evidence missing")?;
        if entry.parent != Some(*expected_parent)
            || expected.native_source_order().is_none()
            || entry.style.native_source_order() != expected.native_source_order()
            || !entry.style.has_cascade_provenance()
            || !entry.style.iter().eq(expected.iter())
        {
            return Err("native flex sibling evidence changed".into());
        }
    }
    Ok(())
}

pub(super) fn will_change_owner(snapshot: &LayoutSnapshot, id: SourceId) -> bool {
    snapshot.will_change_owner_certificate(id).is_some()
}

fn transformed_fixed_container(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    ancestors: &[SourceId],
) -> Option<usize> {
    for (index, ancestor) in ancestors.iter().enumerate().rev() {
        let Some(entry) = styles.get(ancestor) else {
            continue;
        };
        if !has_value(&entry.style, "display", "contents")
            && (crate::layout_snapshot::fixed_containing::establishes_transform(&entry.style)
                || will_change_owner(snapshot, *ancestor)
                || crate::layout_snapshot::fixed_containing::supported_containment_owner(
                    &entry.style,
                    crate::layout::value::display_of(&entry.style),
                    entry
                        .parent
                        .and_then(|id| styles.get(&id))
                        .is_some_and(|parent| has_value(&parent.style, "display", "flex")),
                ))
        {
            return Some(index);
        }
        if entry.style.get("-internal-top-layer").is_some() {
            return None;
        }
    }
    None
}

fn fixed_ancestor(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    ancestors: &[SourceId],
    own: SourceId,
) -> bool {
    ancestors.iter().enumerate().any(|(index, ancestor)| {
        *ancestor != own
            && styles.get(ancestor).is_some_and(|entry| {
                !has_value(&entry.style, "display", "contents")
                    && has_value(&entry.style, "position", "fixed")
                    && (entry.style.get("-internal-top-layer").is_some()
                        || transformed_fixed_container(snapshot, styles, &ancestors[..index])
                            .is_none())
            })
    })
}

fn has_word(style: &ComputedStyle, property: &str, words: &[&str]) -> bool {
    style.get(property).is_some_and(|value| {
        value.split_ascii_whitespace().any(|word| {
            words
                .iter()
                .any(|keyword| word.eq_ignore_ascii_case(keyword))
        })
    })
}

// CSS Containment also includes containment activated by other properties.
fn containment_blocks_propagation(style: &ComputedStyle) -> bool {
    has_word(
        style,
        "contain",
        &[
            "size",
            "inline-size",
            "layout",
            "style",
            "paint",
            "content",
            "strict",
        ],
    ) || has_value(style, "content-visibility", "auto")
        || has_value(style, "content-visibility", "hidden")
        || has_word(style, "container-type", &["size", "inline-size"])
}

fn permits_body_propagation(style: &ComputedStyle) -> bool {
    !has_value(style, "display", "none") && !containment_blocks_propagation(style)
}

/// CSS Overflow viewport propagation excludes hidden roots/bodies and active
/// containment on either element (including containment from other properties).
#[must_use]
pub fn propagated_body(styles: &SourceStyles, id: SourceId) -> bool {
    let Some(entry) = styles.get(&id) else {
        return false;
    };
    let Some(parent) = entry.parent.and_then(|parent| styles.get(&parent)) else {
        return false;
    };
    entry.tag.eq_ignore_ascii_case("body")
        && parent.parent.is_none()
        && parent.tag.eq_ignore_ascii_case("html")
        && permits_body_propagation(&entry.style)
        && permits_body_propagation(&parent.style)
        && overflow(&parent.style, "overflow-x") == "visible"
        && overflow(&parent.style, "overflow-y") == "visible"
        && (overflow(&entry.style, "overflow-x") != "visible"
            || overflow(&entry.style, "overflow-y") != "visible")
}

/// Whether an element establishes an element scrolling box (not the viewport).
#[must_use]
pub fn element_scroller(styles: &SourceStyles, id: SourceId) -> bool {
    let Some(entry) = styles.get(&id) else {
        return false;
    };
    !is_root(styles, id)
        && !propagated_body(styles, id)
        && !has_value(&entry.style, "display", "none")
        && !has_value(&entry.style, "display", "contents")
        && (permits_scroll(overflow(&entry.style, "overflow-x"))
            || permits_scroll(overflow(&entry.style, "overflow-y")))
}

/// Whether the viewport is right-to-left: the root's used direction, which for HTML is
/// its `<body>` child's when it has one (CSS Writing Modes 3 §8; Chrome 156,
/// miaskiewicz/turbo-dom#238).
fn viewport_rtl(styles: &SourceStyles, root: SourceId) -> bool {
    let body = styles
        .values()
        .find(|entry| entry.parent == Some(root) && entry.tag.eq_ignore_ascii_case("body"));
    body.or_else(|| styles.get(&root))
        .is_some_and(|entry| has_value(&entry.style, "direction", "rtl"))
}

#[allow(clippy::too_many_arguments)] // Carries viewport bounds and snapshot evidence.
fn extend_viewport_bounds(
    snapshot: &LayoutSnapshot,
    fragment: &crate::layout_snapshot::SnapshotFragment,
    styles: &SourceStyles,
    root: SourceId,
    rtl: bool,
    right: &mut f32,
    left: &mut f32,
    bottom: &mut f32,
) {
    if !matches!(
        fragment.kind,
        GeometryKind::BorderBox | GeometryKind::TextLineContainer
    ) {
        return;
    }
    let own = fragment.source_id.unwrap_or(root);
    let position = fragment.used_box.map(|used| used.position);
    if (position == Some(Position::Fixed)
        && (styles
            .get(&own)
            .is_some_and(|entry| entry.style.get("-internal-top-layer").is_some())
            || transformed_fixed_container(snapshot, styles, &fragment.source_ancestors).is_none()))
        || fixed_ancestor(snapshot, styles, &fragment.source_ancestors, own)
    {
        return;
    }
    let blocked = viewport_blocked_axes(fragment, styles, own);
    let quad = |axis: usize| {
        fragment
            .quad
            .iter()
            .map(|point| if axis == 0 { point.x } else { point.y })
            .fold(f32::NEG_INFINITY, f32::max)
    };
    let quad_left = || {
        fragment
            .quad
            .iter()
            .map(|point| point.x)
            .fold(f32::INFINITY, f32::min)
    };
    let flow = fragment
        .used_box
        .filter(|_| position != Some(Position::Absolute))
        .map_or([0.0; 2], |used| {
            let inline_level = matches!(
                used.display,
                Display::Inline
                    | Display::InlineBlock
                    | Display::InlineTable
                    | Display::InlineFlex
                    | Display::InlineGrid
            );
            let inline_end = if rtl {
                used.margin.left
            } else {
                used.margin.right
            };
            [
                if inline_level { inline_end } else { 0.0 },
                used.margin.bottom,
            ]
        });
    if !blocked[0] {
        if rtl {
            *left = left.min(quad_left() - flow[0]);
        } else {
            *right = right.max(quad(0) + flow[0]);
        }
    }
    if !blocked[1] {
        *bottom = bottom.max(quad(1) + flow[1]);
    }
}

/// Which axes a clipping ancestor (overflow-x/y that clips) blocks between
/// `own` and the viewport. Skips `own`, the root, and the propagated body,
/// and `display: contents` ancestors.
fn viewport_blocked_axes(
    fragment: &crate::layout_snapshot::SnapshotFragment,
    styles: &SourceStyles,
    own: SourceId,
) -> [bool; 2] {
    let mut blocked = [false; 2];
    for ancestor in &fragment.source_ancestors {
        if *ancestor == own || is_root(styles, *ancestor) || propagated_body(styles, *ancestor) {
            continue;
        }
        if let Some(entry) = styles.get(ancestor) {
            if has_value(&entry.style, "display", "contents") {
                continue;
            }
            blocked[0] |= clips(overflow(&entry.style, "overflow-x"));
            blocked[1] |= clips(overflow(&entry.style, "overflow-y"));
        }
    }
    blocked
}

/// Viewport scrollable overflow: the initial containing block plus every
/// in-flow or absolute descendant edge not owned by a nested clipping box. An RTL
/// viewport's overflow extends left instead (offsets `min_x..=0`), its content past
/// the right edge unreachable, as an LTR one's past the left edge.
pub fn viewport_metrics(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    root: SourceId,
    size: [f32; 2],
) -> Result<ScrollMetrics, String> {
    verify_will_change_chain(snapshot, styles, snapshot.will_change_owner_ids())?;
    let source = snapshot
        .source(root)
        .ok_or("native scroll source missing")?;
    let rtl = viewport_rtl(styles, root);
    let mut right = size[0];
    let mut left = 0.0f32;
    let mut bottom = size[1];
    for &index in source
        .fragment_indices
        .iter()
        .chain(&source.descendant_fragment_indices)
    {
        let fragment = &snapshot.fragments()[index];
        extend_viewport_bounds(
            snapshot,
            fragment,
            styles,
            root,
            rtl,
            &mut right,
            &mut left,
            &mut bottom,
        );
    }
    Ok(ScrollMetrics {
        width: rounded(right - left)?,
        height: rounded(bottom)?,
        scroll_x: true,
        scroll_y: true,
        max_x: f64::from((right - size[0]).max(0.0)),
        max_y: f64::from((bottom - size[1]).max(0.0)),
        min_x: f64::from(left),
    })
}

/// Chromium `ScrollAlignment` behaviors for one axis: fully visible, hidden and
/// partially visible exposure.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    None,
    Start,
    Center,
    End,
    Closest,
}

pub fn alignment(block: u32, mode: u32) -> Result<[Align; 3], String> {
    Ok(match (mode, block) {
        (0, 0) => [Align::Start; 3],
        (0, 1) => [Align::Center; 3],
        (0, 2) => [Align::End; 3],
        (0, 3) | (2, _) => [Align::None, Align::Closest, Align::Closest],
        (1, _) => [Align::None, Align::Center, Align::Closest],
        _ => return Err("native scroll alignment is invalid".into()),
    })
}

/// The inline-axis behaviors of an RTL scroller: its inline start is its right edge,
/// so `start` and `end` swap (Chrome 156, miaskiewicz/turbo-dom#190).
#[must_use]
pub fn inline_alignment(behaviors: [Align; 3], rtl: bool) -> [Align; 3] {
    if !rtl {
        return behaviors;
    }
    behaviors.map(|behavior| match behavior {
        Align::Start => Align::End,
        Align::End => Align::Start,
        other => other,
    })
}

// LayoutUnit precision (1/64 px) decides visibility exactly like layout does.
fn layout_unit(value: f64) -> f64 {
    (value * 64.0).round() / 64.0
}

fn select_behavior(intersection: f64, length: f64, visible: f64, behaviors: [Align; 3]) -> Align {
    if intersection == length || intersection == visible {
        behaviors[0]
    } else if intersection > 0.0 {
        behaviors[2]
    } else {
        behaviors[1]
    }
}

fn resolve_closest(end: f64, length: f64, current: f64, visible: f64) -> Align {
    let visible_end = current + visible;
    if (end > visible_end && length < visible) || (end < visible_end && length > visible) {
        Align::End
    } else {
        Align::Start
    }
}

/// Scroll position exposing `[start, start + length)` in one scroller axis whose
/// visible content range is `[current, current + visible)`.
#[must_use]
pub fn expose(start: f64, length: f64, current: f64, visible: f64, behaviors: [Align; 3]) -> f64 {
    let (start, length, current, visible) = (
        layout_unit(start),
        layout_unit(length),
        layout_unit(current),
        layout_unit(visible),
    );
    let end = start + length;
    let intersection = (end.min(current + visible) - start.max(current)).max(0.0);
    let mut behavior = select_behavior(intersection, length, visible, behaviors);
    if behavior == Align::Closest {
        behavior = resolve_closest(end, length, current, visible);
    }
    match behavior {
        Align::None | Align::Closest => current,
        Align::Start => start,
        Align::Center => (start + end - visible) / 2.0,
        Align::End => end - visible,
    }
}

/// The CSSOM-View Chrome 156 control (`tests/fixtures/cssom_view_chrome156.json`, generated
/// by turbo-dom's `scripts/cssom-view-chrome-control.mjs`): each case laid out through the
/// live HTML snapshot as turbo-surf takes it (`testing::layout`), shared by the scroll,
/// visibility, text and range tests.
#[cfg(test)]
pub(crate) mod chrome {
    use super::{SourceStyles, VIEWPORT};
    use crate::layout_snapshot::{LayoutSnapshot, Rect, SourceId};
    use crate::live::source_id;
    use crate::live::testing::{self, DOCUMENT};
    use serde_json::Value;
    use std::collections::BTreeMap;

    use turbo_dom::Tree;

    const FIXTURE: &str = include_str!("../../tests/fixtures/cssom_view_chrome156.json");

    pub(crate) struct Case {
        pub json: Value,
        pub tree: Tree,
        pub snapshot: LayoutSnapshot,
        pub styles: SourceStyles,
    }

    /// The control case `id`, laid out at Chrome's 1280x800 viewport.
    pub(crate) fn case(id: &str) -> Case {
        let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
        assert!(fixture["chrome"].as_str().unwrap().starts_with("156."));
        let json = fixture["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["id"] == id)
            .unwrap_or_else(|| panic!("no control case {id}"))
            .clone();
        let html = json["html"].as_str().unwrap();
        let css = html
            .split_once("<style>")
            .and_then(|(_, rest)| rest.split_once("</style>"))
            .map_or("", |(css, _)| css);
        let (tree, snapshot, styles) = if html.contains("<img") {
            with_images(html, css)
        } else {
            testing::layout(html, css, (1280.0, 800.0), Some(1.0))
        };
        Case {
            json,
            tree,
            snapshot,
            styles,
        }
    }

    /// Every image of a control document is its 150x80 PNG `data:` URI.
    struct DataImages;
    impl crate::ImageResolver for DataImages {
        fn resolve(&self, name: &str) -> Option<&[u8]> {
            use std::sync::OnceLock;
            static PNG: OnceLock<Vec<u8>> = OnceLock::new();
            let encoded = name.strip_prefix("data:image/png;base64,")?;
            Some(PNG.get_or_init(|| base64_decode(encoded)))
        }
    }

    fn base64_decode(text: &str) -> Vec<u8> {
        let value = |c: u8| match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            _ => 63,
        };
        let digits: Vec<u8> = text.bytes().filter(|&c| c != b'=').map(value).collect();
        digits
            .chunks(4)
            .flat_map(|chunk| {
                let bits = chunk
                    .iter()
                    .enumerate()
                    .fold(0u32, |acc, (i, &d)| acc | u32::from(d) << (18 - 6 * i));
                let bytes = bits.to_be_bytes();
                bytes[1..chunk.len()].to_vec()
            })
            .collect()
    }

    /// [`testing::layout`] with the control's `data:` images resolved.
    fn with_images(html: &str, css: &str) -> (Tree, LayoutSnapshot, SourceStyles) {
        use crate::live::{snapshot, LiveOptions, LiveStyle, LiveTree, OriginRules};
        let tree = Tree::parse(html);
        let children = testing::light_children(&tree);
        let captured = testing::capture_light(&tree, &children);
        let origins = testing::prematch(&tree, css, 1280.0);
        let origins: Vec<_> = origins
            .iter()
            .map(|(origin, rules)| OriginRules {
                origin: *origin,
                rules: rules.iter().map(Some).collect(),
            })
            .collect();
        let provider = |h| children.get(&h).map_or(&[][..], Vec::as_slice);
        let style = LiveStyle {
            tree: LiveTree {
                tree: &tree,
                document: DOCUMENT,
                children: &provider,
            },
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
        };
        let fonts = crate::FontRegistry::new();
        let images = crate::ImageCtx {
            resolver: &DataImages,
            body_height: None,
        };
        let inputs = crate::layout_snapshot::SnapshotInputs {
            width: 1280.0,
            height: 800.0,
            fonts: &fonts,
            images: &images,
        };
        let (snapshot, styles) = snapshot(
            &style,
            &captured,
            &LiveOptions { layout_scale: 1.0 },
            |styled| Ok(testing::collect(styled)),
            &inputs,
            &mut crate::Diagnostics::default(),
        )
        .unwrap();
        (tree, snapshot, styles)
    }

    impl Case {
        /// The source of the `[data-cid]` element (`"viewport"`: the scroll key).
        pub(crate) fn id(&self, cid: &str) -> SourceId {
            if cid == "viewport" {
                return VIEWPORT;
            }
            let handle = self
                .tree
                .query_selector(&format!("[data-cid=\"{cid}\"]"))
                .unwrap_or_else(|| panic!("no element {cid}"));
            source_id(DOCUMENT, handle)
        }
        pub(crate) fn root(&self) -> SourceId {
            source_id(DOCUMENT, self.tree.query_selector("html").unwrap())
        }
        /// The case's scroll offsets, keyed like turbo-surf's scroll state.
        pub(crate) fn offsets(&self) -> BTreeMap<SourceId, [f64; 2]> {
            self.json["scroll"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(cid, xy)| {
                    (
                        self.id(cid),
                        [xy[0].as_f64().unwrap(), xy[1].as_f64().unwrap()],
                    )
                })
                .collect()
        }
        /// Chrome's `getBoundingClientRect()` of `cid` (after the case's scrolls).
        pub(crate) fn chrome_box(&self, cid: &str) -> Rect {
            let want = self.json["boxes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|b| b["cid"] == cid)
                .unwrap();
            let f = |key: &str| want[key].as_f64().unwrap() as f32;
            Rect {
                x: f("x"),
                y: f("y"),
                width: f("width"),
                height: f("height"),
            }
        }
        /// The layout border-box bounds of `cid` (unscrolled).
        pub(crate) fn bounds(&self, cid: &str) -> Rect {
            super::super::metrics::element_geometry(&self.snapshot, self.id(cid))
                .unwrap()
                .bounds
        }
        /// The readout list `key` (`metrics`, `visibility`, ...).
        pub(crate) fn reads(&self, key: &str) -> &[Value] {
            self.json[key].as_array().unwrap()
        }
    }

    /// `[x, y, width, height]` of a Chrome rect readout (read by the text-laid range /
    /// caret controls, which need the bundled fonts).
    #[cfg(feature = "bundled-fonts")]
    pub(crate) fn rect(value: &Value) -> [f32; 4] {
        std::array::from_fn(|i| value[i].as_f64().unwrap() as f32)
    }

    pub(crate) fn close(a: f32, b: f32) -> bool {
        (a - b).abs() <= 0.01
    }
}

#[cfg(test)]
mod tests {
    use super::chrome::{case, close};
    use super::*;

    /// turbo-surf's device-pixel snap of a scroll offset (device scale 1).
    fn snap(value: f64) -> f64 {
        (value + 0.5).floor()
    }

    fn assert_extents(id: &str) {
        let case = case(id);
        for want in case.reads("metrics") {
            let cid = want["cid"].as_str().unwrap();
            let source = case.id(cid);
            let style = &case.styles[&source].style;
            assert_eq!(
                [overflow(style, "overflow-x"), overflow(style, "overflow-y")],
                [
                    want["overflowX"].as_str().unwrap(),
                    want["overflowY"].as_str().unwrap()
                ],
                "{id}: {cid} computed overflow"
            );
            let got = scroll_metrics(&case.snapshot, &case.styles, source).unwrap();
            // A non-scrollable axis keeps offset 0 (turbo-surf's clamp).
            let max = |max: f64, scrolls: bool| if scrolls { snap(max) as i64 } else { 0 };
            assert_eq!(
                [
                    i64::from(got.width),
                    i64::from(got.height),
                    max(got.max_x, got.scroll_x),
                    max(got.max_y, got.scroll_y)
                ],
                ["scrollWidth", "scrollHeight", "maxX", "maxY"].map(|k| want[k].as_i64().unwrap()),
                "{id}: {cid} scroll extents"
            );
            // An RTL scroller's offsets run 0..-(scrollWidth - clientWidth), and a set
            // offset reads back clamped to them (turbo-surf's clamp; miaskiewicz/turbo-dom#190).
            let min = if got.scroll_x { snap(got.min_x) } else { 0.0 };
            assert_eq!(
                min as i64,
                want["minX"].as_i64().unwrap_or(0),
                "{id}: {cid} minimum scroll offset"
            );
            if let Some(set) = case.json["scroll"].get(cid) {
                let read = set[0]
                    .as_f64()
                    .unwrap()
                    .clamp(min, max(got.max_x, got.scroll_x) as f64);
                assert_eq!(
                    read as i64,
                    want["scrollLeft"].as_i64().unwrap_or(0),
                    "{id}: {cid} scrollLeft read back"
                );
            }
            // An element without a box scrolls in neither axis.
            let boxed = want["scrollWidth"].as_i64() != Some(0);
            assert_eq!(
                [got.scroll_x, got.scroll_y],
                [
                    boxed && permits_scroll(want["overflowX"].as_str().unwrap()),
                    boxed && permits_scroll(want["overflowY"].as_str().unwrap())
                ],
                "{id}: {cid} scrollable axes"
            );
        }
    }

    #[test]
    fn text_sources_refuse_scroll_metrics_without_border_provenance() {
        let (_, snapshot, styles) = crate::live::testing::layout_with_fonts(
            "<body style='margin:0'>abc</body>",
            "",
            (400.0, 300.0),
            Some(1.0),
            |_| {},
            &crate::test_support::fixture_fonts(),
        );
        let source = snapshot.text_runs()[0].source_id.unwrap();
        assert!(snapshot.source(source).is_some());
        assert_eq!(
            scroll_metrics(&snapshot, &styles, source).unwrap_err(),
            "native scroll requires inline border provenance",
        );
    }

    #[test]
    fn computed_overflow_pairs_match_chrome_156() {
        assert_extents("overflow-computed-pairs");
    }

    #[test]
    fn scroll_extents_add_flow_margins_and_end_padding_like_chrome_156() {
        assert_extents("scroll-extent-flow-and-padding");
        assert_extents("scroll-extent-hidden-and-visible");
    }

    /// miaskiewicz/turbo-dom#180: a clip axis beside a scrollable one still gets the
    /// scroll container's end margin and padding.
    #[test]
    fn clip_axis_of_a_scroll_container_keeps_end_padding_like_chrome_156() {
        assert_extents("scroll-extent-clip-axis-padding");
    }

    #[test]
    fn positioned_descendants_reach_the_scroller_through_their_containing_block_like_chrome_156() {
        assert_extents("scroll-extent-positioned-children");
    }

    #[test]
    fn absolute_boxes_count_only_inside_their_containing_block_like_chrome_156() {
        assert_extents("scroll-extent-containing-blocks");
    }

    #[test]
    fn nested_clips_own_their_overflow_and_transforms_project_like_chrome_156() {
        assert_extents("scroll-extent-nested-clip-and-transform");
    }

    #[test]
    fn image_boxes_reach_the_scroll_extents_like_chrome_156() {
        assert_extents("scroll-extent-image");
        assert_viewport("scroll-extent-image");
    }

    #[test]
    fn transformed_scrollers_and_children_project_their_extents_like_chrome_156() {
        assert_extents("scroll-extent-transforms");
    }

    #[test]
    fn boxless_elements_have_zero_extents_like_chrome_156() {
        assert_extents("scroll-extent-no-box");
    }

    fn assert_viewport(id: &str) {
        let case = case(id);
        let got =
            viewport_metrics(&case.snapshot, &case.styles, case.root(), [1280.0, 800.0]).unwrap();
        let want = &case.json["viewport"];
        assert_eq!(
            [
                i64::from(got.width),
                i64::from(got.height),
                snap(got.max_x) as i64,
                snap(got.max_y) as i64,
                snap(got.min_x) as i64,
            ],
            ["scrollWidth", "scrollHeight", "maxX", "maxY", "minX"]
                .map(|k| want[k].as_i64().unwrap_or(0)),
            "{id}"
        );
        assert!(got.scroll_x && got.scroll_y);
    }

    /// The body's overflow scrolls the viewport unless the root's own overflow is not
    /// visible; the root and display:contents boxes are never element scrollers.
    #[test]
    fn body_overflow_propagation_matches_chrome_156() {
        for (id, propagates) in [
            ("body-overflow-propagates", true),
            ("body-overflow-own-scroller", false),
            ("body-visible-not-a-scroller", false),
            ("body-overflow-one-axis-propagates", true),
            ("body-visible-stays", false),
        ] {
            let case = case(id);
            for want in case.reads("metrics") {
                let cid = want["cid"].as_str().unwrap();
                let source = if cid == "body" || cid == "html" {
                    crate::live::source_id(
                        crate::live::testing::DOCUMENT,
                        case.tree.query_selector(cid).unwrap(),
                    )
                } else {
                    case.id(cid)
                };
                let scrolls =
                    want["maxX"].as_f64() != Some(0.0) || want["maxY"].as_f64() != Some(0.0);
                assert_eq!(
                    element_scroller(&case.styles, source),
                    scrolls && cid != "html",
                    "{id}: {cid}"
                );
                assert_eq!(is_root(&case.styles, source), cid == "html", "{id}: {cid}");
                assert_eq!(
                    propagated_body(&case.styles, source),
                    propagates && cid == "body",
                    "{id}: {cid}"
                );
                // The extents themselves (the embedder addresses a propagated body's and
                // the root's scrolling through the viewport).
                let got = if cid == "html" {
                    viewport_metrics(&case.snapshot, &case.styles, source, [1280.0, 800.0])
                } else {
                    scroll_metrics(&case.snapshot, &case.styles, source)
                }
                .unwrap();
                assert_eq!(
                    [i64::from(got.width), i64::from(got.height)],
                    [
                        want["scrollWidth"].as_i64().unwrap(),
                        want["scrollHeight"].as_i64().unwrap()
                    ],
                    "{id}: {cid} extents"
                );
            }
        }
        assert_viewport("body-overflow-propagates");
        let case = case("body-overflow-propagates");
        assert!(!element_scroller(&case.styles, SourceId(3)));
        assert!(!propagated_body(&case.styles, SourceId(3)));
        assert!(!is_root(&case.styles, SourceId(3)));
    }

    #[test]
    fn containment_retains_the_body_element_scrollport() {
        for css in ["body{contain:paint}", "html{contain:paint}"] {
            let (tree, snapshot, styles) = crate::live::testing::layout_with_fonts(
                "<!doctype html><body><div style='height:130px'></div></body>",
                &format!("body{{margin:8px;height:40px;overflow:hidden}}{css}"),
                (400.0, 300.0),
                Some(1.0),
                |_| {},
                &crate::test_support::fixture_fonts(),
            );
            let body = crate::live::source_id(
                crate::live::testing::DOCUMENT,
                tree.query_selector("body").unwrap(),
            );
            assert!(!propagated_body(&styles, body), "{css}");
            assert!(element_scroller(&styles, body), "{css}");
            assert_eq!(
                scroll_metrics(&snapshot, &styles, body).unwrap().max_y,
                90.0,
                "{css}"
            );
        }
    }

    /// miaskiewicz/turbo-dom#147: neither a block's inline-end margin nor a transformed
    /// box's untransformed rect is viewport overflow (nor an absolute box's for a scroller).
    const SCROLLER_GAPS: &[&str] = &["scroll-extent-transformed-absolute"];

    /// miaskiewicz/turbo-dom#147 for element scrollers: an absolute box's untransformed
    /// rect.
    #[test]
    fn absolute_untransformed_boxes_are_not_scroller_overflow_like_chrome_156() {
        for id in SCROLLER_GAPS {
            assert_extents(id);
        }
    }

    const VIEWPORT_GAPS: &[&str] = &[
        "viewport-extent-block-margins",
        "viewport-extent-float-margin",
        "viewport-extent-transformed-flow",
        "viewport-extent-transformed-absolute",
    ];

    #[test]
    fn viewport_extents_skip_block_margins_and_untransformed_boxes_like_chrome_156() {
        for id in VIEWPORT_GAPS {
            assert_viewport(id);
        }
    }

    #[test]
    fn viewport_extents_match_chrome_156() {
        assert_viewport("viewport-extent-root-hidden");
        assert_viewport("viewport-extent-inline-block-margin");
        assert_viewport("viewport-extent");
        assert_viewport("viewport-extent-fits");
        assert_viewport("viewport-extent-body-overflow-propagates");
    }

    fn assert_translated(id: &str) {
        let case = case(id);
        // The embedder clamps a set offset to the scroller's range first.
        let offsets: BTreeMap<_, _> = case
            .offsets()
            .into_iter()
            .map(|(source, [x, y])| {
                let m = if source == VIEWPORT {
                    viewport_metrics(&case.snapshot, &case.styles, case.root(), [1280.0, 800.0])
                } else {
                    scroll_metrics(&case.snapshot, &case.styles, source)
                }
                .unwrap();
                (
                    source,
                    [
                        x.clamp(snap(m.min_x), snap(m.max_x)),
                        y.clamp(0.0, snap(m.max_y)),
                    ],
                )
            })
            .collect();
        for want in case.json["boxes"].as_array().unwrap() {
            let cid = want["cid"].as_str().unwrap();
            let [dx, dy] =
                scroll_translation(&case.snapshot, &case.styles, case.id(cid), &offsets).unwrap();
            let bounds = case.bounds(cid);
            let chrome = case.chrome_box(cid);
            assert!(
                close(bounds.x - dx, chrome.x) && close(bounds.y - dy, chrome.y),
                "{id}: {cid} at ({}, {}), Chrome ({}, {})",
                bounds.x - dx,
                bounds.y - dy,
                chrome.x,
                chrome.y
            );
        }
    }

    #[test]
    fn scrolled_boxes_move_with_their_scrolling_ancestors_like_chrome_156() {
        assert_translated("translation-nested-scrollers");
        assert_translated("translation-absolute-skips-static-scroller");
        assert_translated("translation-transformed-scroller");
    }

    /// miaskiewicz/turbo-dom#190: an RTL scroller overflows to the left; its negative
    /// offsets move its boxes right.
    #[test]
    fn rtl_scrollers_scroll_from_the_right_like_chrome_156() {
        assert_extents("rtl-scroll-origin");
        assert_translated("rtl-scroll-origin");
        assert_extents("rtl-into-view");
    }

    /// miaskiewicz/turbo-dom#238 item 3: an RTL root (the body's direction, CSS Writing
    /// Modes 3 §8) lays the initial containing block's content from the right; the
    /// viewport's offsets run `0..=-(scrollWidth - innerWidth)` and move the boxes right.
    #[test]
    fn rtl_root_viewport_scrolls_from_the_right_like_chrome_156() {
        for id in [
            "rtl-viewport-root",
            "rtl-viewport-root-scrolled",
            "rtl-viewport-root-clamped",
            "rtl-viewport-root-style",
            "rtl-viewport-body-only",
            "rtl-viewport-body-ltr",
        ] {
            assert_viewport(id);
            assert_translated(id);
        }
    }

    #[test]
    fn scroll_into_view_offsets_match_chrome_156() {
        assert_into_view("into-view");
    }

    /// miaskiewicz/turbo-dom#190: in an RTL scroller the inline start is the right edge
    /// and the offsets are negative.
    #[test]
    fn rtl_scroll_into_view_offsets_match_chrome_156() {
        assert_into_view("rtl-into-view");
    }

    fn assert_into_view(id: &str) {
        let case = case(id);
        let scroller = case.id("s");
        let metrics = scroll_metrics(&case.snapshot, &case.styles, scroller).unwrap();
        let port = case.bounds("s");
        for want in case.reads("intoView") {
            let target = want["target"].as_str().unwrap();
            let bounds = case.bounds(target);
            let from = [
                want["from"][0].as_f64().unwrap(),
                want["from"][1].as_f64().unwrap(),
            ];
            // Chrome clamps the starting offsets first, as the embedder does.
            let from = [
                from[0].clamp(snap(metrics.min_x), snap(metrics.max_x)),
                from[1].clamp(0.0, snap(metrics.max_y)),
            ];
            let mode = want["mode"].as_u64().unwrap() as u32;
            let rtl = case.styles[&scroller].style.get("direction") == Some("rtl");
            let behaviors = [
                inline_alignment(
                    alignment(want["inline"].as_u64().unwrap() as u32, mode).unwrap(),
                    rtl,
                ),
                alignment(want["block"].as_u64().unwrap() as u32, mode).unwrap(),
            ];
            let min = [snap(metrics.min_x), 0.0];
            let max = [snap(metrics.max_x), snap(metrics.max_y)];
            let start = [bounds.x - port.x, bounds.y - port.y];
            let length = [bounds.width, bounds.height];
            let visible = [port.width, port.height];
            let got: [f64; 2] = std::array::from_fn(|axis| {
                snap(
                    expose(
                        f64::from(start[axis]),
                        f64::from(length[axis]),
                        from[axis],
                        f64::from(visible[axis]),
                        behaviors[axis],
                    )
                    .clamp(min[axis], max[axis]),
                )
            });
            let chrome = [
                want["to"][0].as_f64().unwrap(),
                want["to"][1].as_f64().unwrap(),
            ];
            assert_eq!(got, chrome, "{want}");
        }
    }

    #[test]
    fn alignment_maps_options_to_chromium_behaviors() {
        use Align::{Center, Closest, End, None, Start};
        assert_eq!(alignment(0, 0).unwrap(), [Start; 3]);
        assert_eq!(alignment(1, 0).unwrap(), [Center; 3]);
        assert_eq!(alignment(2, 0).unwrap(), [End; 3]);
        assert_eq!(alignment(3, 0).unwrap(), [None, Closest, Closest]);
        assert_eq!(alignment(7, 2).unwrap(), [None, Closest, Closest]);
        assert_eq!(alignment(7, 1).unwrap(), [None, Center, Closest]);
        assert_eq!(
            alignment(4, 0).unwrap_err(),
            "native scroll alignment is invalid"
        );
        assert_eq!(
            alignment(0, 3).unwrap_err(),
            "native scroll alignment is invalid"
        );
    }

    #[test]
    fn rounded_rejects_extents_outside_the_integer_range() {
        assert_eq!(rounded(2.5).unwrap(), 3);
        assert_eq!(rounded(0.0).unwrap(), 0);
        for bad in [-0.5, f32::NAN, f32::INFINITY, 3.0e9] {
            assert_eq!(
                rounded(bad).unwrap_err(),
                "native scroll extent exceeds integer range"
            );
        }
    }
    fn laid_out(html: &str) -> (turbo_dom::Tree, LayoutSnapshot, SourceStyles) {
        crate::live::testing::layout(html, "", (800.0, 600.0), Some(1.0))
    }

    #[test]
    fn generic_snapshots_do_not_fabricate_native_scroll_provenance() {
        let (tree, snapshot, styles) = crate::live::testing::layout_with_fonts(
            "<body><div id=b style='width:60px;height:30px'><span id=i>text</span></div><span id=bg style='background:red'>text</span><span id=frame style='border:1px solid'>text</span></body>",
            "",
            (200.0, 100.0),
            None,
            |_| {},
            &crate::test_support::fixture_fonts(),
        );
        let inline = crate::live::testing::id(&tree, "#i");
        assert_eq!(
            scroll_metrics(&snapshot, &styles, inline).unwrap_err(),
            "native scroll requires inline border provenance"
        );
        for selector in ["#bg", "#frame"] {
            let source = crate::live::testing::id(&tree, selector);
            assert_eq!(
                scroll_metrics(&snapshot, &styles, source).unwrap(),
                zero_scroll_metrics(),
                "{selector}"
            );
        }
        let block = crate::live::testing::id(&tree, "#b");
        let metrics = scroll_metrics(&snapshot, &styles, block).unwrap();
        assert_eq!((metrics.width, metrics.height), (60, 30));
    }

    #[test]
    fn unsupported_scroll_geometry_is_an_error_not_a_guess() {
        let (tree, snapshot, styles) = laid_out(
            "<body><div id=z style='width:20px;height:10px;transform:scale(0);overflow:auto'></div><svg><foreignObject id=s width=5 height=5></foreignObject></svg><span id=i>x</span></body>",
        );
        let id = |selector| crate::live::testing::id(&tree, selector);
        let error = |selector| scroll_metrics(&snapshot, &styles, id(selector)).unwrap_err();
        let zero_scale = scroll_metrics(&snapshot, &styles, id("#z")).unwrap();
        assert_eq!((zero_scale.width, zero_scale.height), (20, 10));
        assert_eq!(
            error("#s"),
            "native SVG descendant scroll geometry is unsupported"
        );
        assert_eq!(
            scroll_metrics(&snapshot, &styles, SourceId(3)).unwrap_err(),
            "native scroll source missing"
        );
        assert_eq!(
            scroll_translation(&snapshot, &styles, SourceId(3), &BTreeMap::new()).unwrap_err(),
            "native scroll source missing"
        );
        assert_eq!(
            viewport_metrics(&snapshot, &styles, SourceId(3), [1.0, 1.0]).unwrap_err(),
            "native scroll source missing"
        );
    }
}

#[cfg(test)]
mod focused_missing_style_tests {
    use super::*;

    #[test]
    fn focused_fixed_container_does_not_infer_missing_ancestor_style() {
        let (tree, snapshot, mut styles) = crate::live::testing::layout(
            "<body><div id=owner style='transform:translate(1px,0px)'>text</div></body>",
            "",
            (100.0, 100.0),
            Some(1.0),
        );
        let owner = crate::live::source_id(
            crate::live::testing::DOCUMENT,
            tree.query_selector("#owner").unwrap(),
        );
        assert_eq!(
            transformed_fixed_container(&snapshot, &styles, &[owner]),
            Some(0)
        );
        styles.remove(&owner);
        assert_eq!(
            transformed_fixed_container(&snapshot, &styles, &[owner]),
            None
        );
    }
}
