use turbo_dom_layout::layout_snapshot::{SnapshotInputs, SourceId, SourceIdentity};
use turbo_dom_layout::Rgba;
use turbo_dom_layout::{FontRegistry, ImageCtx, NoImages};
use turbo_dom_raster::{
    ImageAssets, PaintImages, PaintSceneResources, PreparedPaintScene, SceneWorkStats,
    ScreenshotOptions, ScreenshotRect, Viewport,
};

const PAGE: Viewport = Viewport {
    width: 40,
    height: 30,
};
const HTML: &str = "<html><body style='margin:0'><div style='width:10px;height:10px;background:red'></div><div style='width:10px;height:10px;background:blue'></div></body></html>";

fn prepared() -> turbo_dom_raster::SceneWork<PreparedPaintScene> {
    PreparedPaintScene::from_html_with_work(
        HTML,
        "",
        PAGE,
        &ImageAssets::new(),
        &ScreenshotOptions::default(),
    )
    .unwrap()
}

#[test]
fn preparation_and_repeated_selected_full_paint_are_distinct_actual_work() {
    let prepared = prepared();
    assert_eq!(
        prepared.work,
        SceneWorkStats {
            full_context_capture_calls: 1,
            ..Default::default()
        }
    );
    let scene = prepared.output;
    let source = scene.source_at_path(&[0, 1, 0]).unwrap();
    let selected = scene.select(&source).unwrap();
    let first = scene
        .component_rgba_with_work(&selected, PAGE, 1.0)
        .unwrap();
    let second = scene
        .component_rgba_with_work(&selected, PAGE, 1.0)
        .unwrap();
    assert_eq!(first.output, second.output);
    assert_eq!(
        first.output,
        scene.component_rgba(&selected, PAGE, 1.0).unwrap()
    );
    assert_eq!(first.work, second.work);
    assert_eq!(first.work.full_context_capture_calls, 0);
    assert_eq!(first.work.paint_calls, 1);
    assert_eq!(first.work.paint_canvas_pixels, 1200);
    assert_eq!(first.work.copy_calls, 1);
    assert_eq!(first.work.copied_pixels, 1200);
    assert_eq!(first.work.copied_bytes, 4800);
    assert_eq!(first.work.scheduled_fragment_visits, 5);
    assert_eq!(first.work.own_paint_visits, 1);
    let full = scene
        .screenshot(
            40,
            30,
            Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            },
            1.0,
        )
        .unwrap();
    let full_work = full.rgba_with_work().unwrap();
    assert_eq!(full_work.output, full.rgba().unwrap());
    assert_eq!(full_work.work.full_context_capture_calls, 0);
    assert_eq!(
        full_work.work.scheduled_fragment_visits,
        first.work.scheduled_fragment_visits
    );
    assert_eq!(full_work.work.own_paint_visits, 5);
}

#[test]
fn crop_reports_page_sized_paint_and_real_output_copy_but_empty_does_neither() {
    let scene = prepared().output;
    let selected = scene
        .select(&scene.source_at_path(&[0, 1, 0]).unwrap())
        .unwrap();
    let rect = ScreenshotRect {
        x: 2.0,
        y: 2.0,
        width: 4.0,
        height: 3.0,
    };
    let crop = scene
        .component_region_with_work(&selected, PAGE, rect, 1.0)
        .unwrap();
    assert_eq!(
        crop.output,
        scene.component_region(&selected, PAGE, rect, 1.0).unwrap()
    );
    assert_eq!(crop.work.paint_calls, 1);
    assert_eq!(crop.work.paint_canvas_pixels, 1200);
    assert_eq!(crop.work.copy_calls, 1);
    assert_eq!(crop.work.copied_pixels, 12);
    assert_eq!(crop.work.copied_bytes, 48);
    let image = &crop.output.as_ref().unwrap().image;
    assert_eq!((image.width(), image.height()), (4, 3));
    assert_eq!(crop.work.full_context_capture_calls, 0);
    let empty = scene
        .component_region_with_work(&selected, PAGE, ScreenshotRect { x: 40.0, ..rect }, 1.0)
        .unwrap();
    assert!(empty.output.is_none());
    assert_eq!(empty.work, SceneWorkStats::default());
}

