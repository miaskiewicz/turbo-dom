//! Taffy 0.8 resolves percentage preferred sizes against the whole grid when
//! computing an item's minimum contribution. CSS treats that cyclic percentage
//! as indefinite until tracks have been sized. Resolve tracks without it, then
//! retain those tracks while restoring area-relative sizes for final placement.
use super::{
    line, solve, Ctx, Dimension, Display, Fill, FromLength, GridTrackRepetition, JustifyContent,
    LayoutBox, LengthPercentage, LengthPercentageAuto, Line, Position, Style, TaffyId, TaffyTree,
    TrackSizingFunction,
};
use taffy::util::{MaybeResolve, ResolveOrZero};
use taffy::DetailedGridInfo;
use taffy::DetailedLayoutInfo;

#[path = "grid_frames.rs"]
mod frames;
#[path = "grid_repeat.rs"]
mod repeat;

pub(super) fn solve_grid(
    tree: &mut TaffyTree<usize>,
    root: TaffyId,
    leaves: &[TaffyId],
    items: &[LayoutBox],
    dimensions: (f32, f32),
    fill: Fill,
    ctx: &Ctx,
) {
    let auto_repeat = repeat::has_auto_repeat(tree.style(root).unwrap());
    let root_input = tree.style(root).unwrap();
    let row_repeat = has_row_repeat(root_input);
    let cyclic_height = leaves
        .iter()
        .any(|id| has_cyclic_height(tree.style(*id).unwrap()));
    if !requires_probe(tree, root, leaves) {
        solve(tree, root, items, dimensions, fill, ctx);
        return;
    }
    let mut root_style = tree.style(root).unwrap().clone();
    let (row_count, row_basis) = capacity_rows(&root_style);
    let (probe, originals) = grid_probe(
        tree,
        leaves,
        &root_style,
        dimensions.1,
        auto_repeat,
        row_repeat,
        (row_count, row_basis),
    );
    defer_intrinsic_styles(tree, leaves, &originals);
    tree.set_style(root, probe).unwrap();
    solve(tree, root, items, dimensions, fill, ctx);
    let DetailedLayoutInfo::Grid(info) = tree.detailed_layout_info(root) else {
        unreachable!("a solved grid records its tracks");
    };
    let mut info = info.clone();
    let mut offsets = info.columns.gutters.clone();
    if let Some(mut plan) = repeat::collapse_plan(&root_style, &info) {
        plan.style.grid_template_rows = counted_rows(&root_style, row_basis);
        let deferred = leaves
            .iter()
            .map(|id| tree.style(*id).unwrap().clone())
            .collect();
        tree.set_style(root, plan.style).unwrap();
        restore_items(tree, leaves, deferred, &info, None, (None, false, None));
        solve(tree, root, items, dimensions, fill, ctx);
        let DetailedLayoutInfo::Grid(sized) = tree.detailed_layout_info(root) else {
            unreachable!("the expanded grid records its tracks");
        };
        repeat::project(&mut info, sized, plan.gutters);
        offsets = plan.offsets;
    }
    let (gutters, trailing) = freeze_columns(&mut root_style, &info, &offsets, dimensions.1);
    let areas = frames::Areas::new(&info.columns.sizes, &gutters, dimensions.1);
    let authored_rows = root_style.grid_template_rows.clone();
    root_style.grid_template_rows = counted_rows(&root_style, row_basis);
    tree.set_style(root, root_style.clone()).unwrap();
    restore_items(
        tree,
        leaves,
        originals.clone(),
        &info,
        Some(&areas),
        (trailing, false, None),
    );
    defer_cyclic_heights(tree, leaves, cyclic_height);
    solve(tree, root, items, dimensions, fill, ctx);
    if !row_repeat && !cyclic_height {
        return;
    }
    // Resolve percentage frames and actual inline widths before row intrinsic
    // sizing: deferred column-probe frames are not valid block contributions.
    let DetailedLayoutInfo::Grid(actual) = tree.detailed_layout_info(root) else {
        unreachable!("resolved grid records its row topology");
    };
    info.rows = actual.rows.clone();
    for (original, actual) in info.items.iter_mut().zip(&actual.items) {
        original.row_start = actual.row_start;
        original.row_end = actual.row_end;
    }
    root_style.grid_template_rows = authored_rows;
    let row_offsets = if row_repeat {
        collapse_rows(
            tree,
            (root, leaves, items),
            dimensions,
            fill,
            ctx,
            &root_style,
            &mut info,
        )
    } else {
        None
    };
    let row_trailing = resolved_row_tracks(
        &mut root_style,
        &info,
        row_offsets.as_deref(),
        row_basis,
        cyclic_height,
    );
    tree.set_style(root, root_style).unwrap();
    restore_items(
        tree,
        leaves,
        originals,
        &info,
        Some(&areas),
        (
            trailing,
            row_offsets.is_some() || cyclic_height,
            row_trailing,
        ),
    );
    solve(tree, root, items, dimensions, fill, ctx);
}

