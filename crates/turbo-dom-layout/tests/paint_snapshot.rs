use turbo_dom_layout::layout_snapshot::{
    snapshot_html_styled_tree_with_paint, snapshot_html_styled_tree_with_text, SnapshotInputs,
    SourceId, SourceIdentity,
};
use turbo_dom_layout::{
    ComputedStyle, Diagnostics, FontRegistry, ImageCtx, NoImages, StyledElement, StyledNode, Tag,
};

fn node(properties: &[(&str, &str)]) -> StyledNode {
    StyledNode::Element(StyledElement {
        tag: Tag::Html("div".into()),
        source: None,
        attrs: vec![],
        children: vec![],
        style: ComputedStyle::from_pairs(
            [("display", "block"), ("width", "20px"), ("height", "10px")]
                .into_iter()
                .chain(properties.iter().copied()),
        ),
    })
}

#[test]
fn paint_evidence_is_opt_in_without_changing_native_geometry() {
    let fonts = FontRegistry::new();
    let image_ctx = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 100.0,
        height: 100.0,
        fonts: &fonts,
        images: &image_ctx,
    };
    let forest = [node(&[("transform", "translate(10px, 20px)")])];
    let identities = [SourceIdentity {
        id: SourceId(7),
        path: vec![0],
    }];
    let ordinary = snapshot_html_styled_tree_with_text(
        &forest,
        &identities,
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let painted = snapshot_html_styled_tree_with_paint(
        &forest,
        &identities,
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    assert!(ordinary.paint_metadata().is_none());
    assert!(painted.paint_metadata().unwrap().supports_component_paint());
    assert_eq!(ordinary.fragments(), painted.fragments());
    assert_eq!(ordinary.paint_order(), painted.paint_order());
    let stack = painted.paint_stack();
    let order: Vec<_> = stack.items.iter().map(|item| item.fragment_index).collect();
    assert_eq!(order, painted.paint_order());
    assert!(stack
        .items
        .iter()
        .all(|item| item.fragment_index < painted.fragments().len()));
}

#[test]
fn retained_effect_evidence_cannot_be_changed_by_later_style_edits() {
    let fonts = FontRegistry::new();
    let image_ctx = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 100.0,
        height: 100.0,
        fonts: &fonts,
        images: &image_ctx,
    };
    let mut forest = [node(&[])];
    let identities = [SourceIdentity {
        id: SourceId(7),
        path: vec![0],
    }];
    let first = snapshot_html_styled_tree_with_paint(
        &forest,
        &identities,
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    forest[0] = node(&[("backdrop-filter", "blur(2px)")]);
    let second = snapshot_html_styled_tree_with_paint(
        &forest,
        &identities,
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    assert!(first.paint_metadata().unwrap().supports_component_paint());
    let metadata = second.paint_metadata().unwrap();
    assert!(!metadata.supports_component_paint());
    assert_eq!(metadata.unsupported_effects()[0].path, [0]);
    assert_eq!(
        metadata.unsupported_effects()[0].property,
        "backdrop-filter"
    );
}

#[test]
fn unmapped_styled_nodes_cannot_be_assumed_neutral_or_disappear_from_evidence() {
    let fonts = FontRegistry::new();
    let image_ctx = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 100.0,
        height: 100.0,
        fonts: &fonts,
        images: &image_ctx,
    };
    let forest = [node(&[]), node(&[("filter", "blur(2px)")])];
    let identities = [SourceIdentity {
        id: SourceId(7),
        path: vec![0],
    }];
    let snapshot = snapshot_html_styled_tree_with_paint(
        &forest,
        &identities,
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let metadata = snapshot.paint_metadata().unwrap();
    assert!(!metadata.supports_component_paint());
    assert_eq!(metadata.unsupported_effects()[0].path, [1]);
}

fn paint_capture(
    forest: &[StyledNode],
    identities: &[SourceIdentity],
) -> turbo_dom_layout::layout_snapshot::LayoutSnapshot {
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 100.0,
        height: 100.0,
        fonts: &fonts,
        images: &images,
    };
    snapshot_html_styled_tree_with_paint(forest, identities, &inputs, &mut Diagnostics::default())
        .unwrap()
}

#[test]
fn certified_2d_transforms_and_lossy_or_malformed_refusals_are_public_metadata_contracts() {
    let ids = [SourceIdentity {
        id: SourceId(1),
        path: vec![0],
    }];
    let supported = [
        "none",
        "translate(10px,20px)",
        "translateX(1em)",
        "translateY(10%)",
        "scale(1.5)",
        "scaleX(2)",
        "scaleY(2)",
        "matrix(1,0,0,1,20,20)",
        "rotate(20deg)",
        "rotateZ(0.1turn)",
        "skewX(10deg)",
        "skewY(10deg)",
        "rotate(1rad)",
        "rotate(0)",
    ];
    for transform in supported {
        let snapshot = paint_capture(&[node(&[("transform", transform)])], &ids);
        assert!(
            snapshot
                .paint_metadata()
                .unwrap()
                .supports_component_paint(),
            "{transform}"
        );
    }
    let unsupported = [
        "translate",
        "translate(2px",
        "rotate(1deg) translate(10px,0)",
        "perspective(100px)",
        "translate3d(1px,2px,3px)",
        "scale(foo)",
        "translate(auto)",
        "rotate(bad)",
    ];
    for transform in unsupported {
        let snapshot = paint_capture(&[node(&[("transform", transform)])], &ids);
        let metadata = snapshot.paint_metadata().unwrap();
        assert!(!metadata.supports_component_paint(), "{transform}");
        assert_eq!(metadata.unsupported_effects()[0].property, "transform");
    }
}

#[test]
fn effect_evidence_rejects_active_nonlocal_values_and_accepts_inactive_inverses() {
    let ids = [SourceIdentity {
        id: SourceId(1),
        path: vec![0],
    }];
    let cases = [
        ("filter", "none", "blur(1px)"),
        ("backdrop-filter", "none", "blur(1px)"),
        ("perspective", "none", "100px"),
        ("clip-path", "none", "circle(50%)"),
        ("mask-image", "none", "url(mask)"),
        ("text-shadow", "none", "1px 1px red"),
        ("border-image-source", "none", "url(border)"),
        ("animation-name", "none", "move"),
        ("transition-property", "none", "opacity"),
        ("view-transition-name", "none", "named"),
        ("translate", "none", "10px"),
        ("rotate", "none", "20deg"),
        ("scale", "none", "2"),
        ("mix-blend-mode", "normal", "multiply"),
        ("background-blend-mode", "normal", "screen"),
        ("transform-style", "flat", "preserve-3d"),
    ];
    for (property, inactive, active) in cases {
        for (value, expected) in [(inactive, true), (active, false)] {
            let snapshot = paint_capture(&[node(&[(property, value)])], &ids);
            assert_eq!(
                snapshot
                    .paint_metadata()
                    .unwrap()
                    .supports_component_paint(),
                expected,
                "{property}: {value}"
            );
        }
    }
    for contain in ["paint", "strict", "content", "LAYOUT PAINT"] {
        let snapshot = paint_capture(&[node(&[("contain", contain)])], &ids);
        assert!(!snapshot
            .paint_metadata()
            .unwrap()
            .supports_component_paint());
    }
    for property in [
        "transition-duration",
        "transition-delay",
        "animation-duration",
        "animation-delay",
    ] {
        for (value, expected) in [("0s", true), ("0ms,0s", true), ("1s", false)] {
            let snapshot = paint_capture(&[node(&[(property, value)])], &ids);
            assert_eq!(
                snapshot
                    .paint_metadata()
                    .unwrap()
                    .supports_component_paint(),
                expected,
                "{property}: {value}"
            );
        }
    }
    let snapshot = paint_capture(&[node(&[("transform-origin", "10px 20px 1px")])], &ids);
    assert!(!snapshot
        .paint_metadata()
        .unwrap()
        .supports_component_paint());
}

#[test]
fn native_opaque_presentation_context_cannot_be_reconstructed_from_scalar_styles() {
    let mut opaque = node(&[]);
    if let StyledNode::Element(element) = &mut opaque {
        element.style = element.style.clone().with_stacking_context();
        assert!(element.style.has_stacking_context());
    }
    let snapshot = paint_capture(
        &[opaque],
        &[SourceIdentity {
            id: SourceId(1),
            path: vec![0],
        }],
    );
    let metadata = snapshot.paint_metadata().unwrap();
    assert!(!metadata.supports_component_paint());
    assert_eq!(
        metadata.unsupported_effects()[0].property,
        "-internal-presentation-context"
    );
}

#[test]
fn complete_owned_shadow_lists_resolve_source_fonts_and_preserve_all_layers() {
    let forest = [node(&[
        ("font-size", "2em"),
        ("box-shadow", "1em 0 red,2em 0 blue"),
    ])];
    let snapshot = paint_capture(
        &forest,
        &[SourceIdentity {
            id: SourceId(1),
            path: vec![0],
        }],
    );
    let metadata = snapshot.paint_metadata().unwrap();
    assert!(metadata.supports_component_paint());
    let node_id = snapshot
        .fragments()
        .iter()
        .find(|fragment| fragment.source_id == Some(SourceId(1)))
        .unwrap()
        .layout_node_id;
    let layers = &metadata.shadow_layers()[&node_id];
    assert_eq!(layers.len(), 2);
    assert_eq!((layers[0].offset_x, layers[1].offset_x), (32, 64));
    assert_eq!(
        [layers[0].color.r, layers[0].color.g, layers[0].color.b],
        [255, 0, 0]
    );
    assert_eq!(
        [layers[1].color.r, layers[1].color.g, layers[1].color.b],
        [0, 0, 255]
    );
}

#[test]
fn partial_source_maps_do_not_infer_shadow_ownership_from_an_ancestor() {
    let mut parent = node(&[("box-shadow", "5px 0 red,10px 0 blue")]);
    if let StyledNode::Element(element) = &mut parent {
        element
            .children
            .push(node(&[("box-shadow", "5px 0 green,10px 0 yellow")]));
    }
    let snapshot = paint_capture(
        &[parent],
        &[SourceIdentity {
            id: SourceId(1),
            path: vec![0],
        }],
    );
    let metadata = snapshot.paint_metadata().unwrap();
    assert_eq!(metadata.unsupported_effects(), []);
    assert!(!metadata.supports_component_paint());
    for layers in metadata.shadow_layers().values() {
        assert_eq!(
            [layers[0].color.r, layers[0].color.g, layers[0].color.b],
            [255, 0, 0]
        );
    }
    assert!(!metadata.shadow_layers().is_empty());
    let unowned = paint_capture(&[node(&[("box-shadow", "5px 0 red,10px 0 blue")])], &[]);
    assert_eq!(unowned.sources(), []);
    assert!(!unowned.paint_metadata().unwrap().supports_component_paint());
    assert!(unowned.paint_metadata().unwrap().shadow_layers().is_empty());
}

#[test]
fn bounded_layer_stack_owns_geometry_and_marks_unavailable_capabilities() {
    use turbo_dom_layout::layout_snapshot::{LayerCaptureIdentity, LayerUnavailable};
    let mut parent = node(&[
        ("position", "relative"),
        ("transform", "translate(10px,20px)"),
        ("opacity", "0.5"),
    ]);
    if let StyledNode::Element(element) = &mut parent {
        element
            .children
            .push(node(&[("position", "absolute"), ("z-index", "2")]));
    }
    let identities = [
        SourceIdentity {
            id: SourceId(3),
            path: vec![0],
        },
        SourceIdentity {
            id: SourceId(4),
            path: vec![0, 0],
        },
    ];
    let snapshot = paint_capture(&[parent], &identities);
    let label = LayerCaptureIdentity {
        snapshot_id: 1,
        frame_id: 2,
        document_id: 3,
        revision: 4,
    };
    let capture = snapshot.capture_layer_stack(label.clone(), usize::MAX);
    assert_eq!(capture.identity, label);
    assert_eq!(capture.schema_version, 1);
    assert_eq!(capture.viewport_css_px, [100.0, 100.0]);
    assert_eq!(capture.total_items, snapshot.paint_order().len());
    assert!(!capture.items_truncated);
    assert_eq!(
        capture
            .items
            .iter()
            .map(|item| item.fragment_id)
            .collect::<Vec<_>>(),
        snapshot.paint_order()
    );
    let parent = capture
        .items
        .iter()
        .find(|item| item.source_id == Some(3))
        .unwrap();
    assert_eq!(parent.document_quad[0], [10.0, 20.0]);
    assert_eq!(parent.border_or_fragment_rect, [0.0, 0.0, 20.0, 10.0]);
    assert!(parent.content_rect.is_some());
    assert!(parent.creates_context);
    assert_eq!(parent.own_opacity, 0.5);
    assert!(parent
        .context_reasons
        .contains(&turbo_dom_layout::layout_snapshot::LayerContextReason::Opacity));
    assert_eq!(
        capture.capabilities.frame_tree,
        LayerUnavailable::HostFrameTreeRequired
    );
    assert_eq!(
        capture.capabilities.revision_validation,
        LayerUnavailable::HostRevisionValidationRequired
    );
    assert_eq!(
        capture.capabilities.visibility,
        LayerUnavailable::VisibilityNotEstablished
    );
    let short = snapshot.capture_layer_stack(label, 1);
    assert_eq!(short.items.len(), 1);
    assert!(short.items_truncated);
    assert_eq!(short.total_items, capture.total_items);
    drop(snapshot);
    assert_eq!(capture.identity.document_id, 3);
}

#[cfg(feature = "serde")]
#[test]
fn layer_stack_serializes_capability_gaps() {
    use turbo_dom_layout::layout_snapshot::LayerCaptureIdentity;
    let snapshot = paint_capture(
        &[node(&[])],
        &[SourceIdentity {
            id: SourceId(42),
            path: vec![0],
        }],
    );
    let capture = snapshot.capture_layer_stack(
        LayerCaptureIdentity {
            snapshot_id: 1,
            frame_id: 2,
            document_id: 3,
            revision: 4,
        },
        0,
    );
    let json = serde_json::to_value(capture).unwrap();
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["identity"]["frame_id"], 2);
    assert_eq!(
        json["capabilities"]["frame_tree"],
        "host_frame_tree_required"
    );
    assert_eq!(json["items_truncated"], true);
}

