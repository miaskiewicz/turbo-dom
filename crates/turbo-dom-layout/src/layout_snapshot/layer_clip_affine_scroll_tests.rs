use super::rounded_tests::{capture, identity};
use super::*;

fn oracle() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../tests/fixtures/layer-affine-scroll-chrome158.json"
    ))
    .unwrap()
}

#[test]
fn affine_geometry_keeps_existing_hit_rect_and_round_guards_strict() {
    let control = oracle();
    let (tree, snapshot, styles, layers, scroll, target) = capture(&control["results"][0]);
    let points = [[180.2, 41.4], [190.0, 60.0], [202.0, 94.0]];
    let result = snapshot
        .native_scrolled_affine_clip_point_observations(
            &layers,
            &tree,
            crate::live::testing::DOCUMENT,
            &styles,
            &identity(),
            4,
            &scroll,
            target,
            &points,
        )
        .unwrap();
    assert_eq!(result.target_scroll_translation, [10.0, 20.0]);
    assert!(result.samples.iter().all(|p| p.target_contains_point));
    assert!(
        !result.samples[0].clips_contain_point
            && result.samples[1].clips_contain_point
            && result.samples[2].clips_contain_point
    );
    assert_eq!(result.chain, layers.native_rect_clip_chain(target).unwrap());
    assert!(matches!(
        snapshot.native_layer_hit_observation_with_scroll(
            &layers,
            &tree,
            crate::live::testing::DOCUMENT,
            &styles,
            &identity(),
            4,
            &scroll,
            points[0],
            256
        ),
        Err(LayerNativeHitError::UnsupportedStyle)
    ));
    for query in [
        LayoutSnapshot::native_scrolled_rect_clip_point_observations,
        LayoutSnapshot::native_scrolled_rounded_clip_point_observations,
    ] {
        assert!(matches!(
            query(
                &snapshot,
                &layers,
                &tree,
                crate::live::testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                &scroll,
                target,
                &points
            ),
            Err(NativeLayerScrolledClipPointError::Admission(
                LayerNativeHitError::UnsupportedStyle
            ))
        ));
    }
    assert!(
        !result.chain.pixel_visibility_established
            && !result.chain.css_clip_paths_complete
            && !result.chain.frame_clips_included
    );
}

#[test]
fn nested_reflections_keep_negative_world_scroll_projection() {
    let control = oracle();
    let (tree, snapshot, styles, layers, scroll, target) = capture(&control["results"][1]);
    let result = snapshot
        .native_scrolled_affine_clip_point_observations(
            &layers,
            &tree,
            crate::live::testing::DOCUMENT,
            &styles,
            &identity(),
            4,
            &scroll,
            target,
            &[],
        )
        .unwrap();
    assert_eq!(result.target_scroll_translation, [-15.0, 25.0]);
    assert!(result.clip_scroll_translations.contains(&[17.5, 17.5]));
    assert!(result.clip_scroll_translations.contains(&[0.0, 0.0]));
    let (tree, snapshot, styles, layers, scroll, target) = capture(&control["results"][2]);
    let root = snapshot
        .native_scrolled_affine_clip_point_observations(
            &layers,
            &tree,
            crate::live::testing::DOCUMENT,
            &styles,
            &identity(),
            4,
            &scroll,
            target,
            &[],
        )
        .unwrap();
    assert_eq!(root.target_scroll_translation, [30.0, 207.5]);
    assert!(root.clip_scroll_translations.contains(&[0.0, 200.0]));
    drop(snapshot);
    drop(tree);
    drop(styles);
    drop(layers);
    #[cfg(feature = "serde")]
    {
        let json = serde_json::to_value(&root).unwrap();
        assert_eq!(
            json["target_scroll_translation"],
            serde_json::json!([30.0, 207.5])
        );
    }
}

#[test]
fn affine_admission_rejects_noncanonical_functions_and_foreign_layers() {
    let control = oracle();
    let mut case = control["results"][0].clone();
    case["html"] = serde_json::Value::String(case["html"].as_str().unwrap().replacen(
        "matrix(0.8,0.6,-0.6,0.8,100,0)",
        "rotate(30deg)",
        1,
    ));
    let (tree, snapshot, styles, layers, scroll, target) = capture(&case);
    assert!(matches!(
        snapshot.native_scrolled_affine_clip_point_observations(
            &layers,
            &tree,
            crate::live::testing::DOCUMENT,
            &styles,
            &identity(),
            4,
            &scroll,
            target,
            &[]
        ),
        Err(NativeLayerScrolledClipPointError::Admission(
            LayerNativeHitError::UnsupportedStyle
        ))
    ));
    let (tree, snapshot, styles, mut layers, scroll, target) = capture(&control["results"][0]);
    layers
        .items
        .iter_mut()
        .find(|i| i.fragment_id == target)
        .unwrap()
        .world_transform[4] += 1.0;
    assert!(matches!(
        snapshot.native_scrolled_affine_clip_point_observations(
            &layers,
            &tree,
            crate::live::testing::DOCUMENT,
            &styles,
            &identity(),
            4,
            &scroll,
            target,
            &[]
        ),
        Err(NativeLayerScrolledClipPointError::Admission(
            LayerNativeHitError::InvalidJoin
        ))
    ));
}

#[test]
fn affine_scroll_samples_and_bounds_match_fresh_pinned_chrome() {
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
                "../../../../scripts/layer-affine-scroll-chrome-control.mjs"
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
        assert_eq!(case["result"]["compatMode"], "CSS1Compat");
        let (tree, snapshot, styles, layers, scroll, target) = capture(case);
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
            .native_scrolled_affine_clip_point_observations(
                &layers,
                &tree,
                crate::live::testing::DOCUMENT,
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
        assert_ne!([a, b, c, d], [1.0, 0.0, 0.0, 1.0]);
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
            let hit = chrome["hits"]
                .as_array()
                .unwrap()
                .iter()
                .any(|name| name.as_str() == Some("t"));
            assert_eq!(
                native.target_contains_point && native.clips_contain_point,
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
    assert_eq!(count, 21);
    assert!(positive >= 10 && negative >= 10);
}