fn grid_probe(
    tree: &mut TaffyTree<usize>,
    leaves: &[TaffyId],
    root_style: &Style,
    width: f32,
    auto_repeat: bool,
    row_repeat: bool,
    (row_count, row_basis): (usize, Option<f32>),
) -> (Style, Vec<Style>) {
    let mut probe = if auto_repeat {
        repeat::probe_style(root_style.clone(), width)
    } else {
        root_style.clone()
    };
    if row_repeat {
        probe.grid_template_rows = counted_rows(root_style, row_basis);
    }
    let mut originals: Vec<_> = leaves
        .iter()
        .map(|id| tree.style(*id).unwrap().clone())
        .collect();
    if super::grid_capacity::needed(
        originals.iter(),
        probe.grid_template_columns.len(),
        row_count,
    ) {
        super::grid_capacity::prepare(
            &mut originals,
            probe.grid_template_columns.len(),
            row_count,
            root_style.grid_auto_flow,
        );
        for (id, style) in leaves.iter().zip(&originals) {
            tree.set_style(*id, style.clone()).unwrap();
        }
    }
    (probe, originals)
}

fn defer_cyclic_heights(tree: &mut TaffyTree<usize>, leaves: &[TaffyId], cyclic_height: bool) {
    if cyclic_height {
        for id in leaves {
            let mut style = tree.style(*id).unwrap().clone();
            if has_cyclic_height(&style) {
                defer_height(&mut style);
                tree.set_style(*id, style).unwrap();
            }
        }
    }
}

fn resolved_row_tracks(
    root_style: &mut Style,
    info: &DetailedGridInfo,
    row_offsets: Option<&[f32]>,
    row_basis: Option<f32>,
    cyclic_height: bool,
) -> Option<super::GridPlacement> {
    if cyclic_height && row_offsets.is_none() {
        freeze_rows(root_style, info, &info.rows.gutters, row_basis)
    } else {
        final_row_tracks(root_style, info, row_offsets, row_basis)
    }
}

fn has_row_repeat(style: &Style) -> bool {
    style
        .grid_template_rows
        .iter()
        .any(|track| matches!(track, TrackSizingFunction::Repeat(_, _)))
}
fn requires_probe(tree: &TaffyTree<usize>, root: TaffyId, leaves: &[TaffyId]) -> bool {
    let style = tree.style(root).unwrap();
    repeat::has_auto_repeat(style)
        || has_row_repeat(style)
        || super::grid_capacity::needed(
            leaves.iter().map(|id| tree.style(*id).unwrap()),
            style.grid_template_columns.len(),
            style.grid_template_rows.len(),
        )
        || leaves
            .iter()
            .any(|id| needs_intrinsic_style(tree.style(*id).unwrap()))
}

fn capacity_rows(style: &Style) -> (usize, Option<f32>) {
    let resolve = super::native_tree::resolve_calc;
    let preferred = style.size.height.maybe_resolve(None, resolve);
    let maximum = style.max_size.height.maybe_resolve(None, resolve);
    let minimum = style.min_size.height.maybe_resolve(None, resolve);
    let basis = preferred
        .or(maximum)
        .map(|value| {
            maximum
                .map_or(value, |max| value.min(max))
                .max(minimum.unwrap_or(0.0))
        })
        .or(minimum);
    (counted_rows(style, basis).len(), basis)
}
fn counted_rows(style: &Style, basis: Option<f32>) -> Vec<TrackSizingFunction> {
    let gap = style
        .gap
        .height
        .resolve_or_zero(basis, super::native_tree::resolve_calc);
    repeat::counted_tracks_mode(&style.grid_template_rows, basis, gap, minimum_only(style))
}

fn minimum_only(style: &Style) -> bool {
    let resolve = super::native_tree::resolve_calc;
    style.size.height.maybe_resolve(None, resolve).is_none()
        && style.max_size.height.maybe_resolve(None, resolve).is_none()
}

fn collapse_rows(
    tree: &mut TaffyTree<usize>,
    nodes: (TaffyId, &[TaffyId], &[LayoutBox]),
    dimensions: (f32, f32),
    fill: Fill,
    ctx: &Ctx,
    style: &Style,
    info: &mut DetailedGridInfo,
) -> Option<Vec<f32>> {
    let (root, leaves, items) = nodes;
    let mut plan = repeat::row_plan(style, info)?;
    // The column phase has already solved its original track functions. Keep
    // that exact horizontal topology while solving original row functions.
    let current = tree.style(root).unwrap();
    plan.style
        .grid_template_columns
        .clone_from(&current.grid_template_columns);
    plan.style.gap.width = current.gap.width;
    plan.style.justify_content = current.justify_content;
    tree.set_style(root, plan.style).unwrap();
    restore_rows(tree, leaves, info);
    solve(tree, root, items, dimensions, fill, ctx);
    let DetailedLayoutInfo::Grid(sized) = tree.detailed_layout_info(root) else {
        unreachable!("expanded row tracks record their sizes");
    };
    repeat::project_rows(info, sized, plan.gutters);
    Some(plan.offsets)
}
fn restore_rows(tree: &mut TaffyTree<usize>, leaves: &[TaffyId], info: &DetailedGridInfo) {
    let mut placements = info.items.iter();
    for id in leaves {
        let mut style = tree.style(*id).unwrap().clone();
        if style.position != Position::Absolute && style.display != Display::None {
            let placement = placements.next().expect("every in-flow item has an area");
            style.grid_row = Line {
                start: frozen_line(u32::from(placement.row_start.saturating_sub(1)), true).unwrap(),
                end: frozen_line(u32::from(placement.row_end.saturating_sub(1)), false).unwrap(),
            };
        } else if style.position == Position::Absolute {
            style.grid_row = absolute_placement(style.grid_row, &info.rows, true, None);
        }
        tree.set_style(*id, style).unwrap();
    }
}