#[test]
fn styled_capture_counts_once_and_import_does_not_invent_previous_work() {
    let styled = vec![turbo_dom_layout::StyledNode::Element(
        turbo_dom_layout::StyledElement {
            tag: turbo_dom_layout::Tag::Html("div".into()),
            attrs: vec![],
            source: None,
            style: turbo_dom_layout::ComputedStyle::from_pairs([
                ("display", "block"),
                ("width", "10px"),
                ("height", "10px"),
            ]),
            children: vec![],
        },
    )];
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 40.0,
        height: 30.0,
        fonts: &fonts,
        images: &images,
    };
    let identities = [SourceIdentity {
        id: SourceId(1),
        path: vec![0],
    }];
    let capture = PreparedPaintScene::from_styled_with_work(
        &styled,
        &identities,
        &inputs,
        PaintImages::new(),
    )
    .unwrap();
    assert_eq!(capture.work.full_context_capture_calls, 1);
    let snapshot = turbo_dom_layout::layout_snapshot::snapshot_html_styled_tree_with_paint(
        &styled,
        &identities,
        &inputs,
        &mut turbo_dom_layout::Diagnostics::default(),
    )
    .unwrap();
    let imported =
        PreparedPaintScene::new_with_work(snapshot, PaintSceneResources::default()).unwrap();
    assert_eq!(imported.work, SceneWorkStats::default());
    assert_eq!(
        imported.output.layout().galley().width,
        capture.output.layout().galley().width
    );
}

#[test]
fn measured_variants_keep_foreign_token_and_invalid_region_guards() {
    let scene = prepared().output;
    let other = prepared().output;
    let selected = scene
        .select(&scene.source_at_path(&[0, 1, 0]).unwrap())
        .unwrap();
    assert!(other
        .component_rgba_with_work(&selected, PAGE, 1.0)
        .is_err());
    assert!(scene
        .component_region_with_work(
            &selected,
            PAGE,
            ScreenshotRect {
                x: 0.0,
                y: 0.0,
                width: f32::NAN,
                height: 1.0
            },
            1.0
        )
        .is_err());
    assert!(scene
        .component_rgba_with_work(&selected, PAGE, 0.0)
        .is_err());
}

#[test]
fn actual_dispatches_respect_opacity_rejection_and_unsupported_guards() {
    let hidden = PreparedPaintScene::from_html_with_work(
        "<body style='opacity:0'><div style='width:10px;height:10px;background:red'></div></body>",
        "",
        PAGE,
        &ImageAssets::new(),
        &ScreenshotOptions::default(),
    )
    .unwrap()
    .output;
    let selected = hidden
        .select(&hidden.source_at_path(&[0, 1, 0]).unwrap())
        .unwrap();
    assert_ne!(selected.own_fragment_indices(), &[] as &[usize]);
    let paint = hidden
        .component_rgba_with_work(&selected, PAGE, 1.0)
        .unwrap();
    assert!(paint.work.scheduled_fragment_visits > 0);
    assert_eq!(paint.work.own_paint_visits, 0);
    assert!(paint.output.rgba().iter().all(|byte| *byte == 0));

    let unsupported = PreparedPaintScene::from_html(
        "<body><div style='filter:blur(2px);width:10px;height:10px'></div></body>",
        "",
        PAGE,
        &ImageAssets::new(),
        &ScreenshotOptions::default(),
    )
    .unwrap();
    let selected = unsupported
        .select(&unsupported.source_at_path(&[0]).unwrap())
        .unwrap();
    assert!(matches!(
        unsupported.component_rgba_with_work(&selected, PAGE, 1.0),
        Err(turbo_dom_raster::SceneSourceError::UnknownPaintCapabilities)
    ));
    let masks = [turbo_dom_raster::ScreenshotMask::new(ScreenshotRect {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    })];
    let mut options = ScreenshotOptions::default();
    options.masks = &masks;
    assert!(matches!(
        PreparedPaintScene::from_html_with_work(HTML, "", PAGE, &ImageAssets::new(), &options),
        Err(turbo_dom_raster::SceneSourceError::UnsupportedCaptureOption("masks"))
    ));
}

