//! Cross-frame hit retargeting over the host-attested frame census
//! (miaskiewicz/turbo-dom#670 wave 5: hit retarget admission).
//!
//! The admission widens the hit surface so a root-viewport query resolves
//! descendant same-origin iframes:
//!
//! 1. Run [`super::hit::elements_at_point`] on the root frame's snapshot at
//!    `point` (root-viewport coordinates).
//! 2. For each accessible non-root entry in the root census, if its composed
//!    `clip_chain` (root-viewport coords with per-corner radii) contains
//!    `point`, invert `scroll_mapping` to get the frame's scrolled-content
//!    coordinates and run `elements_at_point` on that frame's snapshot.
//! 3. A frame not provided in the `children` map is treated as cross-origin
//!    (opaque stop): the iframe host still appears in the parent's hits, but
//!    its descendants are not visited.
//! 4. A frame whose `scroll_mapping` has no derivation, or is singular, is
//!    not descended (the embedder has not committed enough to project into
//!    it yet).
//!
//! Admission scope: this is the ONLY new entry point. [`super::hit::elements_at_point`]
//! is unchanged, so a single-frame caller sees byte-identical behaviour.
use std::collections::BTreeMap;

use turbo_dom::{FrameClip, FrameId};

use super::hit::elements_at_point;
use super::scroll::SourceStyles;
use crate::layout_snapshot::{LayoutSnapshot, SourceId};

/// One frame's hit inputs: its snapshot and the styles / offsets its hit
/// walk uses. The frame id ties the inputs back to the root census.
pub struct FrameHit<'a> {
    pub frame_id: FrameId,
    pub snapshot: &'a LayoutSnapshot,
    pub styles: &'a SourceStyles,
    pub offsets: &'a BTreeMap<SourceId, [f64; 2]>,
}

/// Cross-frame `elementsFromPoint`: given the root's hit inputs, the hit
/// inputs for any same-origin child frames the caller wants to descend
/// into, and a point in root-viewport coordinates, walk the frame census
/// and return the hits deepest-last as `(frame_id, source_id)` pairs.
///
/// The output starts with the root's own hits (in `elements_at_point`
/// paint order — the innermost element first inside each frame) and is
/// followed by each accessible descendant frame's hits in census id
/// order. A caller that wants a single "top-most" element reads the
/// LAST element whose frame id is the deepest accessible child the
/// point reaches; see the module tests.
///
/// # Errors
///
/// Returns the error [`elements_at_point`] returns on any visited frame
/// snapshot (asymmetric overflow clip, cubic clip budget, missing native
/// transforms). A cross-frame transform that is not finite or invertible
/// is reported as `"cross-frame hit transform unavailable"`.
pub fn elements_at_root_point(
    root: &FrameHit<'_>,
    children: &BTreeMap<FrameId, &FrameHit<'_>>,
    point: [f64; 2],
) -> Result<Vec<(FrameId, SourceId)>, String> {
    let mut out = Vec::new();
    let root_hits = elements_at_point(root.snapshot, root.styles, root.offsets, point)?;
    for id in root_hits {
        out.push((root.frame_id, id));
    }
    for entry in root.snapshot.frame_entries() {
        descend_into_child(root.frame_id, entry, children, point, &mut out)?;
    }
    Ok(out)
}

fn descend_into_child(
    root_id: FrameId,
    entry: &turbo_dom::FrameCensusEntry,
    children: &BTreeMap<FrameId, &FrameHit<'_>>,
    point: [f64; 2],
    out: &mut Vec<(FrameId, SourceId)>,
) -> Result<(), String> {
    if entry.frame_id == root_id || !entry.status.is_accessible() {
        return Ok(());
    }
    let Some(child) = children.get(&entry.frame_id) else {
        return Ok(());
    };
    if !clip_chain_contains(&entry.clip_chain, point) {
        return Ok(());
    }
    let Some(local) = project_into_frame(entry, point)? else {
        return Ok(());
    };
    let (width, height) = child.snapshot.viewport();
    if !point_in_viewport(local, width, height) {
        return Ok(());
    }
    for id in elements_at_point(child.snapshot, child.styles, child.offsets, local)? {
        out.push((entry.frame_id, id));
    }
    Ok(())
}