#[test]
fn frame_coordinator_joins_real_native_layer_captures() {
    use turbo_dom_layout::layout_snapshot::{
        coordinate_frame_layers, FrameAccess, FrameLayerContent, FrameLayerRecord, FrameLayerScope,
        LayerCaptureIdentity,
    };
    let snapshot = paint_capture(
        &[node(&[])],
        &[SourceIdentity {
            id: SourceId(42),
            path: vec![0],
        }],
    );
    let capture = |frame_id, document_id, max_items| {
        snapshot.capture_layer_stack(
            LayerCaptureIdentity {
                snapshot_id: 1,
                frame_id,
                document_id,
                revision: 4,
            },
            max_items,
        )
    };
    let root = FrameLayerRecord {
        frame_id: 2,
        parent_frame_id: None,
        embedding_source_id: None,
        document_id: Some(3),
        revision: Some(4),
        access: FrameAccess::SameOrigin,
        content: FrameLayerContent::Captured(capture(2, 3, usize::MAX)),
    };
    let child = FrameLayerRecord {
        frame_id: 5,
        parent_frame_id: Some(2),
        embedding_source_id: Some(42),
        document_id: Some(6),
        revision: Some(4),
        access: FrameAccess::SameOrigin,
        content: FrameLayerContent::Captured(capture(5, 6, 1)),
    };
    let joined =
        coordinate_frame_layers(1, vec![child, root], FrameLayerScope::RootWithFrames).unwrap();
    assert_eq!(
        joined
            .frames
            .iter()
            .map(|frame| frame.frame_id)
            .collect::<Vec<_>>(),
        [2, 5]
    );
    assert!(
        matches!(&joined.frames[1].content, FrameLayerContent::Captured(layer) if layer.items_truncated)
    );
    assert!(!joined.root_coordinate_mapping_available);
}

