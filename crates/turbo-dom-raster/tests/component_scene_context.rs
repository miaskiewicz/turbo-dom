//! Full-context selection controls. These exercise owned native snapshots, not
//! detached layout or a live-document/ShadowRoot capture implementation.
use turbo_dom_raster::{
    ImageAssets, PreparedPaintScene, SceneSourceError, ScreenshotOptions, Viewport,
};

const PAGE: Viewport = Viewport {
    width: 100,
    height: 60,
};

fn capture(html: &str) -> PreparedPaintScene {
    PreparedPaintScene::from_html(
        html,
        "",
        PAGE,
        &ImageAssets::new(),
        &ScreenshotOptions::default(),
    )
    .unwrap()
}

fn pixel(image: &turbo_dom_raster::DecodedScreenshot, x: usize, y: usize) -> &[u8] {
    let at = (y * image.width() as usize + x) * 4;
    &image.rgba()[at..at + 4]
}

#[test]
fn inherited_custom_properties_are_resolved_before_component_selection() {
    let scene = capture("<html><body style='margin:0;--tone:rgb(255,0,0);--size:20px'><div style='width:var(--size);height:10px;background:var(--tone)'></div></body></html>");
    let selected = scene
        .select(&scene.source_at_path(&[0, 1, 0]).unwrap())
        .unwrap();
    let measured = scene
        .component_rgba_with_work(&selected, PAGE, 1.0)
        .unwrap();
    assert_eq!(pixel(&measured.output, 15, 5), [255, 0, 0, 255]);
    assert_eq!(pixel(&measured.output, 25, 5), [0, 0, 0, 0]);
    assert_eq!(measured.work.full_context_capture_calls, 0);
}

#[test]
fn grid_auto_track_keeps_unselected_sibling_intrinsic_size() {
    for sibling_width in [20, 40] {
        let html = format!("<html><body style='margin:0'><div style='display:grid;grid-template-columns:auto 20px;justify-content:start;width:100px'><div style='width:{sibling_width}px;height:10px;background:blue'></div><div style='height:10px;background:red'></div></div></body></html>");
        let scene = capture(&html);
        let selected = scene
            .select(&scene.source_at_path(&[0, 1, 0, 1]).unwrap())
            .unwrap();
        let measured = scene
            .component_rgba_with_work(&selected, PAGE, 1.0)
            .unwrap();
        assert_eq!(pixel(&measured.output, sibling_width - 1, 5), [0, 0, 0, 0]);
        assert_eq!(
            pixel(&measured.output, sibling_width + 5, 5),
            [255, 0, 0, 255]
        );
        assert_eq!(pixel(&measured.output, sibling_width + 25, 5), [0, 0, 0, 0]);
        assert_eq!(measured.work.full_context_capture_calls, 0);
    }
}

#[test]
fn replacement_capture_removal_does_not_invalidate_the_owned_old_scene() {
    let old = capture("<html><body style='margin:0'><div style='width:20px;height:10px;background:red'></div></body></html>");
    let source = old.source_at_path(&[0, 1, 0]).unwrap();
    let selected = old.select(&source).unwrap();
    let original = old.component_rgba(&selected, PAGE, 1.0).unwrap();
    let replacement = capture("<html><body style='margin:0'></body></html>");
    assert!(replacement.source_at_path(&[0, 1, 0]).is_err());
    assert!(matches!(
        replacement.select(&source),
        Err(SceneSourceError::ForeignScene)
    ));
    assert!(matches!(
        replacement.component_rgba(&selected, PAGE, 1.0),
        Err(SceneSourceError::ForeignScene)
    ));
    drop(replacement);
    assert_eq!(old.component_rgba(&selected, PAGE, 1.0).unwrap(), original);
}