fn project_into_frame(
    entry: &turbo_dom::FrameCensusEntry,
    point: [f64; 2],
) -> Result<Option<[f64; 2]>, String> {
    let Some(mapping) = entry.scroll_mapping else {
        return Ok(None);
    };
    invert_affine_apply(mapping, point)
        .map(Some)
        .ok_or_else(|| "cross-frame hit transform unavailable".into())
}

fn point_in_viewport(point: [f64; 2], width: f32, height: f32) -> bool {
    point.iter().all(|v| v.is_finite())
        && point[0] >= 0.0
        && point[1] >= 0.0
        && point[0] < f64::from(width)
        && point[1] < f64::from(height)
}

fn clip_chain_contains(chain: &[FrameClip], point: [f64; 2]) -> bool {
    chain.iter().all(|clip| clip_contains(clip, point))
}

fn clip_contains(clip: &FrameClip, point: [f64; 2]) -> bool {
    let [x, y, w, h] = clip.rect;
    if !(point[0] >= x && point[0] < x + w && point[1] >= y && point[1] < y + h) {
        return false;
    }
    if !has_corner_radii(clip) {
        return true;
    }
    inside_rounded(clip.rect, clip.radii, point)
}

fn has_corner_radii(clip: &FrameClip) -> bool {
    clip.radii
        .iter()
        .any(|[rx, ry]| *rx > 0.0 || *ry > 0.0)
}

fn inside_rounded(rect: [f64; 4], radii: [[f64; 2]; 4], point: [f64; 2]) -> bool {
    // Each corner clips to an inside-ellipse quadrant whose ellipse is
    // centred at the corner's inside point (`rx, ry` away from the rect's
    // corner). A point inside the axis-aligned rect but inside a corner's
    // bounding square and outside the ellipse is outside the rounded rect.
    let [x, y, w, h] = rect;
    let [px, py] = [point[0] - x, point[1] - y];
    let tests: [([f64; 2], [f64; 2], bool, bool); 4] = [
        (
            radii[0],
            [radii[0][0], radii[0][1]],
            px < radii[0][0],
            py < radii[0][1],
        ),
        (
            radii[1],
            [w - radii[1][0], radii[1][1]],
            px > w - radii[1][0],
            py < radii[1][1],
        ),
        (
            radii[2],
            [w - radii[2][0], h - radii[2][1]],
            px > w - radii[2][0],
            py > h - radii[2][1],
        ),
        (
            radii[3],
            [radii[3][0], h - radii[3][1]],
            px < radii[3][0],
            py > h - radii[3][1],
        ),
    ];
    for ([rx, ry], [cx, cy], inside_x, inside_y) in tests {
        if inside_x && inside_y && rx > 0.0 && ry > 0.0 {
            let dx = (px - cx) / rx;
            let dy = (py - cy) / ry;
            if dx * dx + dy * dy > 1.0 {
                return false;
            }
        }
    }
    true
}