#[test]
fn host_frame_capture_adapter_uses_native_snapshots() {
    use turbo_dom_layout::layout_snapshot::{
        capture_host_frame_layers, FrameAccess, FrameLayerHost, FrameLayerScope,
        HostFrameDescriptor, LayerCaptureIdentity, LayerStackSnapshot, LayoutSnapshot,
    };
    struct Host<'a> {
        layout: &'a LayoutSnapshot,
        calls: Vec<u64>,
    }
    impl FrameLayerHost for Host<'_> {
        type Error = ();
        fn epoch(&mut self) -> Result<u64, Self::Error> {
            Ok(7)
        }
        fn frame_tree(&mut self) -> Result<Vec<HostFrameDescriptor>, Self::Error> {
            Ok(vec![
                HostFrameDescriptor {
                    frame_id: 2,
                    parent_frame_id: None,
                    embedding_source_id: None,
                    document_id: Some(3),
                    revision: Some(4),
                    access: FrameAccess::SameOrigin,
                    unavailable: None,
                },
                HostFrameDescriptor {
                    frame_id: 5,
                    parent_frame_id: Some(2),
                    embedding_source_id: Some(42),
                    document_id: Some(6),
                    revision: Some(4),
                    access: FrameAccess::SameOrigin,
                    unavailable: None,
                },
            ])
        }
        fn capture_frame(
            &mut self,
            snapshot_id: u64,
            frame: &HostFrameDescriptor,
            max_items: usize,
        ) -> Result<LayerStackSnapshot, Self::Error> {
            self.calls.push(frame.frame_id);
            Ok(self.layout.capture_layer_stack(
                LayerCaptureIdentity {
                    snapshot_id,
                    frame_id: frame.frame_id,
                    document_id: frame.document_id.unwrap(),
                    revision: frame.revision.unwrap(),
                },
                max_items,
            ))
        }
    }
    let layout = paint_capture(
        &[node(&[])],
        &[SourceIdentity {
            id: SourceId(42),
            path: vec![0],
        }],
    );
    let mut host = Host {
        layout: &layout,
        calls: Vec::new(),
    };
    let result = capture_host_frame_layers(
        &mut host,
        1,
        FrameLayerScope::Frame {
            frame_id: 5,
            include_descendants: false,
        },
        1,
    )
    .unwrap();
    assert_eq!(host.calls, [5]);
    assert_eq!(result.host_epoch, 7);
    assert_eq!(result.layers.frames[0].frame_id, 5);
    assert_eq!(result.layers.ancestors[0].frame_id, 2);
    assert!(!result.layers.root_coordinate_mapping_available);
}

#[test]
fn layer_capture_reports_work_ceiling_before_building_schedule() {
    use turbo_dom_layout::layout_snapshot::LayerCaptureIdentity;
    let mut root = node(&[]);
    for _ in 0..65 {
        let mut parent = node(&[]);
        if let StyledNode::Element(element) = &mut parent {
            element.children.push(root);
        }
        root = parent;
    }
    let snapshot = paint_capture(
        &[root],
        &[SourceIdentity {
            id: SourceId(42),
            path: vec![0],
        }],
    );
    let result = snapshot.capture_layer_stack(
        LayerCaptureIdentity {
            snapshot_id: 1,
            frame_id: 2,
            document_id: 3,
            revision: 4,
        },
        1,
    );
    assert!(result.work_budget_exceeded);
    assert!(result.items_truncated);
    assert!(result.items.is_empty());
    assert_eq!(result.total_items, snapshot.fragments().len());
}

