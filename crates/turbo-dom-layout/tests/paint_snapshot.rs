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
