use super::*;
use crate::{layout_snapshot::LayerFragmentKind, live::testing};

pub(super) fn identity() -> LayerCaptureIdentity {
    LayerCaptureIdentity {
        snapshot_id: 1,
        frame_id: 2,
        document_id: u64::from(testing::DOCUMENT),
        revision: 4,
    }
}
fn oracle() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../tests/fixtures/layer-rounded-scroll-chrome158.json"
    ))
    .unwrap()
}
pub(super) fn capture(
    case: &serde_json::Value,
) -> (
    Tree,
    LayoutSnapshot,
    SourceStyles,
    LayerStackSnapshot,
    LayerNativeHitScroll,
    usize,
) {
    let (tree, snapshot, styles) = testing::layout(
        case["html"].as_str().unwrap(),
        "",
        (300.0, 300.0),
        Some(1.0),
    );
    let layers = snapshot.capture_layer_stack(identity(), 10_000);
    let source = testing::id(&tree, "#t").0;
    let target = layers
        .items
        .iter()
        .find(|i| i.source_id == Some(source) && i.kind == LayerFragmentKind::BorderBox)
        .unwrap()
        .fragment_id;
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
fn rounded_scroll_geometry_keeps_existing_hit_and_rect_admission_strict() {
    let control = oracle();
    let case = &control["results"][0];
    let (tree, snapshot, styles, layers, scroll, target) = capture(case);
    let points = [[51.0, 51.0], [70.0, 55.0], [80.0, 80.0]];
    let result = snapshot
        .native_scrolled_rounded_clip_point_observations(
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
    assert_eq!(result.target_scroll_translation, [25.0, 25.0]);
    assert!(result.clip_scroll_translations.contains(&[10.0, 10.0]));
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
            testing::DOCUMENT,
            &styles,
            &identity(),
            4,
            &scroll,
            points[0],
            256
        ),
        Err(LayerNativeHitError::UnsupportedStyle)
    ));
    assert!(matches!(
        snapshot.native_scrolled_rect_clip_point_observations(
            &layers,
            &tree,
            testing::DOCUMENT,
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
            serde_json::json!([25.0, 25.0])
        );
    }
}

#[test]
fn rounded_scroll_preserves_source_style_revision_and_offset_guards() {
    let control = oracle();
    let case = &control["results"][0];
    let (tree, snapshot, styles, mut layers, mut scroll, target) = capture(case);
    let query =
        |l: &LayerStackSnapshot, s: &SourceStyles, scroll: &LayerNativeHitScroll, revision| {
            snapshot.native_scrolled_rounded_clip_point_observations(
                l,
                &tree,
                testing::DOCUMENT,
                s,
                &identity(),
                revision,
                scroll,
                target,
                &[],
            )
        };
    assert!(matches!(
        query(&layers, &styles, &scroll, 5),
        Err(NativeLayerScrolledClipPointError::Admission(
            LayerNativeHitError::IdentityMismatch
        ))
    ));
    let id = testing::id(&tree, "#o");
    scroll.element_offsets.remove(&id);
    assert!(matches!(
        query(&layers, &styles, &scroll, 4),
        Err(NativeLayerScrolledClipPointError::Admission(
            LayerNativeHitError::ScrollUnavailable
        ))
    ));
    scroll.element_offsets.insert(id, [10.0, 10.0]);
    let mut changed: SourceStyles = styles
        .iter()
        .map(|(id, e)| {
            (
                *id,
                crate::cssom_view::scroll::SourceStyle {
                    style: e.style.clone(),
                    parent: e.parent,
                    tag: e.tag.clone(),
                    zoom: e.zoom,
                },
            )
        })
        .collect();
    changed.get_mut(&id).unwrap().style = crate::ComputedStyle::from_pairs([
        ("display", "block"),
        ("overflow", "hidden"),
        ("border-radius", "25px / 20px"),
    ]);
    assert!(matches!(
        query(&layers, &changed, &scroll, 4),
        Err(NativeLayerScrolledClipPointError::Admission(
            LayerNativeHitError::StyleMismatch
        ))
    ));
    layers
        .items
        .iter_mut()
        .find(|i| i.fragment_id == target)
        .unwrap()
        .border_or_fragment_rect[0] += 1.0;
    assert!(matches!(
        query(&layers, &styles, &scroll, 4),
        Err(NativeLayerScrolledClipPointError::Admission(
            LayerNativeHitError::InvalidJoin
        ))
    ));
}

#[test]
fn rounded_geometry_admission_does_not_admit_transformed_scroll() {
    let control = oracle();
    let mut case = control["results"][0].clone();
    case["html"] = serde_json::Value::String(case["html"].as_str().unwrap().replacen(
        "position:relative;",
        "position:relative;transform:translate(1px,0);",
        1,
    ));
    let (tree, snapshot, styles, layers, scroll, target) = capture(&case);
    assert!(matches!(
        snapshot.native_scrolled_rounded_clip_point_observations(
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
        Err(NativeLayerScrolledClipPointError::Admission(
            LayerNativeHitError::UnsupportedStyle
        ))
    ));
}

#[test]
fn rounded_scroll_samples_and_rects_match_fresh_pinned_chrome() {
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
                "../../../../scripts/layer-rounded-scroll-chrome-control.mjs"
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
            .native_scrolled_rounded_clip_point_observations(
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
        assert!(result.chain.clips.iter().any(|clip| clip
            .clip
            .radii
            .iter()
            .flatten()
            .any(|r| *r > 0.0)));
        assert_eq!(
            result.target_layout_transform,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
        );
        let r = result.target_rect;
        let shift = result.target_scroll_translation;
        let rect = [r[0] - shift[0], r[1] - shift[1], r[2], r[3]];
        for (native, chrome) in rect
            .into_iter()
            .zip(case["result"]["targetRect"].as_array().unwrap())
        {
            assert!(
                (f64::from(native) - chrome.as_f64().unwrap()).abs() <= 1.0 / 64.0,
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
    assert_eq!(count, 18);
    assert!(positive >= 8 && negative >= 8);
}