#[test]
fn layer_capture_exposes_native_self_and_overflow_clips() {
    use turbo_dom_layout::layout_snapshot::{LayerCaptureIdentity, LayerUnavailable};
    let mut parent = node(&[
        ("position", "absolute"),
        ("clip", "rect(1px, 18px, 9px, 2px)"),
        ("overflow", "hidden"),
        ("border-radius", "4px"),
    ]);
    if let StyledNode::Element(element) = &mut parent {
        element.children.push(node(&[]));
    }
    let snapshot = paint_capture(
        &[parent],
        &[SourceIdentity {
            id: SourceId(42),
            path: vec![0],
        }],
    );
    let result = snapshot.capture_layer_stack(
        LayerCaptureIdentity {
            snapshot_id: 1,
            frame_id: 2,
            document_id: 3,
            revision: 4,
        },
        100,
    );
    let element = result
        .items
        .iter()
        .find(|item| item.source_id == Some(42))
        .unwrap();
    let own = element.self_clip.as_ref().expect("native clip: rect()");
    assert_eq!(own.rect, [2.0, 1.0, 16.0, 8.0]);
    let overflow = element
        .descendant_overflow_clip
        .as_ref()
        .expect("native overflow clip");
    assert_eq!(overflow.rect, [0.0, 0.0, 20.0, 10.0]);
    assert!(overflow.radii.iter().all(|corner| *corner == [4.0, 4.0]));
    #[cfg(feature = "serde")]
    {
        let json = serde_json::to_value(own).unwrap();
        assert_eq!(json["rect"], serde_json::json!([2.0, 1.0, 16.0, 8.0]));
        assert_eq!(json["radii"].as_array().unwrap().len(), 4);
    }
    // Partial native shapes do not certify every clip chain or pixel visibility.
    assert_eq!(
        result.capabilities.clip_geometry,
        LayerUnavailable::ClipGeometryNotCaptured
    );
    assert_eq!(
        result.capabilities.visibility,
        LayerUnavailable::VisibilityNotEstablished
    );
}

#[test]
fn later_box_overlap_candidates_preserve_native_order_and_limits() {
    use turbo_dom_layout::layout_snapshot::{LayerBoxOverlapError, LayerCaptureIdentity};
    let mut parent = node(&[
        ("position", "relative"),
        ("width", "100px"),
        ("height", "100px"),
    ]);
    if let StyledNode::Element(element) = &mut parent {
        element.children.push(node(&[
            ("position", "absolute"),
            ("left", "0px"),
            ("top", "0px"),
            ("z-index", "1"),
        ]));
        element.children.push(node(&[
            ("position", "absolute"),
            ("left", "10px"),
            ("top", "0px"),
            ("z-index", "2"),
        ]));
        element.children.push(node(&[
            ("position", "absolute"),
            ("left", "80px"),
            ("top", "0px"),
            ("z-index", "3"),
        ]));
    }
    let identities = [
        SourceIdentity {
            id: SourceId(1),
            path: vec![0],
        },
        SourceIdentity {
            id: SourceId(2),
            path: vec![0, 0],
        },
        SourceIdentity {
            id: SourceId(3),
            path: vec![0, 1],
        },
        SourceIdentity {
            id: SourceId(4),
            path: vec![0, 2],
        },
    ];
    let snapshot = paint_capture(&[parent], &identities);
    let identity = LayerCaptureIdentity {
        snapshot_id: 7,
        frame_id: 8,
        document_id: 9,
        revision: 10,
    };
    let capture = snapshot.capture_layer_stack(identity, usize::MAX);
    let target = capture
        .items
        .iter()
        .find(|item| item.source_id == Some(2))
        .unwrap()
        .fragment_id;
    let result = capture.box_overlap_candidates(target, 100).unwrap();
    assert_eq!(
        (
            result.identity.snapshot_id,
            result.identity.frame_id,
            result.identity.document_id,
            result.identity.revision
        ),
        (7, 8, 9, 10)
    );
    assert_eq!(result.total_captured_candidates, 1);
    assert_eq!(result.candidates[0].source_id, Some(3));
    assert_eq!(
        result.candidates[0].bounds_intersection,
        [10.0, 0.0, 10.0, 10.0]
    );
    #[cfg(feature = "serde")]
    {
        use sha2::{Digest, Sha256};
        let control: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/layer-overlap-chrome158.json")).unwrap();
        let hash = format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/layer-overlap-chrome-control.mjs"
            ))
        );
        assert_eq!(control["probeSha256"], hash);
        assert_eq!(control["result"]["hits"][0], "cover");
        assert_eq!(control["result"]["hits"][1], "target");
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["identity"]["document_id"], 9);
        assert_eq!(json["identity"]["revision"], 10);
        assert_eq!(json["pixel_occlusion_established"], false);
        assert_eq!(json["clips_applied"], false);
        let target_rect: [f32; 4] =
            serde_json::from_value(control["result"]["target"].clone()).unwrap();
        let cover_rect: [f32; 4] =
            serde_json::from_value(control["result"]["cover"].clone()).unwrap();
        assert_eq!(
            capture
                .items
                .iter()
                .find(|item| item.source_id == Some(2))
                .unwrap()
                .document_bounds,
            target_rect
        );
        assert_eq!(
            capture
                .items
                .iter()
                .find(|item| item.source_id == Some(3))
                .unwrap()
                .document_bounds,
            cover_rect
        );
    }
    assert!(!result.source_items_truncated);
    assert!(!result.outside_box_paint_included);
    assert!(!result.clips_applied);
    assert!(!result.pixel_occlusion_established);
    let limited = capture.box_overlap_candidates(target, 0).unwrap();
    assert!(limited.candidates.is_empty());
    assert!(limited.candidates_truncated);
    assert_eq!(limited.total_captured_candidates, 1);
    assert_eq!(
        capture.box_overlap_candidates(usize::MAX, 1),
        Err(LayerBoxOverlapError::TargetUnavailable)
    );
    let mut partial = capture.clone();
    partial.items_truncated = true;
    assert!(
        partial
            .box_overlap_candidates(target, 1)
            .unwrap()
            .source_items_truncated
    );
    let mut many = capture.clone();
    let template = many
        .items
        .iter()
        .find(|item| item.source_id == Some(3))
        .unwrap()
        .clone();
    for id in 10_000..10_600 {
        let mut item = template.clone();
        item.fragment_id = id;
        many.items.push(item);
    }
    many.total_items = many.items.len();
    let capped = many.box_overlap_candidates(target, usize::MAX).unwrap();
    assert_eq!(capped.candidates.len(), 512);
    assert_eq!(capped.total_captured_candidates, 601);
    assert!(capped.candidates_truncated);
    let mut invalid = capture.clone();
    invalid
        .items
        .iter_mut()
        .find(|item| item.source_id == Some(3))
        .unwrap()
        .document_bounds[0] = f32::NAN;
    assert_eq!(
        invalid.box_overlap_candidates(target, 1),
        Err(LayerBoxOverlapError::InvalidBounds)
    );
}

