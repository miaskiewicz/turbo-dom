use super::*;
use crate::{CanvasDescriptor, PreparedPaintScene, SceneOwner};
use std::rc::Rc;
use turbo_dom_layout::{BorderRadii, NodeId, Rgba};

fn scene() -> PreparedScene {
    let scene = PreparedPaintScene::from_html(
        "<body style='margin:0'><div style='width:10px;height:10px;background:red'></div></body>",
        "",
        crate::Viewport {
            width: 64,
            height: 64,
        },
        &crate::ImageAssets::new(),
        &crate::ScreenshotOptions::default(),
    )
    .unwrap();
    PreparedScene::new(
        &SceneOwner::new(),
        Rc::new(scene),
        CanvasDescriptor {
            width: 64,
            height: 64,
            scale: 1.0,
            background: Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            },
        },
    )
    .unwrap()
}
fn box_fragment() -> Fragment {
    Fragment::new(
        NodeId(1),
        5.,
        5.,
        10.,
        10.,
        FragmentContent::Box {
            background: Some(Rgba {
                r: 255,
                g: 0,
                b: 0,
                a: 255,
            }),
            border: turbo_dom_layout::layout::value::BorderEdges::default(),
            border_radius: BorderRadii::ZERO,
            shadow: None,
            gradient: None,
            transform: None,
        },
    )
}

#[test]
fn unbounded_geometry_and_changed_contexts_fall_back() {
    let scene = scene();
    let a = box_fragment();
    let mut b = a.clone();
    b.z_index = Some(2);
    assert!(matches!(
        changed_bounds(&[&a], &[&b], &scene).unwrap(),
        Damage::Full(Reason::ContextChanged)
    ));
    b = a.clone();
    b.x = f32::NAN;
    assert!(local_bounds(&b, &scene).is_err());
    assert!(matches!(
        changed_bounds(&[&a], &[&b], &scene).unwrap(),
        Damage::Full(Reason::UnboundedContent)
    ));
    b.x = 1000.;
    assert_eq!(local_bounds(&b, &scene).unwrap(), None);
    b = a.clone();
    b.width = f32::MAX;
    b.x = f32::MAX;
    assert!(local_bounds(&b, &scene).is_err());
}

#[test]
fn no_ink_markers_column_rules_and_tiles_compare_without_debug_or_hashes() {
    use turbo_dom_layout::{ColumnRuleStyle, TilePattern};
    let marker = FragmentContent::Marker(turbo_dom_layout::tag::MarkerKind {
        id: 1,
        inline: false,
    });
    assert!(same_content(&marker, &marker));
    let rule = FragmentContent::ColumnRule {
        style: ColumnRuleStyle::Solid,
        color: Rgba {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        },
    };
    assert!(same_content(&rule, &rule));
    assert!(!same_content(&marker, &rule));
    let tile = FragmentContent::Tiles(TilePattern {
        tile: Box::new(box_fragment().content),
        x: 0.,
        y: 0.,
        tile_width: 2.,
        tile_height: 2.,
        step_x: 2.,
        step_y: 2.,
    });
    assert!(same_content(&tile, &tile));
    let mut f = box_fragment();
    f.content = tile;
    assert!(local_bounds(&f, &scene()).is_err());
}

#[test]
fn shadow_bounds_cover_all_layers_and_off_canvas_mutations_are_noops() {
    let scene = scene();
    let mut a = box_fragment();
    if let FragmentContent::Box { shadow, .. } = &mut a.content {
        *shadow = Some(turbo_dom_layout::BoxShadow {
            offset_x: 20,
            offset_y: 5,
            blur: 4,
            spread: 3,
            color: Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            inset: false,
        });
    }
    let bounds = local_bounds(&a, &scene).unwrap().unwrap();
    assert!(bounds.width > 30);
    let mut b = a.clone();
    a.x = 1000.;
    b.x = 2000.;
    assert!(matches!(changed_bounds(&[&a],&[&b],&scene).unwrap(),Damage::Rects(r) if r.is_empty()));
}

