//! Public source-driven admission checks; no private proof flags are fabricated.
use crate::{
    ImageAssets, PreparedPaintScene, PreparedScreenshot, ScreenshotOptions, ScreenshotRect,
    Viewport,
};

fn document(transform: &str) -> String {
    format!("<!doctype html><style>body{{margin:0}}#owner{{position:absolute;left:5px;top:7px;width:100px;height:80px;transform:{transform}}}#target{{position:fixed;left:5px;top:7px;width:10px;height:10px;background:blue}}</style><div id=owner><div id=target></div></div>")
}

fn scene(html: &str) -> PreparedScreenshot {
    PreparedScreenshot::new(
        html,
        "",
        Viewport {
            width: 320,
            height: 240,
        },
        &ImageAssets::new(),
        &ScreenshotOptions::default(),
    )
}

fn live_snapshot(transform: &str) -> turbo_dom_layout::layout_snapshot::LayoutSnapshot {
    use turbo_dom_layout::live::{self, LiveOptions, LiveStyle, LiveTree};
    let html = format!("<!doctype html><html style='display:block'><head style='display:none'></head><body style='display:block;margin:0'><div style='display:block;position:absolute;left:5px;top:7px;width:100px;height:80px;transform:{transform};transform-origin:0 0'><div style='display:block;position:fixed;left:5px;top:7px;width:10px;height:10px'></div></div></body></html>");
    let tree = turbo_dom_layout::turbo_dom::Tree::parse(&html);
    let children: std::collections::HashMap<_, _> = tree
        .handles()
        .map(|node| (node, tree.children(node)))
        .collect();
    let provider = |node| children.get(&node).map_or(&[][..], Vec::as_slice);
    let source = LiveTree {
        tree: &tree,
        document: 1,
        children: &provider,
    };
    let capture = live::capture(&source).unwrap();
    let style = LiveStyle {
        tree: source,
        origins: &[],
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(turbo_dom_layout::style::parse_declarations(text)),
    };
    let fonts = turbo_dom_layout::test_support::fixture_fonts();
    let images = turbo_dom_layout::ImageCtx {
        resolver: &turbo_dom_layout::NoImages,
        body_height: None,
    };
    let inputs = turbo_dom_layout::layout_snapshot::SnapshotInputs {
        width: 320.,
        height: 240.,
        fonts: &fonts,
        images: &images,
    };
    live::snapshot(
        &style,
        &capture,
        &LiveOptions { layout_scale: 1. },
        |_| Ok(()),
        &inputs,
        &mut turbo_dom_layout::Diagnostics::default(),
    )
    .unwrap()
    .0
}

#[test]
fn affine_flat_3d_prepared_original_groups_reject_every_actual_paint_entry() {
    for transform in [
        "rotateY(60deg)",
        "rotateX(0deg)",
        "matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1)",
    ] {
        let html = document(transform);
        let prepared = scene(&html);
        assert_eq!(prepared.pixel_size().unwrap(), (320, 240));
        let rect = ScreenshotRect {
            x: 0.,
            y: 0.,
            width: 20.,
            height: 20.,
        };
        let errors = [
            prepared.png().err(),
            prepared.svg().err(),
            prepared.rgba().err(),
            prepared.rgba_with_work().err(),
            prepared.region(rect).err(),
            prepared.paint_region(rect).err(),
        ];
        for error in errors {
            assert_eq!(
                error.as_deref(),
                Some("3D transform group paint unavailable")
            );
        }
        assert!(prepared.svg_region(rect).is_err());
        // Transforms that project to a planar 2D affine (matrix3d identity
        // here) succeed snapshot capture: scene construction stays source-
        // driven and the paint-producing APIs separately reject the lossy
        // 3D transform. Non-planar depth transforms with a position:fixed
        // descendant still refuse the whole snapshot (fixed containing
        // block mismatch).
        let imported = PreparedPaintScene::from_html(
            &html,
            "",
            Viewport {
                width: 320,
                height: 240,
            },
            &ImageAssets::new(),
            &ScreenshotOptions::default(),
        );
        let transparent = crate::Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        };
        if transform.starts_with("matrix3d") {
            let scene = imported.unwrap();
            assert_eq!(
                scene
                    .screenshot(320, 240, transparent, 1.0)
                    .unwrap()
                    .png()
                    .err()
                    .as_deref(),
                Some("3D transform group paint unavailable"),
                "{transform}"
            );
        } else {
            assert_eq!(
                imported.err().unwrap(),
                crate::SceneSourceError::Capture(
                    "fixed descendants of transformed ancestors require an unsupported containing block".into()
                ),
                "{transform}"
            );
        }
        // Direct snapshot handoff: scene construction stays source-driven;
        // the paint-producing APIs separately reject lossy 3D transforms.
        let captured = live_snapshot(transform);
        assert!(captured.has_unavailable_3d_transform_paint());
        let scene_new =
            PreparedPaintScene::new(captured, crate::PaintSceneResources::default()).unwrap();
        assert_eq!(
            scene_new
                .screenshot(320, 240, transparent, 1.0)
                .unwrap()
                .png()
                .err()
                .as_deref(),
            Some("3D transform group paint unavailable"),
            "{transform}"
        );
    }
}