#[cfg(feature = "serde")]
#[test]
fn overlap_candidates_follow_nested_context_and_auto_promotion_chrome_controls() {
    use sha2::{Digest, Sha256};
    use turbo_dom_layout::layout_snapshot::LayerCaptureIdentity;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/layer-context-chrome158.json")).unwrap();
    let hash = format!(
        "{:x}",
        Sha256::digest(include_bytes!(
            "../../../scripts/layer-context-chrome-control.mjs"
        ))
    );
    assert_eq!(control["probeSha256"], hash);
    for (index, z) in ["1", "auto"].into_iter().enumerate() {
        let mut root = node(&[
            ("position", "relative"),
            ("width", "100px"),
            ("height", "100px"),
        ]);
        let mut a = node(&[
            ("position", "absolute"),
            ("left", "0px"),
            ("top", "0px"),
            ("z-index", z),
        ]);
        if let StyledNode::Element(element) = &mut a {
            element.children.push(node(&[
                ("position", "absolute"),
                ("left", "0px"),
                ("top", "0px"),
                ("z-index", "999"),
            ]));
        }
        if let StyledNode::Element(element) = &mut root {
            element.children.push(a);
            element.children.push(node(&[
                ("position", "absolute"),
                ("left", "0px"),
                ("top", "0px"),
                ("z-index", "2"),
            ]));
        }
        let identities = [
            SourceIdentity {
                id: SourceId(1),
                path: vec![0],
            },
            SourceIdentity {
                id: SourceId(2),
                path: vec![0, 0],
            },
            SourceIdentity {
                id: SourceId(3),
                path: vec![0, 0, 0],
            },
            SourceIdentity {
                id: SourceId(4),
                path: vec![0, 1],
            },
        ];
        let snapshot = paint_capture(&[root], &identities);
        let capture = snapshot.capture_layer_stack(
            LayerCaptureIdentity {
                snapshot_id: 1,
                frame_id: 2,
                document_id: 3,
                revision: 4,
            },
            100,
        );
        let position = |source| {
            capture
                .items
                .iter()
                .position(|item| item.source_id == Some(source))
                .unwrap()
        };
        let inner = capture
            .items
            .iter()
            .find(|item| item.source_id == Some(3))
            .unwrap()
            .fragment_id;
        let b = capture
            .items
            .iter()
            .find(|item| item.source_id == Some(4))
            .unwrap()
            .fragment_id;
        let inner_candidates = capture.box_overlap_candidates(inner, 100).unwrap();
        let b_candidates = capture.box_overlap_candidates(b, 100).unwrap();
        if z == "1" {
            assert_eq!(control["result"][index]["hits"][0], "b");
            assert_eq!(control["result"][index]["hits"][1], "inner");
            assert!(position(3) < position(4));
            assert!(inner_candidates
                .candidates
                .iter()
                .any(|item| item.source_id == Some(4)));
        } else {
            assert_eq!(control["result"][index]["hits"][0], "inner");
            assert_eq!(control["result"][index]["hits"][1], "b");
            assert!(position(4) < position(3));
            assert!(b_candidates
                .candidates
                .iter()
                .any(|item| item.source_id == Some(3)));
        }
    }
}

