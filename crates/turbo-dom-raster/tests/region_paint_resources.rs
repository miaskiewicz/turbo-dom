//! Public crop equivalence for sparse repeated image and spaced gradient sources.
use turbo_dom_raster::{
    ImageAssets, PreparedScreenshot, ScreenshotOptions, ScreenshotRect, Viewport,
};

#[test]
fn sparse_background_sources_match_the_native_full_paint_crop() {
    let fonts = turbo_dom_layout::test_support::fixture_fonts();
    let source = tiny_skia::Pixmap::from_vec(
        vec![
            255, 0, 0, 255, 0, 128, 0, 128, 0, 0, 255, 255, 64, 64, 0, 64,
        ],
        tiny_skia::IntSize::from_wh(2, 2).unwrap(),
    )
    .unwrap();
    let images: ImageAssets = [("tile.png".into(), source.encode_png().unwrap())]
        .into_iter()
        .collect();
    let mut options = ScreenshotOptions::default();
    options.fonts = Some(&fonts);
    for background in [
        "background-image:url(tile.png);background-size:2px 2px;background-repeat:repeat",
        "background-image:linear-gradient(red,blue);background-size:4px 3px;background-repeat:space",
    ] {
        let css = format!("body{{margin:0}}div{{width:31px;height:29px;{background}}}");
        let scene = PreparedScreenshot::new("<div></div>", &css, Viewport { width: 40, height: 40 }, &images, &options);
        let area = ScreenshotRect { x: 3., y: 4., width: 11., height: 13. };
        let reference = scene.region(area).unwrap().unwrap();
        let actual = scene.paint_region(area).unwrap().unwrap();
        assert_eq!(actual.region, reference, "{background}");
        assert!(actual.region.image.rgba().as_chunks::<4>().0.iter().any(|p| p[0] != p[2]), "fixture has colored pixels");
        assert!(actual.allocations.image_source_bytes > 0);
    }
}
