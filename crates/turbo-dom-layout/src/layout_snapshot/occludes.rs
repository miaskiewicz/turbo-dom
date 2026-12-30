//! [`LayoutSnapshot::occludes`]: which sources painted after a given hit cover
//! that hit's own offset point and so visually occlude it.
//!
//! The accessor layers four filters on top of
//! [`LayoutSnapshot::source_paint_order`]'s back-to-front stream:
//!
//! 1. the candidate's covered rectangle, inverse-mapped through its
//!    native hit transform, contains the hit's offset point (its own
//!    fragment's rect center);
//! 2. its computed `opacity` is strictly greater than `0.999` (an exact
//!    opaque paint, not merely a near-opaque one);
//! 3. its computed `pointer-events` is not `none` (an element that does
//!    not take pointer events is not a visual occluder for the purpose of
//!    this seam, matching Chrome 158's hit-test stack);
//! 4. its own `border-radius` does not bite into the hit's offset point
//!    (a rounded corner outside the elliptical shape is transparent to
//!    hit testing and also to the visual occlusion this seam reports).
//!
//! The matching Chrome 158 fixture lives in
//! `scripts/occludes-chrome-control.mjs` →
//! `crates/turbo-dom-layout/tests/fixtures/occludes_chrome158.json`.

use std::collections::{BTreeSet, HashMap};

use crate::layout::fragment::{BorderRadii, CornerRadii};
use crate::layout_snapshot::{LayoutSnapshot, Rect, SourceId};
use crate::{Fragment, FragmentContent};

impl LayoutSnapshot {
    /// Sources painted strictly after `hit` whose covered rect contains the
    /// hit's own rect center AND whose `opacity > 0.999` AND whose
    /// `pointer-events` is not `none` AND whose `border-radius` does not
    /// bite into the hit's offset point.
    ///
    /// Returned in back-to-front paint order (the lowest-painted occluder
    /// first), with each occluding source listed at most once. An unknown
    /// `hit` — not present in the snapshot's paint stream — returns an
    /// empty vector.
    #[must_use]
    pub fn occludes(&self, hit: SourceId) -> Vec<SourceId> {
        occludes(self, hit)
    }
}

fn occludes(snapshot: &LayoutSnapshot, hit: SourceId) -> Vec<SourceId> {
    let entries: Vec<_> = snapshot.source_paint_order().collect();
    let Some(hit_pos) = entries.iter().position(|entry| entry.source == hit) else {
        return Vec::new();
    };
    let hit_fragment = &snapshot.fragments()[entries[hit_pos].fragment_index];
    let point = rect_center(hit_fragment.rect);
    let radii = collect_box_radii(snapshot.galley());
    let mut seen: BTreeSet<SourceId> = BTreeSet::new();
    seen.insert(hit);
    let mut result = Vec::new();
    for entry in &entries[hit_pos + 1..] {
        let source = entry.source;
        if seen.contains(&source) {
            continue;
        }
        let fragment = &snapshot.fragments()[entry.fragment_index];
        if !fragment_contains(snapshot, entry.fragment_index, fragment.rect, point) {
            continue;
        }
        if !style_admits_occlusion(snapshot, source) {
            continue;
        }
        if let Some(corner_radii) = radii.get(&entry.fragment_index) {
            if radius_bites(fragment.rect, *corner_radii, point) {
                continue;
            }
        }
        seen.insert(source);
        result.push(source);
    }
    result
}

fn rect_center(rect: Rect) -> [f64; 2] {
    [
        f64::from(rect.x + rect.width / 2.0),
        f64::from(rect.y + rect.height / 2.0),
    ]
}

fn fragment_contains(
    snapshot: &LayoutSnapshot,
    fragment_index: usize,
    rect: Rect,
    point: [f64; 2],
) -> bool {
    let matrix = snapshot
        .native_hit_transform(fragment_index)
        .unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let [a, b, c, d, e, f] = matrix;
    let determinant = a * d - b * c;
    if determinant == 0.0 || !determinant.is_finite() {
        return false;
    }
    let (px, py) = (point[0] - e, point[1] - f);
    let local_x = (d * px - c * py) / determinant;
    let local_y = (-b * px + a * py) / determinant;
    local_x >= f64::from(rect.x)
        && local_x < f64::from(rect.x + rect.width)
        && local_y >= f64::from(rect.y)
        && local_y < f64::from(rect.y + rect.height)
}

fn style_admits_occlusion(snapshot: &LayoutSnapshot, source: SourceId) -> bool {
    let Some(style) = snapshot.native_hit_style_proofs.get(&source) else {
        // Without a captured style proof the seam cannot prove occlusion,
        // so it drops the candidate (fail-closed, matching the paint-order
        // slice's contract).
        return false;
    };
    if parse_opacity(style.get("opacity")) <= 0.999 {
        return false;
    }
    if style
        .get("pointer-events")
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("none"))
    {
        return false;
    }
    true
}