#[cfg(feature = "serde")]
#[test]
fn native_context_triggers_follow_chrome_stacking_control() {
    use sha2::{Digest, Sha256};
    use turbo_dom_layout::layout_snapshot::LayerCaptureIdentity;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/layer-triggers-chrome158.json")).unwrap();
    let hash = format!(
        "{:x}",
        Sha256::digest(include_bytes!(
            "../../../scripts/layer-triggers-chrome-control.mjs"
        ))
    );
    assert_eq!(control["probeSha256"], hash);
    for (index, (property, value)) in [
        ("opacity", ".5"),
        ("transform", "translate(0px)"),
        ("isolation", "isolate"),
        ("filter", "blur(0px)"),
        ("contain", "paint"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut root = node(&[
            ("position", "relative"),
            ("width", "100px"),
            ("height", "100px"),
        ]);
        let mut a = node(&[
            ("position", "absolute"),
            ("left", "0px"),
            ("top", "0px"),
            (property, value),
        ]);
        if let StyledNode::Element(element) = &mut a {
            element.children.push(node(&[
                ("position", "absolute"),
                ("left", "0px"),
                ("top", "0px"),
                ("z-index", "999"),
            ]));
        }
        if let StyledNode::Element(element) = &mut root {
            element.children.push(a);
            element.children.push(node(&[
                ("position", "absolute"),
                ("left", "0px"),
                ("top", "0px"),
                ("z-index", "2"),
            ]));
        }
        let identities = [
            SourceIdentity {
                id: SourceId(1),
                path: vec![0],
            },
            SourceIdentity {
                id: SourceId(2),
                path: vec![0, 0],
            },
            SourceIdentity {
                id: SourceId(3),
                path: vec![0, 0, 0],
            },
            SourceIdentity {
                id: SourceId(4),
                path: vec![0, 1],
            },
        ];
        let snapshot = paint_capture(&[root], &identities);
        let capture = snapshot.capture_layer_stack(
            LayerCaptureIdentity {
                snapshot_id: 1,
                frame_id: 2,
                document_id: 3,
                revision: 4,
            },
            100,
        );
        let position = |source| {
            capture
                .items
                .iter()
                .position(|item| item.source_id == Some(source))
                .unwrap()
        };
        let owner = capture
            .items
            .iter()
            .find(|item| item.source_id == Some(2))
            .unwrap();
        assert_eq!(control["result"][index]["hits"][0], "b", "{property}");
        assert_eq!(control["result"][index]["hits"][1], "inner", "{property}");
        assert!(owner.creates_context, "{property}");
        assert!(position(3) < position(4), "{property}");
    }
}

#[test]
fn native_clip_chain_includes_promoted_and_own_clips() {
    use turbo_dom_layout::layout_snapshot::{
        LayerCaptureIdentity, NativeLayerClipChainError, NativeLayerClipKind, NativeLayerClipOrigin,
    };
    let mut root = node(&[
        ("position", "relative"),
        ("width", "100px"),
        ("height", "100px"),
    ]);
    let mut parent = node(&[
        ("position", "absolute"),
        ("width", "20px"),
        ("height", "10px"),
        ("overflow", "hidden"),
        ("clip", "rect(1px,18px,9px,2px)"),
    ]);
    if let StyledNode::Element(element) = &mut parent {
        element.children.push(node(&[
            ("position", "absolute"),
            ("z-index", "999"),
            ("clip", "rect(0px,5px,5px,0px)"),
        ]));
    }
    if let StyledNode::Element(element) = &mut root {
        element.children.push(parent);
        element
            .children
            .push(node(&[("position", "absolute"), ("z-index", "2")]));
    }
    let identities = [
        SourceIdentity {
            id: SourceId(1),
            path: vec![0],
        },
        SourceIdentity {
            id: SourceId(2),
            path: vec![0, 0],
        },
        SourceIdentity {
            id: SourceId(3),
            path: vec![0, 0, 0],
        },
        SourceIdentity {
            id: SourceId(4),
            path: vec![0, 1],
        },
    ];
    let mut transformed_root = root.clone();
    if let StyledNode::Element(element) = &mut transformed_root {
        element.style = ComputedStyle::from_pairs([
            ("display", "block"),
            ("position", "relative"),
            ("width", "100px"),
            ("height", "100px"),
            ("transform", "translate(5px,7px)"),
        ]);
    }
    let snapshot = paint_capture(&[root], &identities);
    let capture = snapshot.capture_layer_stack(
        LayerCaptureIdentity {
            snapshot_id: 7,
            frame_id: 8,
            document_id: 9,
            revision: 10,
        },
        100,
    );
    let owner = capture
        .items
        .iter()
        .find(|item| item.source_id == Some(2))
        .unwrap()
        .fragment_id;
    let target = capture
        .items
        .iter()
        .find(|item| item.source_id == Some(3))
        .unwrap()
        .fragment_id;
    let owner_chain = capture.native_rect_clip_chain(owner).unwrap();
    assert!(owner_chain
        .clips
        .iter()
        .any(|clip| clip.owner_fragment_id == owner && clip.kind == NativeLayerClipKind::SelfClip));
    assert!(!owner_chain
        .clips
        .iter()
        .any(|clip| clip.owner_fragment_id == owner
            && clip.kind == NativeLayerClipKind::DescendantOverflow));
    let chain = capture.native_rect_clip_chain(target).unwrap();
    assert_eq!(chain.identity, capture.identity);
    assert_eq!(
        chain
            .clips
            .iter()
            .map(|clip| (clip.owner_fragment_id, clip.kind, clip.origin))
            .collect::<Vec<_>>(),
        vec![
            (
                owner,
                NativeLayerClipKind::SelfClip,
                NativeLayerClipOrigin::ReplayedForPromotion
            ),
            (
                owner,
                NativeLayerClipKind::DescendantOverflow,
                NativeLayerClipOrigin::ReplayedForPromotion
            ),
            (
                target,
                NativeLayerClipKind::SelfClip,
                NativeLayerClipOrigin::PaintAncestry
            ),
        ]
    );
    assert!(!chain.native_raster_clip_placement_established);
    assert!(!chain.css_clip_paths_complete);
    assert!(!chain.frame_clips_included);
    assert!(!chain.pixel_visibility_established);
    #[cfg(feature = "serde")]
    {
        use sha2::{Digest, Sha256};
        let control: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/layer-clip-chain-chrome158.json")).unwrap();
        let hash = format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/layer-clip-chain-chrome-control.mjs"
            ))
        );
        assert_eq!(control["probeSha256"], hash);
        for (index, point) in [[3.0f32, 3.0f32], [7.0, 3.0], [1.0, 3.0]]
            .into_iter()
            .enumerate()
        {
            let admitted = chain.clips.iter().all(|entry| {
                let [x, y, width, height] = entry.clip.rect;
                let [ox, oy] = entry.owner_border_origin;
                point[0] >= ox + x
                    && point[0] < ox + x + width
                    && point[1] >= oy + y
                    && point[1] < oy + y + height
            });
            assert_eq!(admitted, control["hits"][index][0] == "target");
        }
    }
    let mut replay_truncated = capture.clone();
    replay_truncated
        .items
        .iter_mut()
        .find(|item| item.fragment_id == target)
        .unwrap()
        .replayed_clips_truncated = true;
    assert_eq!(
        replay_truncated.native_rect_clip_chain(target),
        Err(NativeLayerClipChainError::CaptureUnavailable)
    );
    #[cfg(feature = "serde")]
    {
        use sha2::{Digest, Sha256};
        let control: serde_json::Value = serde_json::from_str(include_str!(
            "fixtures/layer-transformed-clip-v2-chrome158.json"
        ))
        .unwrap();
        let hash = format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/layer-transformed-clip-v2-chrome-control.mjs"
            ))
        );
        assert_eq!(control["probeSha256"], hash);
        let outside_control: serde_json::Value = serde_json::from_str(include_str!(
            "fixtures/layer-transformed-clip-chrome158.json"
        ))
        .unwrap();
        let outside_hash = format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/layer-transformed-clip-chrome-control.mjs"
            ))
        );
        assert_eq!(outside_control["probeSha256"], outside_hash);
        assert!(outside_control["hits"]
            .as_array()
            .unwrap()
            .iter()
            .all(|hits| hits[0] == "BODY"));
        let transformed = paint_capture(&[transformed_root], &identities)
            .capture_layer_stack(capture.identity.clone(), 100);
        let target = transformed
            .items
            .iter()
            .find(|item| item.source_id == Some(3))
            .unwrap()
            .fragment_id;
        let chain = transformed.native_rect_clip_chain(target).unwrap();
        assert!(chain
            .clips
            .iter()
            .all(|clip| clip.owner_layout_transform == [1.0, 0.0, 0.0, 1.0, 5.0, 7.0]));
        for (index, point) in [[8.0f32, 10.0f32], [12.0, 10.0], [6.0, 10.0]]
            .into_iter()
            .enumerate()
        {
            let admitted = chain.clips.iter().all(|entry| {
                let [x, y, width, height] = entry.clip.rect;
                let [ox, oy] = entry.owner_border_origin;
                let [_, _, _, _, tx, ty] = entry.owner_layout_transform;
                point[0] >= ox + x + tx
                    && point[0] < ox + x + width + tx
                    && point[1] >= oy + y + ty
                    && point[1] < oy + y + height + ty
            });
            assert_eq!(admitted, control["hits"][index][0] == "target");
        }
    }
    let mut partial = capture.clone();
    partial.items_truncated = true;
    assert_eq!(
        partial.native_rect_clip_chain(target),
        Err(NativeLayerClipChainError::CaptureUnavailable)
    );
    assert_eq!(
        capture.native_rect_clip_chain(usize::MAX),
        Err(NativeLayerClipChainError::TargetUnavailable)
    );
    let mut false_ancestor = capture.clone();
    let root_id = false_ancestor
        .items
        .iter()
        .find(|item| item.paint_parent.is_none())
        .unwrap()
        .fragment_id;
    false_ancestor
        .items
        .iter_mut()
        .find(|item| item.fragment_id == target)
        .unwrap()
        .replayed_clip_fragments = vec![target];
    assert_eq!(
        false_ancestor.native_rect_clip_chain(target),
        Err(NativeLayerClipChainError::InvalidReferences)
    );
    let mut duplicate_replay = capture.clone();
    duplicate_replay
        .items
        .iter_mut()
        .find(|item| item.fragment_id == target)
        .unwrap()
        .replayed_clip_fragments = vec![owner, owner];
    assert_eq!(
        duplicate_replay.native_rect_clip_chain(target),
        Err(NativeLayerClipChainError::InvalidReferences)
    );
    let mut layout_cycle = capture.clone();
    layout_cycle
        .items
        .iter_mut()
        .find(|item| item.fragment_id == owner)
        .unwrap()
        .layout_parent = Some(owner);
    assert_eq!(
        layout_cycle.native_rect_clip_chain(target),
        Err(NativeLayerClipChainError::InvalidReferences)
    );
    let mut empty_replay = capture.clone();
    let replay = empty_replay
        .items
        .iter_mut()
        .find(|item| item.fragment_id == owner)
        .unwrap();
    replay.self_clip = None;
    replay.descendant_overflow_clip = None;
    assert_eq!(
        empty_replay.native_rect_clip_chain(target),
        Err(NativeLayerClipChainError::InvalidReferences)
    );
    let mut cyclic = capture.clone();
    cyclic
        .items
        .iter_mut()
        .find(|item| item.fragment_id == target)
        .unwrap()
        .paint_parent = Some(target);
    assert_eq!(
        cyclic.native_rect_clip_chain(target),
        Err(NativeLayerClipChainError::InvalidReferences)
    );
    let mut multiple_roots = capture.clone();
    multiple_roots
        .items
        .iter_mut()
        .find(|item| item.fragment_id == target)
        .unwrap()
        .paint_parent = None;
    assert_ne!(root_id, target);
    assert_eq!(
        multiple_roots.native_rect_clip_chain(target),
        Err(NativeLayerClipChainError::InvalidReferences)
    );
    let mut invalid = capture.clone();
    invalid
        .items
        .iter_mut()
        .find(|item| item.fragment_id == owner)
        .unwrap()
        .self_clip
        .as_mut()
        .unwrap()
        .rect[0] = f32::NAN;
    assert_eq!(
        invalid.native_rect_clip_chain(target),
        Err(NativeLayerClipChainError::InvalidGeometry)
    );
}

