use turbo_dom_layout::layout_snapshot::{SnapshotInputs, SourceId, SourceIdentity};
use turbo_dom_layout::{
    ComputedStyle, FontRegistry, ImageCtx, NoImages, StyledElement, StyledNode, Tag,
};
use turbo_dom_raster::{
    PaintImages, PreparedPaintScene, SceneSourceError, ScreenshotRect, Viewport,
};

fn box_node(style: &[(&str, &str)], children: Vec<StyledNode>) -> StyledNode {
    StyledNode::Element(StyledElement {
        tag: Tag::Html("div".into()),
        attrs: vec![],
        style: ComputedStyle::from_pairs(
            [("display", "block")]
                .into_iter()
                .chain(style.iter().copied()),
        ),
        children,
        source: None,
    })
}

fn identities(nodes: &[StyledNode], path: &mut Vec<usize>, out: &mut Vec<SourceIdentity>) {
    for (index, node) in nodes.iter().enumerate() {
        path.push(index);
        out.push(SourceIdentity {
            id: SourceId(out.len() as u64 + 1),
            path: path.clone(),
        });
        if let StyledNode::Element(element) = node {
            identities(&element.children, path, out);
        }
        path.pop();
    }
}

fn scene(nodes: &[StyledNode], composed: bool) -> PreparedPaintScene {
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
    let mut ids = Vec::new();
    identities(nodes, &mut Vec::new(), &mut ids);
    if composed {
        PreparedPaintScene::from_composed_styled(
            nodes,
            &ids,
            &[SourceId(1)],
            &inputs,
            PaintImages::new(),
        )
        .unwrap()
    } else {
        PreparedPaintScene::from_styled(nodes, &ids, &inputs, PaintImages::new()).unwrap()
    }
}

const PAGE: Viewport = Viewport {
    width: 100,
    height: 100,
};
fn rgba_at(image: &turbo_dom_raster::DecodedScreenshot, x: usize, y: usize) -> &[u8] {
    let offset = (y * image.width() as usize + x) * 4;
    &image.rgba()[offset..offset + 4]
}

#[test]
fn component_omits_neighbors_and_ancestor_own_paint_but_keeps_full_layout() {
    let nodes = [box_node(
        &[
            ("display", "flex"),
            ("width", "100px"),
            ("height", "30px"),
            ("background-color", "blue"),
        ],
        vec![
            box_node(
                &[
                    ("width", "30px"),
                    ("height", "20px"),
                    ("background-color", "green"),
                ],
                vec![],
            ),
            box_node(
                &[
                    ("width", "20px"),
                    ("height", "20px"),
                    ("background-color", "red"),
                ],
                vec![],
            ),
        ],
    )];
    let scene = scene(&nodes, false);
    let selected = scene
        .select(&scene.source_at_path(&[0, 1]).unwrap())
        .unwrap();
    let image = scene.component_rgba(&selected, PAGE, 1.0).unwrap();
    assert_eq!(rgba_at(&image, 10, 10), [0, 0, 0, 0]);
    assert_eq!(rgba_at(&image, 35, 10), [255, 0, 0, 255]);
    assert_eq!(rgba_at(&image, 70, 10), [0, 0, 0, 0]);
    let anchored = scene
        .component_region(
            &selected,
            PAGE,
            ScreenshotRect {
                x: 30.0,
                y: 0.0,
                width: 20.0,
                height: 20.0,
            },
            1.0,
        )
        .unwrap()
        .unwrap();
    assert_eq!(anchored.bounds.x, 30);
    assert_eq!(rgba_at(&anchored.image, 5, 10), [255, 0, 0, 255]);
}

#[test]
fn retained_ancestor_transform_clip_and_group_opacity_apply_to_selected_paint() {
    let nodes = [box_node(
        &[
            ("width", "20px"),
            ("height", "20px"),
            ("overflow", "hidden"),
            ("transform", "translate(10px, 10px)"),
            ("opacity", "0.5"),
            ("background-color", "blue"),
        ],
        vec![box_node(
            &[
                ("width", "40px"),
                ("height", "40px"),
                ("background-color", "red"),
            ],
            vec![],
        )],
    )];
    let scene = scene(&nodes, false);
    let selected = scene
        .select(&scene.source_at_path(&[0, 0]).unwrap())
        .unwrap();
    let image = scene.component_rgba(&selected, PAGE, 1.0).unwrap();
    assert_eq!(rgba_at(&image, 5, 5), [0, 0, 0, 0]);
    assert_eq!(&rgba_at(&image, 15, 15)[..3], [255, 0, 0]);
    assert!((127..=128).contains(&rgba_at(&image, 15, 15)[3]));
    assert_eq!(rgba_at(&image, 35, 15), [0, 0, 0, 0]);
}

#[test]
fn scene_tokens_reject_foreign_even_when_source_numbers_match() {
    let nodes = [box_node(&[("width", "10px"), ("height", "10px")], vec![])];
    let old = scene(&nodes, false);
    let token = old.source_at_path(&[0]).unwrap();
    let selected = old.select(&token).unwrap();
    let replacement = scene(&nodes, false);
    assert!(matches!(
        replacement.select(&token),
        Err(SceneSourceError::ForeignScene)
    ));
    assert!(matches!(
        replacement.component_rgba(&selected, PAGE, 1.0),
        Err(SceneSourceError::ForeignScene)
    ));
    assert!(matches!(
        old.source(SourceId(999)),
        Err(SceneSourceError::MissingSource(_))
    ));
    drop(replacement);
    old.component_rgba(&selected, PAGE, 1.0).unwrap();
}

#[test]
fn unsupported_nonlocal_effects_fail_closed_with_derived_evidence() {
    for property in [
        "filter",
        "backdrop-filter",
        "mix-blend-mode",
        "mask-image",
        "perspective",
    ] {
        let value = match property {
            "mix-blend-mode" => "multiply",
            "perspective" => "10px",
            "mask-image" => "url(mask)",
            _ => "blur(2px)",
        };
        let nodes = [box_node(
            &[(property, value), ("width", "20px"), ("height", "20px")],
            vec![],
        )];
        let scene = scene(&nodes, false);
        assert_ne!(
            scene
                .layout()
                .paint_metadata()
                .unwrap()
                .unsupported_effects(),
            []
        );
        let selected = scene.select(&scene.source_at_path(&[0]).unwrap()).unwrap();
        assert!(matches!(
            scene.component_rgba(&selected, PAGE, 1.0),
            Err(SceneSourceError::UnknownPaintCapabilities)
        ));
    }
}

#[test]
fn trusted_composed_host_includes_nested_slot_capture_without_raw_root_box() {
    // This is a trusted native composed forest, not serialized shadow HTML.
    let nodes = [box_node(
        &[("width", "30px"), ("height", "30px")],
        vec![box_node(
            &[("display", "contents")],
            vec![box_node(
                &[
                    ("width", "20px"),
                    ("height", "10px"),
                    ("background-color", "red"),
                ],
                vec![],
            )],
        )],
    )];
    let scene = scene(&nodes, true);
    let selected = scene
        .select(&scene.composed_host(SourceId(1)).unwrap())
        .unwrap();
    let image = scene.component_rgba(&selected, PAGE, 1.0).unwrap();
    assert_eq!(rgba_at(&image, 5, 5), [255, 0, 0, 255]);
    assert!(matches!(
        scene.composed_host(SourceId(2)),
        Err(SceneSourceError::NotComposedHost(_))
    ));
}

#[test]
fn multiple_shadow_layers_are_derived_and_retained_not_truncated_to_fragment_first() {
    let nodes = [box_node(
        &[
            ("width", "10px"),
            ("height", "10px"),
            ("box-shadow", "15px 0 red, 30px 0 blue"),
        ],
        vec![],
    )];
    let scene = scene(&nodes, false);
    assert!(scene
        .layout()
        .paint_metadata()
        .unwrap()
        .shadow_layers()
        .values()
        .any(|layers| layers.len() == 2));
    let selected = scene.select(&scene.source_at_path(&[0]).unwrap()).unwrap();
    let image = scene.component_rgba(&selected, PAGE, 1.0).unwrap();
    assert_eq!(rgba_at(&image, 18, 5), [255, 0, 0, 255]);
    assert_eq!(rgba_at(&image, 33, 5), [0, 0, 255, 255]);
}

#[test]
fn legacy_geometry_and_partial_provenance_do_not_mint_component_proof() {
    let nodes = [box_node(
        &[("width", "20px"), ("height", "20px")],
        vec![box_node(&[("width", "10px"), ("height", "10px")], vec![])],
    )];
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
    let ids = [SourceIdentity {
        id: SourceId(1),
        path: vec![0],
    }];
    let legacy = turbo_dom_layout::layout_snapshot::snapshot_styled_tree(
        &nodes,
        &ids,
        &inputs,
        &mut turbo_dom_layout::Diagnostics::default(),
    )
    .unwrap();
    assert!(legacy.paint_metadata().is_none());
    let partial =
        PreparedPaintScene::from_styled(&nodes, &ids, &inputs, PaintImages::new()).unwrap();
    assert!(!partial
        .layout()
        .paint_metadata()
        .unwrap()
        .supports_component_paint());
    let selected = partial
        .select(&partial.source(SourceId(1)).unwrap())
        .unwrap();
    assert!(matches!(
        partial.component_rgba(&selected, PAGE, 1.0),
        Err(SceneSourceError::UnknownPaintCapabilities)
    ));
}

#[test]
fn selected_source_follows_promoted_positioned_descendant_provenance() {
    let nodes = [box_node(
        &[
            ("position", "relative"),
            ("width", "80px"),
            ("height", "80px"),
        ],
        vec![box_node(
            &[("width", "10px"), ("height", "10px")],
            vec![box_node(
                &[
                    ("position", "absolute"),
                    ("left", "30px"),
                    ("top", "20px"),
                    ("width", "10px"),
                    ("height", "10px"),
                    ("background-color", "red"),
                ],
                vec![],
            )],
        )],
    )];
    let scene = scene(&nodes, false);
    let selected = scene
        .select(&scene.source_at_path(&[0, 0]).unwrap())
        .unwrap();
    let image = scene.component_rgba(&selected, PAGE, 1.0).unwrap();
    assert_eq!(rgba_at(&image, 35, 25), [255, 0, 0, 255]);
    let full = scene
        .screenshot(
            100,
            100,
            turbo_dom_layout::Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            },
            1.0,
        )
        .unwrap()
        .rgba()
        .unwrap();
    assert_eq!(image, full);
}

#[test]
fn zero_fragment_sources_are_valid_empty_selections_not_missing_sources() {
    let nodes = [box_node(
        &[("display", "none"), ("background-color", "red")],
        vec![],
    )];
    let scene = scene(&nodes, false);
    let selected = scene.select(&scene.source_at_path(&[0]).unwrap()).unwrap();
    assert_eq!(selected.own_fragment_indices(), &[] as &[usize]);
    let image = scene.component_rgba(&selected, PAGE, 1.0).unwrap();
    assert!(image.rgba().iter().all(|value| *value == 0));
}

