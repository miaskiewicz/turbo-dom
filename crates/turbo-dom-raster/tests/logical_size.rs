use turbo_dom_raster::{
    screenshot_png_with_options, DecodedScreenshot, ImageAssets, ScreenshotOptions, Viewport,
};

#[test]
fn logical_image_size_controls_screenshot_pixels() {
    let mut images = ImageAssets::new();
    let red = DecodedScreenshot::new(1, 1, vec![255, 0, 0, 255])
        .unwrap()
        .png()
        .unwrap();
    images.insert("pixel".into(), red);
    let png = screenshot_png_with_options(
        "<style>body{margin:0}img{inline-size:52px;block-size:52px}</style><img src='pixel'>",
        "",
        Viewport {
            width: 100,
            height: 100,
        },
        &images,
        &ScreenshotOptions::default(),
    )
    .unwrap();
    let pixels = image::load_from_memory(&png).unwrap().to_rgba8();
    assert_eq!(pixels.get_pixel(20, 20).0, [255, 0, 0, 255]);
    assert_eq!(pixels.get_pixel(60, 20).0, [255, 255, 255, 255]);
    assert_eq!(pixels.get_pixel(20, 60).0, [255, 255, 255, 255]);
}
