use turbo_dom_layout::layout_snapshot::SourceId;
use turbo_dom_raster::{
    DecodedScreenshot, PreparedPaintScene, PreparedScreenshot, ScreenshotOptions, Viewport,
};

const PAGE: Viewport = Viewport {
    width: 100,
    height: 100,
};

fn pixel(image: &DecodedScreenshot, x: usize, y: usize) -> &[u8] {
    let at = (y * 100 + x) * 4;
    &image.rgba()[at..at + 4]
}

fn layers_for(scene: &PreparedPaintScene, id: SourceId, extra: [u8; 3]) {
    let layers = scene.layout().paint_metadata().unwrap().shadow_layers();
    let mut found = 0;
    for fragment in scene.layout().fragments() {
        let owner = fragment
            .source_id
            .or_else(|| fragment.source_ancestors.last().copied());
        if owner != Some(id) {
            continue;
        }
        if let Some(layers) = layers.get(&fragment.layout_node_id) {
            assert_eq!(layers.len(), 2);
            assert_eq!(
                [layers[0].color.r, layers[0].color.g, layers[0].color.b],
                [255, 0, 0]
            );
            assert_eq!(
                [layers[1].color.r, layers[1].color.g, layers[1].color.b],
                extra
            );
            found += 1;
        }
    }
    assert!(found > 0, "source {id:?} must own an actual painted frame");
}

fn capture(html: &str) -> (PreparedPaintScene, DecodedScreenshot) {
    let assets = turbo_dom_raster::ImageAssets::new();
    let mut options = ScreenshotOptions::default();
    options.omit_background = true;
    let scene = PreparedPaintScene::from_html(html, "", PAGE, &assets, &options).unwrap();
    let legacy = PreparedScreenshot::new(html, "", PAGE, &assets, &options)
        .rgba()
        .unwrap();
    assert!(scene
        .layout()
        .paint_metadata()
        .unwrap()
        .supports_component_paint());
    (scene, legacy)
}

#[test]
fn table_grid_aliases_keep_distinct_extra_layers_when_first_shadow_matches() {
    let html = "<body style='margin:0'><div style='position:relative;width:100px;height:90px'><table style='border-spacing:0;width:10px;height:10px;box-shadow:20px 0 red,40px 0 blue'><tr><td style='padding:0;width:10px;height:10px'></td></tr></table><table style='position:absolute;left:0;top:40px;border-spacing:0;width:10px;height:10px;box-shadow:20px 0 red,40px 0 green'><tr><td style='padding:0;width:10px;height:10px'></td></tr></table></div></body>";
    let (scene, legacy) = capture(html);
    let a = scene.source_at_path(&[0, 1, 0, 0]).unwrap();
    let b = scene.source_at_path(&[0, 1, 0, 1]).unwrap();
    let a_id = scene
        .layout()
        .sources()
        .iter()
        .find(|source| source.path == [0, 1, 0, 0])
        .unwrap()
        .id;
    let b_id = scene
        .layout()
        .sources()
        .iter()
        .find(|source| source.path == [0, 1, 0, 1])
        .unwrap()
        .id;
    layers_for(&scene, a_id, [0, 0, 255]);
    layers_for(&scene, b_id, [0, 128, 0]);
    let a = scene
        .component_rgba(&scene.select(&a).unwrap(), PAGE, 1.0)
        .unwrap();
    let b = scene
        .component_rgba(&scene.select(&b).unwrap(), PAGE, 1.0)
        .unwrap();
    for (x, y, expected) in [
        (25, 5, [255, 0, 0, 255]),
        (45, 5, [0, 0, 255, 255]),
        (25, 45, [255, 0, 0, 255]),
        (45, 45, [0, 128, 0, 255]),
    ] {
        assert_eq!(
            pixel(&legacy, x, y),
            expected,
            "independent legacy at {x},{y}"
        );
        let (selected, omitted) = if y < 20 { (&a, &b) } else { (&b, &a) };
        assert_eq!(pixel(selected, x, y), expected);
        assert_eq!(pixel(omitted, x, y), [0, 0, 0, 0]);
    }
}

#[test]
fn split_inline_alias_does_not_assign_its_extra_shadow_to_lifted_block() {
    let html = "<body style='margin:0'><div style='width:100px;font-size:10px;line-height:10px'><span style='box-shadow:20px 0 red,40px 0 blue'><span style='display:inline-block;width:10px;height:10px'></span><div style='width:10px;height:10px;box-shadow:20px 0 red,40px 0 green'></div><span style='display:inline-block;width:10px;height:10px'></span></span></div></body>";
    let (scene, legacy) = capture(html);
    let inline_path = [0, 1, 0, 0];
    let block_path = [0, 1, 0, 0, 1];
    let inline_id = scene
        .layout()
        .sources()
        .iter()
        .find(|source| source.path == inline_path)
        .unwrap()
        .id;
    let block_id = scene
        .layout()
        .sources()
        .iter()
        .find(|source| source.path == block_path)
        .unwrap()
        .id;
    layers_for(&scene, inline_id, [0, 0, 255]);
    layers_for(&scene, block_id, [0, 128, 0]);
    let inline = scene
        .component_rgba(
            &scene.select(&scene.source(inline_id).unwrap()).unwrap(),
            PAGE,
            1.0,
        )
        .unwrap();
    let block = scene
        .component_rgba(
            &scene.select(&scene.source(block_id).unwrap()).unwrap(),
            PAGE,
            1.0,
        )
        .unwrap();
    for (x, y, expected) in [
        (25, 5, [255, 0, 0, 255]),
        (45, 5, [0, 0, 255, 255]),
        (25, 17, [255, 0, 0, 255]),
        (45, 17, [0, 128, 0, 255]),
    ] {
        assert_eq!(
            pixel(&legacy, x, y),
            expected,
            "independent legacy at {x},{y}"
        );
        assert_eq!(pixel(&inline, x, y), expected);
        let expected_block = if y < 10 { [0, 0, 0, 0] } else { expected };
        assert_eq!(pixel(&block, x, y), expected_block);
    }
}