#[test]
fn resource_payload_and_plain_images_are_admitted_exactly() {
    let placement = turbo_dom_layout::ImagePlacement {
        name: "x.png".into(),
        intrinsic_w: 1,
        intrinsic_h: 1,
        has_alpha: true,
        tint: None,
        orientation: turbo_dom_layout::image::Orientation::IDENTITY,
    };
    let image = FragmentContent::Image(placement);
    assert!(same_content(&image, &image));
    assert_eq!(content_bytes(&image).unwrap(), 5);
    let mut scene = scene();
    scene.layers.insert(
        NodeId(1),
        vec![turbo_dom_layout::BoxShadow {
            offset_x: 0,
            offset_y: 0,
            blur: 2,
            spread: 1,
            color: Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            inset: false,
        }],
    );
    assert!(matches!(
        admit_images(&scene, 0),
        Err(RenderError::BudgetExceeded)
    ));
    assert!(admit_images(&scene, 1024).unwrap() > 0);
    let mut bytes = usize::MAX;
    assert!(matches!(
        add_payload(&mut bytes, 1, usize::MAX),
        Err(RenderError::BudgetExceeded)
    ));
    let mut bytes = 0;
    assert!(matches!(
        add_payload(&mut bytes, 2, 1),
        Err(RenderError::BudgetExceeded)
    ));
    let marker = FragmentContent::Marker(turbo_dom_layout::tag::MarkerKind {
        id: 1,
        inline: false,
    });
    assert_eq!(content_bytes(&marker).unwrap(), 0);
    let rule = FragmentContent::ColumnRule {
        style: turbo_dom_layout::ColumnRuleStyle::Solid,
        color: Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        },
    };
    assert_eq!(content_bytes(&rule).unwrap(), 0);
}

#[test]
fn paint_payload_budget_covers_tile_depth_glyphs_and_gradients() {
    let mut content = box_fragment().content;
    for _ in 0..256 {
        content = FragmentContent::Tiles(turbo_dom_layout::TilePattern {
            tile: Box::new(content),
            x: 0.,
            y: 0.,
            tile_width: 1.,
            tile_height: 1.,
            step_x: 1.,
            step_y: 1.,
        });
    }
    let mut bytes = 0;
    let mut fonts = std::collections::HashSet::new();
    assert!(matches!(
        admit_content(&content, &mut fonts, &mut bytes, usize::MAX),
        Err(RenderError::BudgetExceeded)
    ));
    assert!(matches!(
        admit_structure(&box_fragment(), 256, 0, 100),
        Err(RenderError::BudgetExceeded)
    ));
    let mut content = box_fragment().content;
    if let FragmentContent::Box { gradient, .. } = &mut content {
        *gradient = Some(turbo_dom_layout::LinearGradient {
            angle_deg: 0.,
            stops: vec![turbo_dom_layout::GradientStop {
                color: Rgba {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 0,
                },
                pos: 0.,
            }],
        });
    }
    assert!(content_bytes(&content).unwrap() > 0);
}

#[test]
fn zero_payload_budget_refuses_before_retaining_any_fragment() {
    assert!(matches!(
        items(
            &scene(),
            RetainedRenderConfig {
                max_resource_bytes: 0,
                ..Default::default()
            }
        ),
        Err(RenderError::BudgetExceeded)
    ));
}

#[test]
#[should_panic(expected = "admit_content unwraps bounded tile chains")]
fn leaf_measure_cannot_silently_admit_an_unexpanded_pattern() {
    let content = FragmentContent::Tiles(turbo_dom_layout::TilePattern {
        tile: Box::new(box_fragment().content),
        x: 0.,
        y: 0.,
        tile_width: 1.,
        tile_height: 1.,
        step_x: 1.,
        step_y: 1.,
    });
    let _ = content_bytes(&content);
}

#[test]
fn geometry_only_import_admits_no_polygon_payload() {
    use turbo_dom_layout::layout_snapshot::{snapshot_styled_tree, SnapshotInputs};
    let fonts = turbo_dom_layout::FontRegistry::new();
    let images = turbo_dom_layout::ImageCtx {
        resolver: &turbo_dom_layout::NoImages,
        body_height: None,
    };
    let snapshot = snapshot_styled_tree(
        &[],
        &[],
        &SnapshotInputs {
            width: 20.0,
            height: 20.0,
            fonts: &fonts,
            images: &images,
        },
        &mut turbo_dom_layout::Diagnostics::default(),
    )
    .unwrap();
    assert!(snapshot.paint_metadata().is_none());
    let scene = PreparedPaintScene::new(snapshot, crate::PaintSceneResources::default()).unwrap();
    let scene = PreparedScene::new(
        &SceneOwner::new(),
        Rc::new(scene),
        CanvasDescriptor {
            width: 20,
            height: 20,
            scale: 1.0,
            background: Rgba::BLACK,
        },
    )
    .unwrap();
    let mut bytes = 7;
    admit_polygons(&scene, &mut bytes, 7).unwrap();
    assert_eq!(bytes, 7);
}