#[cfg(feature = "serde")]
#[test]
fn fractional_scaled_clip_chain_labels_layout_transform_without_claiming_raster() {
    use sha2::{Digest, Sha256};
    use turbo_dom_layout::layout_snapshot::{
        snapshot_html_styled_tree_with_native_text, LayerCaptureIdentity, NativeTextOptions,
    };
    let control: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/layer-fractional-clip-chrome158.json"
    ))
    .unwrap();
    let hash = format!(
        "{:x}",
        Sha256::digest(include_bytes!(
            "../../../scripts/layer-fractional-clip-chrome-control.mjs"
        ))
    );
    assert_eq!(control["probeSha256"], hash);
    assert_eq!(control["hits"][0][0], "target");
    assert_eq!(control["hits"][1][0], "parent");
    let mut root = node(&[
        ("position", "absolute"),
        ("left", ".3px"),
        ("top", ".3px"),
        ("width", "40px"),
        ("height", "40px"),
        ("transform", "scale(2)"),
        ("transform-origin", "0px 0px"),
    ]);
    let mut parent = node(&[
        ("position", "absolute"),
        ("width", "20px"),
        ("height", "10px"),
        ("overflow", "hidden"),
        ("clip", "rect(1px,18px,9px,2px)"),
    ]);
    if let StyledNode::Element(element) = &mut parent {
        element.children.push(node(&[
            ("position", "absolute"),
            ("z-index", "999"),
            ("clip", "rect(0px,5px,5px,0px)"),
        ]));
    }
    if let StyledNode::Element(element) = &mut root {
        element.children.push(parent);
    }
    let ids = [
        SourceIdentity {
            id: SourceId(1),
            path: vec![0],
        },
        SourceIdentity {
            id: SourceId(2),
            path: vec![0, 0],
        },
        SourceIdentity {
            id: SourceId(3),
            path: vec![0, 0, 0],
        },
    ];
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 100.0,
        height: 100.0,
        fonts: &fonts,
        images: &images,
    };
    let options = NativeTextOptions {
        original_text: &[],
        svg_viewports: &[],
        layout_scale: 1.0,
    };
    let snapshot = snapshot_html_styled_tree_with_native_text(
        &[root],
        &ids,
        &options,
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let capture = snapshot.capture_layer_stack(
        LayerCaptureIdentity {
            snapshot_id: 1,
            frame_id: 2,
            document_id: 3,
            revision: 4,
        },
        100,
    );
    let target = capture
        .items
        .iter()
        .find(|item| item.source_id == Some(3))
        .unwrap()
        .fragment_id;
    let chain = capture.native_rect_clip_chain(target).unwrap();
    assert!(!chain.native_raster_clip_placement_established);
    let entry = chain.clips.first().unwrap();
    let hit = snapshot
        .native_hit_transform(entry.owner_fragment_id)
        .unwrap();
    let layout = entry.owner_layout_transform;
    assert!(
        (hit[4] - f64::from(layout[4])).abs() > 0.01
            || (hit[5] - f64::from(layout[5])).abs() > 0.01,
        "hit={hit:?} layout={layout:?}"
    );
}

#[test]
fn large_layer_capture_records_cost_and_enforces_output_bound() {
    use turbo_dom_layout::layout_snapshot::LayerCaptureIdentity;
    let forest = (0..1500)
        .map(|index| {
            node(&[
                ("position", "relative"),
                ("z-index", if index % 2 == 0 { "1" } else { "2" }),
            ])
        })
        .collect::<Vec<_>>();
    let identities = (0..forest.len())
        .map(|index| SourceIdentity {
            id: SourceId(index as u64 + 1),
            path: vec![index],
        })
        .collect::<Vec<_>>();
    let snapshot = paint_capture(&forest, &identities);
    let started = std::time::Instant::now();
    let result = snapshot.capture_layer_stack(
        LayerCaptureIdentity {
            snapshot_id: 1,
            frame_id: 1,
            document_id: 1,
            revision: 1,
        },
        128,
    );
    let elapsed = started.elapsed();
    assert!(!result.work_budget_exceeded);
    assert!(result.items_truncated);
    assert_eq!(result.items.len(), 128);
    assert!(result.total_items >= 1500);
    #[cfg(feature = "serde")]
    {
        let bytes = serde_json::to_vec(&result).unwrap().len();
        assert!(bytes < 1024 * 1024);
        eprintln!(
            "large layer capture: {} fragments, {} items, {} bytes, {:?}",
            snapshot.fragments().len(),
            result.items.len(),
            bytes,
            elapsed
        );
    }
    #[cfg(not(feature = "serde"))]
    eprintln!(
        "large layer capture: {} fragments, {} items, {:?}",
        snapshot.fragments().len(),
        result.items.len(),
        elapsed
    );
}