fn invert_affine_apply(matrix: [f64; 6], point: [f64; 2]) -> Option<[f64; 2]> {
    let [a, b, c, d, e, f] = matrix;
    let det = a * d - b * c;
    if det == 0.0 || !det.is_finite() {
        return None;
    }
    let x = point[0] - e;
    let y = point[1] - f;
    let local = [(d * x - c * y) / det, (-b * x + a * y) / det];
    if !local.iter().all(|v| v.is_finite()) {
        return None;
    }
    Some(local)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::testing;
    use std::sync::Arc;
    use turbo_dom::{
        FrameCensus, FrameCensusEntry, FrameClip, FrameEpoch, FrameStatus, Origin,
    };

    fn install_single_child(
        parent_snapshot: &mut LayoutSnapshot,
        child_id: FrameId,
        transform_from_root: [f64; 6],
        scroll_offset: [f64; 2],
        viewport: [f64; 2],
        clip_chain: Vec<FrameClip>,
        status: FrameStatus,
    ) {
        let mut census = FrameCensus::new();
        let mut scroll_mapping = transform_from_root;
        scroll_mapping[4] -= transform_from_root[0] * scroll_offset[0]
            + transform_from_root[2] * scroll_offset[1];
        scroll_mapping[5] -= transform_from_root[1] * scroll_offset[0]
            + transform_from_root[3] * scroll_offset[1];
        census.entries.push(FrameCensusEntry {
            frame_id: child_id,
            epoch: FrameEpoch(1),
            parent: Some(FrameId::root()),
            origin: Origin::Opaque,
            status,
            transform_from_root: Some(transform_from_root),
            scroll_offset: Some(scroll_offset),
            content_viewport_size: Some(viewport),
            clip_chain,
            local_embedding_rect: None,
            local_transform: None,
            embedding_border: None,
            root_viewport_coord: Some([transform_from_root[4], transform_from_root[5]]),
            scroll_mapping: Some(scroll_mapping),
        });
        parent_snapshot.set_frame_census(Arc::new(census));
    }

    fn only_frame<'a>(child: &'a FrameHit<'a>) -> BTreeMap<FrameId, &'a FrameHit<'a>> {
        BTreeMap::from([(child.frame_id, child)])
    }

    #[test]
    fn root_only_matches_single_frame_hit() {
        let html = "<!doctype html><body style='margin:0'><div id=d style='position:absolute;left:0;top:0;width:200px;height:100px;background:red'></div></body>";
        let (tree, snapshot, styles) = testing::layout(html, "", (400.0, 300.0), Some(1.0));
        let offsets = BTreeMap::new();
        let root = FrameHit {
            frame_id: FrameId::root(),
            snapshot: &snapshot,
            styles: &styles,
            offsets: &offsets,
        };
        let point = [50.0, 50.0];
        let via_root = elements_at_root_point(&root, &BTreeMap::new(), point).unwrap();
        let direct = super::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
        let expected: Vec<_> = direct.into_iter().map(|id| (FrameId::root(), id)).collect();
        assert_eq!(via_root, expected);
        let d = testing::id(&tree, "#d");
        assert!(via_root.iter().any(|(f, s)| *f == FrameId::root() && *s == d));
    }

    #[test]
    fn descends_into_accessible_same_origin_child() {
        let parent = "<!doctype html><body style='margin:0'><iframe id=a style='position:absolute;left:10px;top:20px;width:300px;height:200px;border:0'></iframe></body>";
        let (_, mut parent_snap, parent_styles) =
            testing::layout(parent, "", (800.0, 600.0), Some(1.0));
        let child_id = FrameId(1);
        install_single_child(
            &mut parent_snap,
            child_id,
            [1.0, 0.0, 0.0, 1.0, 10.0, 20.0],
            [0.0, 0.0],
            [300.0, 200.0],
            vec![FrameClip {
                rect: [10.0, 20.0, 300.0, 200.0],
                from_scroll: false,
                radii: [[0.0, 0.0]; 4],
            }],
            FrameStatus::Accessible,
        );
        let child_html = "<!doctype html><body style='margin:0'><div id=inner style='position:absolute;left:0;top:0;width:200px;height:100px;background:red'></div></body>";
        let (child_tree, child_snap, child_styles) =
            testing::layout(child_html, "", (300.0, 200.0), Some(1.0));
        let child_offsets = BTreeMap::new();
        let child = FrameHit {
            frame_id: child_id,
            snapshot: &child_snap,
            styles: &child_styles,
            offsets: &child_offsets,
        };
        let parent_offsets = BTreeMap::new();
        let root = FrameHit {
            frame_id: FrameId::root(),
            snapshot: &parent_snap,
            styles: &parent_styles,
            offsets: &parent_offsets,
        };
        let point = [50.0, 50.0];
        let hits = elements_at_root_point(&root, &only_frame(&child), point).unwrap();
        let inner = testing::id(&child_tree, "#inner");
        assert!(
            hits.iter().any(|(f, s)| *f == child_id && *s == inner),
            "expected child inner hit in {hits:?}"
        );
    }

    #[test]
    fn cross_origin_frame_is_opaque_stop() {
        let parent = "<!doctype html><body style='margin:0'><iframe id=a style='position:absolute;left:30px;top:40px;width:250px;height:150px;border:0'></iframe></body>";
        let (_, mut parent_snap, parent_styles) =
            testing::layout(parent, "", (800.0, 600.0), Some(1.0));
        let child_id = FrameId(1);
        install_single_child(
            &mut parent_snap,
            child_id,
            [1.0, 0.0, 0.0, 1.0, 30.0, 40.0],
            [0.0, 0.0],
            [250.0, 150.0],
            vec![FrameClip {
                rect: [30.0, 40.0, 250.0, 150.0],
                from_scroll: false,
                radii: [[0.0, 0.0]; 4],
            }],
            FrameStatus::CrossOrigin,
        );
        let child_html = "<!doctype html><body><div id=inner>x</div></body>";
        let (_, child_snap, child_styles) =
            testing::layout(child_html, "", (250.0, 150.0), Some(1.0));
        let child_offsets = BTreeMap::new();
        let child = FrameHit {
            frame_id: child_id,
            snapshot: &child_snap,
            styles: &child_styles,
            offsets: &child_offsets,
        };
        let parent_offsets = BTreeMap::new();
        let root = FrameHit {
            frame_id: FrameId::root(),
            snapshot: &parent_snap,
            styles: &parent_styles,
            offsets: &parent_offsets,
        };
        // Even though the caller passes a child FrameHit, the status is
        // CrossOrigin so the walker stops at the iframe host.
        let point = [100.0, 100.0];
        let hits = elements_at_root_point(&root, &only_frame(&child), point).unwrap();
        assert!(
            hits.iter().all(|(f, _)| *f == FrameId::root()),
            "cross-origin descent leaked into child frame: {hits:?}"
        );
    }

    #[test]
    fn point_outside_ancestor_clip_chain_skips_descent() {
        let parent = "<!doctype html><body style='margin:0'><div id=s style='overflow:scroll;width:200px;height:200px;position:absolute;left:0;top:0'><div style='width:600px;height:600px;position:relative'><iframe id=a style='position:absolute;left:100px;top:150px;width:300px;height:200px;border:0'></iframe></div></div></body>";
        let (_, mut parent_snap, parent_styles) =
            testing::layout(parent, "", (800.0, 600.0), Some(1.0));
        let child_id = FrameId(1);
        // The iframe's root-viewport position after a (50, 80) scroll on the
        // outer div is (50, 70). Its ancestor clip (the div's padding box)
        // is [0, 0, 200, 200] in root coordinates.
        install_single_child(
            &mut parent_snap,
            child_id,
            [1.0, 0.0, 0.0, 1.0, 50.0, 70.0],
            [0.0, 0.0],
            [300.0, 200.0],
            vec![
                FrameClip {
                    rect: [0.0, 0.0, 200.0, 200.0],
                    from_scroll: false,
                    radii: [[0.0, 0.0]; 4],
                },
                FrameClip {
                    rect: [50.0, 70.0, 300.0, 200.0],
                    from_scroll: false,
                    radii: [[0.0, 0.0]; 4],
                },
            ],
            FrameStatus::Accessible,
        );
        let child_html = "<!doctype html><body style='margin:0'><div id=inner style='width:100%;height:100%;background:red'></div></body>";
        let (_, child_snap, child_styles) =
            testing::layout(child_html, "", (300.0, 200.0), Some(1.0));
        let child_offsets = BTreeMap::new();
        let child = FrameHit {
            frame_id: child_id,
            snapshot: &child_snap,
            styles: &child_styles,
            offsets: &child_offsets,
        };
        let parent_offsets = BTreeMap::new();
        let root = FrameHit {
            frame_id: FrameId::root(),
            snapshot: &parent_snap,
            styles: &parent_styles,
            offsets: &parent_offsets,
        };
        // Point (180, 180) is inside the outer clip [0,0,200,200] AND inside
        // the iframe's rect [50,70,300,200] → descent runs.
        let inside = elements_at_root_point(&root, &only_frame(&child), [180.0, 180.0]).unwrap();
        assert!(
            inside.iter().any(|(f, _)| *f == child_id),
            "expected descent, got {inside:?}"
        );
        // Point (210, 180) is OUTSIDE the outer clip → no descent, no child hit.
        let outside = elements_at_root_point(&root, &only_frame(&child), [210.0, 180.0]).unwrap();
        assert!(
            outside.iter().all(|(f, _)| *f == FrameId::root()),
            "clip-chain exclusion failed: {outside:?}"
        );
    }

    #[test]
    fn border_radius_rounded_corner_excludes_point() {
        let parent = "<!doctype html><body style='margin:0'><iframe id=a style='position:absolute;left:20px;top:30px;width:200px;height:200px;border:0;border-radius:50px'></iframe></body>";
        let (_, mut parent_snap, parent_styles) =
            testing::layout(parent, "", (800.0, 600.0), Some(1.0));
        let child_id = FrameId(1);
        install_single_child(
            &mut parent_snap,
            child_id,
            [1.0, 0.0, 0.0, 1.0, 20.0, 30.0],
            [0.0, 0.0],
            [200.0, 200.0],
            vec![FrameClip {
                rect: [20.0, 30.0, 200.0, 200.0],
                from_scroll: false,
                radii: [[50.0, 50.0]; 4],
            }],
            FrameStatus::Accessible,
        );
        let child_html = "<!doctype html><body style='margin:0'><div id=inner style='position:absolute;left:0;top:0;width:200px;height:200px;background:red'></div></body>";
        let (_, child_snap, child_styles) =
            testing::layout(child_html, "", (200.0, 200.0), Some(1.0));
        let child_offsets = BTreeMap::new();
        let child = FrameHit {
            frame_id: child_id,
            snapshot: &child_snap,
            styles: &child_styles,
            offsets: &child_offsets,
        };
        let parent_offsets = BTreeMap::new();
        let root = FrameHit {
            frame_id: FrameId::root(),
            snapshot: &parent_snap,
            styles: &parent_styles,
            offsets: &parent_offsets,
        };
        // Centre hits the content.
        let centre = elements_at_root_point(&root, &only_frame(&child), [150.0, 150.0]).unwrap();
        assert!(centre.iter().any(|(f, _)| *f == child_id));
        // Top-left corner (25, 35) is inside the bbox but outside the 50px
        // rounded corner — Chrome 158 returns html here (fixture case
        // `iframe-with-border-radius` at point [25, 35]).
        let corner = elements_at_root_point(&root, &only_frame(&child), [25.0, 35.0]).unwrap();
        assert!(
            corner.iter().all(|(f, _)| *f == FrameId::root()),
            "rounded corner did not exclude descent: {corner:?}"
        );
    }

    #[test]
    fn translate_transform_inverse_lands_on_child_content() {
        // Child iframe at root offset (80, 60). A point at root (120, 90)
        // must land at child-local (40, 30) via the inverse of
        // `transform_from_root`.
        let parent = "<!doctype html><body style='margin:0'><iframe id=a style='position:absolute;left:80px;top:60px;width:200px;height:100px;border:0'></iframe></body>";
        let (_, mut parent_snap, parent_styles) =
            testing::layout(parent, "", (400.0, 300.0), Some(1.0));
        let child_id = FrameId(1);
        install_single_child(
            &mut parent_snap,
            child_id,
            [1.0, 0.0, 0.0, 1.0, 80.0, 60.0],
            [0.0, 0.0],
            [200.0, 100.0],
            vec![FrameClip {
                rect: [80.0, 60.0, 200.0, 100.0],
                from_scroll: false,
                radii: [[0.0, 0.0]; 4],
            }],
            FrameStatus::Accessible,
        );
        // Child has a 40x40 red box at (40, 30), hit by the local (40, 30) that
        // (120, 90) maps to.
        let child_html = "<!doctype html><body style='margin:0'><div id=box style='position:absolute;left:40px;top:30px;width:40px;height:40px;background:red'></div></body>";
        let (child_tree, child_snap, child_styles) =
            testing::layout(child_html, "", (200.0, 100.0), Some(1.0));
        let child_offsets = BTreeMap::new();
        let child = FrameHit {
            frame_id: child_id,
            snapshot: &child_snap,
            styles: &child_styles,
            offsets: &child_offsets,
        };
        let parent_offsets = BTreeMap::new();
        let root = FrameHit {
            frame_id: FrameId::root(),
            snapshot: &parent_snap,
            styles: &parent_styles,
            offsets: &parent_offsets,
        };
        let hits = elements_at_root_point(&root, &only_frame(&child), [120.0, 90.0]).unwrap();
        let bx = testing::id(&child_tree, "#box");
        assert!(
            hits.iter().any(|(f, s)| *f == child_id && *s == bx),
            "expected child box hit via transformed point, got {hits:?}"
        );
    }

    #[test]
    fn nested_two_level_descent() {
        // Outer frame at root (30, 40), inner frame at root (40, 60) — the
        // inner inherits the outer offset (+10 inside) and its clip chain is
        // composed outer-first.
        let parent = "<!doctype html><body style='margin:0'><iframe id=a style='position:absolute;left:30px;top:40px;width:400px;height:300px;border:0'></iframe></body>";
        let (_, mut parent_snap, parent_styles) =
            testing::layout(parent, "", (800.0, 600.0), Some(1.0));
        let outer_id = FrameId(1);
        let inner_id = FrameId(2);
        let mut census = FrameCensus::new();
        census.entries.push(FrameCensusEntry {
            frame_id: outer_id,
            epoch: FrameEpoch(1),
            parent: Some(FrameId::root()),
            origin: Origin::Opaque,
            status: FrameStatus::Accessible,
            transform_from_root: Some([1.0, 0.0, 0.0, 1.0, 30.0, 40.0]),
            scroll_offset: Some([0.0, 0.0]),
            content_viewport_size: Some([400.0, 300.0]),
            clip_chain: vec![FrameClip {
                rect: [30.0, 40.0, 400.0, 300.0],
                from_scroll: false,
                radii: [[0.0, 0.0]; 4],
            }],
            local_embedding_rect: None,
            local_transform: None,
            embedding_border: None,
            root_viewport_coord: Some([30.0, 40.0]),
            scroll_mapping: Some([1.0, 0.0, 0.0, 1.0, 30.0, 40.0]),
        });
        census.entries.push(FrameCensusEntry {
            frame_id: inner_id,
            epoch: FrameEpoch(1),
            parent: Some(outer_id),
            origin: Origin::Opaque,
            status: FrameStatus::Accessible,
            transform_from_root: Some([1.0, 0.0, 0.0, 1.0, 40.0, 60.0]),
            scroll_offset: Some([0.0, 0.0]),
            content_viewport_size: Some([150.0, 100.0]),
            clip_chain: vec![
                FrameClip {
                    rect: [30.0, 40.0, 400.0, 300.0],
                    from_scroll: false,
                    radii: [[0.0, 0.0]; 4],
                },
                FrameClip {
                    rect: [40.0, 60.0, 150.0, 100.0],
                    from_scroll: false,
                    radii: [[0.0, 0.0]; 4],
                },
            ],
            local_embedding_rect: None,
            local_transform: None,
            embedding_border: None,
            root_viewport_coord: Some([40.0, 60.0]),
            scroll_mapping: Some([1.0, 0.0, 0.0, 1.0, 40.0, 60.0]),
        });
        parent_snap.set_frame_census(Arc::new(census));
        // Outer child: an iframe at local (10, 20) size 150x100.
        let outer_html = "<!doctype html><body style='margin:0'><iframe id=b style='position:absolute;left:10px;top:20px;width:150px;height:100px;border:0'></iframe></body>";
        let (_, outer_snap, outer_styles) =
            testing::layout(outer_html, "", (400.0, 300.0), Some(1.0));
        // Inner child: a div at (0, 0) filling the viewport (explicit size,
        // so the 100% dependency on the body box drops out of the test).
        let inner_html = "<!doctype html><body style='margin:0'><div id=inner style='position:absolute;left:0;top:0;width:150px;height:100px;background:red'></div></body>";
        let (inner_tree, inner_snap, inner_styles) =
            testing::layout(inner_html, "", (150.0, 100.0), Some(1.0));
        let empty = BTreeMap::new();
        let outer = FrameHit {
            frame_id: outer_id,
            snapshot: &outer_snap,
            styles: &outer_styles,
            offsets: &empty,
        };
        let inner = FrameHit {
            frame_id: inner_id,
            snapshot: &inner_snap,
            styles: &inner_styles,
            offsets: &empty,
        };
        let children: BTreeMap<FrameId, &FrameHit<'_>> =
            BTreeMap::from([(outer_id, &outer), (inner_id, &inner)]);
        let root = FrameHit {
            frame_id: FrameId::root(),
            snapshot: &parent_snap,
            styles: &parent_styles,
            offsets: &empty,
        };
        // Point (50, 70) in root = local (20, 30) in outer, local (10, 10) in inner.
        let hits = elements_at_root_point(&root, &children, [50.0, 70.0]).unwrap();
        let inner_div = testing::id(&inner_tree, "#inner");
        assert!(
            hits.iter()
                .any(|(f, s)| *f == inner_id && *s == inner_div),
            "expected inner div hit at nested depth 2, got {hits:?}"
        );
    }

    #[test]
    fn singular_scroll_mapping_rejects_descent_with_clear_error() {
        let parent = "<!doctype html><body style='margin:0'><iframe id=a style='position:absolute;left:0;top:0;width:200px;height:100px;border:0'></iframe></body>";
        let (_, mut parent_snap, parent_styles) =
            testing::layout(parent, "", (800.0, 600.0), Some(1.0));
        let child_id = FrameId(1);
        let mut census = FrameCensus::new();
        census.entries.push(FrameCensusEntry {
            frame_id: child_id,
            epoch: FrameEpoch(1),
            parent: Some(FrameId::root()),
            origin: Origin::Opaque,
            status: FrameStatus::Accessible,
            transform_from_root: Some([0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
            scroll_offset: Some([0.0, 0.0]),
            content_viewport_size: Some([200.0, 100.0]),
            clip_chain: vec![FrameClip {
                rect: [0.0, 0.0, 800.0, 600.0],
                from_scroll: false,
                radii: [[0.0, 0.0]; 4],
            }],
            local_embedding_rect: None,
            local_transform: None,
            embedding_border: None,
            root_viewport_coord: Some([0.0, 0.0]),
            scroll_mapping: Some([0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
        });
        parent_snap.set_frame_census(Arc::new(census));
        let (_, child_snap, child_styles) = testing::layout(
            "<!doctype html><body><div id=x></div></body>",
            "",
            (200.0, 100.0),
            Some(1.0),
        );
        let empty = BTreeMap::new();
        let child = FrameHit {
            frame_id: child_id,
            snapshot: &child_snap,
            styles: &child_styles,
            offsets: &empty,
        };
        let root = FrameHit {
            frame_id: FrameId::root(),
            snapshot: &parent_snap,
            styles: &parent_styles,
            offsets: &empty,
        };
        let err = elements_at_root_point(&root, &only_frame(&child), [10.0, 10.0]).unwrap_err();
        assert_eq!(err, "cross-frame hit transform unavailable");
    }

    #[test]
    fn child_frame_without_scroll_mapping_is_skipped() {
        let parent = "<!doctype html><body style='margin:0'><iframe id=a style='position:absolute;left:0;top:0;width:200px;height:100px;border:0'></iframe></body>";
        let (_, mut parent_snap, parent_styles) =
            testing::layout(parent, "", (800.0, 600.0), Some(1.0));
        let child_id = FrameId(1);
        let mut census = FrameCensus::new();
        census.entries.push(FrameCensusEntry {
            frame_id: child_id,
            epoch: FrameEpoch(1),
            parent: Some(FrameId::root()),
            origin: Origin::Opaque,
            status: FrameStatus::Accessible,
            transform_from_root: Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
            scroll_offset: Some([0.0, 0.0]),
            content_viewport_size: Some([200.0, 100.0]),
            clip_chain: vec![FrameClip {
                rect: [0.0, 0.0, 200.0, 100.0],
                from_scroll: false,
                radii: [[0.0, 0.0]; 4],
            }],
            local_embedding_rect: None,
            local_transform: None,
            embedding_border: None,
            root_viewport_coord: Some([0.0, 0.0]),
            scroll_mapping: None,
        });
        parent_snap.set_frame_census(Arc::new(census));
        let (_, child_snap, child_styles) = testing::layout(
            "<!doctype html><body><div id=inner></div></body>",
            "",
            (200.0, 100.0),
            Some(1.0),
        );
        let empty = BTreeMap::new();
        let child = FrameHit {
            frame_id: child_id,
            snapshot: &child_snap,
            styles: &child_styles,
            offsets: &empty,
        };
        let root = FrameHit {
            frame_id: FrameId::root(),
            snapshot: &parent_snap,
            styles: &parent_styles,
            offsets: &empty,
        };
        let hits = elements_at_root_point(&root, &only_frame(&child), [50.0, 50.0]).unwrap();
        assert!(hits.iter().all(|(f, _)| *f == FrameId::root()));
    }

    #[test]
    fn missing_child_entry_in_map_is_treated_as_cross_origin() {
        let parent = "<!doctype html><body style='margin:0'><iframe id=a style='position:absolute;left:0;top:0;width:200px;height:100px;border:0'></iframe></body>";
        let (_, mut parent_snap, parent_styles) =
            testing::layout(parent, "", (800.0, 600.0), Some(1.0));
        let child_id = FrameId(1);
        install_single_child(
            &mut parent_snap,
            child_id,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0],
            [200.0, 100.0],
            vec![FrameClip {
                rect: [0.0, 0.0, 200.0, 100.0],
                from_scroll: false,
                radii: [[0.0, 0.0]; 4],
            }],
            FrameStatus::Accessible,
        );
        let empty = BTreeMap::new();
        let root = FrameHit {
            frame_id: FrameId::root(),
            snapshot: &parent_snap,
            styles: &parent_styles,
            offsets: &empty,
        };
        // Caller provides NO child map — the walker must not crash and
        // must not synthesize child hits.
        let hits = elements_at_root_point(&root, &BTreeMap::new(), [50.0, 50.0]).unwrap();
        assert!(hits.iter().all(|(f, _)| *f == FrameId::root()));
    }

    #[test]
    fn rounded_corner_geometry_cases() {
        // Point in the corner square and outside the ellipse → excluded.
        assert!(!inside_rounded(
            [0.0, 0.0, 100.0, 100.0],
            [[20.0, 20.0]; 4],
            [2.0, 2.0],
        ));
        // Dead centre is always inside.
        assert!(inside_rounded(
            [0.0, 0.0, 100.0, 100.0],
            [[20.0, 20.0]; 4],
            [50.0, 50.0],
        ));
        // A corner with zero radius is a sharp corner (no exclusion).
        assert!(inside_rounded(
            [0.0, 0.0, 100.0, 100.0],
            [[0.0, 0.0]; 4],
            [0.5, 0.5],
        ));
    }

    #[test]
    fn affine_inverse_degenerate_matrix_returns_none() {
        assert!(invert_affine_apply([0.0; 6], [1.0, 1.0]).is_none());
        assert!(invert_affine_apply(
            [f64::INFINITY, 0.0, 0.0, 1.0, 0.0, 0.0],
            [1.0, 1.0],
        )
        .is_none());
        let identity = invert_affine_apply([1.0, 0.0, 0.0, 1.0, 10.0, 20.0], [15.0, 25.0]);
        assert_eq!(identity, Some([5.0, 5.0]));
    }
}