fn final_row_tracks(
    style: &mut Style,
    info: &DetailedGridInfo,
    offsets: Option<&[f32]>,
    basis: Option<f32>,
) -> Option<super::GridPlacement> {
    if let Some(offsets) = offsets {
        return freeze_rows(style, info, offsets, basis);
    }
    // An invalid repeat yields no explicit tracks and no collapse plan. Keep
    // the validated bounded probe, never reinstall the authored repeat AST.
    style.grid_template_rows = counted_rows(style, basis);
    None
}

fn freeze_rows(
    style: &mut Style,
    info: &DetailedGridInfo,
    offsets: &[f32],
    basis: Option<f32>,
) -> Option<super::GridPlacement> {
    let intrinsic: f32 = info.rows.sizes.iter().chain(&info.rows.gutters).sum();
    let size = basis.map_or(intrinsic, |basis| {
        if minimum_only(style) {
            basis.max(intrinsic)
        } else {
            basis
        }
    });
    let mut transposed = info.clone();
    repeat::transpose_info(&mut transposed);
    repeat::transpose_style(style);
    let (_, trailing) = freeze_columns(style, &transposed, offsets, size);
    repeat::transpose_style(style);
    trailing
}

fn defer_intrinsic_styles(tree: &mut TaffyTree<usize>, leaves: &[TaffyId], styles: &[Style]) {
    for (id, original) in leaves.iter().zip(styles) {
        if let Some(intrinsic) = intrinsic_style(original) {
            tree.set_style(*id, intrinsic).unwrap();
        }
    }
}

fn intrinsic_style(original: &Style) -> Option<Style> {
    // Absolutely positioned children do not create tracks. Taffy includes their
    // lines in its initial implicit-grid estimate, so defer those declarations
    // until restore_items can resolve them against the actual in-flow grid.
    if has_deferred_placement(original) {
        let mut intrinsic = original.clone();
        intrinsic.grid_column = Line::default();
        intrinsic.grid_row = Line::default();
        return Some(intrinsic);
    }
    if !has_cyclic_width(original) && !has_cyclic_height(original) {
        return None;
    }
    let mut intrinsic = original.clone();
    for (value, indefinite) in [
        (&mut intrinsic.size.width, Dimension::auto()),
        (&mut intrinsic.max_size.width, Dimension::auto()),
    ] {
        if cyclic_percentage(*value) {
            *value = indefinite;
        }
    }
    if cyclic_percentage(intrinsic.min_size.width) {
        let raw = intrinsic.min_size.width.into_raw();
        intrinsic.min_size.width = if raw.is_calc() {
            Dimension::calc(fixed_calc(raw.calc_value(), true))
        } else {
            Dimension::length(0.0)
        };
    }
    defer_edges(&mut intrinsic);
    defer_height(&mut intrinsic);
    Some(intrinsic)
}

fn defer_height(style: &mut Style) {
    for value in [&mut style.size.height, &mut style.max_size.height] {
        if cyclic_percentage(*value) {
            *value = Dimension::auto();
        }
    }
    if cyclic_percentage(style.min_size.height) {
        let raw = style.min_size.height.into_raw();
        style.min_size.height = if raw.is_calc() {
            Dimension::calc(fixed_calc(raw.calc_value(), true))
        } else {
            Dimension::length(0.0)
        };
    }
}

fn fixed_calc(token: *const (), nonnegative: bool) -> *const () {
    let px = super::native_tree::calc_fixed(token);
    super::native_tree::calc(0.0, if nonnegative { px.max(0.0) } else { px })
}

// CSS Sizing §5.2.1 resolves cyclic frame percentages against zero, retaining
// fixed calc terms and the same LayoutUnit quantization used in final placement.
fn defer_edges(style: &mut Style) {
    for value in [
        &mut style.padding.left,
        &mut style.padding.right,
        &mut style.padding.top,
        &mut style.padding.bottom,
    ] {
        let raw = value.into_raw();
        if raw.is_calc() {
            *value = LengthPercentage::calc(fixed_calc(raw.calc_value(), true));
        } else if raw.tag() == taffy::CompactLength::PERCENT_TAG {
            *value = LengthPercentage::length(0.0);
        }
    }
    for value in [
        &mut style.margin.left,
        &mut style.margin.right,
        &mut style.margin.top,
        &mut style.margin.bottom,
    ] {
        let raw = value.into_raw();
        if raw.is_calc() {
            *value = LengthPercentageAuto::calc(fixed_calc(raw.calc_value(), false));
        } else if raw.tag() == taffy::CompactLength::PERCENT_TAG {
            *value = LengthPercentageAuto::length(0.0);
        }
    }
}

fn needs_intrinsic_style(style: &Style) -> bool {
    has_cyclic_width(style) || has_cyclic_height(style) || has_deferred_placement(style)
}

fn has_deferred_placement(style: &Style) -> bool {
    style.position == Position::Absolute
        && (style.grid_column != Line::default() || style.grid_row != Line::default())
}

