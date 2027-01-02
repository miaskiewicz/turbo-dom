//! Hit testing native border fragments with actual transforms, clipping and
//! per-owner scroll projection. Text hit regions need native cluster provenance.
//! Clipping is an ancestor's `overflow` (its padding box) and the `clip: rect()` of
//! an absolutely positioned box or ancestor (miaskiewicz/turbo-dom#28 item 1).
use super::scroll::{scroll_translation_verified as scroll_translation, SourceStyle, SourceStyles};
use crate::layout_snapshot::{GeometryKind, LayoutSnapshot, Rect, SourceId};
use std::collections::{BTreeMap, BTreeSet};
mod query_area;
mod target_query;
#[must_use]
pub fn contains(rect: Rect, matrix: [f64; 6], translation: [f32; 2], point: [f64; 2]) -> bool {
    let [a, b, c, d, e, f] = matrix;
    let determinant = a * d - b * c;
    if determinant == 0.0 || !determinant.is_finite() {
        return false;
    }
    let x = point[0] + f64::from(translation[0]) - e;
    let y = point[1] + f64::from(translation[1]) - f;
    let (x, y) = (
        (d * x - c * y) / determinant,
        (-b * x + a * y) / determinant,
    );
    x >= f64::from(rect.x)
        && x < f64::from(rect.x + rect.width)
        && y >= f64::from(rect.y)
        && y < f64::from(rect.y + rect.height)
}
#[must_use]
pub fn property<'a>(styles: &'a SourceStyles, mut id: SourceId, name: &str) -> Option<&'a str> {
    loop {
        let source = styles.get(&id)?;
        if let Some(value) = source.style.get(name) {
            return Some(value);
        }
        id = source.parent?;
    }
}
fn clip_axis(style: &crate::ComputedStyle, name: &str) -> bool {
    super::scroll::overflow(style, name) != "visible"
}
fn point_in_viewport(point: [f64; 2], width: f32, height: f32) -> bool {
    point.iter().all(|v| v.is_finite())
        && point[0] >= 0.0
        && point[1] >= 0.0
        && point[0] < f64::from(width)
        && point[1] < f64::from(height)
}

#[derive(Default)]
struct CubicClipQuery {
    values: BTreeMap<SourceId, bool>,
    ancestry_units: usize,
    overflow: query_area::QueryArea,
    point_shape: bool,
}