#[test]
fn generated_background_tiles_retain_work_without_source_selection_filters() {
    let scene = PreparedPaintScene::from_html(
        "<body style='margin:0'><div style='width:12px;height:12px;background-image:linear-gradient(red,blue);background-size:4px 4px'></div></body>",
        "", PAGE, &ImageAssets::new(), &ScreenshotOptions::default(),
    ).unwrap();
    let selected = scene
        .select(&scene.source_at_path(&[0, 1, 0]).unwrap())
        .unwrap();
    let measured = scene
        .component_rgba_with_work(&selected, PAGE, 1.0)
        .unwrap();
    assert_eq!(
        measured.output,
        scene.component_rgba(&selected, PAGE, 1.0).unwrap()
    );
    assert_eq!(measured.work.full_context_capture_calls, 0);
    assert_eq!(measured.work.paint_calls, 1);
    assert_eq!(measured.work.paint_canvas_pixels, 1200);
    assert_eq!(selected.own_fragment_indices().len(), 4);
    assert_eq!(measured.work.scheduled_fragment_visits, 7);
    assert_eq!(measured.work.own_paint_visits, 5);
    assert!(measured
        .output
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .any(|pixel| pixel[3] > 0));
}

#[test]
fn measured_import_rejects_the_same_malformed_decoded_resources() {
    let mut images = PaintImages::new();
    images.insert(
        "bad".into(),
        turbo_dom_raster::PaintImage {
            width: 2,
            height: 2,
            rgba: vec![0; 3],
            placeholder: false,
            intrinsic: turbo_dom_layout::image::Intrinsic::new(2, 2, true),
        },
    );
    // Capture a fresh native snapshot for transfer; no caller capture is counted.
    let fonts = FontRegistry::new();
    let assets = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 40.0,
        height: 30.0,
        fonts: &fonts,
        images: &assets,
    };
    let snapshot = turbo_dom_layout::layout_snapshot::snapshot_html_styled_tree_with_paint(
        &[],
        &[],
        &inputs,
        &mut turbo_dom_layout::Diagnostics::default(),
    )
    .unwrap();
    assert!(PreparedPaintScene::new_with_work(
        snapshot,
        PaintSceneResources {
            images,
            ..Default::default()
        }
    )
    .is_err());
}

#[test]
fn measured_image_dispatch_uses_retained_decoded_resources() {
    let png = turbo_dom_raster::DecodedScreenshot::new(1, 1, vec![255, 0, 0, 255])
        .unwrap()
        .png()
        .unwrap();
    let mut images = ImageAssets::new();
    images.insert("pixel".into(), png);
    let scene = PreparedPaintScene::from_html_with_work(
        "<body style='margin:0'><img src='pixel' style='width:8px;height:8px'></body>",
        "",
        PAGE,
        &images,
        &ScreenshotOptions::default(),
    )
    .unwrap()
    .output;
    drop(images);
    let selected = scene
        .select(&scene.source_at_path(&[0, 1, 0]).unwrap())
        .unwrap();
    let paint = scene
        .component_rgba_with_work(&selected, PAGE, 1.0)
        .unwrap();
    assert_eq!(
        paint.output,
        scene.component_rgba(&selected, PAGE, 1.0).unwrap()
    );
    assert_eq!(&paint.output.rgba()[..4], &[255, 0, 0, 255]);
    assert_eq!(paint.work.full_context_capture_calls, 0);
    assert_eq!(paint.work.paint_calls, 1);
    assert_eq!(paint.work.copy_calls, 1);
    assert_eq!(paint.work.copied_bytes, 4800);
}