#[test]
fn retained_decoded_pixels_survive_caller_mutation_and_scene_drop() {
    let nodes = [box_node(
        &[
            ("width", "10px"),
            ("height", "10px"),
            ("background-image", "url(pixel)"),
        ],
        vec![],
    )];
    let mut pixels = PaintImages::from([(
        "pixel".into(),
        turbo_dom_raster::PaintImage {
            width: 1,
            height: 1,
            rgba: vec![255, 0, 0, 255],
            placeholder: false,
            intrinsic: turbo_dom_layout::image::Intrinsic::new(1, 1, true),
        },
    )]);
    let fonts = FontRegistry::new();
    let resolver = turbo_dom_raster::PaintImageResolver(&pixels);
    let images = ImageCtx {
        resolver: &resolver,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 100.0,
        height: 100.0,
        fonts: &fonts,
        images: &images,
    };
    let ids = [SourceIdentity {
        id: SourceId(1),
        path: vec![0],
    }];
    let scene = PreparedPaintScene::from_styled(&nodes, &ids, &inputs, pixels.clone()).unwrap();
    let snapshot = scene
        .screenshot(
            100,
            100,
            turbo_dom_layout::Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            },
            1.0,
        )
        .unwrap();
    let selection = scene.select(&scene.source_at_path(&[0]).unwrap()).unwrap();
    let selected_before = scene.component_rgba(&selection, PAGE, 1.0).unwrap();
    assert_eq!(rgba_at(&selected_before, 5, 5), [255, 0, 0, 255]);
    pixels.get_mut("pixel").unwrap().rgba = vec![0, 0, 255, 255];
    assert_eq!(
        scene.component_rgba(&selection, PAGE, 1.0).unwrap(),
        selected_before
    );
    let before = snapshot.rgba().unwrap();
    assert_eq!(rgba_at(&before, 5, 5), [255, 0, 0, 255]);
    drop(scene);
    drop(fonts);
    assert_eq!(snapshot.rgba().unwrap(), before);
}

#[test]
fn lossy_transform_functions_cannot_mint_paint_capability() {
    for transform in [
        "perspective(100px) rotateY(30deg)",
        "matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,1,1)",
        "translate3d(1px, 2px, 3px)",
        "rotate(20deg) translate(10px, 0)",
    ] {
        let nodes = [box_node(
            &[
                ("width", "10px"),
                ("height", "10px"),
                ("transform", transform),
            ],
            vec![],
        )];
        let scene = scene(&nodes, false);
        assert!(
            !scene
                .layout()
                .paint_metadata()
                .unwrap()
                .supports_component_paint(),
            "{transform}"
        );
    }
}

#[test]
fn individual_transforms_and_unmodeled_paint_containment_fail_closed() {
    for (property, value) in [
        ("translate", "10px"),
        ("rotate", "30deg"),
        ("scale", "2"),
        ("contain", "paint"),
        ("contain", "strict"),
        ("contain", "content"),
    ] {
        let nodes = [box_node(
            &[("width", "10px"), ("height", "10px"), (property, value)],
            vec![],
        )];
        let scene = scene(&nodes, false);
        assert!(
            !scene
                .layout()
                .paint_metadata()
                .unwrap()
                .supports_component_paint(),
            "{property}: {value}"
        );
    }
}

#[test]
fn unsampled_transition_longhands_do_not_evade_effect_evidence() {
    for (property, value) in [
        ("transition-property", "opacity"),
        ("transition-duration", "1s"),
        ("transition-delay", "1s"),
    ] {
        let nodes = [box_node(
            &[("width", "10px"), ("height", "10px"), (property, value)],
            vec![],
        )];
        let scene = scene(&nodes, false);
        assert!(
            !scene
                .layout()
                .paint_metadata()
                .unwrap()
                .supports_component_paint(),
            "{property}: {value}"
        );
    }
}

#[test]
fn malformed_empty_decoded_pixels_are_rejected_before_paint() {
    let nodes = [box_node(&[("width", "10px"), ("height", "10px")], vec![])];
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
    let ids = [SourceIdentity {
        id: SourceId(1),
        path: vec![0],
    }];
    for (width, height) in [(1, 1), (0, 1), (1, 0)] {
        let layout = turbo_dom_layout::layout_snapshot::snapshot_styled_tree(
            &nodes,
            &ids,
            &inputs,
            &mut turbo_dom_layout::Diagnostics::default(),
        )
        .unwrap();
        let pixels = PaintImages::from([(
            "invalid".into(),
            turbo_dom_raster::PaintImage {
                width,
                height,
                rgba: vec![],
                placeholder: false,
                intrinsic: turbo_dom_layout::image::Intrinsic::new(1, 1, true),
            },
        )]);
        assert!(
            PreparedPaintScene::new(
                layout,
                turbo_dom_raster::PaintSceneResources {
                    images: pixels,
                    ..Default::default()
                }
            )
            .is_err(),
            "{width}x{height}"
        );
    }
    for placeholder in [false, true] {
        let layout = turbo_dom_layout::layout_snapshot::snapshot_styled_tree(
            &nodes,
            &ids,
            &inputs,
            &mut turbo_dom_layout::Diagnostics::default(),
        )
        .unwrap();
        let pixels = PaintImages::from([(
            "size-only".into(),
            turbo_dom_raster::PaintImage {
                width: 0,
                height: 0,
                rgba: vec![],
                placeholder,
                intrinsic: turbo_dom_layout::image::Intrinsic::new(10, 20, true),
            },
        )]);
        PreparedPaintScene::new(
            layout,
            turbo_dom_raster::PaintSceneResources {
                images: pixels,
                ..Default::default()
            },
        )
        .unwrap();
    }
}

#[test]
fn extreme_decoded_dimensions_are_errors_without_arithmetic_overflow() {
    let nodes = [box_node(&[("width", "10px"), ("height", "10px")], vec![])];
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
    let ids = [SourceIdentity {
        id: SourceId(1),
        path: vec![0],
    }];
    let layout = turbo_dom_layout::layout_snapshot::snapshot_styled_tree(
        &nodes,
        &ids,
        &inputs,
        &mut turbo_dom_layout::Diagnostics::default(),
    )
    .unwrap();
    let pixels = PaintImages::from([(
        "oversized".into(),
        turbo_dom_raster::PaintImage {
            width: u32::MAX,
            height: u32::MAX,
            rgba: vec![1],
            placeholder: false,
            intrinsic: turbo_dom_layout::image::Intrinsic::new(1, 1, true),
        },
    )]);
    assert!(PreparedPaintScene::new(
        layout,
        turbo_dom_raster::PaintSceneResources {
            images: pixels,
            ..Default::default()
        }
    )
    .is_err());
}

#[test]
fn html_preparation_mints_complete_sources_from_actual_styled_document() {
    let scene = PreparedPaintScene::from_html(
        "<body style='margin:0'><div style='width:10px;height:10px;background:red'></div></body>",
        "",
        PAGE,
        &turbo_dom_raster::ImageAssets::new(),
        &turbo_dom_raster::ScreenshotOptions::default(),
    )
    .unwrap();
    assert!(scene
        .layout()
        .paint_metadata()
        .unwrap()
        .supports_component_paint());
    let root = scene.source_at_path(&[0]).unwrap();
    let selection = scene.select(&root).unwrap();
    let image = scene.component_rgba(&selection, PAGE, 1.0).unwrap();
    assert_eq!(rgba_at(&image, 5, 5), [255, 0, 0, 255]);
}

#[test]
fn certified_single_2d_transforms_match_full_native_scene_pixels() {
    for transform in [
        "translate(10px,20px)",
        "translateX(10%)",
        "translateY(1em)",
        "rotate(20deg)",
        "rotateZ(0.1turn)",
        "scale(1.5)",
        "scaleX(2)",
        "scaleY(2)",
        "skewX(10deg)",
        "skewY(10deg)",
        "matrix(1,0,0,1,20,20)",
    ] {
        let nodes = [box_node(
            &[
                ("width", "10px"),
                ("height", "10px"),
                ("background-color", "red"),
                ("transform", transform),
            ],
            vec![],
        )];
        let scene = scene(&nodes, false);
        assert!(
            scene
                .layout()
                .paint_metadata()
                .unwrap()
                .supports_component_paint(),
            "{transform}"
        );
        let selection = scene.select(&scene.source_at_path(&[0]).unwrap()).unwrap();
        let component = scene.component_rgba(&selection, PAGE, 1.0).unwrap();
        let full = scene
            .screenshot(
                100,
                100,
                turbo_dom_layout::Rgba {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 0,
                },
                1.0,
            )
            .unwrap()
            .rgba()
            .unwrap();
        assert_eq!(component, full, "{transform}");
    }
}

#[test]
fn captured_inline_native_geometry_unknown_is_not_upgraded_for_an_unrelated_source() {
    let scene = PreparedPaintScene::from_html("<body><div><span style='vertical-align:top'>x</span></div><div style='width:10px;height:10px;background:red'></div></body>", "", PAGE,
        &turbo_dom_raster::ImageAssets::new(), &turbo_dom_raster::ScreenshotOptions::default()).unwrap();
    let flagged = scene
        .layout()
        .sources()
        .iter()
        .find(|source| {
            scene
                .layout()
                .unsupported_inline_geometry(source.id)
                .is_some()
        })
        .unwrap()
        .id;
    assert!(scene
        .layout()
        .unsupported_inline_geometry(flagged)
        .is_some());
    let selection = scene
        .select(&scene.source_at_path(&[0, 1, 1]).unwrap())
        .unwrap();
    assert!(
        matches!(scene.component_rgba(&selection, PAGE, 1.0), Err(SceneSourceError::UnsupportedNativeGeometry(id)) if id == flagged)
    );
    scene
        .screenshot(
            100,
            100,
            turbo_dom_layout::Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            },
            1.0,
        )
        .unwrap()
        .rgba()
        .unwrap();
}

#[test]
fn captured_svg_native_geometry_unknown_remains_typed_and_global() {
    let mut svg = box_node(
        &[("width", "20px"), ("height", "20px")],
        vec![box_node(&[("width", "10px"), ("height", "10px")], vec![])],
    );
    if let StyledNode::Element(element) = &mut svg {
        element.tag = Tag::Html("svg".into());
    }
    let forest = [
        svg,
        box_node(&[("width", "10px"), ("height", "10px")], vec![]),
    ];
    let mut ids = Vec::new();
    identities(&forest, &mut Vec::new(), &mut ids);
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
    let snapshot = turbo_dom_layout::layout_snapshot::snapshot_html_styled_tree_with_svg_viewports(
        &forest,
        &ids,
        &[SourceId(1)],
        1.0,
        &inputs,
        &mut turbo_dom_layout::Diagnostics::default(),
    )
    .unwrap();
    assert!(snapshot.unsupported_svg_source_geometry(SourceId(2)));
    let scene = PreparedPaintScene::new(snapshot, turbo_dom_raster::PaintSceneResources::default())
        .unwrap();
    let selection = scene.select(&scene.source_at_path(&[1]).unwrap()).unwrap();
    assert!(matches!(
        scene.component_rgba(&selection, PAGE, 1.0),
        Err(SceneSourceError::UnsupportedNativeGeometry(SourceId(2)))
    ));
}