pub fn elements_at_point(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    point: [f64; 2],
) -> Result<Vec<SourceId>, String> {
    super::scroll::verify_will_change_chain(snapshot, styles, snapshot.will_change_owner_ids())?;
    let (width, height) = snapshot.viewport();
    if !point_in_viewport(point, width, height) {
        return Ok(Vec::new());
    }
    snapshot.verify_flat_3d_hit_domain()?;
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    let mut cubic_clips = CubicClipQuery::default();
    let runs: BTreeMap<_, _> = snapshot
        .text_runs()
        .iter()
        .map(|run| (run.fragment_index, run))
        .collect();
    for &index in snapshot.paint_order().iter().rev() {
        let fragment = &snapshot.fragments()[index];
        process_fragment_hit(
            snapshot,
            styles,
            offsets,
            point,
            fragment,
            &runs,
            &mut result,
            &mut seen,
            &mut cubic_clips,
        )?;
    }
    if let Some((&root, _)) = styles
        .iter()
        .find(|(_, style)| style.parent.is_none() && style.tag == "html")
    {
        if seen.insert(root) {
            result.push(root);
        }
    }
    Ok(result)
}
#[allow(clippy::too_many_arguments)]
fn process_marker_hit(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    point: [f64; 2],
    fragment: &crate::layout_snapshot::SnapshotFragment,
    runs: &BTreeMap<usize, &crate::layout_snapshot::SnapshotTextRun>,
    result: &mut Vec<SourceId>,
    seen: &mut BTreeSet<SourceId>,
    owner: SourceId,
    cubic_clips: &mut CubicClipQuery,
) -> Result<(), String> {
    let rect = runs
        .get(&fragment.index)
        .map_or(Some(fragment.rect), |run| {
            super::text::run_rect(snapshot, run)
        });
    if !seen.contains(&owner)
        && marker_hit(
            snapshot,
            styles,
            offsets,
            point,
            (fragment, rect, owner),
            cubic_clips,
        )?
    {
        seen.insert(owner);
        result.push(owner);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn process_fragment_hit(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    point: [f64; 2],
    fragment: &crate::layout_snapshot::SnapshotFragment,
    runs: &BTreeMap<usize, &crate::layout_snapshot::SnapshotTextRun>,
    result: &mut Vec<SourceId>,
    seen: &mut BTreeSet<SourceId>,
    cubic_clips: &mut CubicClipQuery,
) -> Result<(), String> {
    if let Some(owner) = snapshot.list_marker_owner(fragment.index) {
        process_marker_hit(
            snapshot,
            styles,
            offsets,
            point,
            fragment,
            runs,
            result,
            seen,
            owner,
            cubic_clips,
        )?;
        return Ok(());
    }
    if let Some(run) = runs.get(&fragment.index) {
        process_run_hit(
            snapshot,
            styles,
            offsets,
            point,
            fragment,
            run,
            result,
            seen,
            cubic_clips,
        )?;
    }
    process_border_box_hit(
        snapshot,
        styles,
        offsets,
        point,
        fragment,
        result,
        seen,
        cubic_clips,
    )
}

/// The border-box arm of [`process_fragment_hit`]: only `BorderBox` fragments
/// with a source hit-test against the fragment's own rect.
fn border_box_candidate(
    fragment: &crate::layout_snapshot::SnapshotFragment,
    styles: &SourceStyles,
    seen: &BTreeSet<SourceId>,
) -> Option<SourceId> {
    if fragment.kind != GeometryKind::BorderBox {
        return None;
    }
    let id = fragment.source_id?;
    if seen.contains(&id) || owns_no_hit_area(styles, id) || !hittable(styles, id) {
        return None;
    }
    Some(id)
}

#[allow(clippy::too_many_arguments)]
fn process_border_box_hit(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    point: [f64; 2],
    fragment: &crate::layout_snapshot::SnapshotFragment,
    result: &mut Vec<SourceId>,
    seen: &mut BTreeSet<SourceId>,
    cubic_clips: &mut CubicClipQuery,
) -> Result<(), String> {
    let Some(id) = border_box_candidate(fragment, styles, seen) else {
        return Ok(());
    };
    let translation = scroll_translation(snapshot, styles, id, offsets)?;
    if !target_query::intersects(
        fragment.rect,
        snapshot
            .native_hit_transform(fragment.index)
            .ok_or("native hit transform unavailable")?,
        translation,
        point,
    ) {
        return Ok(());
    }
    if !hidden_by_clip_cached(
        snapshot,
        styles,
        (&fragment.source_ancestors, Some(id)),
        offsets,
        point,
        cubic_clips,
    )? {
        seen.insert(id);
        result.push(id);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn collect_inline_ancestor_hits(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    point: [f64; 2],
    run: &crate::layout_snapshot::SnapshotTextRun,
    result: &mut Vec<SourceId>,
    seen: &mut BTreeSet<SourceId>,
    cubic_clips: &mut CubicClipQuery,
) -> Result<(), String> {
    for id in run.source_ancestors.iter().rev() {
        match styles.get(id).and_then(|style| style.style.get("display")) {
            Some("inline") => {}
            Some("contents") => continue,
            _ => break,
        }
        if seen.contains(id)
            || property(styles, *id, "pointer-events") == Some("none")
            || property(styles, *id, "visibility").is_some_and(|value| value != "visible")
        {
            continue;
        }
        if !hidden_by_clip_cached(
            snapshot,
            styles,
            (&run.source_ancestors, None),
            offsets,
            point,
            cubic_clips,
        )? {
            seen.insert(*id);
            result.push(*id);
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn process_run_hit(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    point: [f64; 2],
    fragment: &crate::layout_snapshot::SnapshotFragment,
    run: &crate::layout_snapshot::SnapshotTextRun,
    result: &mut Vec<SourceId>,
    seen: &mut BTreeSet<SourceId>,
    cubic_clips: &mut CubicClipQuery,
) -> Result<(), String> {
    let Some(source) = run.source_id else {
        return Ok(());
    };
    let Some(rect) = super::text::run_rect(snapshot, run) else {
        return Ok(());
    };
    let translation = scroll_translation(snapshot, styles, source, offsets)?;
    if !contains(
        rect,
        snapshot
            .native_hit_transform(fragment.index)
            .ok_or("native text hit transform unavailable")?,
        translation,
        point,
    ) {
        return Ok(());
    }
    collect_inline_ancestor_hits(
        snapshot,
        styles,
        offsets,
        point,
        run,
        result,
        seen,
        cubic_clips,
    )
}

/// Whether `id` is a table row or row group, whose box is not a hit target: only its
/// cells are, and a point between them (in the border-spacing, or a missing cell's slot)
/// hits the table (Chrome 156; miaskiewicz/turbo-dom#321). A blockified (floated or out of
/// flow) one is a block and hits.
fn owns_no_hit_area(styles: &SourceStyles, id: SourceId) -> bool {
    use crate::layout::value::{float_of, position_of, Float};
    styles.get(&id).is_some_and(|source| {
        let style = &source.style;
        matches!(
            style.get("display").map(str::trim),
            Some("table-row" | "table-row-group" | "table-header-group" | "table-footer-group")
        ) && !position_of(style).is_out_of_flow()
            && float_of(style) == Float::None
    })
}

/// Whether `id` takes hits (`pointer-events` not `none`, `visibility: visible`).
fn hittable(styles: &SourceStyles, id: SourceId) -> bool {
    property(styles, id, "pointer-events") != Some("none")
        && property(styles, id, "visibility").is_none_or(|value| value == "visible")
}

/// Whether `point` hits the list marker `fragment` (its marker box or text run `rect`):
/// a marker has no source of its own and hits its list item `owner` (Chrome 156;
/// miaskiewicz/turbo-dom#128).
fn marker_hit(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    point: [f64; 2],
    (fragment, rect, owner): (
        &crate::layout_snapshot::SnapshotFragment,
        Option<Rect>,
        SourceId,
    ),
    cubic_clips: &mut CubicClipQuery,
) -> Result<bool, String> {
    let Some(rect) = rect.filter(|_| hittable(styles, owner)) else {
        return Ok(false);
    };
    let translation = scroll_translation(snapshot, styles, owner, offsets)?;
    let transform = snapshot
        .native_hit_transform(fragment.index)
        .ok_or("native hit transform unavailable")?;
    Ok(contains(rect, transform, translation, point)
        && !hidden_by_clip_cached(
            snapshot,
            styles,
            (&fragment.source_ancestors, None),
            offsets,
            point,
            cubic_clips,
        )?)
}

/// Whether `point` is clipped away for a box with `ancestors` (and `own` box): by an
/// ancestor's `overflow` ([`clipped`]) or the `clip: rect()` of an absolutely
/// positioned ancestor or of the box itself (miaskiewicz/turbo-dom#28 item 1).
pub fn hidden_by_clip(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    (ancestors, own): (&[SourceId], Option<SourceId>),
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    point: [f64; 2],
) -> Result<bool, String> {
    hidden_by_clip_cached(
        snapshot,
        styles,
        (ancestors, own),
        offsets,
        point,
        &mut CubicClipQuery::default(),
    )
}

fn hidden_by_clip_cached(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    (ancestors, own): (&[SourceId], Option<SourceId>),
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    point: [f64; 2],
    cubic_clips: &mut CubicClipQuery,
) -> Result<bool, String> {
    cubic_clips.overflow.reset(point);
    cubic_clips.point_shape = false;
    for &id in ancestors.iter().chain(own.as_ref()) {
        match legacy_query_clip(snapshot, styles, id, offsets, &mut cubic_clips.overflow)? {
            Some(false) => return Ok(true),
            Some(true) => continue,
            None => {}
        }
        if clip_rect_excludes(snapshot, styles, id, offsets, point, cubic_clips)? {
            return Ok(true);
        }
    }
    let clipped = clipped_for_owner(
        snapshot,
        styles,
        (ancestors, own),
        offsets,
        point,
        &mut cubic_clips.overflow,
    )?;
    mixed_query_result(clipped, cubic_clips)
}

fn mixed_query_result(clipped: bool, cubic_clips: &CubicClipQuery) -> Result<bool, String> {
    if !clipped && cubic_clips.point_shape && cubic_clips.overflow.extended() {
        return Err("native mixed clip query intersection unavailable".into());
    }
    Ok(clipped)
}

/// Whether a single ancestor's overflow clips the point. Returns `Ok(None)` when this
/// ancestor does not clip (contents, visible, or point inside), `Ok(Some(true))` when
/// clipped, `Err` on asymmetric overflow or missing layout data.
fn ancestor_clips_axis(styles: &SourceStyles, ancestor: SourceId) -> Result<Option<bool>, String> {
    let Some(style) = styles.get(&ancestor) else {
        return Ok(None);
    };
    if style.style.get("display") == Some("contents") {
        return Ok(None);
    }
    let clip_x = clip_axis(&style.style, "overflow-x");
    let clip_y = clip_axis(&style.style, "overflow-y");
    if !clip_x && !clip_y {
        return Ok(None);
    }
    if clip_x != clip_y {
        return Err("native hit testing asymmetric overflow clipping pending".into());
    }
    Ok(Some(true))
}

fn ancestor_overflow_clips(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    ancestor: SourceId,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    query: &mut query_area::QueryArea,
) -> Result<bool, String> {
    if !ancestor_has_clip(snapshot, styles, ancestor)? {
        return Ok(false);
    }
    let source = snapshot
        .source(ancestor)
        .ok_or("native hit clip source missing")?;
    let border = source
        .fragment_indices
        .iter()
        .map(|&index| &snapshot.fragments()[index])
        .find(|fragment| fragment.kind == GeometryKind::BorderBox)
        .ok_or("native hit clip border missing")?;
    let used = border.used_box.ok_or("native hit clip used box missing")?;
    let translation = scroll_translation(snapshot, styles, ancestor, offsets)?;
    let inside = query.intersect(
        used.padding_rect(border.rect),
        snapshot
            .native_hit_transform(border.index)
            .ok_or("native clip transform unavailable")?,
        translation,
    )?;
    Ok(!inside)
}

fn ancestor_has_clip(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
) -> Result<bool, String> {
    if let Some(entry) = styles.get(&id) {
        if paint_containment(&entry.style) && has_containment_box(snapshot, &entry.style, id)? {
            return Ok(true);
        }
    }
    if viewport_overflow(styles, id) {
        return Ok(false);
    }
    Ok(ancestor_clips_axis(styles, id)? == Some(true))
}

/// Whether an ancestor's `overflow` clips `point` away.
pub fn clipped(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    ancestors: &[SourceId],
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    point: [f64; 2],
) -> Result<bool, String> {
    super::scroll::verify_will_change_chain(snapshot, styles, snapshot.will_change_owner_ids())?;
    let mut query = query_area::QueryArea::default();
    query.reset(point);
    clipped_for_owner(
        snapshot,
        styles,
        (ancestors, None),
        offsets,
        point,
        &mut query,
    )
}

fn clipped_for_owner(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    (ancestors, own): (&[SourceId], Option<SourceId>),
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    point: [f64; 2],
    query: &mut query_area::QueryArea,
) -> Result<bool, String> {
    for (index, ancestor) in ancestors.iter().enumerate() {
        if viewport_overflow(styles, *ancestor) {
            let (width, height) = snapshot.viewport();
            if !point_in_viewport(point, width, height) {
                return Ok(true);
            }
        }
        if !overflow_owns_chain(snapshot, styles, &ancestors[index..], own)? {
            continue;
        }
        if ancestor_overflow_clips(snapshot, styles, *ancestor, offsets, query)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn viewport_overflow(styles: &SourceStyles, id: SourceId) -> bool {
    super::scroll::propagated_body(styles, id)
        || styles
            .get(&id)
            .is_some_and(|entry| entry.parent.is_none() && entry.tag.eq_ignore_ascii_case("html"))
}

fn contain_word(style: &crate::ComputedStyle, words: &[&str]) -> bool {
    style.get("contain").is_some_and(|value| {
        value.split_ascii_whitespace().any(|word| {
            words
                .iter()
                .any(|keyword| word.eq_ignore_ascii_case(keyword))
        })
    })
}

fn paint_containment(style: &crate::ComputedStyle) -> bool {
    contain_word(style, &["paint", "content", "strict"])
        || matches!(style.get("content-visibility"), Some("auto" | "hidden"))
}

fn fixed_containment(style: &crate::ComputedStyle) -> bool {
    paint_containment(style) || contain_word(style, &["layout"])
}

fn has_containment_box(
    snapshot: &LayoutSnapshot,
    style: &crate::ComputedStyle,
    id: SourceId,
) -> Result<bool, String> {
    if crate::layout::value::display_of(style) != crate::layout::value::Display::Inline {
        return Ok(true);
    }
    let source = snapshot
        .source(id)
        .ok_or("native hit containment source missing")?;
    for &index in &source.fragment_indices {
        let fragment = &snapshot.fragments()[index];
        if fragment.source_id == Some(id) && fragment.kind == GeometryKind::BorderBox {
            let used = fragment
                .used_box
                .ok_or("native hit containment used box missing")?;
            if !used.inline_fragment {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

// Overflow clips descendants whose containing blocks remain inside that box.
// An out-of-flow descendant may escape an intermediate clip; clips inside its
// fixed/absolute subtree still apply. This consumes native source ancestry only.
fn overflow_owns_chain(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    ancestors: &[SourceId],
    own: Option<SourceId>,
) -> Result<bool, String> {
    let own = own.filter(|id| ancestors.last() != Some(id));
    let (mut absolute, mut fixed) = (false, false);
    for (index, id) in ancestors.iter().chain(own.iter()).enumerate() {
        let Some(entry) = styles
            .get(id)
            .filter(|entry| entry.style.get("display") != Some("contents"))
        else {
            continue;
        };
        let position = entry.style.get("position").unwrap_or("static");
        if escapes_containing_chain(index, position, absolute, fixed) {
            return Ok(false);
        }
        let transformed = entry
            .style
            .get("transform")
            .is_some_and(|value| !value.trim().eq_ignore_ascii_case("none"));
        let owner =
            fixed_containment(&entry.style) || super::scroll::will_change_owner(snapshot, *id);
        let contained = owner && has_containment_box(snapshot, &entry.style, *id)?;
        absolute |= transformed || contained || position != "static";
        fixed |= transformed || contained;
    }
    Ok(true)
}
fn escapes_containing_chain(index: usize, position: &str, absolute: bool, fixed: bool) -> bool {
    index > 0
        && matches!(
            (position, absolute, fixed),
            ("absolute", false, _) | ("fixed", _, false)
        )
}

fn reject_fragmented_polygon(
    snapshot: &LayoutSnapshot,
    style: &SourceStyle,
    id: SourceId,
) -> Result<(), String> {
    if crate::layout::value::polygon_spec(&style.style).is_some()
        && snapshot.source(id).is_some_and(|source| {
            source
                .fragment_indices
                .iter()
                .filter(|&&index| snapshot.fragments()[index].kind == GeometryKind::BorderBox)
                .take(2)
                .count()
                > 1
        })
    {
        return Err("polygon clip reference unavailable".into());
    }
    Ok(())
}

/// Whether `id`'s `clip: rect()` leaves `point` out.
fn legacy_query_style(style: &SourceStyle) -> bool {
    style.style.get("clip").is_some()
        && style
            .style
            .get("clip-path")
            .is_none_or(|value| value.trim().eq_ignore_ascii_case("none"))
}

fn legacy_query_clip(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    query: &mut query_area::QueryArea,
) -> Result<Option<bool>, String> {
    let Some(style) = styles.get(&id).filter(|style| legacy_query_style(style)) else {
        return Ok(None);
    };
    let Some(border) = snapshot.source(id).and_then(|source| {
        source
            .fragment_indices
            .iter()
            .map(|&index| &snapshot.fragments()[index])
            .find(|fragment| fragment.kind == GeometryKind::BorderBox)
    }) else {
        return Ok(None);
    };
    let Some(rect) = clip_rect(style, border.rect) else {
        return Ok(None);
    };
    let translation = scroll_translation(snapshot, styles, id, offsets)?;
    let matrix = snapshot
        .native_hit_transform(border.index)
        .ok_or("native clip transform unavailable")?;
    Ok(Some(query.intersect(rect, matrix, translation)?))
}

fn clip_rect_excludes(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    point: [f64; 2],
    cubic_clips: &mut CubicClipQuery,
) -> Result<bool, String> {
    if let Some(&excluded) = cubic_clips.values.get(&id) {
        cubic_clips.point_shape = true;
        return Ok(excluded);
    }
    let Some(style) = styles.get(&id) else {
        return Ok(false);
    };
    reject_fragmented_polygon(snapshot, style, id)?;
    let Some(border) = snapshot.source(id).and_then(|source| {
        source
            .fragment_indices
            .iter()
            .map(|&index| &snapshot.fragments()[index])
            .find(|fragment| fragment.kind == GeometryKind::BorderBox)
    }) else {
        return Ok(false);
    };
    let Some(clip) = clip_rect(style, border.rect) else {
        return Ok(false);
    };
    cubic_clips.point_shape = true;
    let translation = scroll_translation(snapshot, styles, id, offsets)?;
    let matrix = snapshot
        .native_hit_transform(border.index)
        .ok_or("native clip transform unavailable")?;
    let polygon = crate::layout::value::polygon_clip(
        &style.style,
        border.rect.width,
        border.rect.height,
        clip_length_scale(style),
    );
    if let Some(excluded) = curved_clip_excludes(
        (snapshot, styles, offsets),
        id,
        border,
        point,
        polygon.as_ref(),
        clip,
        cubic_clips,
    )? {
        return Ok(excluded);
    }
    if !contains(clip, matrix, translation, point) {
        return Ok(true);
    }
    let [a, b, c, d, e, f] = matrix;
    let determinant = a * d - b * c;
    let px = point[0] + f64::from(translation[0]) - e;
    let py = point[1] + f64::from(translation[1]) - f;
    let local_x = (d * px - c * py) / determinant;
    let local_y = (-b * px + a * py) / determinant;
    if let Some(polygon) = polygon {
        return Ok(!polygon_contains(
            &polygon,
            [
                local_x - f64::from(border.rect.x),
                local_y - f64::from(border.rect.y),
            ],
        ));
    }
    Ok(rounded_clip_excludes(
        style,
        border.rect,
        clip,
        local_x,
        local_y,
    ))
}

fn curved_clip_excludes(
    (snapshot, styles, offsets): (
        &LayoutSnapshot,
        &SourceStyles,
        &BTreeMap<SourceId, [f64; 2]>,
    ),
    id: SourceId,
    border: &crate::layout_snapshot::SnapshotFragment,
    point: [f64; 2],
    polygon: Option<&crate::layout::value::PolygonClip>,
    clip: Rect,
    cubic_clips: &mut CubicClipQuery,
) -> Result<Option<bool>, String> {
    if let Some(polygon) = polygon {
        if polygon.approximate_arc {
            return Err("arc clip hit testing unavailable".into());
        }
        if polygon.curves.iter().any(Option::is_some) {
            let excluded = cubic_clip_excludes(
                (snapshot, styles, offsets),
                id,
                border,
                point,
                polygon,
                clip,
                cubic_clips,
            )?;
            return Ok(Some(excluded));
        }
    }
    Ok(None)
}

fn rounded_clip_excludes(
    style: &SourceStyle,
    border: Rect,
    clip: Rect,
    local_x: f64,
    local_y: f64,
) -> bool {
    let Some(radii) = crate::layout::value::clip_region_with_inset(
        &style.style,
        border.width,
        border.height,
        clip_length_scale(style),
        style.style.has_html_clip_reference(),
    )
    .map(|clip| clip.radii)
    .filter(crate::layout::fragment::BorderRadii::is_rounded) else {
        return false;
    };
    let x = local_x - f64::from(clip.x);
    let y = local_y - f64::from(clip.y);
    let width = f64::from(clip.width);
    let height = f64::from(clip.height);
    let corners = [
        (
            radii.top_left,
            f64::from(radii.top_left.h),
            f64::from(radii.top_left.v),
            x < f64::from(radii.top_left.h),
            y < f64::from(radii.top_left.v),
        ),
        (
            radii.top_right,
            width - f64::from(radii.top_right.h),
            f64::from(radii.top_right.v),
            x > width - f64::from(radii.top_right.h),
            y < f64::from(radii.top_right.v),
        ),
        (
            radii.bottom_right,
            width - f64::from(radii.bottom_right.h),
            height - f64::from(radii.bottom_right.v),
            x > width - f64::from(radii.bottom_right.h),
            y > height - f64::from(radii.bottom_right.v),
        ),
        (
            radii.bottom_left,
            f64::from(radii.bottom_left.h),
            height - f64::from(radii.bottom_left.v),
            x < f64::from(radii.bottom_left.h),
            y > height - f64::from(radii.bottom_left.v),
        ),
    ];
    for (radius, cx, cy, inside_x, inside_y) in corners {
        if inside_x && inside_y && radius.h > 0.0 && radius.v > 0.0 {
            let dx = (x - cx) / f64::from(radius.h);
            let dy = (y - cy) / f64::from(radius.v);
            return dx * dx + dy * dy > 1.0;
        }
    }
    false
}

fn cubic_clip_excludes(
    (snapshot, styles, offsets): (
        &LayoutSnapshot,
        &SourceStyles,
        &BTreeMap<SourceId, [f64; 2]>,
    ),
    id: SourceId,
    border: &crate::layout_snapshot::SnapshotFragment,
    point: [f64; 2],
    polygon: &crate::layout::value::PolygonClip,
    clip: Rect,
    cubic_clips: &mut CubicClipQuery,
) -> Result<bool, String> {
    if clip.x != border.rect.x + polygon.bounds.x
        || clip.y != border.rect.y + polygon.bounds.y
        || clip.width != polygon.bounds.width
        || clip.height != polygon.bounds.height
    {
        return Err("cubic clip hit testing unavailable".into());
    }
    if cubic_clips.values.len() >= 1024 {
        return Err("cubic clip hit budget exceeded".into());
    }
    cubic_clips.ancestry_units = cubic_clips
        .ancestry_units
        .checked_add(border.source_ancestors.len() + 1)
        .ok_or("cubic clip hit budget exceeded")?;
    if cubic_clips.ancestry_units > 65_536 {
        return Err("cubic clip hit budget exceeded".into());
    }
    let excluded = !conservative_cubic_hit(snapshot, styles, id, border, offsets, point, polygon)
        .ok_or("cubic clip hit testing unavailable")?;
    cubic_clips.values.insert(id, excluded);
    Ok(excluded)
}

// Admit only a narrow integer, untransformed case whose query is separated
// from every curve and line by conservative subdivided control-hull bounds.
fn conservative_cubic_hit(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
    border: &crate::layout_snapshot::SnapshotFragment,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
    point: [f64; 2],
    polygon: &crate::layout::value::PolygonClip,
) -> Option<bool> {
    use kurbo::Shape;
    let integer = |v: f64| v.is_finite() && v.abs() <= 4096.0 && v.fract() == 0.0;
    if !point.into_iter().all(integer)
        || !integer(f64::from(border.rect.x))
        || !integer(f64::from(border.rect.y))
    {
        return None;
    }
    validate_cubic_ancestry(snapshot, styles, id, border, offsets)?;
    validate_cubic_coordinates(polygon)?;
    let path = cubic_polygon_path(polygon);
    let q = kurbo::Point::new(
        point[0] - f64::from(border.rect.x),
        point[1] - f64::from(border.rect.y),
    );
    separated_cubic_path(&path, q)?;
    let winding = path.winding(q);
    Some(if polygon.even_odd {
        winding % 2 != 0
    } else {
        winding != 0
    })
}

fn validate_cubic_coordinates(polygon: &crate::layout::value::PolygonClip) -> Option<()> {
    let integer = |v: f64| v.is_finite() && v.abs() <= 4096.0 && v.fract() == 0.0;
    if polygon.points.len() > 16
        || polygon
            .points
            .iter()
            .flatten()
            .any(|v| !integer(f64::from(*v)))
        || polygon
            .curves
            .iter()
            .flatten()
            .flatten()
            .flatten()
            .any(|v| !integer(f64::from(*v)))
    {
        return None;
    }
    Some(())
}

fn separated_cubic_path(path: &kurbo::BezPath, q: kurbo::Point) -> Option<()> {
    let mut count = 0;
    for segment in path.segments() {
        count += 1;
        if count > 16 {
            // tarpaulin::unreachable: at most sixteen polygon points emit at most sixteen closed path segments
            return None;
        }
        match segment {
            kurbo::PathSeg::Line(line) => {
                if near_hull(q, &[line.p0, line.p1]) {
                    return None;
                }
            }
            kurbo::PathSeg::Cubic(curve) => {
                separated_cubic_curve(curve, q)?;
            }
            kurbo::PathSeg::Quad(_) => return None,
        }
    }
    Some(())
}

fn separated_cubic_curve(curve: kurbo::CubicBez, q: kurbo::Point) -> Option<()> {
    use kurbo::ParamCurve;
    let mut pending = vec![(curve, 0u8)];
    while let Some((curve, depth)) = pending.pop() {
        if depth == 4 {
            if near_hull(q, &[curve.p0, curve.p1, curve.p2, curve.p3]) {
                return None;
            }
        } else {
            let (left, right) = curve.subdivide();
            pending.push((left, depth + 1));
            pending.push((right, depth + 1));
        }
    }
    Some(())
}

fn cubic_polygon_path(polygon: &crate::layout::value::PolygonClip) -> kurbo::BezPath {
    let mut path = kurbo::BezPath::new();
    for (contour, &start) in polygon.contour_starts.iter().enumerate() {
        let end = polygon
            .contour_starts
            .get(contour + 1)
            .copied()
            .unwrap_or(polygon.points.len());
        if end.saturating_sub(start) < 2 {
            continue;
        }
        path.move_to((
            f64::from(polygon.points[start][0]),
            f64::from(polygon.points[start][1]),
        ));
        for i in start + 1..end {
            let p = (
                f64::from(polygon.points[i][0]),
                f64::from(polygon.points[i][1]),
            );
            if let Some([a, b]) = polygon.curves[i] {
                path.curve_to(
                    (f64::from(a[0]), f64::from(a[1])),
                    (f64::from(b[0]), f64::from(b[1])),
                    p,
                );
            } else {
                path.line_to(p);
            }
        }
        path.close_path();
    }
    path
}

fn validate_cubic_ancestry(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    id: SourceId,
    border: &crate::layout_snapshot::SnapshotFragment,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
) -> Option<()> {
    let source = snapshot.source(id)?;
    if source.path.len() != border.source_ancestors.len() + 1 || border.source_ancestors.len() > 64
    {
        return None;
    }
    let CubicParent(parent) =
        validate_cubic_parents(snapshot, styles, source.path.as_slice(), border, offsets)?;
    validate_cubic_style(snapshot, styles.get(&id)?, id, parent, offsets)?;
    validate_cubic_transforms(snapshot, border.index)
}

struct CubicParent(Option<SourceId>);

fn validate_cubic_parents(
    snapshot: &LayoutSnapshot,
    styles: &SourceStyles,
    source_path: &[usize],
    border: &crate::layout_snapshot::SnapshotFragment,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
) -> Option<CubicParent> {
    let mut parent = None;
    for (depth, &ancestor) in border.source_ancestors.iter().enumerate() {
        let captured = snapshot.source(ancestor)?;
        let entry = styles.get(&ancestor)?;
        if captured.path.as_slice() != &source_path[..=depth] {
            return None;
        }
        validate_cubic_style(snapshot, entry, ancestor, parent, offsets)?;
        parent = Some(ancestor);
    }
    Some(CubicParent(parent))
}

fn validate_cubic_style(
    snapshot: &LayoutSnapshot,
    entry: &SourceStyle,
    id: SourceId,
    parent: Option<SourceId>,
    offsets: &BTreeMap<SourceId, [f64; 2]>,
) -> Option<()> {
    if entry.parent != parent
        || !snapshot.matches_native_hit_style(id, &entry.style)
        || !safe_untransformed_style(entry)
        || offsets.get(&id).is_some_and(|offset| *offset != [0.0, 0.0])
    {
        return None;
    }
    Some(())
}

fn validate_cubic_transforms(snapshot: &LayoutSnapshot, index: usize) -> Option<()> {
    const IDENTITY: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut fragment = Some(index);
    for _ in 0..=64 {
        let Some(index) = fragment else { break };
        if snapshot.native_world_transform(index)? != IDENTITY
            || snapshot.native_hit_transform(index)? != IDENTITY
        {
            return None;
        }
        fragment = snapshot.fragments().get(index)?.parent;
    }
    if fragment.is_some() {
        return None;
    }
    Some(())
}

fn near_hull(q: kurbo::Point, points: &[kurbo::Point]) -> bool {
    let left = points.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
    let right = points.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
    let top = points.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let bottom = points.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
    let dx = (left - q.x).max(0.0).max(q.x - right);
    let dy = (top - q.y).max(0.0).max(q.y - bottom);
    dx * dx + dy * dy <= 4.0
}

fn safe_untransformed_style(style: &SourceStyle) -> bool {
    style.zoom == 1.0
        && style.style.native_clip_zoom() == Some(1.0)
        && style.style.get("zoom").is_none()
        && [
            "transform",
            "perspective",
            "translate",
            "rotate",
            "scale",
            "offset-path",
        ]
        .iter()
        .all(|property| {
            style
                .style
                .get(property)
                .is_none_or(|value| value.trim().eq_ignore_ascii_case("none"))
        })
}

fn polygon_contains(polygon: &crate::layout::value::PolygonClip, point: [f64; 2]) -> bool {
    if point.iter().any(|value| !value.is_finite()) {
        return false;
    }
    if polygon.points.len() < 3 {
        return false;
    }
    let [x, y] = point;
    let mut winding = 0i32;
    for (contour, &start) in polygon.contour_starts.iter().enumerate() {
        let end = polygon
            .contour_starts
            .get(contour + 1)
            .copied()
            .unwrap_or(polygon.points.len());
        if end.saturating_sub(start) < 3 {
            continue;
        }
        for index in start..end {
            let [ax, ay] = polygon.points[index].map(f64::from);
            let [bx, by] =
                polygon.points[if index + 1 == end { start } else { index + 1 }].map(f64::from);
            let Some(delta) = polygon_edge_winding([ax, ay], [bx, by], [x, y]) else {
                return true;
            };
            winding += delta;
        }
    }
    if polygon.even_odd {
        winding % 2 != 0
    } else {
        winding != 0
    }
}

fn polygon_edge_winding([ax, ay]: [f64; 2], [bx, by]: [f64; 2], [x, y]: [f64; 2]) -> Option<i32> {
    let cross = (bx - ax) * (y - ay) - (by - ay) * (x - ax);
    if cross == 0.0 && x >= ax.min(bx) && x <= ax.max(bx) && y >= ay.min(by) && y <= ay.max(by) {
        return None;
    }
    Some(polygon_crossing_delta(ay, by, y, cross))
}

fn polygon_crossing_delta(ay: f64, by: f64, y: f64, cross: f64) -> i32 {
    let mut delta = 0;
    if ay <= y && by > y && cross > 0.0 {
        delta += 1;
    }
    if by <= y && ay > y && cross < 0.0 {
        delta -= 1;
    }
    delta
}

/// The region an absolutely positioned box's `clip: rect(top, right, bottom, left)`
/// keeps (CSS 2.1 §11.1.2): offsets from its border box's top-left corner, `auto` the
/// border-box edge, commas optional, lengths in zoomed pixels. `None` when it does not
/// clip: `clip: auto`, an invalid value, or a box that is not absolutely positioned
/// (`clip` does not apply). The parse is layout's (`value::clip_region`).
// Host-certified used declarations already include zoomed CSS lengths.
fn clip_length_scale(style: &SourceStyle) -> f32 {
    if style.style.native_clip_zoom().is_some() {
        1.0
    } else {
        style.zoom
    }
}

fn clip_rect(style: &SourceStyle, border: Rect) -> Option<Rect> {
    let clip = crate::layout::value::clip_region_with_inset(
        &style.style,
        border.width,
        border.height,
        clip_length_scale(style),
        style.style.has_html_clip_reference(),
    )?;
    Some(Rect {
        x: border.x + clip.x,
        y: border.y + clip.y,
        width: clip.width,
        height: clip.height,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn polygon_edge_boundaries_and_signed_crossings() {
        assert_eq!(
            super::polygon_edge_winding([0.0, 0.0], [4.0, 0.0], [2.0, 0.0]),
            None
        );
        assert_eq!(
            super::polygon_edge_winding([0.0, 0.0], [4.0, 0.0], [-1.0, 0.0]),
            Some(0)
        );
        assert_eq!(
            super::polygon_edge_winding([0.0, 0.0], [4.0, 0.0], [5.0, 0.0]),
            Some(0)
        );
        assert_eq!(
            super::polygon_edge_winding([0.0, 0.0], [0.0, 4.0], [0.0, -1.0]),
            Some(0)
        );
        assert_eq!(
            super::polygon_edge_winding([0.0, 0.0], [0.0, 4.0], [0.0, 5.0]),
            Some(0)
        );
        assert_eq!(
            super::polygon_edge_winding([0.0, 0.0], [0.0, 4.0], [-1.0, 2.0]),
            Some(1)
        );
        assert_eq!(
            super::polygon_edge_winding([0.0, 4.0], [0.0, 0.0], [-1.0, 2.0]),
            Some(-1)
        );
        assert_eq!(
            super::polygon_edge_winding([0.0, 0.0], [0.0, 4.0], [1.0, 2.0]),
            Some(0)
        );
    }

    use super::*;
    #[test]
    fn glyphless_runs_do_not_claim_hits_or_seen_sources() {
        let (tree, snapshot, styles) = crate::live::testing::layout_with_fonts(
            "<body style='margin:0'><span id=t>abc</span></body>",
            "",
            (400.0, 300.0),
            Some(1.0),
            |_| {},
            &crate::test_support::fixture_fonts(),
        );
        let target = crate::live::testing::id(&tree, "#t");
        let mut run = snapshot.text_runs()[0].clone();
        let rect = super::super::text::run_rect(&snapshot, &run).unwrap();
        let point = [
            f64::from(rect.x + rect.width / 2.0),
            f64::from(rect.y + rect.height / 2.0),
        ];
        let offsets = BTreeMap::new();
        let mut result = Vec::new();
        let mut seen = BTreeSet::new();
        process_run_hit(
            &snapshot,
            &styles,
            &offsets,
            point,
            &snapshot.fragments()[run.fragment_index],
            &run,
            &mut result,
            &mut seen,
            &mut CubicClipQuery::default(),
        )
        .unwrap();
        assert_eq!(result, vec![target]);
        assert_eq!(seen, BTreeSet::from([target]));
        run.glyphs.clear();
        result.clear();
        seen.clear();
        process_run_hit(
            &snapshot,
            &styles,
            &offsets,
            point,
            &snapshot.fragments()[run.fragment_index],
            &run,
            &mut result,
            &mut seen,
            &mut CubicClipQuery::default(),
        )
        .unwrap();
        assert_eq!(result.as_slice(), &[]);
        assert!(seen.is_empty());
    }

    #[test]
    fn actual_inverse_transform_excludes_axis_bounds_and_degenerate_boxes() {
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 20.0,
        };
        assert!(contains(
            rect,
            [1.0, 0.0, 0.0, 1.0, 3.0, 4.0],
            [0.0; 2],
            [3.0, 4.0]
        ));
        assert!(!contains(
            rect,
            [1.0, 0.0, 0.0, 1.0, 3.0, 4.0],
            [0.0; 2],
            [13.0, 4.0]
        ));
        assert!(contains(
            rect,
            [0.0, 1.0, -1.0, 0.0, 30.0, 0.0],
            [0.0; 2],
            [25.0, 5.0]
        ));
        assert!(!contains(
            rect,
            [0.0, 1.0, -1.0, 0.0, 30.0, 0.0],
            [0.0; 2],
            [10.0, 5.0]
        ));
        assert!(!contains(rect, [0.0; 6], [0.0; 2], [0.0, 0.0]));
    }

    fn styled(pairs: &[(&str, &str)], zoom: f32) -> SourceStyle {
        SourceStyle {
            style: crate::ComputedStyle::from_pairs(pairs.iter().copied()),
            parent: None,
            tag: "span".into(),
            zoom,
        }
    }

    #[test]
    fn clip_rect_resolves_offsets_auto_edges_units_and_zoom() {
        let border = Rect {
            x: 10.0,
            y: 20.0,
            width: 50.0,
            height: 40.0,
        };
        let clip = |pairs: &[(&str, &str)], zoom| clip_rect(&styled(pairs, zoom), border);
        let rect = |x, y, width, height| Rect {
            x,
            y,
            width,
            height,
        };
        let abs = ("position", "absolute");
        assert_eq!(
            clip(&[abs, ("clip", "rect(1px, 30px, 20px, 5px)")], 1.0),
            Some(rect(15.0, 21.0, 25.0, 19.0))
        );
        // `auto` is the border-box edge; commas are optional; `em` uses the font size.
        assert_eq!(
            clip(
                &[("position", "fixed"), ("clip", "rect(auto auto auto auto)")],
                1.0
            ),
            Some(border)
        );
        assert_eq!(
            clip(
                &[abs, ("font-size", "10px"), ("clip", "rect(1em,2em,3em,0)")],
                1.0
            ),
            Some(rect(10.0, 30.0, 20.0, 20.0))
        );
        // A right/bottom edge before the left/top one keeps nothing.
        assert_eq!(
            clip(&[abs, ("clip", "rect(0,0,0,0)")], 1.0),
            Some(rect(10.0, 20.0, 0.0, 0.0))
        );
        assert_eq!(
            clip(&[abs, ("clip", "rect(10px,5px,5px,10px)")], 1.0),
            Some(rect(20.0, 30.0, 0.0, 0.0))
        );
        // Lengths scale with the effective zoom (the layout is in zoomed pixels).
        assert_eq!(
            clip(&[abs, ("clip", "rect(1px,2px,3px,0)")], 2.0),
            Some(rect(10.0, 22.0, 4.0, 4.0))
        );
    }

    #[test]
    fn clip_rect_does_not_clip_when_it_does_not_apply_or_is_invalid() {
        let border = Rect {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
        };
        let clip = |pairs: &[(&str, &str)]| clip_rect(&styled(pairs, 1.0), border);
        let abs = ("position", "absolute");
        for pairs in [
            &[("clip", "rect(0,0,0,0)")][..],
            &[("position", "relative"), ("clip", "rect(0,0,0,0)")],
            &[abs],
            &[abs, ("clip", "auto")],
            &[abs, ("clip", "rect(0,0,0)")],
            &[abs, ("clip", "rect(0,0,0,0,0)")],
            &[abs, ("clip", "rect(0,0,0,0")],
            &[abs, ("clip", "rect(10%,0,0,0)")],
            &[abs, ("clip", "rect(calc(10% + 1px),0,0,0)")],
            &[abs, ("clip", "rect(x,0,0,0)")],
        ] {
            assert_eq!(clip(pairs), None, "{pairs:?}");
        }
        // An unparsable font size falls back to the 16px initial value.
        assert_eq!(
            clip(&[abs, ("font-size", "big"), ("clip", "rect(0,1em,1em,0)")]),
            Some(Rect {
                x: 0.0,
                y: 0.0,
                width: 16.0,
                height: 16.0
            })
        );
    }
}

#[cfg(test)]
mod clip_tests {
    use super::*;
    use crate::live::testing;

    #[test]
    fn percentage_inset_radius_hit_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px solid red;transform:translate(4px,6px);clip-path:inset(10px round 40% / 25%)'></div>";
        let (tree, snapshot, styles) = testing::layout(html, "", (400.0, 300.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        for (x, y, expected) in [
            (35.0, 37.0, false),
            (78.0, 37.0, true),
            (35.0, 56.0, false),
            (143.0, 37.0, false),
            (100.0, 50.0, true),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn zoomed_fitted_ellipses_match_chrome158_hit() {
        // The layout test helper has no host zoom application. Supply its
        // equivalent pre-scaled geometry and the host's effective zoom.
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:30px;top:30px;width:150px;height:120px;padding:7.5px 15px;border:7.5px solid red;transform:translate(6px,9px);clip-path:inset(10px round 100px 20px 10px 80px / 20px 100px 30px 60px)'></div>";
        let (tree, snapshot, mut styles) = testing::layout(html, "", (400.0, 400.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        styles.get_mut(&source).unwrap().zoom = 1.5;
        for (x, y, expected) in [
            (52.0, 55.0, false),
            (145.0, 55.0, true),
            (53.0, 80.0, true),
            (215.0, 55.0, false),
            (200.0, 100.0, true),
            (100.0, 100.0, true),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn certified_used_clip_lengths_are_not_zoomed_twice() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:30px;top:30px;width:150px;height:120px;padding:7.5px 15px;border:7.5px solid red;transform:translate(6px,9px);clip-path:inset(15px round 150px 30px 15px 120px / 30px 150px 45px 90px)'></div>";
        let (tree, snapshot, mut styles) = testing::layout(html, "", (400.0, 400.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        let entry = styles.get_mut(&source).unwrap();
        entry.style = entry
            .style
            .clone()
            .with_native_clip_context_from(&entry.style, 1.5);
        entry.zoom = 1.5;
        for (x, y, expected) in [
            (52.0, 55.0, false),
            (145.0, 55.0, true),
            (53.0, 80.0, true),
            (215.0, 55.0, false),
            (200.0, 100.0, true),
            (100.0, 100.0, true),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn zero_axis_inset_radius_matches_chrome158_hit() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px solid red;transform:translate(4px,6px);clip-path:inset(10px round 40px / 0px)'></div>";
        let (tree, snapshot, styles) = testing::layout(html, "", (400.0, 300.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        for (x, y, expected) in [
            (35.0, 37.0, true),
            (33.0, 37.0, false),
            (143.0, 37.0, true),
            (144.0, 37.0, false),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn ellipse_shape_clip_hit_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px solid red;transform:translate(4px,6px);clip-path:ellipse(40% 20% at 40% 60%)'></div>";
        let (tree, snapshot, styles) = testing::layout(html, "", (400.0, 300.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        for (x, y, expected) in [
            (76.0, 65.0, false),
            (76.0, 67.0, true),
            (26.0, 86.0, true),
            (24.0, 86.0, true),
            (76.0, 86.0, true),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn circle_radius_and_outside_center_match_chrome158_hit() {
        let points = [(30.0, 76.0), (100.0, 76.0), (153.0, 76.0), (24.0, 26.0)];
        for (shape, expected) in [
            (
                "circle(closest-side at 110% 50%)",
                [false, false, false, false],
            ),
            (
                "circle(farthest-side at 110% 50%)",
                [true, true, true, false],
            ),
            ("circle(0px)", [false, false, false, false]),
        ] {
            let html = format!(
                "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px solid red;transform:translate(4px,6px);clip-path:{shape}'></div>"
            );
            let (tree, snapshot, styles) = testing::layout(&html, "", (400.0, 300.0), Some(1.0));
            let source = testing::id(&tree, "#a");
            for ((x, y), expected) in points.into_iter().zip(expected) {
                let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
                assert_eq!(hits.contains(&source), expected, "{shape} point {x},{y}");
            }
        }
    }

    #[test]
    fn zoomed_circle_hit_matches_chrome158() {
        // Pre-scaled geometry matches the host-applied 1.5 CSS zoom.
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:30px;top:30px;width:150px;height:120px;padding:7.5px 15px;border:7.5px solid red;transform:translate(6px,9px);clip-path:circle(30px at 40% 60%)'></div>";
        let (tree, snapshot, mut styles) = testing::layout(html, "", (400.0, 400.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        styles.get_mut(&source).unwrap().zoom = 1.5;
        for (x, y, expected) in [
            (70.0, 85.0, false),
            (114.0, 85.0, true),
            (114.0, 129.0, true),
            (158.0, 129.0, true),
            (160.0, 129.0, false),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn rectangular_shape_edges_match_chrome158_hit() {
        let points = [(24.0, 26.0), (63.0, 30.0), (64.0, 30.0), (100.0, 60.0)];
        for (shape, expected) in [
            ("rect(auto auto auto auto)", [true, true, true, true]),
            ("rect(0px 10px 20px 30px)", [false, false, false, false]),
            ("xywh(-10px -5px 50px 40px)", [true, true, false, false]),
            ("xywh(10px 10px 0px 10px)", [false, false, false, false]),
        ] {
            let html = format!(
                "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px solid red;transform:translate(4px,6px);clip-path:{shape}'></div>"
            );
            let (tree, snapshot, styles) = testing::layout(&html, "", (400.0, 300.0), Some(1.0));
            let source = testing::id(&tree, "#a");
            for ((x, y), expected) in points.into_iter().zip(expected) {
                let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
                assert_eq!(hits.contains(&source), expected, "{shape} point {x},{y}");
            }
        }
    }

    #[test]
    fn fractional_zoomed_xywh_hit_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:30px;top:30px;width:150px;height:120px;padding:7.5px 15px;border:7.5px solid red;transform:translate(6px,9px);clip-path:xywh(10.25px 20.5px 50.25px 40.25px)'></div>";
        let (tree, snapshot, mut styles) = testing::layout(html, "", (400.0, 400.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        styles.get_mut(&source).unwrap().zoom = 1.5;
        for (x, y, expected) in [
            (51.0, 70.0, false),
            (52.0, 70.0, true),
            (126.0, 70.0, true),
            (127.0, 70.0, false),
            (52.0, 69.0, false),
            (52.0, 72.0, true),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn rect_shape_clip_hit_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px solid red;transform:translate(4px,6px);clip-path:rect(10px 80% 70% 20px round 10px)'></div>";
        let (tree, snapshot, styles) = testing::layout(html, "", (400.0, 300.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        for (x, y, expected) in [
            (45.0, 37.0, false),
            (54.0, 37.0, true),
            (45.0, 46.0, true),
            (127.0, 37.0, false),
            (100.0, 60.0, true),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn invalid_calculated_clip_does_not_hide_native_box() {
        for shape in [
            "inset(calc(1px+2px))",
            "inset(calc(1.px + 2px))",
            "inset(calc(1px\u{a0}+ 2px))",
            "inset(calc(1px + 2deg))",
            "inset(calc(1px / 0))",
        ] {
            let html = format!(
                "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;clip-path:{shape}'></div>"
            );
            let (tree, snapshot, styles) = testing::layout(&html, "", (400.0, 300.0), Some(1.0));
            let source = testing::id(&tree, "#a");
            let hits =
                elements_at_point(&snapshot, &styles, &BTreeMap::new(), [20.0, 20.0]).unwrap();
            assert!(hits.contains(&source), "{shape}");
        }
    }

    #[test]
    fn self_intersecting_polygon_fill_rules_match_chrome158() {
        let shape = "0 0, 100% 0, 100% 100%, 0 100%, 0 0, 100% 0, 100% 100%, 0 100%";
        for (rule, expected) in [("evenodd", false), ("nonzero", true)] {
            let html = format!(
                "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px solid red;transform:translate(4px,6px);clip-path:polygon({rule}, {shape})'></div>"
            );
            let (tree, snapshot, styles) = testing::layout(&html, "", (400.0, 300.0), Some(1.0));
            let source = testing::id(&tree, "#a");
            let hits =
                elements_at_point(&snapshot, &styles, &BTreeMap::new(), [70.0, 60.0]).unwrap();
            assert_eq!(hits.contains(&source), expected, "{rule}");
        }
    }

    #[test]
    fn polygon_clip_hit_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px solid red;transform:translate(4px,6px);clip-path:polygon(0 0, 100% 0, 0 100%)'></div>";
        let (tree, snapshot, styles) = testing::layout(html, "", (400.0, 300.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        for (x, y, expected) in [
            (30.0, 30.0, true),
            (140.0, 30.0, true),
            (140.0, 90.0, false),
            (30.0, 90.0, true),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn zoomed_polygon_hit_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:30px;top:30px;width:195px;height:150px;clip-path:polygon(10px 10px,110px 10px,10px 90px)'></div>";
        let (tree, snapshot, mut styles) = testing::layout(html, "", (400.0, 400.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        styles.get_mut(&source).unwrap().zoom = 1.5;
        for (x, y, expected) in [
            (40.0, 40.0, false),
            (50.0, 50.0, true),
            (100.0, 50.0, true),
            (180.0, 50.0, true),
            (50.0, 150.0, true),
            (100.0, 100.0, true),
            (140.0, 100.0, false),
            (60.0, 130.0, true),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn certified_zoomed_linear_path_hit_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:30px;top:30px;width:195px;height:150px;clip-path:path(&quot;M 0 0 L 130 0 L 0 100 Z&quot;)'></div>";
        let (tree, snapshot, mut styles) = testing::layout(html, "", (400.0, 400.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        let entry = styles.get_mut(&source).unwrap();
        entry.style = entry
            .style
            .clone()
            .with_native_clip_context_from(&entry.style, 1.5);
        entry.zoom = 1.5;
        for (x, y, expected) in [
            (40.0, 40.0, true),
            (200.0, 40.0, true),
            (200.0, 100.0, false),
            (40.0, 160.0, true),
            (120.0, 80.0, true),
            (120.0, 130.0, false),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn certified_zero_arc_hit_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:130px;height:100px;clip-path:path(&quot;M0 0 A0 20 0 0 1 130 0 L0 100 Z&quot;)'></div>";
        let (tree, snapshot, mut styles) = testing::layout(html, "", (400.0, 400.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        let entry = styles.get_mut(&source).unwrap();
        entry.style = entry
            .style
            .clone()
            .with_native_clip_context_from(&entry.style, 1.0);
        entry.zoom = 1.0;
        for (x, y, expected) in [
            (30.0, 30.0, true),
            (140.0, 30.0, false),
            (140.0, 90.0, false),
            (30.0, 90.0, true),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn certified_path_holes_match_chrome158_hit() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:130px;height:100px;clip-path:path(evenodd, &quot;M0 0 H130 V100 H0 Z M30 25 H100 V75 H30 Z&quot;)'></div>";
        let (tree, snapshot, mut styles) = testing::layout(html, "", (400.0, 400.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        let entry = styles.get_mut(&source).unwrap();
        entry.style = entry
            .style
            .clone()
            .with_native_clip_context_from(&entry.style, 1.0);
        for (x, y, expected) in [
            (30.0, 30.0, true),
            (70.0, 60.0, false),
            (140.0, 30.0, true),
            (140.0, 90.0, true),
            (30.0, 90.0, true),
            (100.0, 70.0, false),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn path_contours_apply_nonzero_orientation() {
        let html = "<!doctype html><body><div id=a style='clip-path:path(&quot;M0 0 H130 V100 H0 Z M30 25 H100 V75 H30 Z&quot;)'></div>";
        let (tree, _, mut styles) = testing::layout(html, "", (400.0, 400.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        let entry = styles.get_mut(&source).unwrap();
        entry.style = entry
            .style
            .clone()
            .with_native_clip_context_from(&entry.style, 1.0);
        let path = crate::layout::value::polygon_clip(&entry.style, 130.0, 100.0, 1.0).unwrap();
        assert!(super::polygon_contains(&path, [50.0, 50.0]));
        let mut reversed = entry.style.clone();
        reversed.set(
            "clip-path",
            "path(\"M0 0 H130 V100 H0 Z M30 25 V75 H100 V25 Z\")".into(),
        );
        reversed = reversed.with_native_clip_context_from(&entry.style, 1.0);
        let path = crate::layout::value::polygon_clip(&reversed, 130.0, 100.0, 1.0).unwrap();
        assert!(!super::polygon_contains(&path, [50.0, 50.0]));
    }

    #[test]
    fn cubic_clip_hit_is_explicitly_unavailable() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:130px;height:100px;clip-path:path(&quot;M0 100 C0 0 130 0 130 100 Z&quot;)'></div>";
        let (_, snapshot, styles) = testing::certified_clip_layout(html);
        let error =
            elements_at_point(&snapshot, &styles, &BTreeMap::new(), [85.0, 45.0]).unwrap_err();
        assert_eq!(error, "cubic clip hit testing unavailable");
        let quadratic = html.replace("C0 0 130 0 130 100", "Q65 -50 130 100");
        let (_, snapshot, styles) = testing::certified_clip_layout(&quadratic);
        let error =
            elements_at_point(&snapshot, &styles, &BTreeMap::new(), [85.0, 45.0]).unwrap_err();
        assert_eq!(error, "cubic clip hit testing unavailable");
    }

    #[test]
    fn conservative_cubic_hits_match_chrome158_away_from_edges() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:130px;height:100px;clip-path:path(&quot;M0 100 C0 0 130 0 130 100 Z&quot;)'></div>";
        let (tree, snapshot, styles) = testing::certified_clip_layout(html);
        let source = testing::id(&tree, "#a");
        for (x, y, expected) in [
            (30.0, 30.0, false),
            (80.0, 40.0, false),
            (80.0, 60.0, true),
            (30.0, 100.0, true),
            (140.0, 100.0, true),
            (80.0, 110.0, true),
            (145.0, 60.0, false),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
        assert_eq!(
            elements_at_point(&snapshot, &styles, &BTreeMap::new(), [80.5, 60.0]).unwrap_err(),
            "cubic clip hit testing unavailable"
        );
    }

    #[test]
    fn conservative_cubic_crossing_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:130px;height:100px;clip-path:path(evenodd, &quot;M0 0 C30 30 100 70 130 100 L0 100 C30 70 100 30 130 0 Z&quot;)'></div>";
        let (tree, snapshot, styles) = testing::certified_clip_layout(html);
        let source = testing::id(&tree, "#a");
        for (x, y, expected) in [
            (85.0, 30.0, true),
            (85.0, 40.0, true),
            (85.0, 60.0, true),
            (85.0, 80.0, true),
            (85.0, 100.0, true),
            (40.0, 70.0, false),
            (130.0, 70.0, false),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn conservative_cubic_hole_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:130px;height:100px;clip-path:path(evenodd, &quot;M0 50 C0 -15 130 -15 130 50 C130 115 0 115 0 50 Z M35 50 C35 20 95 20 95 50 C95 80 35 80 35 50 Z&quot;)'></div>";
        let (tree, snapshot, styles) = testing::certified_clip_layout(html);
        let source = testing::id(&tree, "#a");
        for (x, y, expected) in [
            (85.0, 70.0, false),
            (30.0, 70.0, true),
            (140.0, 70.0, true),
            (85.0, 40.0, true),
            (85.0, 100.0, true),
            (30.0, 30.0, false),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn conservative_cubic_rejects_stale_styles_transforms_and_scroll() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:130px;height:100px;clip-path:path(&quot;M0 100 C0 0 130 0 130 100 Z&quot;)'></div></body>";
        let (tree, snapshot, mut styles) = testing::certified_clip_layout(html);
        let source = testing::id(&tree, "#a");
        let clone_styles = |input: &SourceStyles| -> SourceStyles {
            input
                .iter()
                .map(|(&id, entry)| {
                    (
                        id,
                        SourceStyle {
                            style: entry.style.clone(),
                            parent: entry.parent,
                            tag: entry.tag.clone(),
                            zoom: entry.zoom,
                        },
                    )
                })
                .collect()
        };
        let baseline = clone_styles(&styles);
        let parent = styles[&source].parent.unwrap();
        let hit = |styles: &SourceStyles, offsets: &BTreeMap<SourceId, [f64; 2]>, point| {
            elements_at_point(&snapshot, styles, offsets, point)
        };
        assert!(hit(&styles, &BTreeMap::new(), [80.0, 60.0])
            .unwrap()
            .contains(&source));
        let original = styles[&source].style.clone();
        styles.get_mut(&source).unwrap().style.set(
            "clip-path",
            "path(\"M0 100 C0 10 130 10 130 100 Z\")".into(),
        );
        let entry = styles.get_mut(&source).unwrap();
        entry.style = entry
            .style
            .clone()
            .with_native_clip_context_from(&original, 1.0);
        assert_eq!(
            hit(&styles, &BTreeMap::new(), [80.0, 60.0]).unwrap_err(),
            "cubic clip hit testing unavailable"
        );
        styles = clone_styles(&baseline);
        styles
            .get_mut(&parent)
            .unwrap()
            .style
            .set("color", "blue".into());
        assert_eq!(
            hit(&styles, &BTreeMap::new(), [80.0, 60.0]).unwrap_err(),
            "cubic clip hit testing unavailable"
        );
        styles = clone_styles(&baseline);
        styles.get_mut(&source).unwrap().zoom = 2.0;
        assert_eq!(
            hit(&styles, &BTreeMap::new(), [80.0, 60.0]).unwrap_err(),
            "cubic clip hit testing unavailable"
        );
        styles = clone_styles(&baseline);
        let entry = styles.get_mut(&parent).unwrap();
        entry.style = entry
            .style
            .clone()
            .with_native_clip_context_from(&entry.style, 2.0);
        assert_eq!(
            hit(&styles, &BTreeMap::new(), [80.0, 60.0]).unwrap_err(),
            "cubic clip hit testing unavailable"
        );
        styles = clone_styles(&baseline);
        styles.get_mut(&source).unwrap().parent = None;
        assert_eq!(
            hit(&styles, &BTreeMap::new(), [80.0, 60.0]).unwrap_err(),
            "cubic clip hit testing unavailable"
        );
        styles = clone_styles(&baseline);
        let offsets = BTreeMap::from([(parent, [1.0, 0.0])]);
        assert_eq!(
            hit(&styles, &offsets, [80.0, 60.0]).unwrap_err(),
            "cubic clip hit testing unavailable"
        );
        assert_eq!(
            hit(&styles, &BTreeMap::new(), [80.5, 60.0]).unwrap_err(),
            "cubic clip hit testing unavailable"
        );
    }

    #[test]
    fn conservative_cubic_rejects_legacy_and_unsupported_transforms() {
        for extra in [
            "clip:rect(0px,30px,100px,0px);",
            "transform:scale(1);",
            "translate:1px;",
        ] {
            let html = format!(
                "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:130px;height:100px;{extra}clip-path:path(&quot;M0 100 C0 0 130 0 130 100 Z&quot;)'></div></body>"
            );
            let (_, snapshot, styles) = testing::certified_clip_layout(&html);
            let point = if extra.starts_with("clip:") {
                [40.0, 100.0]
            } else {
                [80.0, 60.0]
            };
            assert_eq!(
                elements_at_point(&snapshot, &styles, &BTreeMap::new(), point).unwrap_err(),
                "cubic clip hit testing unavailable",
                "{extra}"
            );
        }
    }

    #[test]
    fn cubic_clip_proof_is_cached_and_budgeted_per_query() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:130px;height:100px;clip-path:path(&quot;M0 100 C0 0 130 0 130 100 Z&quot;)'></div></body>";
        let (tree, snapshot, styles) = testing::certified_clip_layout(html);
        let source = testing::id(&tree, "#a");
        let mut cache = CubicClipQuery::default();
        assert!(!clip_rect_excludes(
            &snapshot,
            &styles,
            source,
            &BTreeMap::new(),
            [80.0, 60.0],
            &mut cache
        )
        .unwrap());
        let used = cache.ancestry_units;
        assert!(used > 0);
        assert!(!clip_rect_excludes(
            &snapshot,
            &styles,
            source,
            &BTreeMap::new(),
            [80.0, 60.0],
            &mut cache
        )
        .unwrap());
        assert_eq!(cache.ancestry_units, used);
        cache.values.clear();
        cache.ancestry_units = 65_536;
        assert_eq!(
            clip_rect_excludes(
                &snapshot,
                &styles,
                source,
                &BTreeMap::new(),
                [80.0, 60.0],
                &mut cache
            )
            .unwrap_err(),
            "cubic clip hit budget exceeded"
        );
        cache.ancestry_units = 0;
        cache.values = (0..1024).map(|id| (SourceId(id), false)).collect();
        assert_eq!(
            clip_rect_excludes(
                &snapshot,
                &styles,
                source,
                &BTreeMap::new(),
                [80.0, 60.0],
                &mut cache
            )
            .unwrap_err(),
            "cubic clip hit budget exceeded"
        );
    }

    #[test]
    fn cubic_hit_source_proof_budget_fails_closed() {
        let html = format!(
            "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:130px;height:100px;clip-path:path(&quot;M0 100 C0 0 130 0 130 100 Z&quot;)'></div>{}</body>",
            "<i style='display:none'></i>".repeat(4_100)
        );
        let (_, snapshot, styles) = testing::certified_clip_layout(&html);
        assert_eq!(
            elements_at_point(&snapshot, &styles, &BTreeMap::new(), [80.0, 60.0]).unwrap_err(),
            "cubic clip hit testing unavailable"
        );
    }

    #[test]
    fn calculated_clip_hit_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px solid red;transform:translate(4px,6px);clip-path:xywh(calc(10% + 0.25px) calc(20% - 0.5px) calc(50% - 0.25px) calc(40% + 0.5px))'></div>";
        let (tree, snapshot, styles) = testing::layout(html, "", (400.0, 300.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        for (x, y, expected) in [
            (37.0, 46.0, false),
            (38.0, 46.0, true),
            (101.0, 46.0, true),
            (102.0, 46.0, false),
            (40.0, 45.0, false),
            (40.0, 46.0, true),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn xywh_clip_hit_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px solid red;transform:translate(4px,6px);clip-path:xywh(10% 20% 50% 40% round 20% / 10%)'></div>";
        let (tree, snapshot, styles) = testing::layout(html, "", (400.0, 300.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        for (x, y, expected) in [
            (38.0, 47.0, false),
            (63.0, 47.0, true),
            (38.0, 56.0, true),
            (101.0, 47.0, false),
            (76.0, 65.0, true),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn circle_clip_hit_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px solid red;transform:translate(4px,6px);clip-path:circle(30px at 40% 60%)'></div>";
        let (tree, snapshot, styles) = testing::layout(html, "", (400.0, 300.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        for (x, y, expected) in [
            (47.0, 57.0, false),
            (76.0, 57.0, true),
            (76.0, 86.0, true),
            (105.0, 86.0, true),
            (106.0, 86.0, false),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn elliptical_inset_hit_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px solid red;transform:translate(4px,6px);clip-path:inset(10px round 40px 10px 20px 30px / 10px 20px 30px 40px)'></div>";
        let (tree, snapshot, styles) = testing::layout(html, "", (400.0, 300.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        for (x, y, expected) in [
            (35.0, 37.0, false),
            (74.0, 37.0, true),
            (35.0, 46.0, true),
            (143.0, 37.0, false),
            (134.0, 37.0, true),
            (143.0, 56.0, true),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn scaled_fitted_round_clip_hit_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px solid red;transform:translate(4px,6px) scale(2,0.5);transform-origin:top left;clip-path:inset(10px round 100px)'></div>";
        let (tree, snapshot, styles) = testing::layout(html, "", (400.0, 300.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        for (x, y, expected) in [
            (45.0, 32.0, false),
            (124.0, 32.0, true),
            (45.0, 51.0, true),
            (100.0, 50.0, true),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
        assert!(!contains(
            Rect {
                x: 0.0,
                y: 0.0,
                width: 10.0,
                height: 10.0
            },
            [0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            [0.0; 2],
            [0.0; 2]
        ));
    }

    #[test]
    fn rounded_inset_clip_hit_matches_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px solid red;transform:translate(4px,6px);clip-path:inset(10px round 20px)'></div>";
        let (tree, snapshot, styles) = testing::layout(html, "", (200.0, 200.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        for (x, y, expected) in [
            (35.0, 37.0, false),
            (54.0, 37.0, true),
            (35.0, 56.0, true),
            (80.0, 50.0, true),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(hits.contains(&source), expected, "point {x},{y}");
        }
    }

    #[test]
    fn inset_reference_requires_native_html_namespace() {
        let html = "<body><div id=html style='clip-path:inset(5px)'></div><svg id=svg style='clip-path:inset(5px)' width=80 height=60></svg></body>";
        let (tree, _, styles) = testing::layout(html, "", (200.0, 200.0), Some(1.0));
        let html_id = testing::id(&tree, "#html");
        let svg_id = testing::id(&tree, "#svg");
        assert!(styles[&html_id].style.has_html_clip_reference());
        assert!(!styles[&svg_id].style.has_html_clip_reference());
        assert!(!crate::ComputedStyle::from_pairs([
            ("clip-path", "inset(5px)"),
            ("-internal-html-clip-reference", "true")
        ])
        .has_html_clip_reference());
    }

    #[test]
    fn inset_clip_hit_uses_transformed_border_box() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px solid red;transform:translate(4px,6px);clip-path:inset(10% 20%)'></div>";
        let (tree, snapshot, styles) = testing::layout(html, "", (200.0, 200.0), Some(1.0));
        let source = testing::id(&tree, "#a");
        for (x, y, expected) in [
            (49.0, 40.0, false),
            (50.0, 40.0, true),
            (127.0, 40.0, true),
            (128.0, 40.0, false),
            (60.0, 35.0, false),
            (60.0, 36.0, true),
        ] {
            let hits = elements_at_point(&snapshot, &styles, &BTreeMap::new(), [x, y]).unwrap();
            assert_eq!(
                hits.contains(&source),
                expected,
                "point {x},{y} hits {hits:?} source {:?}",
                snapshot.source(source)
            );
        }
    }

    #[test]
    fn containment_inverts_a_scaled_translated_matrix_after_the_scroll_translation() {
        // World x in [10, 30), y in [20, 60); the point is offset by the scroll
        // translation [5, -5] before the inverse transform.
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
        };
        let matrix = [2.0, 0.0, 0.0, 4.0, 10.0, 20.0];
        let at = |x: f64, y: f64| contains(rect, matrix, [5.0, -5.0], [x, y]);
        assert!(at(6.0, 26.0)); // local (0.5, 0.25)
        assert!(at(5.0, 25.0)); // local (0, 0): the start edges are inside
        assert!(!at(4.0, 26.0)); // local x -0.5
        assert!(!at(6.0, 24.0)); // local y -0.25
        assert!(!at(25.0, 26.0)); // local x 10: the end edge is outside
        assert!(!at(6.0, 65.0)); // local y 10
        assert!(at(24.0, 64.0)); // local (9.5, 9.75)
                                 // A quarter turn: [a b c d] = [0 1 -1 0] maps local (x, y) to (-y, x).
        let rotated = [0.0, 1.0, -1.0, 0.0, 0.0, 0.0];
        assert!(contains(rect, rotated, [0.0; 2], [-2.0, 3.0]));
        assert!(!contains(rect, rotated, [0.0; 2], [2.0, 3.0]));
        let sheared = [1.0, 0.5, 0.0, 1.0, 0.0, 0.0];
        // Shear y by x/2: world (4, 2.5) is local (4, 0.5); world (4, 1.5) local (4, -0.5).
        assert!(contains(rect, sheared, [0.0; 2], [4.0, 2.5]));
        assert!(!contains(rect, sheared, [0.0; 2], [4.0, 1.5]));
    }

    #[test]
    fn the_root_element_is_the_parentless_html_element_last_hit() {
        let (tree, snapshot, mut styles) = testing::layout(
            "<body style='margin:0'></body>",
            "",
            (200.0, 200.0),
            Some(1.0),
        );
        let html = testing::id(&tree, "html");
        let body = testing::id(&tree, "body");
        // The unchanged BackCompat body fills the viewport. Chrome 159's exact
        // hit receipt is in quirks_viewport_chrome159.json: body first, HTML last.
        assert_eq!(
            elements_at_point(&snapshot, &styles, &BTreeMap::new(), [5.0, 150.0]),
            Ok(vec![body, html])
        );
        // Another parentless (non-html) style, ordered first, is not the root.
        let other = SourceStyle {
            style: styles[&body].style.clone(),
            parent: None,
            tag: "div".into(),
            zoom: 1.0,
        };
        styles.insert(SourceId(0), other);
        assert_eq!(
            elements_at_point(&snapshot, &styles, &BTreeMap::new(), [5.0, 150.0]),
            Ok(vec![body, html])
        );
    }

    #[test]
    fn unknown_ancestors_never_clip_and_one_axis_clipping_is_an_explicit_gap() {
        let (tree, snapshot, styles) = testing::layout(
            "<body style='margin:0'><div id=x style='width:50px;height:50px;overflow-x:clip'><div id=k style='width:90px;height:90px'></div></div></body>",
            "",
            (200.0, 200.0),
            Some(1.0),
        );
        let offsets = BTreeMap::new();
        let unknown = SourceId(u64::MAX - 1);
        // A chain entry the styles do not know (no style, no box) clips nothing.
        assert_eq!(
            hidden_by_clip(
                &snapshot,
                &styles,
                (&[unknown], Some(unknown)),
                &offsets,
                [70.0, 10.0]
            ),
            Ok(false)
        );
        assert_eq!(
            clipped(&snapshot, &styles, &[unknown], &offsets, [70.0, 10.0]),
            Ok(false)
        );
        // `overflow-x: clip` alone clips one axis only (`overflow-y` stays visible):
        // Chrome clips horizontally; native hit testing reports the gap.
        let x = testing::id(&tree, "#x");
        assert_eq!(
            clipped(&snapshot, &styles, &[x], &offsets, [70.0, 10.0]).unwrap_err(),
            "native hit testing asymmetric overflow clipping pending"
        );
        let k = testing::id(&tree, "#k");
        assert_eq!(
            elements_at_point(&snapshot, &styles, &offsets, [70.0, 10.0]).unwrap_err(),
            "native hit testing asymmetric overflow clipping pending"
        );
        // The box itself is not its own clipping ancestor.
        assert_eq!(
            clipped(&snapshot, &styles, &[k], &offsets, [70.0, 10.0]),
            Ok(false)
        );
    }

    fn coverage_polygon(value: &str) -> crate::layout::value::PolygonClip {
        let mut style = crate::ComputedStyle::from_pairs([("clip-path", value)]);
        style.certify_html_clip_reference();
        style = style.clone().with_native_clip_context_from(&style, 1.0);
        crate::layout::value::polygon_clip(&style, 100.0, 100.0, 1.0).unwrap()
    }

    #[test]
    fn polygon_winding_ignores_short_contours_and_counts_signed_crossings() {
        let short = coverage_polygon("polygon(0 0,10px 10px)");
        assert!(!polygon_contains(&short, [5.0, 5.0]));
        let shape = coverage_polygon("path('M0 0 L10 0 Z M20 20 H80 V80 H20 Z')");
        assert!(!polygon_contains(&shape, [5.0, 0.0]));
        assert!(polygon_contains(&shape, [30.0, 30.0]));
        assert!(polygon_contains(&shape, [20.0, 30.0]));
        assert!(!polygon_contains(&shape, [90.0, 30.0]));
        assert!(!polygon_contains(&shape, [f64::NAN, 30.0]));
        let reverse = coverage_polygon("polygon(evenodd,0 0,0 100%,100% 100%,100% 0)");
        assert!(polygon_contains(&reverse, [50.0, 50.0]));
        assert!(!polygon_contains(&reverse, [-1.0, 50.0]));
    }

    #[test]
    fn polygon_clip_rejects_split_inline_reference_boxes() {
        let html = "<!doctype html><body><div style='width:20px'><span id=a style='clip-path:polygon(0 0,100% 0,0 100%)'>many wrapped words here</span></div></body>";
        let (tree, snapshot, styles) =
            testing::layout_with_fixture_fonts(html, "", (100.0, 100.0), Some(1.0));
        let id = testing::id(&tree, "#a");
        let source = snapshot.source(id).unwrap();
        assert!(
            source
                .fragment_indices
                .iter()
                .filter(|&&index| snapshot.fragments()[index].kind == GeometryKind::BorderBox)
                .count()
                > 1
        );
        assert_eq!(
            clip_rect_excludes(
                &snapshot,
                &styles,
                id,
                &BTreeMap::new(),
                [5.0, 5.0],
                &mut CubicClipQuery::default()
            ),
            Err("polygon clip reference unavailable".into())
        );
    }

    #[test]
    fn svg_arc_clip_reports_approximation_gap_before_native_hit_claim() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='width:100px;height:100px;clip-path:path(&quot;M0 50 A50 50 0 0 1 100 50 L50 100 Z&quot;)'></div></body>";
        let (tree, snapshot, styles) = testing::certified_clip_layout(html);
        let id = testing::id(&tree, "#a");
        assert!(
            crate::layout::value::polygon_clip(&styles[&id].style, 100.0, 100.0, 1.0)
                .unwrap()
                .approximate_arc
        );
        assert_eq!(
            clip_rect_excludes(
                &snapshot,
                &styles,
                id,
                &BTreeMap::new(),
                [50.0, 50.0],
                &mut CubicClipQuery::default()
            ),
            Err("arc clip hit testing unavailable".into())
        );
    }

    #[test]
    fn conservative_cubic_refuses_line_and_curve_near_hulls() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;width:100px;height:100px;clip-path:path(&quot;M0 100 C0 0 100 0 100 100 Z&quot;)'></div></body>";
        let (tree, snapshot, styles) = testing::certified_clip_layout(html);
        let id = testing::id(&tree, "#a");
        for point in [[50.0, 100.0], [0.0, 100.0], [50.0, 25.0]] {
            assert_eq!(
                clip_rect_excludes(
                    &snapshot,
                    &styles,
                    id,
                    &BTreeMap::new(),
                    point,
                    &mut CubicClipQuery::default()
                ),
                Err("cubic clip hit testing unavailable".into()),
                "{point:?}"
            );
        }
    }

    #[test]
    fn conservative_cubic_ignores_real_move_only_contours() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;width:100px;height:100px;clip-path:path(&quot;M1 1 M0 100 C0 0 100 0 100 100 Z&quot;)'></div></body>";
        let (tree, snapshot, styles) = testing::certified_clip_layout(html);
        let id = testing::id(&tree, "#a");
        let border = snapshot
            .fragments()
            .iter()
            .find(|fragment| {
                fragment.source_id == Some(id) && fragment.kind == GeometryKind::BorderBox
            })
            .unwrap();
        let polygon =
            crate::layout::value::polygon_clip(&styles[&id].style, 100.0, 100.0, 1.0).unwrap();
        assert_eq!(polygon.contour_starts, [0, 1]);
        for (point, inside) in [([50.0, 60.0], true), ([50.0, 10.0], false)] {
            assert_eq!(
                conservative_cubic_hit(
                    &snapshot,
                    &styles,
                    id,
                    border,
                    &BTreeMap::new(),
                    point,
                    &polygon
                ),
                Some(inside)
            );
        }
    }

    #[test]
    fn conservative_cubic_refuses_cross_owner_native_border_joins() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;width:100px;height:100px;clip-path:path(&quot;M0 100 C0 0 100 0 100 100 Z&quot;)'></div><div id=b style='position:absolute;width:100px;height:100px;transform:translateX(10px)'></div></body>";
        let (tree, snapshot, styles) = testing::certified_clip_layout(html);
        let id = testing::id(&tree, "#a");
        let polygon =
            crate::layout::value::polygon_clip(&styles[&id].style, 100.0, 100.0, 1.0).unwrap();
        let border = |owner| {
            snapshot
                .fragments()
                .iter()
                .find(|fragment| {
                    fragment.source_id == Some(owner) && fragment.kind == GeometryKind::BorderBox
                })
                .unwrap()
        };
        assert_eq!(
            conservative_cubic_hit(
                &snapshot,
                &styles,
                id,
                border(id),
                &BTreeMap::new(),
                [50.0, 60.0],
                &polygon
            ),
            Some(true)
        );
        let body = testing::id(&tree, "body");
        let sibling = testing::id(&tree, "#b");
        assert_ne!(
            snapshot.source(id).unwrap().path.len(),
            border(body).source_ancestors.len() + 1
        );
        assert_eq!(
            snapshot.source(id).unwrap().path.len(),
            border(sibling).source_ancestors.len() + 1
        );
        assert_ne!(
            snapshot
                .native_world_transform(border(sibling).index)
                .unwrap(),
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
        );
        for owner in [body, sibling] {
            assert_eq!(
                conservative_cubic_hit(
                    &snapshot,
                    &styles,
                    id,
                    border(owner),
                    &BTreeMap::new(),
                    [50.0, 60.0],
                    &polygon
                ),
                None
            );
        }
    }

    #[test]
    fn conservative_cubic_bounds_real_fragment_ancestry_work() {
        let mut html = "<!doctype html><body style='margin:0'>".to_owned();
        // The anonymous root adds a fragment beyond the 64 source ancestors.
        for _ in 0..62 {
            html.push_str("<div>");
        }
        html.push_str("<div id=a style='width:100px;height:100px;clip-path:path(&quot;M0 100 C0 0 100 0 100 100 Z&quot;)'></div>");
        html.push_str(&"</div>".repeat(62));
        let (tree, snapshot, styles) = testing::certified_clip_layout(&html);
        let id = testing::id(&tree, "#a");
        let border = snapshot
            .fragments()
            .iter()
            .find(|fragment| {
                fragment.source_id == Some(id) && fragment.kind == GeometryKind::BorderBox
            })
            .unwrap();
        let mut index = Some(border.index);
        let mut depth = 0;
        while let Some(current) = index {
            depth += 1;
            index = snapshot.fragments()[current].parent;
        }
        assert_eq!(border.source_ancestors.len(), 64);
        assert!(depth > 65, "actual fragment depth {depth}");
        let polygon =
            crate::layout::value::polygon_clip(&styles[&id].style, 100.0, 100.0, 1.0).unwrap();
        assert_eq!(
            conservative_cubic_hit(
                &snapshot,
                &styles,
                id,
                border,
                &BTreeMap::new(),
                [50.0, 60.0],
                &polygon
            ),
            None
        );
    }
}