fn has_cyclic_width(style: &Style) -> bool {
    if style.position == Position::Absolute || style.display == Display::None {
        return false;
    }
    [style.size.width, style.min_size.width, style.max_size.width]
        .into_iter()
        .any(cyclic_percentage)
        || cyclic_edges(style)
}

fn has_cyclic_height(style: &Style) -> bool {
    style.position != Position::Absolute
        && style.display != Display::None
        && [
            style.size.height,
            style.min_size.height,
            style.max_size.height,
        ]
        .into_iter()
        .any(cyclic_percentage)
}

fn cyclic_edges(style: &Style) -> bool {
    [
        style.padding.left.into_raw(),
        style.padding.right.into_raw(),
        style.padding.top.into_raw(),
        style.padding.bottom.into_raw(),
        style.margin.left.into_raw(),
        style.margin.right.into_raw(),
        style.margin.top.into_raw(),
        style.margin.bottom.into_raw(),
    ]
    .into_iter()
    .any(|value| value.is_calc() || value.tag() == taffy::CompactLength::PERCENT_TAG)
}

fn cyclic_percentage(value: Dimension) -> bool {
    value.tag() == taffy::CompactLength::PERCENT_TAG || value.into_raw().is_calc()
}

/// Represent each already-used gutter as a fixed spacer track. This preserves
/// collapsed auto-fit gutters, implicit tracks and distributed content alignment.
fn freeze_columns(
    style: &mut Style,
    info: &DetailedGridInfo,
    offsets: &[f32],
    width: f32,
) -> (Vec<f32>, Option<super::GridPlacement>) {
    let sizes = &info.columns.sizes;
    let gutters = &info.columns.gutters;
    let active = active_columns(style, info);
    let count = active.iter().filter(|v| **v).count();
    let free = width - sizes.iter().sum::<f32>() - gutters.iter().sum::<f32>();
    let (leading, between) = alignment_spacing(style.justify_content, free, count);
    let gutters = aligned_gutters(offsets, &active, leading, between);
    let tracks = repeat::interleave(
        sizes
            .iter()
            .map(|size| TrackSizingFunction::from_length(*size)),
        &gutters,
    );

    style.grid_template_columns = tracks;
    style.gap.width = LengthPercentage::length(0.0);
    style.justify_content = Some(JustifyContent::Start);
    let trailing = active.iter().rposition(|present| *present).map_or_else(
        || frozen_line(0, true),
        |last| frozen_line(last as u32 + 1, false),
    );
    (gutters, trailing)
}

fn aligned_gutters(base: &[f32], active: &[bool], leading: f32, between: f32) -> Vec<f32> {
    let mut gutters = base.to_vec();
    gutters[0] += leading;
    let mut previous = None;
    for (i, present) in active.iter().enumerate() {
        if *present {
            if let Some(previous) = previous {
                gutters[previous + 1] += between;
            }
            previous = Some(i);
        }
    }
    // Chromium's collapsed trailing line anchors continue the last overlapped
    // gutter, although that gutter does not consume track-sizing free space.
    if let Some(previous) = previous {
        if previous + 1 < active.len() {
            gutters[previous + 1] += between;
        }
    }
    gutters
}

fn active_columns(style: &Style, info: &DetailedGridInfo) -> Vec<bool> {
    let mut active = vec![true; info.columns.sizes.len()];
    let total = usize::from(info.columns.explicit_tracks);
    if total == 0 {
        return active;
    }
    // parse_repeat expands every counted repetition into Single tracks. Only
    // auto-fit/auto-fill repetitions reach grid_container_style and this adapter.
    let fixed = style
        .grid_template_columns
        .iter()
        .filter(|track| matches!(track, TrackSizingFunction::Single(_)))
        .count();
    let mut start = usize::from(info.columns.negative_implicit_tracks);
    for track in &style.grid_template_columns {
        match track {
            TrackSizingFunction::Repeat(GridTrackRepetition::AutoFit, _) => {
                for (i, value) in active
                    .iter_mut()
                    .enumerate()
                    .skip(start)
                    .take(total - fixed)
                {
                    *value = info.items.iter().any(|item| {
                        usize::from(item.column_start) <= i + 1
                            && i + 1 < usize::from(item.column_end)
                    });
                }
                start += total - fixed;
            }
            TrackSizingFunction::Repeat(_, _) => start += total - fixed,
            TrackSizingFunction::Single(_) => start += 1,
        }
    }
    active
}

fn alignment_spacing(alignment: Option<JustifyContent>, free: f32, count: usize) -> (f32, f32) {
    let n = count as f32;
    match alignment {
        Some(JustifyContent::End | JustifyContent::FlexEnd) => (free, 0.0),
        Some(JustifyContent::SpaceBetween) if count > 1 && free > 0.0 => (0.0, free / (n - 1.0)),
        Some(JustifyContent::SpaceAround) if free > 0.0 && count > 0 => {
            (free / (2.0 * n), free / n)
        }
        Some(JustifyContent::SpaceEvenly) if free > 0.0 => (free / (n + 1.0), free / (n + 1.0)),
        Some(
            JustifyContent::Center | JustifyContent::SpaceAround | JustifyContent::SpaceEvenly,
        ) => (free / 2.0, 0.0),
        _ => (0.0, 0.0),
    }
}

