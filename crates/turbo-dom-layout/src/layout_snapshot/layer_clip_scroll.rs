//! Same-capture rectangular clip points with guarded effective scroll evidence.
use super::{
    layer_clip_points::Shape, LayerCaptureIdentity, LayerNativeHitError, LayerNativeHitScroll,
    LayerStackSnapshot, LayoutSnapshot, NativeLayerClipChain, NativeLayerClipChainError,
    NativeLayerClipPointError, SourceId,
};
use crate::cssom_view::scroll::{SourceStyles, VIEWPORT};
use std::collections::BTreeMap;
use turbo_dom::Tree;

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerScrollOffset {
    pub source_id: u64,
    pub offset_css_px: [f64; 2],
}

/// Geometry at a local-viewport point; not a hit or visibility observation.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerScrolledClipPoint {
    pub point_viewport_css_px: [f64; 2],
    pub target_contains_point: bool,
    pub clips_contain_point: bool,
    pub first_excluding_clip: Option<usize>,
}

/// Original document-space inputs plus separate native scroll translations.
/// Add a translation to a viewport point before testing its corresponding
/// original target/clip shape. Clip translations follow the returned chain order.
/// Offset freshness/clamping are host assertions, not independently established.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerScrolledClipPointBatch {
    pub chain: NativeLayerClipChain,
    pub target_rect: [f32; 4],
    pub target_layout_transform: [f32; 6],
    pub target_scroll_translation: [f32; 2],
    pub clip_scroll_translations: Vec<[f32; 2]>,
    pub scroll_root_source_id: u64,
    pub viewport_scroll_css_px: [f64; 2],
    pub element_scroll_offsets: Vec<NativeLayerScrollOffset>,
    pub samples: Vec<NativeLayerScrolledClipPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NativeLayerScrolledClipPointError {
    #[error(transparent)]
    Admission(#[from] LayerNativeHitError),
    #[error(transparent)]
    ClipChain(#[from] NativeLayerClipChainError),
    #[error(transparent)]
    Point(#[from] NativeLayerClipPointError),
    #[error("native source scroll projection is unavailable")]
    ProjectionUnavailable,
}

fn shifted(point: [f64; 2], translation: [f32; 2]) -> [f64; 2] {
    [
        point[0] + f64::from(translation[0]),
        point[1] + f64::from(translation[1]),
    ]
}

impl LayoutSnapshot {
    /// Classify at most 256 viewport points against actual rectangular native
    /// clip inputs, projected by a complete effective scroll map from the host.
    /// Reuses guarded native-hit admission to check the exact capture, Tree,
    /// original text and private style provenance before using native per-owner
    /// scroll translations. The hit result is not used as clip geometry proof.
    ///
    /// The supported profile is standards-mode horizontal LTR light DOM, with
    /// symmetric overflow-hidden scrollers and no rounded clips, transforms,
    /// fixed/sticky positions, vector effects or frames. Effective offsets must
    /// be clamped and current at this revision, include every styled element,
    /// use 1/64px units and total at most 131,072px per axis. The host owns those
    /// freshness/clamping assertions; matching labels do not establish them.
    /// No guest script/events run. Pixel coverage/visibility remain unproved.
    #[allow(clippy::too_many_arguments)]
    pub fn native_scrolled_rect_clip_point_observations(
        &self,
        layers: &LayerStackSnapshot,
        tree: &Tree,
        document: u32,
        styles: &SourceStyles,
        identity: &LayerCaptureIdentity,
        observed_revision: u64,
        scroll: &LayerNativeHitScroll,
        target_fragment_id: usize,
        points: &[[f64; 2]],
    ) -> Result<NativeLayerScrolledClipPointBatch, NativeLayerScrolledClipPointError> {
        self.scrolled_clip_point_observations_impl(
            layers,
            tree,
            document,
            styles,
            identity,
            observed_revision,
            scroll,
            target_fragment_id,
            points,
            false,
            false,
        )
    }

    /// Analytic rounded-rectangle clip samples with complete host-attested scroll.
    /// Uses the same private source/style/tree checks as guarded hits but admits
    /// native rounded corners only for this geometric query. Existing hit and
    /// rectangular-query admission are unchanged. No native hit result is used.
    /// Nonoverlapping resolved radii, standards-mode horizontal LTR, symmetric
    /// overflow-hidden owners, identity/mode/numeric bounds and complete effective
    /// offsets are required. Transforms, fixed/sticky, vector/frame clips and
    /// independently proved scroll freshness/clamping remain unsupported.
    #[allow(clippy::too_many_arguments)]
    pub fn native_scrolled_rounded_clip_point_observations(
        &self,
        layers: &LayerStackSnapshot,
        tree: &Tree,
        document: u32,
        styles: &SourceStyles,
        identity: &LayerCaptureIdentity,
        observed_revision: u64,
        scroll: &LayerNativeHitScroll,
        target_fragment_id: usize,
        points: &[[f64; 2]],
    ) -> Result<NativeLayerScrolledClipPointBatch, NativeLayerScrolledClipPointError> {
        self.scrolled_clip_point_observations_impl(
            layers,
            tree,
            document,
            styles,
            identity,
            observed_revision,
            scroll,
            target_fragment_id,
            points,
            true,
            false,
        )
    }

    /// Native affine rounded-clip samples with guarded effective scroll.
    /// Admits only canonical matrix(a,b,c,d,e,f), six finite CSS numbers with
    /// linear components <=16 in magnitude, translation components <=131072,
    /// and determinant magnitude >=1/4096. Geometry is read from the exact
    /// capture, not reconstructed from these declarations. Other transform
    /// functions, individual transforms, perspective/3D, fixed/sticky and
    /// vector/frame effects remain unsupported. Existing query guards do not
    /// change. Host freshness/clamping authority remains host-attested.
    #[allow(clippy::too_many_arguments)]
    pub fn native_scrolled_affine_clip_point_observations(
        &self,
        layers: &LayerStackSnapshot,
        tree: &Tree,
        document: u32,
        styles: &SourceStyles,
        identity: &LayerCaptureIdentity,
        observed_revision: u64,
        scroll: &LayerNativeHitScroll,
        target_fragment_id: usize,
        points: &[[f64; 2]],
    ) -> Result<NativeLayerScrolledClipPointBatch, NativeLayerScrolledClipPointError> {
        self.scrolled_clip_point_observations_impl(
            layers,
            tree,
            document,
            styles,
            identity,
            observed_revision,
            scroll,
            target_fragment_id,
            points,
            true,
            true,
        )
    }

    fn admit_clip_scroll(
        &self,
        input: ClipScrollAdmission<'_>,
        [allow_rounded, allow_matrix]: [bool; 2],
    ) -> Result<BTreeMap<SourceId, [f64; 2]>, NativeLayerScrolledClipPointError> {
        let ClipScrollAdmission {
            layers,
            tree,
            document,
            styles,
            identity,
            observed_revision,
            scroll,
        } = input;
        let offsets = if allow_matrix {
            self.native_layer_affine_clip_scroll_admission(
                layers,
                tree,
                document,
                styles,
                identity,
                observed_revision,
                scroll,
            )?
        } else if allow_rounded {
            self.native_layer_rounded_clip_scroll_admission(
                layers,
                tree,
                document,
                styles,
                identity,
                observed_revision,
                scroll,
            )?
        } else {
            self.native_layer_hit_observation_with_scroll(
                layers,
                tree,
                document,
                styles,
                identity,
                observed_revision,
                scroll,
                [0.0, 0.0],
                0,
            )?;
            scroll
                .element_offsets
                .iter()
                .map(|(id, offset)| (*id, *offset))
                .chain(std::iter::once((VIEWPORT, scroll.viewport)))
                .collect::<BTreeMap<_, _>>()
        };
        Ok(offsets)
    }

    #[allow(clippy::too_many_arguments)]
    fn scrolled_clip_point_observations_impl(
        &self,
        layers: &LayerStackSnapshot,
        tree: &Tree,
        document: u32,
        styles: &SourceStyles,
        identity: &LayerCaptureIdentity,
        observed_revision: u64,
        scroll: &LayerNativeHitScroll,
        target_fragment_id: usize,
        points: &[[f64; 2]],
        allow_rounded: bool,
        allow_matrix: bool,
    ) -> Result<NativeLayerScrolledClipPointBatch, NativeLayerScrolledClipPointError> {
        validate_scrolled_points(points)?;
        let offsets = self.admit_clip_scroll(
            ClipScrollAdmission {
                layers,
                tree,
                document,
                styles,
                identity,
                observed_revision,
                scroll,
            },
            [allow_rounded, allow_matrix],
        )?;
        let chain = layers.native_rect_clip_chain(target_fragment_id)?;
        let target = layers
            .items
            .iter()
            .find(|i| i.fragment_id == target_fragment_id)
            .ok_or(NativeLayerClipChainError::TargetUnavailable)?;
        let project = |source: Option<u64>| {
            let id =
                SourceId(source.ok_or(NativeLayerScrolledClipPointError::ProjectionUnavailable)?);
            crate::cssom_view::scroll::scroll_translation(self, styles, id, &offsets)
                .map_err(|_| NativeLayerScrolledClipPointError::ProjectionUnavailable)
        };
        let target_scroll_translation = project(target.source_id)?;
        let target_shape = Shape::new(
            target.border_or_fragment_rect.map(f64::from),
            [[0.0; 2]; 4],
            target.world_transform,
        )?;
        let owners: BTreeMap<_, _> = layers.items.iter().map(|i| (i.fragment_id, i)).collect();
        let (shapes, clip_scroll_translations) = scrolled_shapes(&chain, &owners, project)?;
        let samples = scrolled_samples(
            points,
            &target_shape,
            target_scroll_translation,
            &shapes,
            &clip_scroll_translations,
        )?;
        Ok(NativeLayerScrolledClipPointBatch {
            chain,
            target_rect: target.border_or_fragment_rect,
            target_layout_transform: target.world_transform,
            target_scroll_translation,
            clip_scroll_translations,
            scroll_root_source_id: scroll.root.0,
            viewport_scroll_css_px: scroll.viewport,
            element_scroll_offsets: scroll
                .element_offsets
                .iter()
                .map(|(id, offset)| NativeLayerScrollOffset {
                    source_id: id.0,
                    offset_css_px: *offset,
                })
                .collect(),
            samples,
        })
    }
}

fn scrolled_samples(
    points: &[[f64; 2]],
    target_shape: &Shape,
    target_scroll_translation: [f32; 2],
    shapes: &[Shape],
    clip_scroll_translations: &[[f32; 2]],
) -> Result<Vec<NativeLayerScrolledClipPoint>, NativeLayerScrolledClipPointError> {
    let mut samples = Vec::with_capacity(points.len());
    for &point in points {
        let target_contains_point =
            target_shape.contains(shifted(point, target_scroll_translation))?;
        let mut first_excluding_clip = None;
        for (index, (shape, translation)) in shapes.iter().zip(clip_scroll_translations).enumerate()
        {
            if !shape.contains(shifted(point, *translation))? {
                first_excluding_clip = Some(index);
                break;
            }
        }
        samples.push(NativeLayerScrolledClipPoint {
            point_viewport_css_px: point,
            target_contains_point,
            clips_contain_point: first_excluding_clip.is_none(),
            first_excluding_clip,
        });
    }
    Ok(samples)
}
fn scrolled_shapes(
    chain: &super::NativeLayerClipChain,
    owners: &BTreeMap<usize, &super::LayerItem>,
    project: impl Fn(Option<u64>) -> Result<[f32; 2], NativeLayerScrolledClipPointError>,
) -> Result<(Vec<Shape>, Vec<[f32; 2]>), NativeLayerScrolledClipPointError> {
    let mut shapes = Vec::with_capacity(chain.clips.len());
    let mut clip_scroll_translations = Vec::with_capacity(chain.clips.len());
    for entry in &chain.clips {
        let owner = owners
            .get(&entry.owner_fragment_id)
            .ok_or(NativeLayerScrolledClipPointError::ProjectionUnavailable)?;
        clip_scroll_translations.push(project(owner.source_id)?);
        let [x, y, w, h] = entry.clip.rect.map(f64::from);
        shapes.push(Shape::new(
            [
                x + f64::from(entry.owner_border_origin[0]),
                y + f64::from(entry.owner_border_origin[1]),
                w,
                h,
            ],
            entry.clip.radii.map(|r| r.map(f64::from)),
            entry.owner_layout_transform,
        )?);
    }
    Ok((shapes, clip_scroll_translations))
}

#[derive(Clone, Copy)]
struct ClipScrollAdmission<'a> {
    layers: &'a LayerStackSnapshot,
    tree: &'a Tree,
    document: u32,
    styles: &'a SourceStyles,
    identity: &'a LayerCaptureIdentity,
    observed_revision: u64,
    scroll: &'a LayerNativeHitScroll,
}
fn validate_scrolled_points(points: &[[f64; 2]]) -> Result<(), NativeLayerScrolledClipPointError> {
    if points.len() > 256 {
        return Err(NativeLayerClipPointError::PointBudget.into());
    }
    if points.iter().flatten().any(|v| !v.is_finite()) {
        return Err(NativeLayerClipPointError::InvalidPoint.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{layout_snapshot::LayerFragmentKind, live::testing};
    fn identity() -> LayerCaptureIdentity {
        LayerCaptureIdentity {
            snapshot_id: 1,
            frame_id: 2,
            document_id: u64::from(testing::DOCUMENT),
            revision: 4,
        }
    }
    const HTML:&str="<!doctype html><body style='margin:0'><div id=o style='position:relative;left:10px;top:10px;width:60px;height:60px;overflow:hidden'><div id=outerFill style='width:100px;height:100px'><div id=i style='position:relative;left:20px;top:20px;width:40px;height:40px;overflow:hidden'><div id=innerFill style='width:100px;height:100px'><div id=t style='position:absolute;left:30px;top:30px;width:10px;height:10px'></div></div></div></div></div></body>";
    fn fixture() -> (
        Tree,
        LayoutSnapshot,
        SourceStyles,
        LayerStackSnapshot,
        LayerNativeHitScroll,
        usize,
    ) {
        let (tree, snapshot, styles) = testing::layout(HTML, "", (300.0, 300.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let source = testing::id(&tree, "#t").0;
        let target = layers
            .items
            .iter()
            .find(|i| i.source_id == Some(source) && i.kind == LayerFragmentKind::BorderBox)
            .unwrap()
            .fragment_id;
        let mut offsets = styles
            .keys()
            .map(|id| (*id, [0.0, 0.0]))
            .collect::<BTreeMap<_, _>>();
        offsets.insert(testing::id(&tree, "#o"), [10.5, 10.5]);
        offsets.insert(testing::id(&tree, "#i"), [15.5, 15.5]);
        let scroll = LayerNativeHitScroll {
            identity: identity(),
            root: testing::id(&tree, "html"),
            viewport: [0.0; 2],
            element_offsets: offsets,
        };
        (tree, snapshot, styles, layers, scroll, target)
    }
    #[test]
    fn nested_fractional_scroll_moves_target_and_keeps_each_clip_owner() {
        let (tree, snapshot, styles, layers, scroll, target) = fixture();
        let result = snapshot
            .native_scrolled_rect_clip_point_observations(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                &scroll,
                target,
                &[[38.0, 38.0], [5.0, 38.0], [32.0, 38.0], [60.0, 38.0]],
            )
            .unwrap();
        assert_eq!(result.target_scroll_translation, [26.0, 26.0]);
        assert!(result.clip_scroll_translations.contains(&[0.0, 0.0]));
        assert!(result.clip_scroll_translations.contains(&[10.5, 10.5]));
        assert!(result.samples[0].target_contains_point && result.samples[0].clips_contain_point);
        assert!(!result.samples[1].clips_contain_point && !result.samples[3].clips_contain_point);
        assert!(!result.samples[2].target_contains_point && result.samples[2].clips_contain_point);
        assert_eq!(result.chain, layers.native_rect_clip_chain(target).unwrap());
        assert!(!result.chain.pixel_visibility_established);
        drop(snapshot);
        drop(layers);
        drop(tree);
        assert_eq!(result.element_scroll_offsets.len(), styles.len());
        #[cfg(feature = "serde")]
        {
            let json = serde_json::to_value(&result).unwrap();
            assert_eq!(
                json["target_scroll_translation"],
                serde_json::json!([26.0, 26.0])
            );
        }
    }
    #[test]
    fn refuses_missing_stale_style_drift_and_out_of_profile_scroll() {
        let (tree, snapshot, styles, mut layers, mut scroll, target) = fixture();
        let query =
            |l: &LayerStackSnapshot, s: &SourceStyles, scroll: &LayerNativeHitScroll, revision| {
                snapshot.native_scrolled_rect_clip_point_observations(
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
        let id = testing::id(&tree, "#i");
        scroll.element_offsets.remove(&id);
        assert!(matches!(
            query(&layers, &styles, &scroll, 4),
            Err(NativeLayerScrolledClipPointError::Admission(
                LayerNativeHitError::ScrollUnavailable
            ))
        ));
        scroll.element_offsets.insert(id, [0.1, 0.0]);
        assert!(matches!(
            query(&layers, &styles, &scroll, 4),
            Err(NativeLayerScrolledClipPointError::Admission(
                LayerNativeHitError::ScrollUnavailable
            ))
        ));
        scroll.element_offsets.insert(id, [15.5, 15.5]);
        let mut changed: SourceStyles = styles
            .iter()
            .map(|(id, entry)| {
                (
                    *id,
                    crate::cssom_view::scroll::SourceStyle {
                        style: entry.style.clone(),
                        parent: entry.parent,
                        tag: entry.tag.clone(),
                        zoom: entry.zoom,
                    },
                )
            })
            .collect();
        // Preserve scroll admission so the private style identity is checked.
        changed.get_mut(&id).unwrap().style =
            crate::ComputedStyle::from_pairs([("display", "block"), ("overflow", "hidden")]);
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
    fn scrolled_clip_geometry_matches_fresh_chrome_measured_offsets() {
        use sha2::{Digest, Sha256};
        let control: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/layer-scrolled-clips-chrome158.json"
        ))
        .unwrap();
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
                    "../../../../scripts/layer-scrolled-clips-chrome-control.mjs"
                ))
            )
        );
        assert_eq!(control["viewport"], serde_json::json!([300, 300]));
        assert_eq!(control["deviceScaleFactor"], 1);
        assert_eq!(control["results"].as_array().unwrap().len(), 3);
        let mut count = 0;
        let mut included = 0;
        let mut excluded = 0;
        for case in control["results"].as_array().unwrap() {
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
                    // The declared profile carries viewport-owned scroll once,
                    // separately from the element offsets. Retain the raw oracle.
                    [0.0, 0.0]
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
            let samples = case["result"]["samples"].as_array().unwrap();
            let points = samples
                .iter()
                .map(|s| read(&s["point"]))
                .collect::<Vec<_>>();
            let result = snapshot
                .native_scrolled_rect_clip_point_observations(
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
            assert_eq!(
                result.target_layout_transform,
                [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
            );
            let r = result.target_rect;
            let shift = result.target_scroll_translation;
            let actual = [r[0] - shift[0], r[1] - shift[1], r[2], r[3]];
            for (native, chrome) in actual
                .into_iter()
                .zip(case["result"]["targetRect"].as_array().unwrap())
            {
                assert!(
                    (f64::from(native) - chrome.as_f64().unwrap()).abs() <= 1.0 / 64.0,
                    "{}: {actual:?}",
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
                    included += 1;
                } else {
                    excluded += 1;
                }
                count += 1;
            }
        }
        assert_eq!(count, 13);
        assert!(included >= 5 && excluded >= 5);
    }
    #[test]
    fn preserves_rounded_profile_rejection_and_point_limits() {
        let html = HTML.replace("overflow:hidden", "overflow:hidden;border-radius:4px");
        let (tree, snapshot, styles) = testing::layout(&html, "", (300.0, 300.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let source = testing::id(&tree, "#t").0;
        let target = layers
            .items
            .iter()
            .find(|i| i.source_id == Some(source) && i.kind == LayerFragmentKind::BorderBox)
            .unwrap()
            .fragment_id;
        let scroll = LayerNativeHitScroll {
            identity: identity(),
            root: testing::id(&tree, "html"),
            viewport: [0.0; 2],
            element_offsets: styles.keys().map(|id| (*id, [0.0; 2])).collect(),
        };
        let query = |points: &[[f64; 2]]| {
            snapshot.native_scrolled_rect_clip_point_observations(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                &scroll,
                target,
                points,
            )
        };
        assert!(matches!(
            query(&[]),
            Err(NativeLayerScrolledClipPointError::Admission(
                LayerNativeHitError::UnsupportedStyle
            ))
        ));
        assert!(matches!(
            query(&[[0.0; 2]; 257]),
            Err(NativeLayerScrolledClipPointError::Point(
                NativeLayerClipPointError::PointBudget
            ))
        ));
        assert!(matches!(
            query(&[[f64::INFINITY, 0.0]]),
            Err(NativeLayerScrolledClipPointError::Point(
                NativeLayerClipPointError::InvalidPoint
            ))
        ));
    }
}

#[cfg(test)]
#[path = "layer_clip_rounded_scroll_tests.rs"]
mod rounded_tests;

#[cfg(test)]
#[path = "layer_clip_affine_scroll_tests.rs"]
mod affine_tests;