fn parse_opacity(value: Option<&str>) -> f64 {
    let Some(raw) = value.map(str::trim) else {
        return 1.0;
    };
    let parsed = match raw.strip_suffix('%') {
        Some(pct) => pct.trim().parse::<f64>().map(|p| p / 100.0),
        None => raw.parse::<f64>(),
    };
    parsed
        .ok()
        .filter(|o| !o.is_nan())
        .map_or(1.0, |o| o.clamp(0.0, 1.0))
}

fn collect_box_radii(galley: &Fragment) -> HashMap<usize, BorderRadii> {
    let mut indices = HashMap::new();
    super::geometry::index_storage(galley, &mut indices);
    let mut out = HashMap::new();
    walk_box_radii(galley, &indices, &mut out);
    out
}

fn walk_box_radii(
    fragment: &Fragment,
    indices: &HashMap<*const Fragment, usize>,
    out: &mut HashMap<usize, BorderRadii>,
) {
    if let FragmentContent::Box { border_radius, .. } = &fragment.content {
        if border_radius.is_rounded() {
            let index = indices[&std::ptr::from_ref(fragment)];
            out.insert(index, *border_radius);
        }
    }
    for child in &fragment.children {
        walk_box_radii(child, indices, out);
    }
}

/// Whether a rounded rectangle's `border-radius` excludes `point` from the
/// fragment's shape. The point is already known to lie inside `rect`; a
/// point in one of the four corner quadrants (bounded by the per-corner
/// radii) lies outside the shape when it falls outside the corner's
/// elliptical arc. Zero-sized axes and points on the ellipse boundary
/// count as inside.
fn radius_bites(rect: Rect, radii: BorderRadii, point: [f64; 2]) -> bool {
    let (px, py) = (point[0], point[1]);
    let (x, y, w, h) = (
        f64::from(rect.x),
        f64::from(rect.y),
        f64::from(rect.width),
        f64::from(rect.height),
    );
    let corners: [(CornerRadii, f64, f64, (f64, f64)); 4] = [
        (
            radii.top_left,
            x + f64::from(radii.top_left.h),
            y + f64::from(radii.top_left.v),
            (-1.0, -1.0),
        ),
        (
            radii.top_right,
            x + w - f64::from(radii.top_right.h),
            y + f64::from(radii.top_right.v),
            (1.0, -1.0),
        ),
        (
            radii.bottom_right,
            x + w - f64::from(radii.bottom_right.h),
            y + h - f64::from(radii.bottom_right.v),
            (1.0, 1.0),
        ),
        (
            radii.bottom_left,
            x + f64::from(radii.bottom_left.h),
            y + h - f64::from(radii.bottom_left.v),
            (-1.0, 1.0),
        ),
    ];
    corners
        .into_iter()
        .any(|(corner, cx, cy, (sx, sy))| corner_bites(corner, (cx, cy, sx, sy), px, py))
}

fn corner_bites(corner: CornerRadii, center: (f64, f64, f64, f64), px: f64, py: f64) -> bool {
    let (cx, cy, sx, sy) = center;
    let (rx, ry) = (f64::from(corner.h), f64::from(corner.v));
    if rx <= 0.0 || ry <= 0.0 {
        return false;
    }
    let (dx, dy) = (px - cx, py - cy);
    if dx * sx <= 0.0 || dy * sy <= 0.0 {
        return false;
    }
    let nx = dx / rx;
    let ny = dy / ry;
    nx * nx + ny * ny > 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_opacity_handles_numbers_percent_and_unparsable() {
        assert!((parse_opacity(None) - 1.0).abs() < 1e-9);
        assert!((parse_opacity(Some("1")) - 1.0).abs() < 1e-9);
        assert!((parse_opacity(Some(" 0.5 ")) - 0.5).abs() < 1e-9);
        assert!((parse_opacity(Some("50%")) - 0.5).abs() < 1e-9);
        assert!((parse_opacity(Some("-1")) - 0.0).abs() < 1e-9);
        assert!((parse_opacity(Some("2")) - 1.0).abs() < 1e-9);
        assert!((parse_opacity(Some("not-a-number")) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn radius_bites_only_the_elliptical_corner_quadrants() {
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 200.0,
        };
        let radii: BorderRadii = 100.0_f32.into();
        // Top-left quadrant, well inside the ellipse.
        assert!(!radius_bites(rect, radii, [100.0, 100.0]));
        // Top-left quadrant, outside the ellipse (the 20x20 case).
        assert!(radius_bites(rect, radii, [20.0, 20.0]));
        // Straight edge (middle of top edge): never bitten.
        assert!(!radius_bites(rect, radii, [100.0, 0.5]));
        // Zero-radius box never bites.
        assert!(!radius_bites(rect, BorderRadii::ZERO, [0.0, 0.0]));
    }

    #[test]
    fn corner_bites_skips_axes_with_zero_radius() {
        let corner = CornerRadii::circle(0.0);
        assert!(!corner_bites(corner, (0.0, 0.0, 1.0, 1.0), 1.0, 1.0));
    }
}