fn restore_items(
    tree: &mut TaffyTree<usize>,
    leaves: &[TaffyId],
    originals: Vec<Style>,
    info: &DetailedGridInfo,
    areas: Option<&frames::Areas>,
    mapping: (
        Option<super::GridPlacement>,
        bool,
        Option<super::GridPlacement>,
    ),
) {
    let (trailing, expanded_rows, row_trailing) = mapping;
    let mut placements = info.items.iter();
    for (id, mut style) in leaves.iter().zip(originals) {
        if style.position != Position::Absolute && style.display != Display::None {
            let placement = placements
                .next()
                .expect("every in-flow grid item has a placement");
            style.grid_column = Line {
                start: frozen_line(u32::from(placement.column_start.saturating_sub(1)), true)
                    .unwrap_or(super::GridPlacement::Auto),
                end: frozen_line(u32::from(placement.column_end.saturating_sub(1)), false)
                    .unwrap_or(super::GridPlacement::Auto),
            };
            let row = |boundary: u16, start| {
                let original =
                    i32::from(boundary) - 1 - i32::from(info.rows.negative_implicit_tracks);
                mapped_absolute_line(original, &info.rows, expanded_rows, start)
                    .unwrap_or(super::GridPlacement::Auto)
            };
            style.grid_row = Line {
                start: row(placement.row_start, true),
                end: row(placement.row_end, false),
            };
        } else if style.position == Position::Absolute {
            style.grid_column =
                absolute_placement(style.grid_column, &info.columns, true, trailing);
            style.grid_row =
                absolute_placement(style.grid_row, &info.rows, expanded_rows, row_trailing);
        }
        if let Some(areas) = areas {
            let width = areas.width(style.grid_column);
            frames::resolve(&mut style, width);
        }
        tree.set_style(*id, style).unwrap();
    }
}

/// Resolve spans before converting grid coordinates. Doing this in i32 prevents
/// Taffy's i16 origin-line arithmetic from overflowing on valid large CSS spans.
fn absolute_placement(
    placement: Line<super::GridPlacement>,
    tracks: &taffy::DetailedGridTracksInfo,
    expanded: bool,
    trailing: Option<super::GridPlacement>,
) -> Line<super::GridPlacement> {
    let start = explicit_line(placement.start, tracks.explicit_tracks);
    let end = explicit_line(placement.end, tracks.explicit_tracks);
    let (start, end) = match (start, end) {
        (Some(a), Some(b)) if a == b => (Some(a), Some(a + 1)),
        (Some(a), Some(b)) => (Some(a.min(b)), Some(a.max(b))),
        (Some(a), None) => (Some(a), span_line(placement.end, a, 1)),
        (None, Some(b)) => (span_line(placement.start, b, -1), Some(b)),
        (None, None) => (None, None),
    };
    let map = |value: Option<i32>, start: bool| {
        value
            .and_then(|value| {
                if expanded
                    && value + i32::from(tracks.negative_implicit_tracks)
                        == tracks.sizes.len() as i32
                {
                    return trailing
                        .or_else(|| mapped_absolute_line(value, tracks, expanded, start));
                }
                mapped_absolute_line(value, tracks, expanded, start)
            })
            .unwrap_or(super::GridPlacement::Auto)
    };
    let start = map(start, true);
    let mut end = map(end, false);
    // Logical indices were normalized above. A collapsed trailing internal line
    // may lie beyond the outer end line; its area remains zero at that start,
    // rather than letting Taffy sort the transformed physical indices again.
    if let (super::GridPlacement::Line(a), super::GridPlacement::Line(b)) = (start, end) {
        if a.as_i16() > b.as_i16() {
            end = start;
        }
    }
    Line { start, end }
}

fn explicit_line(placement: super::GridPlacement, explicit: u16) -> Option<i32> {
    let super::GridPlacement::Line(index) = placement else {
        return None;
    };
    let index = i32::from(index.as_i16());
    match index {
        0 => None,
        1.. => Some(index - 1),
        _ => Some(i32::from(explicit) + index + 1),
    }
}

fn span_line(placement: super::GridPlacement, base: i32, sign: i32) -> Option<i32> {
    match placement {
        super::GridPlacement::Span(n) if n > 0 => Some(base + sign * i32::from(n)),
        _ => None,
    }
}

fn mapped_absolute_line(
    original: i32,
    tracks: &taffy::DetailedGridTracksInfo,
    expanded: bool,
    start: bool,
) -> Option<super::GridPlacement> {
    let index = original + i32::from(tracks.negative_implicit_tracks);
    if index < 0 || index as usize > tracks.sizes.len() {
        return None;
    }
    if expanded {
        let start = if index == 0 {
            true
        } else if index as usize == tracks.sizes.len() {
            false
        } else {
            start
        };
        return frozen_line(index as u32, start);
    }
    // Rows retain their original explicit grid, including negative implicit rows.
    let css_line = if original >= 0 {
        i64::from(original) + 1
    } else {
        i64::from(original) - i64::from(tracks.explicit_tracks) - 1
    };
    i16::try_from(css_line).ok().map(line)
}

