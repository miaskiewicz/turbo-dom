use super::*;
use crate::cssom_view::scroll::SourceStyles;
use crate::{
    layout_snapshot::{
        GeometryKind, LayerNativeHitError, LayerNativeHitScroll, LayerStackSnapshot,
        NativeLayerScrolledVectorClipPointError,
    },
    live::testing,
};
fn identity() -> LayerCaptureIdentity {
    LayerCaptureIdentity {
        snapshot_id: 1,
        frame_id: 2,
        document_id: u64::from(testing::DOCUMENT),
        revision: 4,
    }
}
fn oracle() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../tests/fixtures/layer-scrolled-cubic-clips-chrome158.json"
    ))
    .unwrap()
}
fn capture(
    case: &serde_json::Value,
    paint: bool,
) -> (
    turbo_dom::Tree,
    LayoutSnapshot,
    SourceStyles,
    LayerStackSnapshot,
    LayerNativeHitScroll,
    usize,
) {
    let html = case["html"].as_str().unwrap();
    let (tree, snapshot, styles) = if paint {
        testing::painted_clip_layout_in_viewport(html, (300.0, 300.0))
    } else {
        testing::certified_clip_layout_in_viewport(html, (300.0, 300.0))
    };
    let layers = snapshot.capture_layer_stack(identity(), 10_000);
    let source = testing::id(&tree, "#t");
    let target = snapshot
        .fragments()
        .iter()
        .find(|f| f.source_id == Some(source) && f.kind == GeometryKind::BorderBox)
        .unwrap()
        .index;
    let read = |v: &serde_json::Value| [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()];
    let viewport = read(&case["result"]["viewportScroll"]);
    let mut offsets = BTreeMap::new();
    let mut root = None;
    for entry in case["result"]["elementOffsets"].as_array().unwrap() {
        let id = testing::id(&tree, entry["selector"].as_str().unwrap());
        assert!(styles.contains_key(&id));
        let raw = read(&entry["rawOffset"]);
        let effective = if entry["viewportOwned"] == true {
            assert!(root.replace(id).is_none());
            assert_eq!(raw, viewport);
            [0.0; 2]
        } else {
            raw
        };
        assert!(offsets.insert(id, effective).is_none());
    }
    assert_eq!(offsets.len(), styles.len());
    let scroll = LayerNativeHitScroll {
        identity: identity(),
        root: root.unwrap(),
        viewport,
        element_offsets: offsets,
    };
    (tree, snapshot, styles, layers, scroll, target)
}
#[test]
fn cubic_scroll_retains_original_controls_and_linear_refusal() {
    let control = oracle();
    let (tree, snapshot, styles, layers, scroll, target) = capture(&control["results"][0], true);
    let result = snapshot
        .native_scrolled_cubic_vector_clip_point_observations(
            &layers,
            &tree,
            testing::DOCUMENT,
            &styles,
            &identity(),
            4,
            &scroll,
            target,
            &[[55.0, 55.0], [85.0, 90.0], [115.0, 90.0]],
        )
        .unwrap();
    assert_eq!(result.target_scroll_translation, [30.0, 25.0]);
    assert!(result.clip_scroll_translations.contains(&[10.0, 10.0]));
    assert_eq!(result.chain, layers.native_rect_clip_chain(target).unwrap());
    assert!(result
        .vector_inputs
        .iter()
        .any(|v| v.cubic_controls.iter().any(Option::is_some)));
    assert_eq!(
        result.samples[0].clip_relation,
        NativeLayerCubicPointRelation::Inside
    );
    assert_eq!(
        result.samples[1].clip_relation,
        NativeLayerCubicPointRelation::Outside
    );
    assert!(matches!(
        snapshot.native_scrolled_linear_vector_clip_point_observations(
            &layers,
            &tree,
            testing::DOCUMENT,
            &styles,
            &identity(),
            4,
            &scroll,
            target,
            &[]
        ),
        Err(NativeLayerScrolledVectorClipPointError::Vector(
            NativeLayerVectorClipPointError::CurvedVectorUnsupported
        ))
    ));
    assert!(matches!(
        snapshot.native_layer_hit_observation_with_scroll(
            &layers,
            &tree,
            testing::DOCUMENT,
            &styles,
            &identity(),
            4,
            &scroll,
            [55.0, 55.0],
            256
        ),
        Err(LayerNativeHitError::UnsupportedStyle)
    ));
    assert!(
        !result.chain.pixel_visibility_established
            && !result.chain.css_clip_paths_complete
            && !result.chain.frame_clips_included
    );
    drop(snapshot);
    drop(tree);
    drop(styles);
    drop(layers);
    #[cfg(feature = "serde")]
    {
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(
            json["target_scroll_translation"],
            serde_json::json!([30.0, 25.0])
        );
    }
}
#[test]
fn cubic_scroll_near_edges_remain_uncertain_in_owner_space() {
    let control = oracle();
    let (tree, snapshot, styles, layers, scroll, target) = capture(&control["results"][0], true);
    let result = snapshot
        .native_scrolled_cubic_vector_clip_point_observations(
            &layers,
            &tree,
            testing::DOCUMENT,
            &styles,
            &identity(),
            4,
            &scroll,
            target,
            &[[70.0, 90.0], [71.0, 90.0], [75.0, 90.0], [65.0, 90.0]],
        )
        .unwrap();
    assert_eq!(
        result.samples[0].clip_relation,
        NativeLayerCubicPointRelation::NearVectorEdge
    );
    assert_eq!(
        result.samples[1].clip_relation,
        NativeLayerCubicPointRelation::NearVectorEdge
    );
    assert_eq!(
        result.samples[2].clip_relation,
        NativeLayerCubicPointRelation::Outside
    );
    assert_eq!(
        result.samples[3].clip_relation,
        NativeLayerCubicPointRelation::Inside
    );
    assert_eq!(result.local_edge_guard_css_px, 2.0);
    assert_eq!(result.curve_subdivision_depth, 4);
}
#[test]
fn cubic_scroll_checks_revisions_offsets_layers_and_private_sidecars() {
    let control = oracle();
    let case = &control["results"][0];
    let (tree, snapshot, styles, mut layers, mut scroll, target) = capture(case, true);
    let query = |l: &LayerStackSnapshot, s: &LayerNativeHitScroll, revision| {
        snapshot.native_scrolled_cubic_vector_clip_point_observations(
            l,
            &tree,
            testing::DOCUMENT,
            &styles,
            &identity(),
            revision,
            s,
            target,
            &[],
        )
    };
    assert!(matches!(
        query(&layers, &scroll, 5),
        Err(NativeLayerScrolledCubicClipPointError::Admission(
            LayerNativeHitError::IdentityMismatch
        ))
    ));
    let id = testing::id(&tree, "#i");
    scroll.element_offsets.remove(&id);
    assert!(matches!(
        query(&layers, &scroll, 4),
        Err(NativeLayerScrolledCubicClipPointError::Admission(
            LayerNativeHitError::ScrollUnavailable
        ))
    ));
    scroll.element_offsets.insert(id, [20.0, 15.0]);
    layers
        .items
        .iter_mut()
        .find(|i| i.fragment_id == target)
        .unwrap()
        .world_transform[4] += 1.0;
    assert!(matches!(
        query(&layers, &scroll, 4),
        Err(NativeLayerScrolledCubicClipPointError::Admission(
            LayerNativeHitError::InvalidJoin
        ))
    ));
    let (tree, snapshot, styles, layers, scroll, target) = capture(case, false);
    assert!(matches!(
        snapshot.native_scrolled_cubic_vector_clip_point_observations(
            &layers,
            &tree,
            testing::DOCUMENT,
            &styles,
            &identity(),
            4,
            &scroll,
            target,
            &[]
        ),
        Err(NativeLayerScrolledCubicClipPointError::Cubic(
            NativeLayerCubicClipPointError::Vector(
                NativeLayerVectorClipPointError::PaintMetadataUnavailable
            )
        ))
    ));
}
#[test]
fn scrolled_cubic_samples_and_bounds_match_fresh_pinned_chrome() {
    use sha2::{Digest, Sha256};
    let control = oracle();
    assert_eq!(control["browser"], "158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        control["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/layer-scrolled-cubic-clips-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(control["viewport"], serde_json::json!([300, 300]));
    assert_eq!(control["deviceScaleFactor"], 1);
    assert_eq!(control["results"].as_array().unwrap().len(), 3);
    let mut count = 0;
    let mut positive = 0;
    let mut negative = 0;
    for case in control["results"].as_array().unwrap() {
        let (tree, snapshot, styles, layers, scroll, target) = capture(case, true);
        let samples = case["result"]["samples"].as_array().unwrap();
        let points = samples
            .iter()
            .map(|s| {
                [
                    s["point"][0].as_f64().unwrap(),
                    s["point"][1].as_f64().unwrap(),
                ]
            })
            .collect::<Vec<_>>();
        let result = snapshot
            .native_scrolled_cubic_vector_clip_point_observations(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                &scroll,
                target,
                &points,
            )
            .unwrap();
        let [x, y, w, h] = result.target_rect.map(f64::from);
        let [a, b, c, d, e, f] = result.target_layout_transform.map(f64::from);
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for [x, y] in [[x, y], [x + w, y], [x + w, y + h], [x, y + h]] {
            let p = [a * x + c * y + e, b * x + d * y + f];
            for axis in 0..2 {
                min[axis] = min[axis].min(p[axis]);
                max[axis] = max[axis].max(p[axis]);
            }
        }
        let shift = result.target_scroll_translation.map(f64::from);
        let rect = [
            min[0] - shift[0],
            min[1] - shift[1],
            max[0] - min[0],
            max[1] - min[1],
        ];
        for (native, chrome) in rect
            .into_iter()
            .zip(case["result"]["targetRect"].as_array().unwrap())
        {
            assert!(
                (native - chrome.as_f64().unwrap()).abs() <= 1.0 / 64.0,
                "{}: {rect:?}",
                case["name"]
            );
        }
        assert_eq!(result.samples.len(), samples.len());
        for (native, chrome) in result.samples.iter().zip(samples) {
            assert_ne!(
                native.clip_relation,
                NativeLayerCubicPointRelation::NearVectorEdge,
                "{}: {native:?}",
                case["name"]
            );
            let hit = chrome["hits"]
                .as_array()
                .unwrap()
                .iter()
                .any(|name| name.as_str() == Some("t"));
            assert_eq!(
                native.target_contains_point
                    && native.clip_relation == NativeLayerCubicPointRelation::Inside,
                hit,
                "{}: {native:?} Chrome {chrome}",
                case["name"]
            );
            if hit {
                positive += 1;
            } else {
                negative += 1;
            }
            count += 1;
        }
    }
    assert_eq!(count, 22);
    assert!(positive >= 13 && negative >= 9);
}

#[test]
fn coverage_cubic_scrolled_query_point_boundaries_preserve_valid_controls() {
    let control = oracle();
    let (tree, snapshot, styles, layers, scroll, target) = capture(&control["results"][0], true);
    let valid = snapshot
        .native_scrolled_cubic_vector_clip_point_observations(
            &layers,
            &tree,
            testing::DOCUMENT,
            &styles,
            &identity(),
            4,
            &scroll,
            target,
            &[[55.0, 55.0]; 256],
        )
        .unwrap();
    assert_eq!(valid.samples.len(), 256);
    assert!(matches!(
        snapshot.native_scrolled_cubic_vector_clip_point_observations(
            &layers,
            &tree,
            testing::DOCUMENT,
            &styles,
            &identity(),
            4,
            &scroll,
            target,
            &[[55.0, 55.0]; 257],
        ),
        Err(NativeLayerScrolledCubicClipPointError::Cubic(
            NativeLayerCubicClipPointError::Vector(NativeLayerVectorClipPointError::Point(
                NativeLayerClipPointError::PointBudget
            ))
        ))
    ));
    for point in [
        [f64::NAN, 0.0],
        [0.0, f64::INFINITY],
        [f64::NEG_INFINITY, 0.0],
    ] {
        assert!(matches!(
            snapshot.native_scrolled_cubic_vector_clip_point_observations(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                &scroll,
                target,
                &[point],
            ),
            Err(NativeLayerScrolledCubicClipPointError::Cubic(
                NativeLayerCubicClipPointError::Vector(NativeLayerVectorClipPointError::Point(
                    NativeLayerClipPointError::InvalidPoint
                ))
            ))
        ));
    }
}