#[test]
fn scene_html_rejects_masks_instead_of_discarding_them_and_accepts_empty_inverse() {
    let html =
        "<body style='margin:0'><div style='width:10px;height:10px;background:red'></div></body>";
    let masks = [turbo_dom_raster::ScreenshotMask::new(ScreenshotRect {
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 10.0,
    })];
    let mut options = turbo_dom_raster::ScreenshotOptions::default();
    options.masks = &masks;
    let rejected = PreparedPaintScene::from_html(
        html,
        "",
        PAGE,
        &turbo_dom_raster::ImageAssets::new(),
        &options,
    );
    assert!(matches!(
        rejected,
        Err(SceneSourceError::UnsupportedCaptureOption("masks"))
    ));
    let legacy = turbo_dom_raster::PreparedScreenshot::new(
        html,
        "",
        PAGE,
        &turbo_dom_raster::ImageAssets::new(),
        &options,
    )
    .rgba()
    .unwrap();
    assert_eq!(rgba_at(&legacy, 5, 5), [255, 0, 255, 255]);
    options.masks = &[];
    let scene = PreparedPaintScene::from_html(
        html,
        "",
        PAGE,
        &turbo_dom_raster::ImageAssets::new(),
        &options,
    )
    .unwrap();
    let image = scene
        .component_rgba(
            &scene.select(&scene.source_at_path(&[0]).unwrap()).unwrap(),
            PAGE,
            1.0,
        )
        .unwrap();
    assert_eq!(rgba_at(&image, 5, 5), [255, 0, 0, 255]);
}

#[test]
fn public_scene_errors_report_actionable_context_through_std_error() {
    let nodes = [box_node(&[("width", "10px"), ("height", "10px")], vec![])];
    let captured = scene(&nodes, false);
    let other = scene(&nodes, false);
    let token = captured.source_at_path(&[0]).unwrap();
    let selection = captured.select(&token).unwrap();
    let unsupported = scene(&[box_node(&[("filter", "blur(2px)")], vec![])], false);
    let unsupported_selection = unsupported
        .select(&unsupported.source_at_path(&[0]).unwrap())
        .unwrap();
    let native_unknown = PreparedPaintScene::from_html(
        "<span style='vertical-align:top'>x</span>",
        "",
        PAGE,
        &turbo_dom_raster::ImageAssets::new(),
        &turbo_dom_raster::ScreenshotOptions::default(),
    )
    .unwrap();
    let native_selection = native_unknown
        .select(&native_unknown.source_at_path(&[0]).unwrap())
        .unwrap();
    let masks = [turbo_dom_raster::ScreenshotMask::new(ScreenshotRect {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    })];
    let mut masked = turbo_dom_raster::ScreenshotOptions::default();
    masked.masks = &masks;
    assert!(unsupported
        .component_alpha_coverage(&unsupported_selection, PAGE, 1.0)
        .is_err());
    assert!(native_unknown
        .component_alpha_coverage(&native_selection, PAGE, 1.0)
        .is_err());
    let errors = [
        (
            other.select(&token).err().unwrap(),
            "different immutable scene",
        ),
        (captured.source_at_path(&[42]).err().unwrap(), "[42]"),
        (
            captured.composed_host(SourceId(1)).err().unwrap(),
            "composed host",
        ),
        (captured.source(SourceId(999)).err().unwrap(), "999"),
        (
            unsupported
                .component_rgba(&unsupported_selection, PAGE, 1.0)
                .err()
                .unwrap(),
            "unknown or unsupported",
        ),
        (
            native_unknown
                .component_rgba(&native_selection, PAGE, 1.0)
                .err()
                .unwrap(),
            "native geometry",
        ),
        (
            captured
                .component_rgba(&selection, PAGE, f64::NAN)
                .err()
                .unwrap(),
            "device scale",
        ),
        (
            PreparedPaintScene::from_html(
                "<div style='transform:translate(1px,0)'><div style='position:fixed'>x</div></div>",
                "",
                PAGE,
                &turbo_dom_raster::ImageAssets::new(),
                &turbo_dom_raster::ScreenshotOptions::default(),
            )
            .err()
            .unwrap(),
            "fixed descendants",
        ),
        (
            PreparedPaintScene::from_html(
                "",
                "",
                PAGE,
                &turbo_dom_raster::ImageAssets::new(),
                &masked,
            )
            .err()
            .unwrap(),
            "masks",
        ),
    ];
    for (error, hint) in errors {
        let reported: &dyn std::error::Error = &error;
        assert!(reported.to_string().contains(hint));
        assert!(reported.source().is_none());
    }
}

#[test]
fn trusted_composed_host_registration_rejects_text_and_missing_sources() {
    let forest = [box_node(
        &[("width", "20px"), ("height", "20px")],
        vec![StyledNode::Text("x".into())],
    )];
    let mut ids = Vec::new();
    identities(&forest, &mut Vec::new(), &mut ids);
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
    let captured =
        PreparedPaintScene::from_styled(&forest, &ids, &inputs, PaintImages::new()).unwrap();
    assert_eq!(
        captured.layout().source(SourceId(2)).unwrap().kind,
        turbo_dom_layout::layout_snapshot::SourceKind::Text
    );
    assert!(captured.layout().source(SourceId(999)).is_none());
    for invalid in [SourceId(2), SourceId(999)] {
        let result = PreparedPaintScene::from_composed_styled(
            &forest,
            &ids,
            &[invalid],
            &inputs,
            PaintImages::new(),
        );
        assert!(result.err().unwrap().contains("not a captured element"));
    }
}

#[test]
fn component_region_empty_intersection_preserves_global_admission() {
    let captured = scene(
        &[box_node(&[("width", "20px"), ("height", "20px")], vec![])],
        false,
    );
    let selection = captured
        .select(&captured.source_at_path(&[0]).unwrap())
        .unwrap();
    let outside = ScreenshotRect {
        x: 200.0,
        y: 200.0,
        width: 10.0,
        height: 10.0,
    };
    assert!(captured
        .component_region(&selection, PAGE, outside, 1.0)
        .unwrap()
        .is_none());
    let unknown = scene(&[box_node(&[("filter", "blur(2px)")], vec![])], false);
    let selection = unknown
        .select(&unknown.source_at_path(&[0]).unwrap())
        .unwrap();
    assert!(matches!(
        unknown.component_region(&selection, PAGE, outside, 1.0),
        Err(SceneSourceError::UnknownPaintCapabilities)
    ));
}

#[test]
fn percentage_parent_fonts_preserve_descendant_shadow_geometry() {
    for (relative, absolute, pixels) in [
        ("200%", "32px", 32),
        ("150%", "24px", 24),
        ("50%", "8px", 8),
        ("100%", "16px", 16),
    ] {
        let capture = |font| {
            scene(
                &[box_node(
                    &[("font-size", font)],
                    vec![box_node(
                        &[
                            ("width", "10px"),
                            ("height", "10px"),
                            ("background", "black"),
                            ("box-shadow", "1em 1em red, 2em 2em blue"),
                        ],
                        vec![],
                    )],
                )],
                false,
            )
        };
        let expected = capture(absolute);
        let actual = capture(relative);
        let expected_pixels = expected
            .screenshot(
                100,
                100,
                turbo_dom_layout::Rgba {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                },
                1.0,
            )
            .unwrap()
            .rgba()
            .unwrap();
        assert_eq!(
            rgba_at(&expected_pixels, 2 * pixels + 2, 2 * pixels + 2),
            [0, 0, 255, 255]
        );
        let actual_pixels = actual
            .screenshot(
                100,
                100,
                turbo_dom_layout::Rgba {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                },
                1.0,
            )
            .unwrap()
            .rgba()
            .unwrap();
        assert_eq!(
            actual_pixels
                .rgba()
                .iter()
                .zip(expected_pixels.rgba())
                .position(|(actual, expected)| actual != expected),
            None,
            "font {relative} must match {absolute}"
        );
        let expected_selection = expected
            .select(&expected.source(SourceId(2)).unwrap())
            .unwrap();
        let actual_selection = actual.select(&actual.source(SourceId(2)).unwrap()).unwrap();
        assert_eq!(
            actual.component_rgba(&actual_selection, PAGE, 1.0).unwrap(),
            expected
                .component_rgba(&expected_selection, PAGE, 1.0)
                .unwrap(),
            "selected font {relative}"
        );
    }
}

#[test]
fn pixel_counterfactual_compares_painted_and_occluded_samples() {
    let nodes = [box_node(
        &[
            ("position", "relative"),
            ("width", "60px"),
            ("height", "40px"),
            ("background-color", "blue"),
        ],
        vec![
            box_node(
                &[
                    ("position", "absolute"),
                    ("left", "0px"),
                    ("top", "0px"),
                    ("width", "30px"),
                    ("height", "30px"),
                    ("background-color", "red"),
                ],
                vec![],
            ),
            box_node(
                &[
                    ("position", "absolute"),
                    ("left", "0px"),
                    ("top", "0px"),
                    ("width", "20px"),
                    ("height", "30px"),
                    ("background-color", "black"),
                ],
                vec![],
            ),
        ],
    )];
    let scene = scene(&nodes, false);
    let selected = scene.select(&scene.source(SourceId(2)).unwrap()).unwrap();
    let result = scene
        .component_pixel_differences(&selected, PAGE, 1.0, &[[5, 5], [25, 5]])
        .unwrap();
    assert_eq!(result[0].full, [0, 0, 0, 255]);
    assert_eq!(result[0].full, result[0].without_selected);
    assert_eq!(result[1].full, [255, 0, 0, 255]);
    assert_eq!(result[1].without_selected, [0, 0, 255, 255]);
    let summary = scene
        .component_pixel_difference_summary(&selected, PAGE, 1.0)
        .unwrap();
    assert_eq!(summary.device_size, [100, 100]);
    assert_eq!(summary.changed_pixels, 300);
    let scaled = scene
        .component_pixel_difference_summary(&selected, PAGE, 2.0)
        .unwrap();
    assert_eq!(scaled.changed_pixels, 1200);
    assert_eq!(
        scaled.changed_bounds,
        Some(turbo_dom_raster::DevicePixelRect {
            x: 40,
            y: 0,
            width: 20,
            height: 60
        })
    );
    assert_eq!(
        summary.changed_bounds,
        Some(turbo_dom_raster::DevicePixelRect {
            x: 20,
            y: 0,
            width: 10,
            height: 30
        })
    );
    assert!(scene
        .component_pixel_difference_summary(
            &selected,
            Viewport {
                width: 1024,
                height: 1024
            },
            1.0
        )
        .is_err());
    assert!(scene
        .component_pixel_differences(&selected, PAGE, 1.0, &[[100, 0]])
        .is_err());
    assert!(scene
        .component_pixel_differences(
            &selected,
            Viewport {
                width: 1024,
                height: 1024
            },
            1.0,
            &[[0, 0]]
        )
        .is_err());
    assert!(scene
        .component_pixel_differences(&selected, PAGE, 1.0, &vec![[0, 0]; 1025])
        .is_err());
}

