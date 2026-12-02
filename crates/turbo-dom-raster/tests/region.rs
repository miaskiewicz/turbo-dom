use turbo_dom_raster::{
    DevicePixelRect, ImageAssets, PreparedScreenshot, ScreenshotMask, ScreenshotOptions,
    ScreenshotRect, Viewport,
};

#[test]
fn region_equals_full_png_pixels_with_overlap_clip_transform_mask_and_alpha() {
    let html = "<style>body{margin:0;background:transparent}.clip{overflow:hidden;width:7px;height:6px;background:#00ff0080}.wide{width:10px;height:4px;background:red;transform:translateX(2px)}.top{position:absolute;left:3px;top:2px;width:3px;height:3px;background:blue}</style><div class=clip><div class=wide></div></div><div class=top></div>";
    let masks = [ScreenshotMask {
        rect: ScreenshotRect {
            x: 4.0,
            y: 3.0,
            width: 1.0,
            height: 1.0,
        },
        color: [255, 0, 255, 128],
    }];
    for scale in [1.0, 1.25, 2.0] {
        let mut options = ScreenshotOptions::default();
        options.device_scale = scale;
        options.omit_background = true;
        options.masks = &masks;
        let scene = PreparedScreenshot::new(
            html,
            "",
            Viewport {
                width: 10,
                height: 8,
            },
            &ImageAssets::new(),
            &options,
        );
        let full = image::load_from_memory(&scene.png().unwrap())
            .unwrap()
            .to_rgba8();
        assert!(full.pixels().any(|pixel| pixel.0[3] == 0));
        assert!(full
            .pixels()
            .any(|pixel| pixel.0[3] > 0 && pixel.0[3] < 255));
        let decoded = scene.rgba().unwrap();
        assert_eq!(decoded.rgba(), full.as_raw());
        let region = scene
            .region(ScreenshotRect {
                x: -0.25,
                y: 1.25,
                width: 8.0,
                height: 8.0,
            })
            .unwrap()
            .unwrap();
        let bounds = region.bounds;
        let expected =
            image::imageops::crop_imm(&full, bounds.x, bounds.y, bounds.width, bounds.height)
                .to_image();
        assert_eq!(region.image.rgba(), expected.as_raw());
        let roundtrip = image::load_from_memory(&region.image.png().unwrap())
            .unwrap()
            .to_rgba8();
        assert_eq!(roundtrip.as_raw(), expected.as_raw());
    }
}

#[test]
fn page_coordinates_do_not_scroll_or_resize_and_preserve_full_source_budget() {
    let scene = PreparedScreenshot::new(
        "<body style='margin:0;height:20px;background:red'>",
        "",
        Viewport {
            width: 8,
            height: 8,
        },
        &ImageAssets::new(),
        &ScreenshotOptions::default(),
    );
    assert!(scene
        .region(ScreenshotRect {
            x: 0.0,
            y: 8.0,
            width: 2.0,
            height: 2.0
        })
        .unwrap()
        .is_none());
    let mut full_page = ScreenshotOptions::default();
    full_page.full_page = true;
    let scene = PreparedScreenshot::new(
        "<body style='margin:0;height:20px;background:red'>",
        "",
        Viewport {
            width: 8,
            height: 8,
        },
        &ImageAssets::new(),
        &full_page,
    );
    assert_eq!(
        scene
            .region(ScreenshotRect {
                x: 0.0,
                y: 8.0,
                width: 2.0,
                height: 2.0
            })
            .unwrap()
            .unwrap()
            .bounds,
        DevicePixelRect {
            x: 0,
            y: 8,
            width: 2,
            height: 2
        }
    );
    let huge = PreparedScreenshot::new(
        "",
        "",
        Viewport {
            width: 32768,
            height: 32768,
        },
        &ImageAssets::new(),
        &ScreenshotOptions::default(),
    );
    assert!(huge
        .region(ScreenshotRect {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0
        })
        .is_err());
}

#[test]
fn supported_device_aligned_region_pixels_match_current_stable_chrome() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/region_chrome158.json")).unwrap();
    assert_eq!(fixture["chrome"], "158.0.8127.88");
    for case in fixture["cases"].as_array().unwrap() {
        let decode = |key: &str| {
            let png: Vec<u8> = case[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| u8::try_from(v.as_u64().unwrap()).unwrap())
                .collect();
            image::load_from_memory(&png).unwrap().to_rgba8()
        };
        let scale = case["scale"].as_f64().unwrap();
        let mut options = ScreenshotOptions::default();
        options.device_scale = scale;
        options.omit_background = true;
        let scene = PreparedScreenshot::new(
            case["html"].as_str().unwrap(),
            "",
            Viewport {
                width: 16,
                height: 16,
            },
            &ImageAssets::new(),
            &options,
        );
        let region = scene
            .region(ScreenshotRect {
                x: 4.0,
                y: 4.0,
                width: 8.0,
                height: 8.0,
            })
            .unwrap()
            .unwrap();
        let chrome = decode("region_png");
        assert_eq!(
            (region.image.width(), region.image.height()),
            chrome.dimensions()
        );
        assert_eq!(region.image.rgba(), chrome.as_raw(), "scale={scale}");
        let full = decode("full_png");
        let b = region.bounds;
        let reference = image::imageops::crop_imm(&full, b.x, b.y, b.width, b.height).to_image();
        assert_eq!(
            region.image.rgba(),
            reference.as_raw(),
            "Chrome full crop scale={scale}"
        );
    }
}

#[test]
fn enormous_finite_regions_clip_before_integer_conversion() {
    let scene = PreparedScreenshot::new(
        "<body style='background:red'>",
        "",
        Viewport {
            width: 8,
            height: 8,
        },
        &ImageAssets::new(),
        &ScreenshotOptions::default(),
    );
    let outside = ScreenshotRect {
        x: f32::MAX,
        y: 0.0,
        width: f32::MAX,
        height: 1.0,
    };
    assert!(scene.region(outside).unwrap().is_none());
    let spanning = ScreenshotRect {
        x: -f32::MAX / 2.0,
        y: -f32::MAX / 2.0,
        width: f32::MAX,
        height: f32::MAX,
    };
    let region = scene.region(spanning).unwrap().unwrap();
    assert_eq!(
        region.bounds,
        DevicePixelRect {
            x: 0,
            y: 0,
            width: 8,
            height: 8
        }
    );
    assert_eq!(region.image, scene.rgba().unwrap());
}