#[test]
fn descendant_fragment_bounds_are_bounded_and_distinct_from_container() {
    use sha2::Digest;
    use turbo_dom_layout::layout_snapshot::{LayerCaptureIdentity, NativeDescendantBoundsError};
    let control: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/layer-descendant-bounds-chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("fixtures/layer-descendant-bounds.html"))
        ),
        control["fixtureSha256"]
    );
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("fixtures/layer-descendant-bounds-probe.js"))
        ),
        control["probeSha256"]
    );
    assert_eq!(control["result"]["hit"][0], "HTML");
    let mut parent = node(&[("overflow", "hidden")]);
    if let StyledNode::Element(element) = &mut parent {
        element.children.push(node(&[
            ("position", "relative"),
            ("left", "40px"),
            ("top", "20px"),
            ("transform", "translate(5px,0px)"),
        ]));
    }
    let snapshot = paint_capture(
        &[parent],
        &[
            SourceIdentity {
                id: SourceId(1),
                path: vec![0],
            },
            SourceIdentity {
                id: SourceId(2),
                path: vec![0, 0],
            },
        ],
    );
    let identity = LayerCaptureIdentity {
        snapshot_id: 1,
        frame_id: 2,
        document_id: 3,
        revision: 4,
    };
    let layers = snapshot.capture_layer_stack(identity.clone(), 100);
    let parent = layers
        .items
        .iter()
        .find(|item| item.source_id == Some(1))
        .unwrap();
    let child = layers
        .items
        .iter()
        .find(|item| item.source_id == Some(2))
        .unwrap();
    let bounds = layers
        .native_descendant_fragment_bounds(parent.fragment_id)
        .unwrap();
    assert_eq!(bounds.identity, identity);
    assert_eq!(bounds.descendant_fragments, 1);
    assert_eq!(bounds.nonempty_descendant_fragments, 1);
    let expected_child = control["result"]["child"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_f64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        bounds.unclipped_document_bounds.unwrap().as_slice(),
        expected_child
    );
    let expected_parent = control["result"]["parent"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_f64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        parent.document_bounds.map(f64::from).as_slice(),
        expected_parent
    );
    assert_ne!(
        parent.document_bounds.map(f64::from),
        bounds.unclipped_document_bounds.unwrap()
    );
    assert!(
        !bounds.clips_applied
            && !bounds.nested_scroll_applied
            && !bounds.outside_fragment_effects_included
            && !bounds.pixel_visibility_established
    );
    assert!(layers
        .native_descendant_fragment_bounds(child.fragment_id)
        .unwrap()
        .unclipped_document_bounds
        .is_none());
    let batch = layers.native_descendant_fragment_bounds_batch(100).unwrap();
    assert!(!batch.entries_truncated);
    assert_eq!(batch.total_entries, layers.items.len());
    assert_eq!(
        batch
            .entries
            .iter()
            .find(|entry| entry.target_fragment_id == parent.fragment_id),
        Some(&bounds)
    );
    let limited = layers.native_descendant_fragment_bounds_batch(1).unwrap();
    assert_eq!(limited.entries.len(), 1);
    assert!(limited.entries_truncated);
    #[cfg(feature = "serde")]
    assert_eq!(
        serde_json::to_value(&batch).unwrap()["entries_truncated"],
        false
    );
    #[cfg(feature = "serde")]
    assert_eq!(
        serde_json::to_value(NativeDescendantBoundsError::CaptureUnavailable).unwrap(),
        "capture_unavailable"
    );
    let short = snapshot.capture_layer_stack(identity, 1);
    assert_eq!(
        short.native_descendant_fragment_bounds(parent.fragment_id),
        Err(NativeDescendantBoundsError::CaptureUnavailable)
    );
    let mut malformed = layers.clone();
    malformed
        .items
        .iter_mut()
        .find(|item| item.fragment_id == child.fragment_id)
        .unwrap()
        .layout_parent = Some(child.fragment_id);
    assert_eq!(
        malformed.native_descendant_fragment_bounds(parent.fragment_id),
        Err(NativeDescendantBoundsError::InvalidAncestry)
    );
    assert_eq!(
        malformed.native_descendant_fragment_bounds_batch(100),
        Err(NativeDescendantBoundsError::InvalidAncestry)
    );
    let mut too_deep = layers.clone();
    let sample = too_deep.items[0].clone();
    too_deep.items = (0..65)
        .map(|id| {
            let mut item = sample.clone();
            item.fragment_id = id;
            item.layout_parent = id.checked_sub(1);
            item
        })
        .collect();
    too_deep.total_items = too_deep.items.len();
    assert_eq!(
        too_deep.native_descendant_fragment_bounds_batch(100),
        Err(NativeDescendantBoundsError::InvalidAncestry)
    );
}

#[test]
fn vector_clip_admission_is_reported_independently_of_component_effects() {
    let identities = [SourceIdentity {
        id: SourceId(1),
        path: vec![0],
    }];
    for (value, unsupported) in [("none", false), ("polygon(0 0,10px 0,0 10px)", true)] {
        let snapshot = paint_capture(&[node(&[("clip-path", value)])], &identities);
        let metadata = snapshot.paint_metadata().unwrap();
        assert_eq!(
            metadata.has_unsupported_vector_clips(),
            unsupported,
            "{value}"
        );
        assert_eq!(
            metadata.supports_vector_clip_paint(),
            !unsupported,
            "{value}"
        );
    }
}

#[test]
fn fragmented_polygon_owners_cannot_certify_a_unique_reference_box() {
    use turbo_dom_layout::test_support::literal::{style_nodes, Element, Node};
    use turbo_dom_layout::{build_cascade, Attr};
    let styled = style_nodes(
        &[Node::Element(Element {
            tag: Tag::Html("div".into()),
            attrs: vec![Attr {
                name: "style".into(),
                value: "display:block;column-count:2;column-gap:20px;width:100px;height:40px"
                    .into(),
            }],
            children: vec![Node::Element(Element {
                tag: Tag::Html("div".into()),
                attrs: vec![Attr {
                    name: "style".into(),
                    value:
                        "display:block;height:100px;clip-path:polygon(0 0,100% 0,100% 100%,0 100%)"
                            .into(),
                }],
                children: vec![],
            })],
        })],
        &build_cascade("", "", turbo_dom_layout::style::TokenSet::default()),
    );
    let container = styled[0].as_element().unwrap();
    let single = paint_capture(
        &container.children,
        &[SourceIdentity {
            id: SourceId(2),
            path: vec![0],
        }],
    );
    assert!(single
        .paint_metadata()
        .unwrap()
        .polygon_styles()
        .values()
        .all(|polygon| polygon.point_count() == 4));
    assert_eq!(single.paint_metadata().unwrap().polygon_styles().len(), 1);
    let snapshot = paint_capture(
        &styled,
        &[
            SourceIdentity {
                id: SourceId(1),
                path: vec![0],
            },
            SourceIdentity {
                id: SourceId(2),
                path: vec![0, 0],
            },
        ],
    );
    let metadata = snapshot.paint_metadata().unwrap();
    assert!(!metadata.has_unsupported_vector_clips());
    let polygons = metadata.polygon_styles();
    assert!(
        snapshot.source(SourceId(2)).unwrap().fragment_indices.len() >= 2,
        "expected source fragments: {:?}",
        snapshot.fragments()
    );
    assert!(!polygons.is_empty());
    assert!(polygons.values().all(|polygon| polygon.point_count() == 0));
}