#[test]
fn affine_flat_3d_prepared_keeps_stock_planar_and_overridden_hidden_sources() {
    for transform in [
        "none",
        "matrix(1,0,0,1,2,3)",
        "translate3d(2px,3px,0)",
        "scale3d(2,3,1)",
        "rotateZ(30deg)",
        "TRANSLATE3D(2PX,3PX,-0PX)",
        "SCALE3D(2,3,1E0)",
        "ROTATEZ(30DEG)",
    ] {
        let html = document(transform);
        let prepared = scene(&html);
        assert!(prepared.png().is_ok(), "{transform}");
        assert!(prepared.svg().is_ok(), "{transform}");
        assert!(
            PreparedPaintScene::from_html(
                &html,
                "",
                Viewport {
                    width: 320,
                    height: 240
                },
                &ImageAssets::new(),
                &ScreenshotOptions::default()
            )
            .is_ok(),
            "{transform}"
        );
    }
    let original = document("rotateY(60deg)");
    for replacement in ["transform:none", "display:none"] {
        let html = original.replace(
            "<div id=owner>",
            &format!("<div id=owner style='{replacement}'>"),
        );
        assert!(scene(&html).png().is_ok(), "{replacement}");
    }
    let hidden_ancestor =
        original.replace("<div id=owner>", "<div style='display:none'><div id=owner>") + "</div>";
    assert!(scene(&hidden_ancestor).png().is_ok());
}

#[test]
fn affine_flat_3d_prepared_owned_versions_keep_their_capture_capability() {
    let old_html = document("translate3d(2px,3px,0)");
    let old = scene(&old_html);
    let old_pixels = old.png().unwrap();
    let new_html = old_html.replace("translate3d(2px,3px,0)", "rotateY(60deg)");
    let new = scene(&new_html);
    assert_eq!(
        new.png().err().as_deref(),
        Some("3D transform group paint unavailable")
    );
    assert_eq!(old.png().unwrap(), old_pixels);
    assert_eq!(scene(&old_html).png().unwrap(), old_pixels);
}

#[test]
fn affine_flat_3d_scene_handoff_keeps_real_planar_pixels_and_image_validation() {
    let captured = live_snapshot("translate3d(2px,3px,0)");
    assert!(!captured.has_unavailable_3d_transform_paint());
    let imported =
        PreparedPaintScene::new(captured, crate::PaintSceneResources::default()).unwrap();
    let retained = imported
        .screenshot(
            320,
            240,
            crate::Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            },
            1.,
        )
        .unwrap();
    assert_eq!(retained.pixel_size().unwrap(), (320, 240));
    assert_eq!(retained.rgba().unwrap().rgba().len(), 320 * 240 * 4);
    for (width, height, rgba, valid) in [
        (0, 0, vec![], true),
        (1, 1, vec![255, 0, 0, 255], true),
        (0, 1, vec![], false),
        (1, 0, vec![], false),
        (1, 1, vec![], false),
        (u32::MAX, u32::MAX, vec![], false),
    ] {
        let mut resources = crate::PaintSceneResources::default();
        resources.images.insert(
            "unit-image".into(),
            crate::image_paint::DecodedImage {
                width,
                height,
                rgba,
                intrinsic: turbo_dom_layout::image::Intrinsic::new(width, height, false),
                placeholder: false,
            },
        );
        let result = PreparedPaintScene::new(live_snapshot("none"), resources);
        assert_eq!(result.is_ok(), valid, "{width}x{height}");
        if !valid {
            assert_eq!(
                result.err().as_deref(),
                Some("invalid decoded scene image \"unit-image\"")
            );
        }
    }
}

#[test]
fn affine_flat_3d_preserves_real_static_planar_image_pixels() {
    use image::ImageEncoder;
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(&[255, 0, 0, 255], 1, 1, image::ExtendedColorType::Rgba8)
        .unwrap();
    let mut images = ImageAssets::new();
    images.insert("pixel.png".into(), png);
    let html = "<body style='margin:0'><img src='pixel.png' style='display:block;width:2px;height:2px;transform:translate(2px,0)'></body>";
    let prepared = PreparedScreenshot::new(
        html,
        "",
        Viewport {
            width: 8,
            height: 4,
        },
        &images,
        &ScreenshotOptions::default(),
    );
    let pixels = prepared.rgba().unwrap();
    assert_eq!((pixels.width(), pixels.height()), (8, 4));
    assert_eq!(&pixels.rgba()[8..12], &[255, 0, 0, 255]);
    assert_eq!(&pixels.rgba()[0..4], &[255, 255, 255, 255]);
}