#[test]
fn full_pixel_counterfactual_zero_difference_is_not_visibility_proof() {
    let nodes = [box_node(
        &[
            ("position", "relative"),
            ("width", "30px"),
            ("height", "30px"),
            ("background-color", "blue"),
        ],
        vec![
            box_node(
                &[
                    ("position", "absolute"),
                    ("width", "30px"),
                    ("height", "30px"),
                    ("background-color", "red"),
                ],
                vec![],
            ),
            box_node(
                &[
                    ("position", "absolute"),
                    ("width", "30px"),
                    ("height", "30px"),
                    ("background-color", "black"),
                ],
                vec![],
            ),
        ],
    )];
    let covered_scene = scene(&nodes, false);
    let selected = covered_scene
        .select(&covered_scene.source(SourceId(2)).unwrap())
        .unwrap();
    let coverage = covered_scene
        .component_alpha_coverage(&selected, PAGE, 1.0)
        .unwrap();
    assert_eq!(
        (coverage.nonzero_pixels, coverage.opaque_pixels),
        (900, 900)
    );
    let summary = covered_scene
        .component_pixel_difference_summary(&selected, PAGE, 1.0)
        .unwrap();
    assert_eq!(summary.changed_pixels, 0);
    assert_eq!(summary.changed_bounds, None);
    let same_color = [box_node(
        &[
            ("position", "relative"),
            ("width", "30px"),
            ("height", "30px"),
            ("background-color", "red"),
        ],
        vec![box_node(
            &[
                ("position", "absolute"),
                ("width", "30px"),
                ("height", "30px"),
                ("background-color", "red"),
            ],
            vec![],
        )],
    )];
    let scene = scene(&same_color, false);
    let selected = scene.select(&scene.source(SourceId(2)).unwrap()).unwrap();
    let summary = scene
        .component_pixel_difference_summary(&selected, PAGE, 1.0)
        .unwrap();
    assert_eq!(summary.changed_pixels, 0);
    assert_eq!(summary.changed_bounds, None);
    let coverage = scene
        .component_alpha_coverage(&selected, PAGE, 1.0)
        .unwrap();
    assert_eq!(
        (coverage.nonzero_pixels, coverage.opaque_pixels),
        (900, 900)
    );
    let at_limit = scene
        .component_pixel_difference_summary(
            &selected,
            Viewport {
                width: 512,
                height: 512,
            },
            1.0,
        )
        .unwrap();
    assert_eq!(at_limit.device_size, [512, 512]);
    assert!(scene
        .component_pixel_difference_summary(
            &selected,
            Viewport {
                width: 513,
                height: 512
            },
            1.0
        )
        .is_err());
}

#[test]
fn pixel_counterfactual_preserves_group_clip_transform_and_overlap() {
    let nodes = [box_node(
        &[
            ("position", "relative"),
            ("width", "30px"),
            ("height", "30px"),
            ("opacity", "0.5"),
            ("overflow", "hidden"),
            ("transform", "translate(5px,0px)"),
        ],
        vec![
            box_node(
                &[
                    ("position", "absolute"),
                    ("left", "0px"),
                    ("top", "0px"),
                    ("width", "60px"),
                    ("height", "30px"),
                    ("background-color", "red"),
                ],
                vec![],
            ),
            box_node(
                &[
                    ("position", "absolute"),
                    ("left", "0px"),
                    ("top", "0px"),
                    ("width", "20px"),
                    ("height", "30px"),
                    ("background-color", "black"),
                ],
                vec![],
            ),
        ],
    )];
    let scene = scene(&nodes, false);
    let selected = scene.select(&scene.source(SourceId(2)).unwrap()).unwrap();
    let result = scene
        .component_pixel_differences(&selected, PAGE, 1.0, &[[10, 5], [30, 5], [40, 5]])
        .unwrap();
    assert_eq!(result[0].full, [0, 0, 0, 128]);
    assert_eq!(result[0].full, result[0].without_selected);
    assert_eq!(result[1].full, [128, 0, 0, 128]);
    assert_eq!(result[1].without_selected, [0, 0, 0, 0]);
    assert_eq!(result[2].full, [0, 0, 0, 0]);
    assert_eq!(result[2].full, result[2].without_selected);
}

#[test]
fn alpha_coverage_matches_fresh_chrome_transparent_pixels() {
    use sha2::{Digest, Sha256};
    let control: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/component_scene/alpha-coverage-chrome158.json"
    ))
    .unwrap();
    assert_eq!(control["version"], "158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(control["deviceScaleFactor"], 1);
    assert_eq!(
        control["viewport"],
        serde_json::json!({"width":100,"height":100})
    );
    assert_eq!(control["cases"].as_array().unwrap().len(), 3);
    assert_eq!(
        control["sourceSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/layer-alpha-coverage-chrome-control.mjs"
            ))
        )
    );
    for case in control["cases"].as_array().unwrap() {
        let pairs = |key: &str| {
            case[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|pair| (pair[0].as_str().unwrap(), pair[1].as_str().unwrap()))
                .collect::<Vec<_>>()
        };
        let nodes = [box_node(
            &pairs("root"),
            vec![box_node(&pairs("child"), vec![])],
        )];
        let scene = scene(&nodes, false);
        let selection = scene.select(&scene.source(SourceId(2)).unwrap()).unwrap();
        let actual = scene
            .component_alpha_coverage(&selection, PAGE, 1.0)
            .unwrap();
        let png: Vec<u8> = case["png"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_u64().unwrap() as u8)
            .collect();
        assert_eq!(case["pngSha256"], format!("{:x}", Sha256::digest(&png)));
        let chrome = tiny_skia::Pixmap::decode_png(&png).unwrap();
        let mut count = 0u64;
        let mut opaque = 0u64;
        let mut sum = 0u64;
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (100, 100, 0, 0);
        for (index, pixel) in chrome.pixels().iter().enumerate() {
            let alpha = pixel.alpha();
            sum += u64::from(alpha);
            opaque += u64::from(alpha == 255);
            if alpha != 0 {
                count += 1;
                let x = index as u32 % 100;
                let y = index as u32 / 100;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x + 1);
                max_y = max_y.max(y + 1);
            }
        }
        assert_eq!(
            (
                actual.nonzero_pixels,
                actual.opaque_pixels,
                actual.alpha_sum
            ),
            (count, opaque, sum),
            "{}",
            case["name"]
        );
        assert_eq!(actual.device_size, [100, 100]);
        assert_eq!(
            actual.nonzero_bounds,
            count
                .checked_sub(1)
                .map(|_| turbo_dom_raster::DevicePixelRect {
                    x: min_x,
                    y: min_y,
                    width: max_x - min_x,
                    height: max_y - min_y
                })
        );
        let scaled = scene
            .component_alpha_coverage(&selection, PAGE, 2.0)
            .unwrap();
        assert_eq!(scaled.nonzero_pixels, actual.nonzero_pixels * 4);
        assert_eq!(scaled.alpha_sum, actual.alpha_sum * 4);
        assert!(scene
            .component_alpha_coverage(
                &selection,
                Viewport {
                    width: 513,
                    height: 512
                },
                1.0
            )
            .is_err());
        assert!(scene
            .component_alpha_coverage(&selection, PAGE, f64::NAN)
            .is_err());
        let replacement = foreign_scene_for_coverage();
        assert!(matches!(
            replacement.component_alpha_coverage(&selection, PAGE, 1.0),
            Err(SceneSourceError::ForeignScene)
        ));
    }
}

fn foreign_scene_for_coverage() -> PreparedPaintScene {
    scene(
        &[box_node(&[("width", "10px"), ("height", "10px")], vec![])],
        false,
    )
}