fn frozen_line(original: u32, start: bool) -> Option<super::GridPlacement> {
    let mapped = 2 * (i64::from(original) + 1) - i64::from(!start);
    i16::try_from(mapped).ok().map(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cyclic_height_minimum_keeps_only_nonnegative_fixed_contribution() {
        let _scope = super::super::native_tree::CalcScope::new(None);
        for (minimum, expected) in [(12.5, 12.5), (-4.0, 0.0)] {
            let original = Style {
                size: taffy::Size {
                    height: Dimension::percent(0.5),
                    ..Style::default().size
                },
                max_size: taffy::Size {
                    height: Dimension::percent(0.8),
                    ..Style::default().max_size
                },
                min_size: taffy::Size {
                    height: Dimension::calc(super::super::native_tree::calc(25.0, minimum)),
                    ..Style::default().min_size
                },
                ..Style::default()
            };
            let intrinsic = intrinsic_style(&original).unwrap();
            assert!(intrinsic.size.height.is_auto());
            assert!(intrinsic.max_size.height.is_auto());
            let token = intrinsic.min_size.height.into_raw().calc_value();
            assert_eq!(
                super::super::native_tree::resolve_for_test(token, 1000.0),
                expected
            );
            assert_eq!(original.size.height, Dimension::percent(0.5));
        }
        let original = Style {
            min_size: taffy::Size {
                height: Dimension::percent(0.2),
                ..Style::default().min_size
            },
            ..Style::default()
        };
        let intrinsic = intrinsic_style(&original).unwrap();
        assert_eq!(intrinsic.min_size.height, Dimension::length(0.0));
    }

    #[test]
    fn cyclic_edges_keep_fixed_calc_terms_and_restore_original_declarations() {
        let _scope = super::super::native_tree::CalcScope::new(None);
        let token = super::super::native_tree::calc(10.0, 4.1);
        let negative = super::super::native_tree::calc(25.0, -3.0);
        let mut original = Style::default();
        original.padding.left = LengthPercentage::calc(token);
        original.padding.right = LengthPercentage::percent(0.1);
        original.padding.top = LengthPercentage::length(5.0);
        original.margin.left = LengthPercentageAuto::calc(negative);
        original.margin.right = LengthPercentageAuto::percent(0.05);
        original.margin.top = LengthPercentageAuto::auto();
        original.min_size.width = Dimension::calc(token);
        let before = original.clone();
        let intrinsic =
            intrinsic_style(&original).expect("percentage edges participate in intrinsic sizing");
        let resolve = |raw: taffy::CompactLength| {
            super::super::native_tree::resolve_for_test(raw.calc_value(), 1000.0)
        };
        assert_eq!(resolve(intrinsic.padding.left.into_raw()), 4.09375);
        assert_eq!(intrinsic.padding.right, LengthPercentage::length(0.0));
        assert_eq!(intrinsic.padding.top, original.padding.top);
        assert_eq!(resolve(intrinsic.margin.left.into_raw()), -3.0);
        assert_eq!(intrinsic.margin.right, LengthPercentageAuto::length(0.0));
        assert_eq!(intrinsic.margin.top, LengthPercentageAuto::auto());
        assert_eq!(resolve(intrinsic.min_size.width.into_raw()), 4.09375);
        assert_eq!(
            original, before,
            "final placement retains the complete declared style"
        );
        let only_edge = Style {
            padding: taffy::Rect {
                bottom: LengthPercentage::percent(0.1),
                ..Style::default().padding
            },
            ..Style::default()
        };
        assert!(needs_intrinsic_style(&only_edge));
        assert!(intrinsic_style(&only_edge).is_some());
    }

    #[test]
    fn counted_repetitions_are_expanded_before_grid_track_adapter() {
        let parsed = super::super::grid_tracks(Some("20px repeat(2, 1fr 50px) 10px"));
        assert_eq!(
            parsed,
            vec![
                TrackSizingFunction::from_length(20.0_f32),
                super::super::fr(1.0_f32),
                TrackSizingFunction::from_length(50.0_f32),
                super::super::fr(1.0_f32),
                TrackSizingFunction::from_length(50.0_f32),
                TrackSizingFunction::from_length(10.0_f32),
            ]
        );
    }

    #[test]
    fn rejected_row_repeat_never_reinstalls_the_unbounded_authored_ast() {
        let tracks = taffy::DetailedGridTracksInfo {
            negative_implicit_tracks: 0,
            explicit_tracks: 0,
            positive_implicit_tracks: 0,
            sizes: Vec::new(),
            gutters: vec![0.0],
        };
        let info = DetailedGridInfo {
            columns: tracks.clone(),
            rows: tracks,
            items: Vec::new(),
        };
        let mut style = Style {
            grid_template_rows: vec![TrackSizingFunction::Repeat(
                GridTrackRepetition::AutoFit,
                Vec::new(),
            )],
            ..Style::default()
        };
        assert!(repeat::row_plan(&style, &info).is_none());
        assert!(final_row_tracks(&mut style, &info, None, Some(1_000_000.0)).is_none());
        assert_eq!(style.grid_template_rows.as_slice(), &[]);
    }

    #[test]
    fn spacer_grid_lines_use_checked_representation_limits() {
        assert_eq!(frozen_line(16_382, true), Some(line(32_766)));
        assert_eq!(frozen_line(16_383, false), Some(line(i16::MAX)));
        assert_eq!(frozen_line(16_383, true), None);
        assert_eq!(frozen_line(u32::MAX, true), None);
        assert_eq!(frozen_line(u32::MAX, false), None);
        assert_eq!(explicit_line(line(0), 3), None);
        assert_eq!(explicit_line(line(1), 3), Some(0));
        assert_eq!(explicit_line(line(-1), 3), Some(3));
        assert_eq!(span_line(super::super::span(0), 1, 1), None);
        let tracks = taffy::DetailedGridTracksInfo {
            negative_implicit_tracks: 0,
            explicit_tracks: 3,
            positive_implicit_tracks: 0,
            sizes: vec![100.0; 3],
            gutters: vec![0.0; 4],
        };
        assert_eq!(mapped_absolute_line(3, &tracks, true, true), Some(line(7)));
        assert_eq!(mapped_absolute_line(3, &tracks, true, false), Some(line(7)));
    }
    #[test]
    fn expanded_rows_preserve_absolute_area_and_ignore_hidden_siblings() {
        fn measure(
            _: taffy::Size<Option<f32>>,
            _: taffy::Size<taffy::AvailableSpace>,
            _: TaffyId,
            _: Option<&mut usize>,
            _: &Style,
            _: taffy::Size<Option<f32>>,
        ) -> taffy::Size<f32> {
            taffy::Size {
                width: 10.0,
                height: 10.0,
            }
        }
        let mut tree = TaffyTree::<usize>::new();
        let item = Style {
            grid_row: Line {
                start: line(1),
                end: line(2),
            },
            size: taffy::Size {
                width: Dimension::length(10.0),
                height: Dimension::length(10.0),
            },
            ..Style::default()
        };
        let normal = tree.new_leaf_with_context(item.clone(), 0);
        let mut absolute_style = item.clone();
        absolute_style.position = Position::Absolute;
        let absolute = tree.new_leaf_with_context(absolute_style, 1);
        let mut hidden_style = item;
        hidden_style.display = Display::None;
        let hidden = tree.new_leaf_with_context(hidden_style.clone(), 2);
        let leaves = [normal, absolute, hidden];
        let root_style = Style {
            display: Display::Grid,
            grid_template_columns: vec![TrackSizingFunction::from_length(40.0_f32)],
            grid_template_rows: vec![TrackSizingFunction::Repeat(
                GridTrackRepetition::AutoFill,
                vec![taffy::NonRepeatedTrackSizingFunction::from_length(10.0_f32)],
            )],
            size: taffy::Size {
                width: Dimension::length(40.0),
                height: Dimension::length(20.0),
            },
            ..Style::default()
        };
        let root = tree.new_with_children(root_style.clone(), &leaves);
        let available = taffy::Size {
            width: taffy::AvailableSpace::Definite(40.0),
            height: taffy::AvailableSpace::Definite(20.0),
        };

        tree.compute_layout_with_measure(root, available, measure);
        let DetailedLayoutInfo::Grid(info) = tree.detailed_layout_info(root) else {
            unreachable!()
        };
        let info = info.clone();
        let before = tree.layout(absolute).unwrap().location.y;
        let mut expanded = root_style;
        expanded.grid_template_rows = [0.0_f32, 10.0, 0.0, 10.0, 0.0]
            .map(TrackSizingFunction::from_length)
            .to_vec();
        tree.set_style(root, expanded).unwrap();
        restore_rows(&mut tree, &leaves, &info);
        assert_eq!(
            tree.style(absolute).unwrap().grid_row,
            Line {
                start: line(2),
                end: line(3)
            }
        );
        assert_eq!(tree.style(hidden).unwrap(), &hidden_style);
        tree.compute_layout_with_measure(root, available, measure);
        assert_eq!(tree.layout(absolute).unwrap().location.y, before);
        assert_eq!(tree.layout(absolute).unwrap().size.height, 10.0);
    }
    #[test]
    fn reachable_probe_normalizes_repeat_axes_without_mutating_authored_styles() {
        let mut tree = TaffyTree::<usize>::new();
        let item = Style::default();
        let leaf = tree.new_leaf_with_context(item.clone(), 0);
        let root = Style {
            display: Display::Grid,
            grid_template_columns: vec![TrackSizingFunction::Repeat(
                GridTrackRepetition::AutoFit,
                vec![taffy::NonRepeatedTrackSizingFunction::from_length(10.0_f32)],
            )],
            grid_template_rows: vec![TrackSizingFunction::Repeat(
                GridTrackRepetition::AutoFill,
                vec![taffy::NonRepeatedTrackSizingFunction::from_length(10.0_f32)],
            )],
            size: taffy::Size {
                width: Dimension::length(40.0),
                height: Dimension::length(20.0),
            },
            ..Style::default()
        };
        let authored = root.clone();
        let (probe, originals) =
            grid_probe(&mut tree, &[leaf], &root, 40.0, true, true, (2, Some(20.0)));
        assert_eq!(
            probe.grid_template_columns,
            vec![TrackSizingFunction::from_length(10.0_f32); 4]
        );
        assert_eq!(
            probe.grid_template_rows,
            vec![TrackSizingFunction::from_length(10.0_f32); 2]
        );
        assert_eq!(originals, vec![item]);
        assert_eq!(root, authored);
    }

    #[test]
    fn reachable_probe_clips_overbudget_areas_and_publishes_prepared_placements() {
        let mut tree = TaffyTree::<usize>::new();
        let item = Style {
            grid_column: Line {
                start: line(2000),
                end: line(2001),
            },
            ..Style::default()
        };
        let leaf = tree.new_leaf_with_context(item.clone(), 0);
        let root = Style {
            display: Display::Grid,
            grid_template_columns: vec![TrackSizingFunction::from_length(10.0_f32)],
            ..Style::default()
        };
        let (_, originals) = grid_probe(&mut tree, &[leaf], &root, 10.0, false, false, (1, None));
        assert_ne!(originals[0].grid_column, item.grid_column);
        assert_eq!(tree.style(leaf).unwrap(), &originals[0]);
        assert!(!super::super::grid_capacity::needed(originals.iter(), 1, 1));
        assert_eq!(item.grid_column.start, line(2000));
    }

    #[test]
    fn reachable_cyclic_height_deferral_preserves_fixed_leaf_styles() {
        let mut tree = TaffyTree::<usize>::new();
        let cyclic = Style {
            size: taffy::Size {
                height: Dimension::percent(0.5),
                ..Style::default().size
            },
            ..Style::default()
        };
        let fixed = Style {
            size: taffy::Size {
                height: Dimension::length(10.0),
                ..Style::default().size
            },
            ..Style::default()
        };
        let a = tree.new_leaf_with_context(cyclic.clone(), 0);
        let b = tree.new_leaf_with_context(fixed.clone(), 1);
        defer_cyclic_heights(&mut tree, &[a, b], false);
        assert_eq!(tree.style(a).unwrap(), &cyclic);
        defer_cyclic_heights(&mut tree, &[a, b], true);
        assert!(tree.style(a).unwrap().size.height.is_auto());
        assert_eq!(tree.style(b).unwrap(), &fixed);
    }

    #[test]
    fn reachable_row_resolution_selects_authored_or_retained_native_tracks() {
        let tracks = taffy::DetailedGridTracksInfo {
            negative_implicit_tracks: 0,
            explicit_tracks: 0,
            positive_implicit_tracks: 0,
            sizes: vec![10.0],
            gutters: vec![0.0, 0.0],
        };
        let info = DetailedGridInfo {
            columns: tracks.clone(),
            rows: tracks,
            items: Vec::new(),
        };
        let authored = Style {
            grid_template_rows: vec![TrackSizingFunction::from_length(20.0_f32)],
            ..Style::default()
        };
        let mut unchanged = authored.clone();
        resolved_row_tracks(&mut unchanged, &info, None, Some(20.0), false);
        assert_eq!(unchanged.grid_template_rows, authored.grid_template_rows);
        for (cyclic, offsets) in [
            (true, None),
            (false, Some([0.0, 0.0].as_slice())),
            (true, Some([0.0, 0.0].as_slice())),
        ] {
            let mut retained = authored.clone();
            resolved_row_tracks(&mut retained, &info, offsets, Some(20.0), cyclic);
            assert_eq!(
                retained.grid_template_rows,
                [0.0_f32, 10.0, 0.0].map(TrackSizingFunction::from_length)
            );
            assert_eq!(retained.gap.height, LengthPercentage::length(0.0));
        }
    }

    #[test]
    fn reachable_cyclic_grid_height_uses_the_explicit_row_basis() {
        let fonts = crate::text::FontRegistry::new();
        let boxes = crate::layout_boxes("<!doctype html><style>*{margin:0;padding:0}.grid{display:grid;width:100px;grid-template-columns:100px;grid-template-rows:20px}.child{height:50%}</style><div class=grid data-cid=grid><div class=child data-cid=child></div></div>", "", 200.0, 100.0, &fonts, &mut crate::Diagnostics::default()).unwrap();
        let grid = boxes.iter().find(|b| b.cid == "grid").unwrap();
        let child = boxes.iter().find(|b| b.cid == "child").unwrap();
        assert_eq!((grid.width, grid.height), (100.0, 20.0));
        assert_eq!(
            (child.x, child.y, child.width, child.height),
            (0.0, 0.0, 100.0, 10.0)
        );
    }

    #[test]
    fn reachable_repeated_rows_retain_the_implicit_overflow_row() {
        let fonts = crate::text::FontRegistry::new();
        let boxes = crate::layout_boxes("<!doctype html><style>*{margin:0;padding:0}.grid{display:grid;width:100px;height:40px;grid-template-columns:100px;grid-template-rows:repeat(auto-fill,10px)}.child{height:5px}</style><div class=grid data-cid=grid><div class=child data-cid=first></div><div class=child></div><div class=child></div><div class=child></div><div class=child data-cid=last></div></div>", "", 200.0, 100.0, &fonts, &mut crate::Diagnostics::default()).unwrap();
        let first = boxes.iter().find(|b| b.cid == "first").unwrap();
        let last = boxes.iter().find(|b| b.cid == "last").unwrap();
        assert_eq!((first.y, first.height), (0.0, 5.0));
        assert_eq!((last.y, last.height), (40.0, 5.0));
    }
}