#[test]
fn opaque_overwrite_uses_native_dispatch_and_fresh_chrome_pixels() {
    use sha2::{Digest, Sha256};
    let control: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/component_scene/opaque-occlusion-chrome158.json"
    ))
    .unwrap();
    assert_eq!(control["version"], "158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(control["deviceScaleFactor"], 1);
    assert_eq!(
        control["viewport"],
        serde_json::json!({"width":100,"height":100})
    );
    assert_eq!(
        control["sourceSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/layer-opaque-occlusion-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(control["cases"].as_array().unwrap().len(), 3);
    for case in control["cases"].as_array().unwrap() {
        let pairs = |key: &str| {
            case[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (p[0].as_str().unwrap(), p[1].as_str().unwrap()))
                .collect::<Vec<_>>()
        };
        let mut children = vec![box_node(&pairs("selected"), vec![])];
        if !case["cover"].is_null() {
            children.push(box_node(&pairs("cover"), vec![]));
        }
        let captured = scene(&[box_node(&pairs("root"), children)], false);
        let selected = captured
            .select(&captured.source(SourceId(2)).unwrap())
            .unwrap();
        let points: Vec<[u32; 2]> = case["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| [p[0].as_u64().unwrap() as u32, p[1].as_u64().unwrap() as u32])
            .collect();
        let proof = captured
            .component_opaque_occlusion_samples(&selected, PAGE, 1.0, &points)
            .unwrap();
        assert_eq!(proof.selected_source_id, SourceId(2));
        assert_eq!(
            proof.selected_own_fragments,
            selected.own_fragment_indices()
        );
        assert_eq!(proof.samples.len(), 3);
        for (key, hash_key) in [("full", "fullSha256"), ("without", "withoutSha256")] {
            let png: Vec<u8> = case[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap() as u8)
                .collect();
            assert_eq!(case[hash_key], format!("{:x}", Sha256::digest(&png)));
            let chrome = tiny_skia::Pixmap::decode_png(&png).unwrap();
            for sample in &proof.samples {
                let c = chrome
                    .pixel(sample.device_xy[0], sample.device_xy[1])
                    .unwrap();
                assert_eq!(
                    if key == "full" {
                        sample.full
                    } else {
                        sample.without_selected
                    },
                    [c.red(), c.green(), c.blue(), c.alpha()],
                    "{} {key}",
                    case["name"]
                );
            }
        }
        let last_selected = proof
            .own_paint_order
            .iter()
            .rposition(|i| selected.own_fragment_indices().contains(i))
            .unwrap();
        for (index, sample) in proof.samples.iter().enumerate() {
            assert_eq!(
                sample.opaque_later_cover.is_some(),
                case["covered"][index].as_bool().unwrap(),
                "{} sample{index}",
                case["name"]
            );
            if let Some(cover) = &sample.opaque_later_cover {
                assert_eq!(cover.source_id, Some(SourceId(3)));
                assert_eq!(cover.premultiplied_rgba, [0, 0, 0, 255]);
                assert_eq!(sample.full, sample.without_selected);
                assert_eq!(sample.selected_alpha, 255);
                assert!(
                    proof
                        .own_paint_order
                        .iter()
                        .position(|i| *i == cover.fragment_index)
                        .unwrap()
                        > last_selected
                );
                assert_eq!(
                    captured.layout().fragments()[cover.fragment_index].source_id,
                    cover.source_id
                );
            }
        }
        if case["name"] == "same-color-uncovered" {
            assert_eq!(proof.samples[0].selected_alpha, 255);
            assert_eq!(proof.samples[0].full, proof.samples[0].without_selected);
            assert!(proof.samples[0].opaque_later_cover.is_none());
        }
        if case["name"] == "earlier-z-cover" {
            let cover = captured
                .layout()
                .source(SourceId(3))
                .unwrap()
                .fragment_indices[0];
            assert!(
                proof
                    .own_paint_order
                    .iter()
                    .position(|i| *i == cover)
                    .unwrap()
                    < last_selected
            );
        }
        let scaled = captured
            .component_opaque_occlusion_samples(
                &selected,
                PAGE,
                2.0,
                &[[10, 10], [50, 10], [90, 10]],
            )
            .unwrap();
        assert_eq!(scaled.device_size, [200, 200]);
        assert_eq!(
            scaled
                .samples
                .iter()
                .map(|p| p.opaque_later_cover.is_some())
                .collect::<Vec<_>>(),
            proof
                .samples
                .iter()
                .map(|p| p.opaque_later_cover.is_some())
                .collect::<Vec<_>>()
        );
        assert!(captured
            .component_opaque_occlusion_samples(&selected, PAGE, 1.0, &[[100, 0]])
            .is_err());
        assert!(captured
            .component_opaque_occlusion_samples(&selected, PAGE, 1.0, &vec![[0, 0]; 129])
            .is_err());
        assert!(captured
            .component_opaque_occlusion_samples(
                &selected,
                Viewport {
                    width: 257,
                    height: 256
                },
                1.0,
                &[]
            )
            .is_err());
        assert!(captured
            .component_opaque_occlusion_samples(&selected, PAGE, f64::NAN, &[])
            .is_err());
        assert!(matches!(
            foreign_scene_for_coverage().component_opaque_occlusion_samples(
                &selected,
                PAGE,
                1.0,
                &[]
            ),
            Err(SceneSourceError::ForeignScene)
        ));
    }
}

#[test]
fn opaque_overwrite_refuses_effects_and_translucent_paint() {
    for extra in [
        ("opacity", "0.5"),
        ("opacity", "0"),
        ("overflow", "hidden"),
        ("transform", "scale(2)"),
        ("border-radius", "5px"),
        ("border", "1px solid black"),
        ("box-shadow", "1px 1px red"),
        ("background-image", "linear-gradient(red,blue)"),
        ("background-color", "rgba(255,0,0,0.5)"),
    ] {
        let captured = scene(
            &[box_node(
                &[("width", "30px"), ("height", "30px"), extra],
                vec![],
            )],
            false,
        );
        let selected = captured
            .select(&captured.source(SourceId(1)).unwrap())
            .unwrap();
        assert!(
            captured
                .component_opaque_occlusion_samples(&selected, PAGE, 1.0, &[[5, 5]])
                .is_err(),
            "{extra:?}"
        );
    }
    let captured = scene(
        &[box_node(
            &[("width", "30px"), ("height", "30px")],
            (0..32)
                .map(|_| box_node(&[("width", "1px"), ("height", "1px")], vec![]))
                .collect(),
        )],
        false,
    );
    let selected = captured
        .select(&captured.source(SourceId(1)).unwrap())
        .unwrap();
    assert!(captured
        .component_opaque_occlusion_samples(&selected, PAGE, 1.0, &[])
        .is_err());
}

#[test]
fn opaque_overwrite_witness_is_not_a_final_pixel_owner() {
    let rect = |left, color| {
        box_node(
            &[
                ("position", "absolute"),
                ("left", left),
                ("top", "0px"),
                ("width", "20px"),
                ("height", "20px"),
                ("background-color", color),
            ],
            vec![],
        )
    };
    let captured = scene(
        &[box_node(
            &[
                ("position", "relative"),
                ("width", "60px"),
                ("height", "40px"),
            ],
            vec![
                rect("0px", "red"),
                rect("0px", "black"),
                rect("0.5px", "lime"),
            ],
        )],
        false,
    );
    let selected = captured
        .select(&captured.source(SourceId(2)).unwrap())
        .unwrap();
    let proof = captured
        .component_opaque_occlusion_samples(&selected, PAGE, 1.5, &[[0, 5]])
        .unwrap();
    let sample = &proof.samples[0];
    let witness = sample.opaque_later_cover.as_ref().unwrap();
    assert_eq!(witness.source_id, Some(SourceId(3)));
    assert_eq!(witness.premultiplied_rgba, [0, 0, 0, 255]);
    assert_ne!(sample.full, witness.premultiplied_rgba);
    assert_eq!(sample.full, sample.without_selected);
    assert_eq!(sample.full[3], 255);
}

#[test]
fn clipped_affine_overwrite_matches_actual_chrome() {
    use sha2::{Digest, Sha256};
    use turbo_dom_raster::SceneOpaqueOcclusionProfile;
    let control: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/component_scene/clipped-occlusion-chrome158.json"
    ))
    .unwrap();
    assert_eq!(control["version"], "158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(control["deviceScaleFactor"], 1);
    assert_eq!(
        control["viewport"],
        serde_json::json!({"width":100,"height":100})
    );
    assert_eq!(
        control["sourceSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/layer-clipped-occlusion-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(control["cases"].as_array().unwrap().len(), 4);
    for case in control["cases"].as_array().unwrap() {
        let pairs = |key: &str| {
            case[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (p[0].as_str().unwrap(), p[1].as_str().unwrap()))
                .collect::<Vec<_>>()
        };
        let nested = case["nested"].as_bool().unwrap();
        let children = if nested {
            vec![box_node(
                &[
                    ("width", "80px"),
                    ("height", "80px"),
                    ("background-color", "black"),
                ],
                vec![],
            )]
        } else {
            vec![]
        };
        let captured = scene(
            &[box_node(
                &pairs("root"),
                vec![
                    box_node(&pairs("selected"), vec![]),
                    box_node(&pairs("cover"), children),
                ],
            )],
            false,
        );
        let selection = captured
            .select(&captured.source(SourceId(2)).unwrap())
            .unwrap();
        let points: Vec<[u32; 2]> = case["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| [p[0].as_u64().unwrap() as u32, p[1].as_u64().unwrap() as u32])
            .collect();
        let proof = captured
            .component_clipped_affine_opaque_occlusion_samples(&selection, PAGE, 1.0, &points)
            .unwrap();
        assert_eq!(
            proof.profile,
            SceneOpaqueOcclusionProfile::ClippedAffineSolidBoxes
        );
        assert!(captured
            .component_opaque_occlusion_samples(&selection, PAGE, 1.0, &points)
            .is_err());
        assert_eq!(proof.samples.len(), 4);
        for (key, hash_key) in [("full", "fullSha256"), ("without", "withoutSha256")] {
            let png: Vec<u8> = case[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap() as u8)
                .collect();
            assert_eq!(case[hash_key], format!("{:x}", Sha256::digest(&png)));
            let chrome = tiny_skia::Pixmap::decode_png(&png).unwrap();
            for (index, sample) in proof.samples.iter().enumerate() {
                let c = chrome
                    .pixel(sample.device_xy[0], sample.device_xy[1])
                    .unwrap();
                let expected = [c.red(), c.green(), c.blue(), c.alpha()];
                assert_eq!(
                    if key == "full" {
                        sample.full
                    } else {
                        sample.without_selected
                    },
                    expected,
                    "{} {key} {index}",
                    case["name"]
                );
                if key == "full" {
                    assert_eq!(
                        expected == [0, 0, 0, 255],
                        case["covered"][index].as_bool().unwrap(),
                        "{} {index}",
                        case["name"]
                    );
                }
            }
        }
        let last = proof
            .own_paint_order
            .iter()
            .rposition(|i| selection.own_fragment_indices().contains(i))
            .unwrap();
        for (index, sample) in proof.samples.iter().enumerate() {
            assert_eq!(
                sample.opaque_later_cover.is_some(),
                case["covered"][index].as_bool().unwrap(),
                "{} {index}",
                case["name"]
            );
            if let Some(cover) = &sample.opaque_later_cover {
                assert_eq!(cover.source_id, Some(SourceId(if nested { 4 } else { 3 })));
                assert_eq!(cover.premultiplied_rgba, [0, 0, 0, 255]);
                assert_eq!(sample.full, sample.without_selected);
                assert!(
                    proof
                        .own_paint_order
                        .iter()
                        .position(|i| *i == cover.fragment_index)
                        .unwrap()
                        > last
                );
            }
        }
        let double: Vec<_> = points.iter().map(|p| [p[0] * 2, p[1] * 2]).collect();
        let scaled = captured
            .component_clipped_affine_opaque_occlusion_samples(&selection, PAGE, 2.0, &double)
            .unwrap();
        assert_eq!(
            scaled
                .samples
                .iter()
                .map(|s| s.opaque_later_cover.is_some())
                .collect::<Vec<_>>(),
            proof
                .samples
                .iter()
                .map(|s| s.opaque_later_cover.is_some())
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn clipped_affine_overwrite_keeps_compositing_and_matrix_guards() {
    for extra in [
        ("opacity", "0.5"),
        ("background-color", "rgba(0,0,0,0.5)"),
        ("border", "1px solid red"),
        ("box-shadow", "1px 1px red"),
        ("background-image", "linear-gradient(red,blue)"),
        ("transform", "matrix(0,0,0,0,0,0)"),
        ("transform", "matrix(17,0,0,1,0,0)"),
        ("transform", "matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1)"),
        ("clip-path", "polygon(0 0,100% 0,0 100%)"),
    ] {
        let captured = scene(
            &[box_node(
                &[("width", "30px"), ("height", "30px"), extra],
                vec![],
            )],
            false,
        );
        let selected = captured
            .select(&captured.source(SourceId(1)).unwrap())
            .unwrap();
        assert!(
            captured
                .component_clipped_affine_opaque_occlusion_samples(&selected, PAGE, 1.0, &[[5, 5]])
                .is_err(),
            "{extra:?}"
        );
    }
    let captured = scene(
        &[box_node(
            &[
                ("width", "30px"),
                ("height", "30px"),
                ("border-radius", "10px"),
            ],
            vec![],
        )],
        false,
    );
    let selected = captured
        .select(&captured.source(SourceId(1)).unwrap())
        .unwrap();
    assert!(matches!(
        foreign_scene_for_coverage().component_clipped_affine_opaque_occlusion_samples(
            &selected,
            PAGE,
            1.0,
            &[]
        ),
        Err(SceneSourceError::ForeignScene)
    ));
    assert!(captured
        .component_clipped_affine_opaque_occlusion_samples(&selected, PAGE, 1.0, &vec![[0, 0]; 129])
        .is_err());
    assert!(captured
        .component_clipped_affine_opaque_occlusion_samples(
            &selected,
            Viewport {
                width: 257,
                height: 256
            },
            1.0,
            &[]
        )
        .is_err());
}

#[test]
fn vector_overwrite_retains_native_inputs_and_matches_chrome() {
    use sha2::{Digest, Sha256};
    use turbo_dom_raster::{ImageAssets, SceneOpaqueOcclusionProfile, ScreenshotOptions};
    let control: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/component_scene/vector-occlusion-chrome158.json"
    ))
    .unwrap();
    assert_eq!(control["version"], "158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(control["deviceScaleFactor"], 1);
    assert_eq!(
        control["viewport"],
        serde_json::json!({"width":100,"height":100})
    );
    assert_eq!(
        control["sourceSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/layer-vector-occlusion-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(control["cases"].as_array().unwrap().len(), 4);
    for case in control["cases"].as_array().unwrap() {
        let captured = PreparedPaintScene::from_html(
            case["html"].as_str().unwrap(),
            "",
            PAGE,
            &ImageAssets::new(),
            &ScreenshotOptions::default(),
        )
        .unwrap();
        let selection = captured
            .select(&captured.source_at_path(&[0, 1, 0, 0]).unwrap())
            .unwrap();
        let cover_source = captured
            .layout()
            .sources()
            .iter()
            .find(|source| source.path == [0, 1, 0, 1])
            .unwrap()
            .id;
        let points: Vec<[u32; 2]> = case["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| [p[0].as_u64().unwrap() as u32, p[1].as_u64().unwrap() as u32])
            .collect();
        let receipt = captured
            .component_vector_opaque_occlusion_samples(&selection, PAGE, 1.0, &points)
            .unwrap();
        let proof = &receipt.occlusion;
        assert_eq!(
            proof.profile,
            SceneOpaqueOcclusionProfile::VectorClippedAffineSolidBoxes
        );
        assert_eq!(receipt.vector_clips.len(), 1);
        let input = &receipt.vector_clips[0];
        assert_eq!(input.source_id, cover_source);
        assert_eq!(
            captured.layout().fragments()[input.fragment_index].source_id,
            Some(cover_source)
        );
        assert_eq!(input.points.len(), input.cubic_controls.len());
        assert_eq!(
            input.cubic_controls.iter().any(Option::is_some),
            case["name"] == "cubic-lobe"
        );
        assert_eq!(
            input.even_odd,
            case["name"].as_str().unwrap().contains("evenodd")
        );
        assert!(!input.points.is_empty());
        assert!(captured
            .component_clipped_affine_opaque_occlusion_samples(&selection, PAGE, 1.0, &points)
            .is_err());
        assert!(captured
            .component_opaque_occlusion_samples(&selection, PAGE, 1.0, &points)
            .is_err());
        for (key, hash_key) in [("full", "fullSha256"), ("without", "withoutSha256")] {
            let png: Vec<u8> = case[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap() as u8)
                .collect();
            assert_eq!(case[hash_key], format!("{:x}", Sha256::digest(&png)));
            let chrome = tiny_skia::Pixmap::decode_png(&png).unwrap();
            for (index, sample) in proof.samples.iter().enumerate() {
                let c = chrome
                    .pixel(sample.device_xy[0], sample.device_xy[1])
                    .unwrap();
                let expected = [c.red(), c.green(), c.blue(), c.alpha()];
                assert_eq!(
                    if key == "full" {
                        sample.full
                    } else {
                        sample.without_selected
                    },
                    expected,
                    "{} {key} {index}",
                    case["name"]
                );
                if key == "full" {
                    assert_eq!(
                        expected == [0, 0, 0, 255],
                        case["covered"][index].as_bool().unwrap(),
                        "{} {index}",
                        case["name"]
                    );
                }
            }
        }
        let last = proof
            .own_paint_order
            .iter()
            .rposition(|i| selection.own_fragment_indices().contains(i))
            .unwrap();
        for (index, sample) in proof.samples.iter().enumerate() {
            assert_eq!(
                sample.opaque_later_cover.is_some(),
                case["covered"][index].as_bool().unwrap(),
                "{} {index}",
                case["name"]
            );
            if let Some(cover) = &sample.opaque_later_cover {
                assert_eq!(cover.source_id, Some(cover_source));
                assert_eq!(cover.premultiplied_rgba, [0, 0, 0, 255]);
                assert_eq!(sample.full, sample.without_selected);
                assert!(
                    proof
                        .own_paint_order
                        .iter()
                        .position(|i| *i == cover.fragment_index)
                        .unwrap()
                        > last
                );
            }
        }
        let double: Vec<_> = points.iter().map(|p| [p[0] * 2, p[1] * 2]).collect();
        let scaled = captured
            .component_vector_opaque_occlusion_samples(&selection, PAGE, 2.0, &double)
            .unwrap();
        assert_eq!(
            scaled
                .occlusion
                .samples
                .iter()
                .map(|s| s.opaque_later_cover.is_some())
                .collect::<Vec<_>>(),
            proof
                .samples
                .iter()
                .map(|s| s.opaque_later_cover.is_some())
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn vector_overwrite_refuses_arcs_unproved_refbox_other_effects_and_budgets() {
    let html = |clip: &str, extra: &str| {
        format!("<!doctype html><body style='margin:0'><div style=\"width:40px;height:40px;background:black;clip-path:{clip};{extra}\"></div></body>")
    };
    let shape = "polygon(0 0,40px 0,0 40px)";
    for (clip, extra) in [
        ("path('M0 0 A20 20 0 0 0 40 40 Z')", ""),
        (shape, "opacity:0.5"),
        (shape, "filter:blur(1px)"),
        (shape, "background:rgba(0,0,0,0.5)"),
        ("url(#missing)", ""),
    ] {
        let captured = PreparedPaintScene::from_html(
            &html(clip, extra),
            "",
            PAGE,
            &turbo_dom_raster::ImageAssets::new(),
            &turbo_dom_raster::ScreenshotOptions::default(),
        )
        .unwrap();
        let selected = captured
            .select(&captured.source_at_path(&[0, 1, 0]).unwrap())
            .unwrap();
        assert!(
            captured
                .component_vector_opaque_occlusion_samples(&selected, PAGE, 1.0, &[[5, 5]])
                .is_err(),
            "{clip} {extra}"
        );
    }
    let unproved = scene(
        &[box_node(
            &[
                ("width", "40px"),
                ("height", "40px"),
                ("clip-path", "path('M0 0 H40 V40 Z')"),
            ],
            vec![],
        )],
        false,
    );
    let selected = unproved
        .select(&unproved.source(SourceId(1)).unwrap())
        .unwrap();
    assert!(unproved
        .component_vector_opaque_occlusion_samples(&selected, PAGE, 1.0, &[[5, 5]])
        .is_err());
    let points = (0..65)
        .map(|i| format!("{}px {}px", i % 40, i / 2))
        .collect::<Vec<_>>()
        .join(",");
    let captured = PreparedPaintScene::from_html(
        &html(&format!("polygon({points})"), ""),
        "",
        PAGE,
        &turbo_dom_raster::ImageAssets::new(),
        &turbo_dom_raster::ScreenshotOptions::default(),
    )
    .unwrap();
    let selected = captured
        .select(&captured.source_at_path(&[0, 1, 0]).unwrap())
        .unwrap();
    assert!(captured
        .component_vector_opaque_occlusion_samples(&selected, PAGE, 1.0, &[[5, 5]])
        .is_err());
    assert!(matches!(
        foreign_scene_for_coverage().component_vector_opaque_occlusion_samples(
            &selected,
            PAGE,
            1.0,
            &[]
        ),
        Err(SceneSourceError::ForeignScene)
    ));
}

#[test]
fn translucent_solid_overwrite_keeps_opaque_witness_and_matches_chrome() {
    use sha2::{Digest, Sha256};
    let control: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/component_scene/translucent-occlusion-chrome158.json"
    ))
    .unwrap();
    assert_eq!(control["version"], "158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(control["deviceScaleFactor"], 1);
    assert_eq!(
        control["viewport"],
        serde_json::json!({"width":100,"height":100})
    );
    assert_eq!(
        control["sourceSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/layer-translucent-occlusion-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(control["cases"].as_array().unwrap().len(), 5);
    for case in control["cases"].as_array().unwrap() {
        let pairs = |key: &str| {
            case[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (p[0].as_str().unwrap(), p[1].as_str().unwrap()))
                .collect::<Vec<_>>()
        };
        let mut children = vec![box_node(&pairs("selected"), vec![])];
        if !case["cover"].is_null() {
            children.push(box_node(&pairs("cover"), vec![]));
        }
        if !case["after"].is_null() {
            children.push(box_node(&pairs("after"), vec![]));
        }
        let captured = scene(&[box_node(&pairs("root"), children)], false);
        let selected = captured
            .select(&captured.source(SourceId(2)).unwrap())
            .unwrap();
        let points: Vec<[u32; 2]> = case["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| [p[0].as_u64().unwrap() as u32, p[1].as_u64().unwrap() as u32])
            .collect();
        let proof = captured
            .component_translucent_solid_opaque_occlusion_samples(&selected, PAGE, 1.0, &points)
            .unwrap();
        assert_eq!(proof.selected_source_id, SourceId(2));
        assert_eq!(
            proof.selected_own_fragments,
            selected.own_fragment_indices()
        );
        assert_eq!(proof.samples.len(), 3);
        assert_eq!(
            proof.profile,
            turbo_dom_raster::SceneOpaqueOcclusionProfile::TranslucentSolidBoxes
        );
        assert!(captured
            .component_opaque_occlusion_samples(&selected, PAGE, 1.0, &points)
            .is_err());
        assert!(captured
            .component_clipped_affine_opaque_occlusion_samples(&selected, PAGE, 1.0, &points)
            .is_err());
        for (key, hash_key) in [("full", "fullSha256"), ("without", "withoutSha256")] {
            let png: Vec<u8> = case[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap() as u8)
                .collect();
            assert_eq!(case[hash_key], format!("{:x}", Sha256::digest(&png)));
            let chrome = tiny_skia::Pixmap::decode_png(&png).unwrap();
            for sample in &proof.samples {
                let c = chrome
                    .pixel(sample.device_xy[0], sample.device_xy[1])
                    .unwrap();
                assert_eq!(
                    if key == "full" {
                        sample.full
                    } else {
                        sample.without_selected
                    },
                    [c.red(), c.green(), c.blue(), c.alpha()],
                    "{} {key}",
                    case["name"]
                );
            }
        }
        let last_selected = proof
            .own_paint_order
            .iter()
            .rposition(|i| selected.own_fragment_indices().contains(i))
            .unwrap();
        for (index, sample) in proof.samples.iter().enumerate() {
            assert_eq!(
                sample.opaque_later_cover.is_some(),
                case["covered"][index].as_bool().unwrap(),
                "{} sample{index}",
                case["name"]
            );
            if let Some(cover) = &sample.opaque_later_cover {
                assert_eq!(cover.source_id, Some(SourceId(3)));
                assert_eq!(cover.premultiplied_rgba, [0, 0, 0, 255]);
                assert_eq!(sample.full, sample.without_selected);
                assert_eq!(sample.selected_alpha, 128);
                assert!(
                    proof
                        .own_paint_order
                        .iter()
                        .position(|i| *i == cover.fragment_index)
                        .unwrap()
                        > last_selected
                );
                assert_eq!(
                    captured.layout().fragments()[cover.fragment_index].source_id,
                    cover.source_id
                );
            }
        }
        if case["name"] == "same-color-translucent" {
            assert_eq!(proof.samples[0].selected_alpha, 128);
            assert_eq!(proof.samples[0].full, proof.samples[0].without_selected);
            assert!(proof.samples[0].opaque_later_cover.is_none());
        }
        if case["name"] == "rounded-alpha-is-not-opaque" {
            let aggregate = scene(
                &[box_node(
                    &[
                        ("position", "relative"),
                        ("width", "60px"),
                        ("height", "40px"),
                    ],
                    vec![
                        box_node(&pairs("cover"), vec![]),
                        box_node(&pairs("after"), vec![]),
                    ],
                )],
                false,
            );
            let root = aggregate
                .select(&aggregate.source(SourceId(1)).unwrap())
                .unwrap();
            let rgba = aggregate.component_rgba(&root, PAGE, 1.0).unwrap();
            assert_eq!(rgba.rgba()[(5 * 100 + 5) * 4 + 3], 255);
            assert!(proof.samples[0].opaque_later_cover.is_none());
        }
        if case["name"] == "translucent-after-opaque" {
            let witness = proof.samples[0].opaque_later_cover.as_ref().unwrap();
            assert_ne!(proof.samples[0].full, witness.premultiplied_rgba);
            assert_eq!(proof.samples[0].full, [0, 128, 0, 255]);
        }
        let scaled = captured
            .component_translucent_solid_opaque_occlusion_samples(
                &selected,
                PAGE,
                2.0,
                &[[10, 10], [50, 10], [90, 10]],
            )
            .unwrap();
        assert_eq!(scaled.device_size, [200, 200]);
        assert_eq!(
            scaled
                .samples
                .iter()
                .map(|p| p.opaque_later_cover.is_some())
                .collect::<Vec<_>>(),
            proof
                .samples
                .iter()
                .map(|p| p.opaque_later_cover.is_some())
                .collect::<Vec<_>>()
        );
        assert!(captured
            .component_translucent_solid_opaque_occlusion_samples(&selected, PAGE, 1.0, &[[100, 0]])
            .is_err());
        assert!(captured
            .component_translucent_solid_opaque_occlusion_samples(
                &selected,
                PAGE,
                1.0,
                &vec![[0, 0]; 129]
            )
            .is_err());
        assert!(captured
            .component_translucent_solid_opaque_occlusion_samples(
                &selected,
                Viewport {
                    width: 257,
                    height: 256
                },
                1.0,
                &[]
            )
            .is_err());
        assert!(captured
            .component_translucent_solid_opaque_occlusion_samples(&selected, PAGE, f64::NAN, &[])
            .is_err());
        assert!(matches!(
            foreign_scene_for_coverage().component_translucent_solid_opaque_occlusion_samples(
                &selected,
                PAGE,
                1.0,
                &[]
            ),
            Err(SceneSourceError::ForeignScene)
        ));
    }
}

#[test]
fn translucent_solid_overwrite_refuses_groups_and_other_paint() {
    for extra in [
        ("opacity", "0.5"),
        ("opacity", "0"),
        ("border", "1px solid red"),
        ("box-shadow", "1px 1px red"),
        ("background-image", "linear-gradient(red,blue)"),
        ("filter", "blur(1px)"),
        ("clip-path", "polygon(0 0,40px 0,0 40px)"),
    ] {
        let captured = scene(
            &[box_node(
                &[
                    ("width", "30px"),
                    ("height", "30px"),
                    ("background-color", "rgba(255,0,0,0.5)"),
                    extra,
                ],
                vec![],
            )],
            false,
        );
        let selected = captured
            .select(&captured.source(SourceId(1)).unwrap())
            .unwrap();
        assert!(
            captured
                .component_translucent_solid_opaque_occlusion_samples(
                    &selected,
                    PAGE,
                    1.0,
                    &[[5, 5]]
                )
                .is_err(),
            "{extra:?}"
        );
    }
}

#[test]
fn group_overwrite_uses_real_composite_events_and_matches_chrome() {
    use sha2::{Digest, Sha256};
    use turbo_dom_raster::{SceneGroupPaintEvent as Event, SceneOpaqueOcclusionProfile};
    fn node(value: &serde_json::Value) -> StyledNode {
        let pairs: Vec<_> = value["style"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_str().unwrap(), p[1].as_str().unwrap()))
            .collect();
        box_node(
            &pairs,
            value["children"]
                .as_array()
                .unwrap()
                .iter()
                .map(node)
                .collect(),
        )
    }
    let control: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/component_scene/group-occlusion-chrome158.json"
    ))
    .unwrap();
    assert_eq!(control["version"], "158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(control["deviceScaleFactor"], 1);
    assert_eq!(
        control["viewport"],
        serde_json::json!({"width":100,"height":100})
    );
    assert_eq!(
        control["sourceSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/layer-group-occlusion-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(control["cases"].as_array().unwrap().len(), 5);
    for case in control["cases"].as_array().unwrap() {
        let captured = scene(&[node(&case["tree"])], false);
        let path: Vec<_> = case["selectedPath"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_u64().unwrap() as usize)
            .collect();
        let selection = captured
            .select(&captured.source_at_path(&path).unwrap())
            .unwrap();
        let points: Vec<[u32; 2]> = case["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| [p[0].as_u64().unwrap() as u32, p[1].as_u64().unwrap() as u32])
            .collect();
        let receipt = captured
            .component_group_solid_opaque_occlusion_samples(&selection, PAGE, 1.0, &points)
            .unwrap();
        let proof = &receipt.occlusion;
        assert_eq!(proof.profile, SceneOpaqueOcclusionProfile::GroupSolidBoxes);
        assert!(captured
            .component_translucent_solid_opaque_occlusion_samples(&selection, PAGE, 1.0, &points)
            .is_err());
        for (key, hash_key) in [("full", "fullSha256"), ("without", "withoutSha256")] {
            let png: Vec<u8> = case[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap() as u8)
                .collect();
            assert_eq!(case[hash_key], format!("{:x}", Sha256::digest(&png)));
            let chrome = tiny_skia::Pixmap::decode_png(&png).unwrap();
            for sample in &proof.samples {
                let c = chrome
                    .pixel(sample.device_xy[0], sample.device_xy[1])
                    .unwrap();
                assert_eq!(
                    if key == "full" {
                        sample.full
                    } else {
                        sample.without_selected
                    },
                    [c.red(), c.green(), c.blue(), c.alpha()],
                    "{} {key}",
                    case["name"]
                );
            }
        }
        let mut active = Vec::new();
        let mut own = Vec::new();
        let mut selected_groups = std::collections::HashSet::new();
        let mut last_effect = 0;
        let mut begins = 0;
        for (position, event) in receipt.paint_events.iter().enumerate() {
            match event {
                Event::OpacityGroupBegin {
                    fragment_index,
                    opacity,
                } => {
                    assert!(*opacity > 0.0 && *opacity < 1.0);
                    active.push(*fragment_index);
                    begins += 1;
                }
                Event::OwnPaint {
                    fragment_index,
                    active_opacity_groups,
                } => {
                    assert_eq!(&active, active_opacity_groups);
                    own.push(*fragment_index);
                    if selection.own_fragment_indices().contains(fragment_index) {
                        last_effect = position;
                        selected_groups.extend(active.iter().copied());
                    }
                }
                Event::OpacityGroupComposited { fragment_index } => {
                    assert_eq!(active.pop(), Some(*fragment_index));
                    if selected_groups.contains(fragment_index) {
                        last_effect = position;
                    }
                }
            }
        }
        assert!(active.is_empty());
        assert_eq!(own, proof.own_paint_order);
        assert_eq!(
            begins,
            if case["name"] == "nested-selected-groups" {
                2
            } else {
                1
            }
        );
        assert!(receipt.paint_events.len() <= 96);
        for (index, sample) in proof.samples.iter().enumerate() {
            assert_eq!(
                sample.opaque_later_cover.is_some(),
                case["covered"][index].as_bool().unwrap(),
                "{} {index}",
                case["name"]
            );
            if let Some(cover) = &sample.opaque_later_cover {
                assert_eq!(sample.full, sample.without_selected);
                let position=receipt.paint_events.iter().position(|event|matches!(event,Event::OwnPaint{fragment_index,active_opacity_groups} if *fragment_index==cover.fragment_index && active_opacity_groups.is_empty())).unwrap();
                assert!(position > last_effect);
                assert_eq!(
                    captured.layout().fragments()[cover.fragment_index].source_id,
                    cover.source_id
                );
            }
        }
        if case["name"] == "near-opaque-group-is-not-witness" {
            let cover = captured
                .select(&captured.source_at_path(&[0, 1, 0]).unwrap())
                .unwrap();
            let rgba = captured.component_rgba(&cover, PAGE, 1.0).unwrap();
            assert_eq!(rgba.rgba()[(5 * 100 + 5) * 4 + 3], 255);
            assert_eq!(proof.samples[0].full, proof.samples[0].without_selected);
            assert!(proof.samples[0].opaque_later_cover.is_none());
        }
        let scaled = captured
            .component_group_solid_opaque_occlusion_samples(
                &selection,
                PAGE,
                2.0,
                &[[10, 10], [50, 10], [90, 10]],
            )
            .unwrap();
        assert_eq!(
            scaled
                .occlusion
                .samples
                .iter()
                .map(|s| s.opaque_later_cover.is_some())
                .collect::<Vec<_>>(),
            proof
                .samples
                .iter()
                .map(|s| s.opaque_later_cover.is_some())
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn group_overwrite_keeps_zero_opacity_and_unsupported_guards() {
    let captured = scene(
        &[box_node(
            &[
                ("position", "relative"),
                ("width", "40px"),
                ("height", "40px"),
            ],
            vec![
                box_node(
                    &[
                        ("opacity", "0"),
                        ("width", "30px"),
                        ("height", "30px"),
                        ("background-color", "red"),
                    ],
                    vec![],
                ),
                box_node(
                    &[
                        ("position", "absolute"),
                        ("top", "0px"),
                        ("width", "30px"),
                        ("height", "30px"),
                        ("background-color", "black"),
                    ],
                    vec![],
                ),
            ],
        )],
        false,
    );
    let selection = captured
        .select(&captured.source(SourceId(2)).unwrap())
        .unwrap();
    let receipt = captured
        .component_group_solid_opaque_occlusion_samples(&selection, PAGE, 1.0, &[[5, 5]])
        .unwrap();
    assert_eq!(receipt.occlusion.samples[0].selected_alpha, 0);
    assert!(receipt.occlusion.samples[0].opaque_later_cover.is_none());
    assert!(matches!(
        foreign_scene_for_coverage().component_group_solid_opaque_occlusion_samples(
            &selection,
            PAGE,
            1.0,
            &[]
        ),
        Err(SceneSourceError::ForeignScene)
    ));
    assert!(captured
        .component_group_solid_opaque_occlusion_samples(&selection, PAGE, 1.0, &vec![[0, 0]; 129])
        .is_err());
    let mut nested = box_node(
        &[
            ("width", "30px"),
            ("height", "30px"),
            ("background-color", "red"),
        ],
        vec![],
    );
    for _ in 0..9 {
        nested = box_node(
            &[("width", "30px"), ("height", "30px"), ("opacity", "0.5")],
            vec![nested],
        );
    }
    let over_budget = scene(&[nested], false);
    let root = over_budget
        .select(&over_budget.source(SourceId(1)).unwrap())
        .unwrap();
    assert!(over_budget
        .component_group_solid_opaque_occlusion_samples(&root, PAGE, 1.0, &[[5, 5]])
        .is_err());
    for extra in [
        ("filter", "blur(1px)"),
        ("border", "1px solid red"),
        ("box-shadow", "1px 1px red"),
        ("background-image", "linear-gradient(red,blue)"),
        ("clip-path", "polygon(0 0,40px 0,0 40px)"),
    ] {
        let captured = scene(
            &[box_node(
                &[
                    ("width", "30px"),
                    ("height", "30px"),
                    ("opacity", "0.5"),
                    extra,
                ],
                vec![],
            )],
            false,
        );
        let selected = captured
            .select(&captured.source(SourceId(1)).unwrap())
            .unwrap();
        assert!(
            captured
                .component_group_solid_opaque_occlusion_samples(&selected, PAGE, 1.0, &[[5, 5]])
                .is_err(),
            "{extra:?}"
        );
    }
}

#[test]
fn inner_group_overwrite_keeps_shared_buffer_scope_and_matches_chrome() {
    use sha2::{Digest, Sha256};
    use turbo_dom_raster::SceneGroupPaintEvent as Event;
    fn node(value: &serde_json::Value) -> StyledNode {
        let pairs: Vec<_> = value["style"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_str().unwrap(), p[1].as_str().unwrap()))
            .collect();
        box_node(
            &pairs,
            value["children"]
                .as_array()
                .unwrap()
                .iter()
                .map(node)
                .collect(),
        )
    }
    let control: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/component_scene/inner-group-occlusion-chrome158.json"
    ))
    .unwrap();
    assert_eq!(control["version"], "158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(control["deviceScaleFactor"], 1);
    assert_eq!(
        control["viewport"],
        serde_json::json!({"width":100,"height":100})
    );
    assert_eq!(
        control["sourceSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/layer-inner-group-occlusion-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(control["cases"].as_array().unwrap().len(), 5);
    for case in control["cases"].as_array().unwrap() {
        let captured = scene(&[node(&case["tree"])], false);
        let path: Vec<_> = case["selectedPath"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_u64().unwrap() as usize)
            .collect();
        let selection = captured
            .select(&captured.source_at_path(&path).unwrap())
            .unwrap();
        let points: Vec<[u32; 2]> = case["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| [p[0].as_u64().unwrap() as u32, p[1].as_u64().unwrap() as u32])
            .collect();
        let receipt = captured
            .component_inner_group_opaque_occlusion_samples(&selection, PAGE, 1.0, &points)
            .unwrap();
        let external = captured
            .component_group_solid_opaque_occlusion_samples(&selection, PAGE, 1.0, &points)
            .unwrap();
        assert!(external
            .occlusion
            .samples
            .iter()
            .all(|sample| sample.opaque_later_cover.is_none()));
        assert_eq!(
            receipt.selected_own_fragments,
            selection.own_fragment_indices()
        );
        for (key, hash_key) in [("full", "fullSha256"), ("without", "withoutSha256")] {
            let png: Vec<u8> = case[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap() as u8)
                .collect();
            assert_eq!(case[hash_key], format!("{:x}", Sha256::digest(&png)));
            let chrome = tiny_skia::Pixmap::decode_png(&png).unwrap();
            for sample in &receipt.samples {
                let c = chrome
                    .pixel(sample.device_xy[0], sample.device_xy[1])
                    .unwrap();
                assert_eq!(
                    if key == "full" {
                        sample.full
                    } else {
                        sample.without_selected
                    },
                    [c.red(), c.green(), c.blue(), c.alpha()],
                    "{} {key}",
                    case["name"]
                );
            }
        }
        let selected_events: Vec<_> = receipt
            .paint_events
            .iter()
            .enumerate()
            .filter_map(|(position, event)| match event {
                Event::OwnPaint {
                    fragment_index,
                    active_opacity_groups,
                } if selection.own_fragment_indices().contains(fragment_index) => {
                    Some((position, active_opacity_groups))
                }
                _ => None,
            })
            .collect();
        for (index, sample) in receipt.samples.iter().enumerate() {
            assert_eq!(
                sample.inner_group_cover.is_some(),
                case["covered"][index].as_bool().unwrap(),
                "{} {index}",
                case["name"]
            );
            if let Some(cover) = &sample.inner_group_cover {
                assert_eq!(cover.unattenuated_replay_rgba, [0, 0, 0, 255]);
                assert!(!cover.shared_opacity_groups.is_empty());
                assert_eq!(sample.full, sample.without_selected);
                assert_eq!(
                    captured.layout().fragments()[cover.fragment_index].source_id,
                    cover.source_id
                );
                let position=receipt.paint_events.iter().position(|event|matches!(event,Event::OwnPaint{fragment_index,active_opacity_groups} if *fragment_index==cover.fragment_index && *active_opacity_groups==cover.shared_opacity_groups)).unwrap();
                for (selected_position, active) in &selected_events {
                    assert!(*selected_position < position);
                    assert!(active.starts_with(&cover.shared_opacity_groups));
                }
                let groups: std::collections::HashSet<_> = selected_events
                    .iter()
                    .flat_map(|(_, active)| active.iter().copied())
                    .collect();
                for (composite_position, event) in receipt.paint_events.iter().enumerate() {
                    if let Event::OpacityGroupComposited { fragment_index } = event {
                        if groups.contains(fragment_index)
                            && !cover.shared_opacity_groups.contains(fragment_index)
                        {
                            assert!(composite_position < position);
                        }
                    }
                }
                let original = captured
                    .select(&captured.source(cover.source_id.unwrap()).unwrap())
                    .unwrap();
                let rgba = captured.component_rgba(&original, PAGE, 1.0).unwrap();
                let at = (sample.device_xy[1] * 100 + sample.device_xy[0]) as usize * 4;
                assert!(rgba.rgba()[at + 3] < 255);
                assert!(rgba.rgba()[at + 3] > 0);
            }
        }
        if case["name"] == "different-nearopaque-cover-group" {
            assert_eq!(receipt.samples[0].full, receipt.samples[0].without_selected);
            assert!(receipt.samples[0].inner_group_cover.is_none());
        }
        let scaled = captured
            .component_inner_group_opaque_occlusion_samples(
                &selection,
                PAGE,
                2.0,
                &[[10, 10], [50, 10], [90, 10]],
            )
            .unwrap();
        assert_eq!(
            scaled
                .samples
                .iter()
                .map(|s| s.inner_group_cover.is_some())
                .collect::<Vec<_>>(),
            receipt
                .samples
                .iter()
                .map(|s| s.inner_group_cover.is_some())
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn inner_group_overwrite_keeps_profile_and_budget_guards() {
    let captured = scene(
        &[box_node(
            &[
                ("width", "30px"),
                ("height", "30px"),
                ("opacity", "0.5"),
                ("background-color", "red"),
            ],
            vec![],
        )],
        false,
    );
    let selected = captured
        .select(&captured.source(SourceId(1)).unwrap())
        .unwrap();
    assert!(matches!(
        foreign_scene_for_coverage().component_inner_group_opaque_occlusion_samples(
            &selected,
            PAGE,
            1.0,
            &[]
        ),
        Err(SceneSourceError::ForeignScene)
    ));
    assert!(captured
        .component_inner_group_opaque_occlusion_samples(&selected, PAGE, 1.0, &vec![[0, 0]; 129])
        .is_err());
    assert!(captured
        .component_inner_group_opaque_occlusion_samples(
            &selected,
            Viewport {
                width: 257,
                height: 256
            },
            1.0,
            &[]
        )
        .is_err());
    let mut nested = box_node(
        &[
            ("width", "30px"),
            ("height", "30px"),
            ("background-color", "red"),
        ],
        vec![],
    );
    for _ in 0..9 {
        nested = box_node(
            &[("width", "30px"), ("height", "30px"), ("opacity", "0.5")],
            vec![nested],
        );
    }
    let over = scene(&[nested], false);
    let selected = over.select(&over.source(SourceId(1)).unwrap()).unwrap();
    assert!(over
        .component_inner_group_opaque_occlusion_samples(&selected, PAGE, 1.0, &[[5, 5]])
        .is_err());
    for extra in [
        ("filter", "blur(1px)"),
        ("border", "1px solid red"),
        ("box-shadow", "1px 1px red"),
        ("background-image", "linear-gradient(red,blue)"),
        ("clip-path", "polygon(0 0,40px 0,0 40px)"),
    ] {
        let captured = scene(
            &[box_node(
                &[
                    ("width", "30px"),
                    ("height", "30px"),
                    ("opacity", "0.5"),
                    extra,
                ],
                vec![],
            )],
            false,
        );
        let selected = captured
            .select(&captured.source(SourceId(1)).unwrap())
            .unwrap();
        assert!(
            captured
                .component_inner_group_opaque_occlusion_samples(&selected, PAGE, 1.0, &[[5, 5]])
                .is_err(),
            "{extra:?}"
        );
    }
}
