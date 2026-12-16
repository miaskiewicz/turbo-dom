//! Chrome 158.0.8127.88 interior pixels for a transformed inset clip.
use turbo_dom_raster::{screenshot_png, Viewport};

#[test]
fn inset_clip_uses_transformed_border_box() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-inset-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "15a83bec309784841fcfcf1f97e8fcf33a312e54daea273a5bb9c22ba5117bf8"
    );
    let png = screenshot_png(
        html,
        Viewport {
            width: 200,
            height: 200,
        },
    )
    .unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    // Chrome 158 headless, device scale 1, same fixture and window width.
    for (x, y, red) in [
        (49, 40, false),
        (50, 40, true),
        (127, 40, true),
        (128, 40, false),
        (60, 35, false),
        (60, 36, true),
    ] {
        let pixel = pixels.pixel(x, y).unwrap();
        let got = [pixel.red(), pixel.green(), pixel.blue()];
        let expected = if red { [255, 0, 0] } else { [0, 255, 255] };
        assert_eq!(got, expected, "pixel {x},{y}");
    }
}

#[test]
fn rounded_inset_clip_matches_chrome158_pixels() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-round-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "92876b40a3dd0a35e1650edceebbb93b4bc3c1f14628f4c45fd6c7c9c7f4e914"
    );
    let png = screenshot_png(
        html,
        Viewport {
            width: 200,
            height: 200,
        },
    )
    .unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    for (x, y, red) in [
        (35, 37, false),
        (54, 37, true),
        (35, 56, true),
        (80, 50, true),
    ] {
        let pixel = pixels.pixel(x, y).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn scaled_fitted_round_clip_matches_chrome158_pixels() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-round-scale-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "a2e0541d76a989a56b1998741c03a6ab8976972e24c237638b627e4dd0ef9a17"
    );
    let png = screenshot_png(
        html,
        Viewport {
            width: 400,
            height: 300,
        },
    )
    .unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    for (x, y, red) in [
        (45, 32, false),
        (124, 32, true),
        (45, 51, true),
        (100, 50, true),
    ] {
        let pixel = pixels.pixel(x, y).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn elliptical_inset_clip_matches_chrome158_pixels() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-ellipse-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "4fd5456440e3754a137f1aa45989aba66b932dd8b73e52516527fadf04bdae96"
    );
    let png = screenshot_png(
        html,
        Viewport {
            width: 400,
            height: 300,
        },
    )
    .unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    for (x, y, red) in [
        (35, 37, false),
        (74, 37, true),
        (35, 46, true),
        (143, 37, false),
        (134, 37, true),
        (143, 56, true),
    ] {
        let pixel = pixels.pixel(x, y).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn percentage_inset_radius_matches_chrome158_pixels() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-percent-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "7a8829b0644c4d3e44e3e10f88f2468453afdf22ac12c447efad08af5f39b091"
    );
    let png = screenshot_png(
        html,
        Viewport {
            width: 400,
            height: 300,
        },
    )
    .unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    for (x, y, red) in [
        (35, 37, false),
        (78, 37, true),
        (143, 37, false),
        (100, 50, true),
    ] {
        let pixel = pixels.pixel(x, y).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn zoomed_fitted_ellipses_match_chrome158_pixels() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-zoom-ellipse-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "be19e3f12f969f99a3a1a9b61e94c1cd1362083399bbefe1aa28232ac77c26e1"
    );
    let scaled = html
        .replace(
            "left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px",
            "left:30px;top:30px;width:150px;height:120px;padding:7.5px 15px;border:7.5px",
        )
        .replace(
            "zoom:1.5;transform:translate(4px,6px)",
            "transform:translate(6px,9px)",
        )
        .replace(
            "inset(10px round 100px 20px 10px 80px / 20px 100px 30px 60px)",
            "inset(15px round 150px 30px 15px 120px / 30px 150px 45px 90px)",
        );
    let png = screenshot_png(
        &scaled,
        Viewport {
            width: 400,
            height: 400,
        },
    )
    .unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    for (x, y, red) in [
        (52, 55, false),
        (145, 55, true),
        (53, 80, true),
        (215, 55, false),
        (200, 100, true),
        (100, 100, true),
    ] {
        let pixel = pixels.pixel(x, y).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn zero_axis_inset_radius_matches_chrome158_pixels() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-zero-radius-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "6b8e0d951f2e17421c19549b57513167c31dd5a78775f73a5f9797d1db27cfa7"
    );
    let png = screenshot_png(
        html,
        Viewport {
            width: 400,
            height: 300,
        },
    )
    .unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    for (x, y, red) in [
        (35, 37, true),
        (33, 37, false),
        (143, 37, true),
        (144, 37, false),
    ] {
        let pixel = pixels.pixel(x, y).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn circle_clip_matches_chrome158_pixels() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-circle-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "a0c3bb8989ff994461bc4954a5683936be2265145a14bd2cc94a432cb5c792c7"
    );
    let png = screenshot_png(
        html,
        Viewport {
            width: 400,
            height: 300,
        },
    )
    .unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    for (x, y, red) in [
        (47, 57, false),
        (76, 57, true),
        (76, 86, true),
        (106, 86, false),
    ] {
        let pixel = pixels.pixel(x, y).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn ellipse_shape_clip_matches_chrome158_pixels() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-ellipse-shape-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "0d485f441f04023bec7284f222815e5ef3b2236eef6bf831ad772430163cf058"
    );
    let png = screenshot_png(
        html,
        Viewport {
            width: 400,
            height: 300,
        },
    )
    .unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    for (x, y, red) in [
        (76, 65, false),
        (76, 67, true),
        (26, 86, true),
        (24, 86, true),
        (76, 86, true),
    ] {
        let pixel = pixels.pixel(x, y).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn xywh_clip_matches_chrome158_pixels() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-xywh-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "16916a727bb4667d4535b64ba54d394de42e549d8632b87eef853f0ddcdddb6a"
    );
    let png = screenshot_png(
        html,
        Viewport {
            width: 400,
            height: 300,
        },
    )
    .unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    for (x, y, red) in [
        (38, 47, false),
        (63, 47, true),
        (38, 56, true),
        (101, 47, false),
        (76, 65, true),
    ] {
        let pixel = pixels.pixel(x, y).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn rect_shape_clip_matches_chrome158_pixels() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-rect-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "f89bde7b15a1a0d2c055982f3575a44c45392a00e7970d363c168bcf04218b72"
    );
    let png = screenshot_png(
        html,
        Viewport {
            width: 400,
            height: 300,
        },
    )
    .unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    for (x, y, red) in [
        (45, 37, false),
        (54, 37, true),
        (45, 46, true),
        (127, 37, false),
        (100, 60, true),
    ] {
        let pixel = pixels.pixel(x, y).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn fractional_zoomed_xywh_matches_chrome158_pixels() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-xywh-zoom-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "36fcfb4351863deb4c1bb1ee8855f49393f85d5d161727f26b0fb7f639a90649"
    );
    // Native static screenshot does not apply host CSS zoom, so present the
    // equivalent pre-scaled geometry to its renderer.
    let scaled = html
        .replace(
            "left:20px;top:20px;width:100px;height:80px;padding:5px 10px;border:5px",
            "left:30px;top:30px;width:150px;height:120px;padding:7.5px 15px;border:7.5px",
        )
        .replace(
            "zoom:1.5;transform:translate(4px,6px)",
            "transform:translate(6px,9px)",
        )
        .replace(
            "xywh(10.25px 20.5px 50.25px 40.25px)",
            "xywh(15.375px 30.75px 75.375px 60.375px)",
        );
    let png = screenshot_png(
        &scaled,
        Viewport {
            width: 400,
            height: 400,
        },
    )
    .unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    for (x, y, red) in [(52, 72, true), (127, 72, false), (100, 100, true)] {
        let pixel = pixels.pixel(x, y).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn calculated_clip_matches_chrome158_pixels() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-calc-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "44209e90e371d97b0e59282d9d81f7dc373fdee0da4173a4b48520685f94d316"
    );
    let png = screenshot_png(
        html,
        Viewport {
            width: 400,
            height: 300,
        },
    )
    .unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    for (x, y, red) in [
        (38, 46, true),
        (101, 46, true),
        (102, 46, false),
        (40, 46, true),
    ] {
        let pixel = pixels.pixel(x, y).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn polygon_clip_matches_chrome158_pixels() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-polygon-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "164e9bfccd7e60b7cedd8bf4be991ce85b78302382085be2e8e1a1da9d6b86c5"
    );
    let png = screenshot_png(
        html,
        Viewport {
            width: 400,
            height: 300,
        },
    )
    .unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    for (x, y, red) in [
        (30, 30, true),
        (140, 30, true),
        (140, 90, false),
        (30, 90, true),
    ] {
        let pixel = pixels.pixel(x, y).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn polygon_svg_matches_chrome158_pixels() {
    let html = include_str!("fixtures/clip-path-polygon-chrome158.html");
    let svg = turbo_dom_raster::screenshot_svg(
        html,
        Viewport {
            width: 400,
            height: 300,
        },
    )
    .unwrap();
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
    let mut pixels = resvg::tiny_skia::Pixmap::new(400, 300).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut pixels.as_mut(),
    );
    for (x, y, red) in [
        (30, 30, true),
        (140, 30, true),
        (140, 90, false),
        (30, 90, true),
    ] {
        let pixel = pixels.pixel(x, y).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn evenodd_polygon_matches_chrome158_png_and_svg() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-polygon-evenodd-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "2cb21d806583ccf0a37f6f86ff6477d9614dbd4c96c1afaa80611b86196ac93e"
    );
    let viewport = Viewport {
        width: 400,
        height: 300,
    };
    let png = screenshot_png(html, viewport).unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    assert_eq!(
        [
            pixels.pixel(70, 60).unwrap().red(),
            pixels.pixel(70, 60).unwrap().green(),
            pixels.pixel(70, 60).unwrap().blue()
        ],
        [0, 255, 255]
    );
    let svg = turbo_dom_raster::screenshot_svg(html, viewport).unwrap();
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
    let mut image = resvg::tiny_skia::Pixmap::new(400, 300).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut image.as_mut(),
    );
    let pixel = image.pixel(70, 60).unwrap();
    assert_eq!([pixel.red(), pixel.green(), pixel.blue()], [0, 255, 255]);
    let nonzero = html.replace("polygon(evenodd,", "polygon(nonzero,");
    let png = screenshot_png(&nonzero, viewport).unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let pixel = pixels.pixel(70, 60).unwrap();
    assert_eq!([pixel.red(), pixel.green(), pixel.blue()], [255, 0, 0]);
}

#[test]
fn polygon_promoted_fixed_descendant_matches_chrome158() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-polygon-promotion-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "7a2a27d9d7661905d7ebd3e2d0b9d320dd2611540078e5fcbd5579f91982d789"
    );
    let viewport = Viewport {
        width: 400,
        height: 300,
    };
    let png = screenshot_png(html, viewport).unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let svg = turbo_dom_raster::screenshot_svg(html, viewport).unwrap();
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
    let mut image = resvg::tiny_skia::Pixmap::new(400, 300).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut image.as_mut(),
    );
    for (x, y, red) in [
        (30, 30, true),
        (140, 30, false),
        (140, 90, false),
        (30, 90, true),
        (10, 10, false),
    ] {
        let expected = if red { [255, 0, 0] } else { [0, 255, 255] };
        let a = pixels.pixel(x, y).unwrap();
        let b = image.pixel(x, y).unwrap();
        assert_eq!([a.red(), a.green(), a.blue()], expected, "PNG {x},{y}");
        assert_eq!([b.red(), b.green(), b.blue()], expected, "SVG {x},{y}");
    }
}

#[test]
fn polygon_sidecar_survives_prepared_scene_transfer() {
    let html = include_str!("fixtures/clip-path-polygon-chrome158.html");
    let viewport = Viewport {
        width: 400,
        height: 300,
    };
    let scene = turbo_dom_raster::PreparedPaintScene::from_html(
        html,
        "",
        viewport,
        &turbo_dom_raster::ImageAssets::new(),
        &turbo_dom_raster::ScreenshotOptions::default(),
    )
    .unwrap();
    let screenshot = scene
        .screenshot(
            400,
            300,
            turbo_dom_layout::Rgba {
                r: 0,
                g: 255,
                b: 255,
                a: 255,
            },
            1.0,
        )
        .unwrap();
    let png = screenshot.png().unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    for (x, y, red) in [
        (30, 30, true),
        (140, 30, true),
        (140, 90, false),
        (30, 90, true),
    ] {
        let pixel = pixels.pixel(x, y).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn polygon_sidecar_survives_prepared_region_paint() {
    let html = include_str!("fixtures/clip-path-polygon-chrome158.html");
    let viewport = Viewport {
        width: 400,
        height: 300,
    };
    let scene = turbo_dom_raster::PreparedScreenshot::new(
        html,
        "",
        viewport,
        &turbo_dom_raster::ImageAssets::new(),
        &turbo_dom_raster::ScreenshotOptions::default(),
    );
    let rect = turbo_dom_raster::ScreenshotRect {
        x: 25.0,
        y: 25.0,
        width: 130.0,
        height: 100.0,
    };
    let full = scene.region(rect).unwrap().unwrap();
    let window = scene.paint_region(rect).unwrap().unwrap();
    assert_eq!(full.bounds, window.region.bounds);
    assert_eq!(full.image.rgba(), window.region.image.rgba());
}

#[test]
fn zoomed_polygon_promoted_descendant_matches_chrome158() {
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-polygon-zoom-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "a7c1a6451ba134bb104724c304eef38b3d37708e8287907ad194284943e06721"
    );
    // Live hosts scale the used lengths before layout and paint.
    let scaled = html
        .replace(
            "left:20px;top:20px;width:130px;height:100px;zoom:1.5",
            "left:30px;top:30px;width:195px;height:150px",
        )
        .replace(
            "polygon(10px 10px,110px 10px,10px 90px)",
            "polygon(15px 15px,165px 15px,15px 135px)",
        )
        .replace("width:200px;height:200px", "width:300px;height:300px");
    let viewport = Viewport {
        width: 400,
        height: 400,
    };
    let png = screenshot_png(&scaled, viewport).unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let svg = turbo_dom_raster::screenshot_svg(&scaled, viewport).unwrap();
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
    let mut image = resvg::tiny_skia::Pixmap::new(400, 400).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut image.as_mut(),
    );
    for (x, y, red) in [
        (40, 40, false),
        (50, 50, true),
        (100, 50, true),
        (180, 50, true),
        (50, 150, true),
        (100, 100, true),
        (140, 100, false),
        (60, 130, true),
    ] {
        let expected = if red { [255, 0, 0] } else { [0, 255, 255] };
        let a = pixels.pixel(x, y).unwrap();
        let b = image.pixel(x, y).unwrap();
        assert_eq!([a.red(), a.green(), a.blue()], expected, "PNG {x},{y}");
        assert_eq!([b.red(), b.green(), b.blue()], expected, "SVG {x},{y}");
    }
}

#[test]
fn fractional_polygon_edge_matches_chrome158() {
    // This isolates the clip mask on a promoted child. Native own-box
    // background edge coverage can differ from Chrome at fractional offsets.
    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-polygon-fraction-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "54322fd17d77418e041ffc309348b22e44df0d185c4496d6abc0dfcb096f0f57"
    );
    let png = screenshot_png(
        html,
        Viewport {
            width: 400,
            height: 400,
        },
    )
    .unwrap();
    let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let svg = turbo_dom_raster::screenshot_svg(
        html,
        Viewport {
            width: 400,
            height: 400,
        },
    )
    .unwrap();
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
    let mut svg_pixels = resvg::tiny_skia::Pixmap::new(400, 400).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut svg_pixels.as_mut(),
    );

    for (x, y, expected) in [
        (20, 30, [128, 127, 127]),
        (21, 30, [255, 0, 0]),
        (30, 20, [128, 127, 127]),
        (20, 20, [64, 191, 191]),
    ] {
        let p = pixels.pixel(x, y).unwrap();
        let s = svg_pixels.pixel(x, y).unwrap();
        for (actual, expected) in [s.red(), s.green(), s.blue()].into_iter().zip(expected) {
            assert!(
                actual.abs_diff(expected) <= 1,
                "SVG {x},{y}: {actual} vs {expected}"
            );
        }

        for (actual, expected) in [p.red(), p.green(), p.blue()].into_iter().zip(expected) {
            assert!(
                actual.abs_diff(expected) <= 1,
                "{x},{y}: {actual} vs {expected}"
            );
        }
    }
}

#[test]
fn narrowed_legacy_and_polygon_clip_reports_unavailable() {
    let html = "<div style='position:absolute;width:100px;height:80px;clip:rect(0px,30px,30px,0px);clip-path:polygon(0 0,100% 0,0 100%)'></div>";
    let error = screenshot_png(
        html,
        Viewport {
            width: 200,
            height: 200,
        },
    )
    .unwrap_err();
    assert_eq!(error, "polygon clip reference unavailable");
}

#[test]
fn linear_path_clip_matches_chrome158() {
    fn certify(
        nodes: &mut [turbo_dom_layout::StyledNode],
        path: &mut Vec<usize>,
        ids: &mut Vec<turbo_dom_layout::layout_snapshot::SourceIdentity>,
    ) {
        use turbo_dom_layout::layout_snapshot::{SourceId, SourceIdentity};
        for (index, node) in nodes.iter_mut().enumerate() {
            path.push(index);
            ids.push(SourceIdentity {
                id: SourceId(ids.len() as u64 + 1),
                path: path.clone(),
            });
            if let turbo_dom_layout::StyledNode::Element(element) = node {
                element.style = element
                    .style
                    .clone()
                    .with_native_clip_context_from(&element.style, 1.0);
                certify(&mut element.children, path, ids);
            }
            path.pop();
        }
    }

    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-linear-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "7ae82cde191cf564ea22ea21d37f790d3d55e989732fc71d0bd918450a97722c"
    );
    let viewport = Viewport {
        width: 400,
        height: 400,
    };
    let static_png = screenshot_png(html, viewport).unwrap();
    let static_pixels = tiny_skia::Pixmap::decode_png(&static_png).unwrap();
    for (x, y, red) in [
        (30, 30, true),
        (140, 30, false),
        (140, 90, false),
        (30, 90, true),
    ] {
        let p = static_pixels.pixel(x, y).unwrap();
        assert_eq!(
            [p.red(), p.green(), p.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] }
        );
    }
    let scene = turbo_dom_raster::PreparedPaintScene::from_html(
        html,
        "",
        viewport,
        &turbo_dom_raster::ImageAssets::new(),
        &turbo_dom_raster::ScreenshotOptions::default(),
    )
    .unwrap();
    assert!(scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .svg()
        .is_ok());
    let sibling = html.replace("<div id=a>", "<div style='zoom:2'></div><div id=a>");
    assert!(screenshot_png(&sibling, viewport).is_ok());
    let zoomed = html
        .replace("<div id=a>", "<div style='zoom:1.5'><div id=a>")
        .replace("</div>\n", "</div></div>\n");
    assert_eq!(
        screenshot_png(&zoomed, viewport).unwrap_err(),
        "vector clip representation unavailable"
    );
    let tree = turbo_dom_layout::parse_html_tree(html);
    let mut styled = turbo_dom_layout::style_html_tree(
        &tree,
        "",
        400.0,
        &turbo_dom_layout::HtmlOptions::default(),
    );
    let mut identities = Vec::new();
    certify(&mut styled, &mut Vec::new(), &mut identities);
    let fonts = turbo_dom_layout::FontRegistry::new();
    let decoded = turbo_dom_raster::PaintImages::default();
    let resolver = turbo_dom_raster::PaintImageResolver(&decoded);
    let images = turbo_dom_layout::ImageCtx {
        resolver: &resolver,
        body_height: None,
    };
    let inputs = turbo_dom_layout::layout_snapshot::SnapshotInputs {
        width: 400.0,
        height: 400.0,
        fonts: &fonts,
        images: &images,
    };
    let scene = turbo_dom_raster::PreparedPaintScene::from_styled(
        &styled,
        &identities,
        &inputs,
        std::collections::HashMap::default(),
    )
    .unwrap();
    let png = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .png()
        .unwrap();
    let image = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let svg = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .svg()
        .unwrap();
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
    let mut svg_image = resvg::tiny_skia::Pixmap::new(400, 400).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut svg_image.as_mut(),
    );
    for (x, y, red) in [
        (30, 30, true),
        (140, 30, false),
        (140, 90, false),
        (30, 90, true),
    ] {
        let p = image.pixel(x, y).unwrap();
        let svg = svg_image.pixel(x, y).unwrap();
        assert_eq!(
            [svg.red(), svg.green(), svg.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "SVG {x},{y}"
        );
        assert_eq!(
            [p.red(), p.green(), p.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn zoomed_linear_path_clip_matches_chrome158() {
    fn certify(
        nodes: &mut [turbo_dom_layout::StyledNode],
        path: &mut Vec<usize>,
        ids: &mut Vec<turbo_dom_layout::layout_snapshot::SourceIdentity>,
    ) {
        use turbo_dom_layout::layout_snapshot::{SourceId, SourceIdentity};
        for (index, node) in nodes.iter_mut().enumerate() {
            path.push(index);
            ids.push(SourceIdentity {
                id: SourceId(ids.len() as u64 + 1),
                path: path.clone(),
            });
            if let turbo_dom_layout::StyledNode::Element(element) = node {
                element.style = element
                    .style
                    .clone()
                    .with_native_clip_context_from(&element.style, 1.5);
                certify(&mut element.children, path, ids);
            }
            path.pop();
        }
    }

    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-linear-zoom-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "2cf99822dd63101cc05bad4f06b07b18dddf99ce2800b17d56fb814fd6c1eecb"
    );
    let used = html.replace(
        "left:20px;top:20px;width:130px;height:100px;zoom:1.5",
        "left:30px;top:30px;width:195px;height:150px",
    );
    let tree = turbo_dom_layout::parse_html_tree(&used);
    let mut styled = turbo_dom_layout::style_html_tree(
        &tree,
        "",
        400.0,
        &turbo_dom_layout::HtmlOptions::default(),
    );
    let mut identities = Vec::new();
    certify(&mut styled, &mut Vec::new(), &mut identities);
    let fonts = turbo_dom_layout::FontRegistry::new();
    let decoded = turbo_dom_raster::PaintImages::default();
    let resolver = turbo_dom_raster::PaintImageResolver(&decoded);
    let images = turbo_dom_layout::ImageCtx {
        resolver: &resolver,
        body_height: None,
    };
    let inputs = turbo_dom_layout::layout_snapshot::SnapshotInputs {
        width: 400.0,
        height: 400.0,
        fonts: &fonts,
        images: &images,
    };
    let scene = turbo_dom_raster::PreparedPaintScene::from_styled(
        &styled,
        &identities,
        &inputs,
        std::collections::HashMap::default(),
    )
    .unwrap();
    let png = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .png()
        .unwrap();
    let image = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let svg = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .svg()
        .unwrap();
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
    let mut svg_image = resvg::tiny_skia::Pixmap::new(400, 400).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut svg_image.as_mut(),
    );
    for (x, y, red) in [
        (40, 40, true),
        (200, 40, true),
        (200, 100, false),
        (40, 160, true),
        (120, 80, true),
        (120, 130, false),
    ] {
        let p = image.pixel(x, y).unwrap();
        let svg = svg_image.pixel(x, y).unwrap();
        assert_eq!(
            [svg.red(), svg.green(), svg.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "SVG {x},{y}"
        );
        assert_eq!(
            [p.red(), p.green(), p.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn linear_path_holes_match_chrome158() {
    fn certify(
        nodes: &mut [turbo_dom_layout::StyledNode],
        path: &mut Vec<usize>,
        ids: &mut Vec<turbo_dom_layout::layout_snapshot::SourceIdentity>,
    ) {
        use turbo_dom_layout::layout_snapshot::{SourceId, SourceIdentity};
        for (index, node) in nodes.iter_mut().enumerate() {
            path.push(index);
            ids.push(SourceIdentity {
                id: SourceId(ids.len() as u64 + 1),
                path: path.clone(),
            });
            if let turbo_dom_layout::StyledNode::Element(element) = node {
                element.style = element
                    .style
                    .clone()
                    .with_native_clip_context_from(&element.style, 1.0);
                certify(&mut element.children, path, ids);
            }
            path.pop();
        }
    }

    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-holes-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "ebc7fd8bf780285caa7035532ad3217f0a1d562b8ef85d9b773be88d7a2c0414"
    );
    let tree = turbo_dom_layout::parse_html_tree(html);
    let mut styled = turbo_dom_layout::style_html_tree(
        &tree,
        "",
        400.0,
        &turbo_dom_layout::HtmlOptions::default(),
    );
    let mut identities = Vec::new();
    certify(&mut styled, &mut Vec::new(), &mut identities);
    let fonts = turbo_dom_layout::FontRegistry::new();
    let decoded = turbo_dom_raster::PaintImages::default();
    let resolver = turbo_dom_raster::PaintImageResolver(&decoded);
    let images = turbo_dom_layout::ImageCtx {
        resolver: &resolver,
        body_height: None,
    };
    let inputs = turbo_dom_layout::layout_snapshot::SnapshotInputs {
        width: 400.0,
        height: 400.0,
        fonts: &fonts,
        images: &images,
    };
    let scene = turbo_dom_raster::PreparedPaintScene::from_styled(
        &styled,
        &identities,
        &inputs,
        std::collections::HashMap::default(),
    )
    .unwrap();
    let png = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .png()
        .unwrap();
    let image = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let svg = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .svg()
        .unwrap();
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
    let mut svg_image = resvg::tiny_skia::Pixmap::new(400, 400).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut svg_image.as_mut(),
    );
    for (x, y, red) in [
        (30, 30, true),
        (70, 60, false),
        (140, 30, true),
        (140, 90, true),
        (30, 90, true),
        (100, 70, false),
    ] {
        let p = image.pixel(x, y).unwrap();
        let svg = svg_image.pixel(x, y).unwrap();
        assert_eq!(
            [svg.red(), svg.green(), svg.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "SVG {x},{y}"
        );
        assert_eq!(
            [p.red(), p.green(), p.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn cubic_path_clip_matches_chrome158() {
    fn certify(
        nodes: &mut [turbo_dom_layout::StyledNode],
        path: &mut Vec<usize>,
        ids: &mut Vec<turbo_dom_layout::layout_snapshot::SourceIdentity>,
    ) {
        use turbo_dom_layout::layout_snapshot::{SourceId, SourceIdentity};
        for (index, node) in nodes.iter_mut().enumerate() {
            path.push(index);
            ids.push(SourceIdentity {
                id: SourceId(ids.len() as u64 + 1),
                path: path.clone(),
            });
            if let turbo_dom_layout::StyledNode::Element(element) = node {
                element.style = element
                    .style
                    .clone()
                    .with_native_clip_context_from(&element.style, 1.0);
                certify(&mut element.children, path, ids);
            }
            path.pop();
        }
    }

    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-curve-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "fa6076e6abaa837d224cbc93b71a7a40eadf96819de13dddb52cf9149ba99ee9"
    );
    let tree = turbo_dom_layout::parse_html_tree(html);
    let mut styled = turbo_dom_layout::style_html_tree(
        &tree,
        "",
        400.0,
        &turbo_dom_layout::HtmlOptions::default(),
    );
    let mut identities = Vec::new();
    certify(&mut styled, &mut Vec::new(), &mut identities);
    let fonts = turbo_dom_layout::FontRegistry::new();
    let decoded = turbo_dom_raster::PaintImages::default();
    let resolver = turbo_dom_raster::PaintImageResolver(&decoded);
    let images = turbo_dom_layout::ImageCtx {
        resolver: &resolver,
        body_height: None,
    };
    let inputs = turbo_dom_layout::layout_snapshot::SnapshotInputs {
        width: 400.0,
        height: 400.0,
        fonts: &fonts,
        images: &images,
    };
    let scene = turbo_dom_raster::PreparedPaintScene::from_styled(
        &styled,
        &identities,
        &inputs,
        std::collections::HashMap::default(),
    )
    .unwrap();
    let png = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .png()
        .unwrap();
    let image = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let svg = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .svg()
        .unwrap();
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
    let mut svg_image = resvg::tiny_skia::Pixmap::new(400, 400).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut svg_image.as_mut(),
    );
    for (x, y, red) in [
        (30, 30, false),
        (80, 40, false),
        (80, 60, true),
        (30, 100, true),
        (140, 100, true),
        (80, 110, true),
        (145, 60, false),
    ] {
        let p = image.pixel(x, y).unwrap();
        let svg = svg_image.pixel(x, y).unwrap();
        assert_eq!(
            [svg.red(), svg.green(), svg.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "SVG {x},{y}"
        );
        assert_eq!(
            [p.red(), p.green(), p.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn zoomed_quadratic_path_clip_matches_chrome158() {
    fn certify(
        nodes: &mut [turbo_dom_layout::StyledNode],
        path: &mut Vec<usize>,
        ids: &mut Vec<turbo_dom_layout::layout_snapshot::SourceIdentity>,
    ) {
        use turbo_dom_layout::layout_snapshot::{SourceId, SourceIdentity};
        for (index, node) in nodes.iter_mut().enumerate() {
            path.push(index);
            ids.push(SourceIdentity {
                id: SourceId(ids.len() as u64 + 1),
                path: path.clone(),
            });
            if let turbo_dom_layout::StyledNode::Element(element) = node {
                element.style = element
                    .style
                    .clone()
                    .with_native_clip_context_from(&element.style, 1.5);
                certify(&mut element.children, path, ids);
            }
            path.pop();
        }
    }

    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-quadratic-zoom-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "6bd3f985e36cb21bc01570ef71b90b5fcc149abd875a24d5296a5f89bca860ed"
    );
    let used = html.replace(
        "left:20px;top:20px;width:130px;height:100px;zoom:1.5",
        "left:30px;top:30px;width:195px;height:150px",
    );
    let tree = turbo_dom_layout::parse_html_tree(&used);
    let mut styled = turbo_dom_layout::style_html_tree(
        &tree,
        "",
        400.0,
        &turbo_dom_layout::HtmlOptions::default(),
    );
    let mut identities = Vec::new();
    certify(&mut styled, &mut Vec::new(), &mut identities);
    let fonts = turbo_dom_layout::FontRegistry::new();
    let decoded = turbo_dom_raster::PaintImages::default();
    let resolver = turbo_dom_raster::PaintImageResolver(&decoded);
    let images = turbo_dom_layout::ImageCtx {
        resolver: &resolver,
        body_height: None,
    };
    let inputs = turbo_dom_layout::layout_snapshot::SnapshotInputs {
        width: 400.0,
        height: 400.0,
        fonts: &fonts,
        images: &images,
    };
    let scene = turbo_dom_raster::PreparedPaintScene::from_styled(
        &styled,
        &identities,
        &inputs,
        std::collections::HashMap::default(),
    )
    .unwrap();
    let png = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .png()
        .unwrap();
    let image = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let svg = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .svg()
        .unwrap();
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
    let mut svg_image = resvg::tiny_skia::Pixmap::new(400, 400).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut svg_image.as_mut(),
    );
    for (x, y, red) in [
        (40, 40, false),
        (120, 60, false),
        (120, 80, true),
        (40, 160, true),
        (200, 160, true),
        (120, 170, true),
        (200, 80, false),
    ] {
        let p = image.pixel(x, y).unwrap();
        let svg = svg_image.pixel(x, y).unwrap();
        assert_eq!(
            [svg.red(), svg.green(), svg.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "SVG {x},{y}"
        );
        assert_eq!(
            [p.red(), p.green(), p.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn cubic_path_holes_match_chrome158() {
    fn certify(
        nodes: &mut [turbo_dom_layout::StyledNode],
        path: &mut Vec<usize>,
        ids: &mut Vec<turbo_dom_layout::layout_snapshot::SourceIdentity>,
    ) {
        use turbo_dom_layout::layout_snapshot::{SourceId, SourceIdentity};
        for (index, node) in nodes.iter_mut().enumerate() {
            path.push(index);
            ids.push(SourceIdentity {
                id: SourceId(ids.len() as u64 + 1),
                path: path.clone(),
            });
            if let turbo_dom_layout::StyledNode::Element(element) = node {
                element.style = element
                    .style
                    .clone()
                    .with_native_clip_context_from(&element.style, 1.0);
                certify(&mut element.children, path, ids);
            }
            path.pop();
        }
    }

    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-curve-holes-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "593ea05bf94fe01ab64bc15e030ee30f86ccfe54680dfaeaf7f9c2be0081eb54"
    );
    let tree = turbo_dom_layout::parse_html_tree(html);
    let mut styled = turbo_dom_layout::style_html_tree(
        &tree,
        "",
        400.0,
        &turbo_dom_layout::HtmlOptions::default(),
    );
    let mut identities = Vec::new();
    certify(&mut styled, &mut Vec::new(), &mut identities);
    let fonts = turbo_dom_layout::FontRegistry::new();
    let decoded = turbo_dom_raster::PaintImages::default();
    let resolver = turbo_dom_raster::PaintImageResolver(&decoded);
    let images = turbo_dom_layout::ImageCtx {
        resolver: &resolver,
        body_height: None,
    };
    let inputs = turbo_dom_layout::layout_snapshot::SnapshotInputs {
        width: 400.0,
        height: 400.0,
        fonts: &fonts,
        images: &images,
    };
    let scene = turbo_dom_raster::PreparedPaintScene::from_styled(
        &styled,
        &identities,
        &inputs,
        std::collections::HashMap::default(),
    )
    .unwrap();
    let png = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .png()
        .unwrap();
    let image = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let svg = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .svg()
        .unwrap();
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
    let mut svg_image = resvg::tiny_skia::Pixmap::new(400, 400).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut svg_image.as_mut(),
    );
    for (x, y, red) in [
        (85, 70, false),
        (30, 70, true),
        (140, 70, true),
        (85, 40, true),
        (85, 100, true),
        (30, 30, false),
    ] {
        let p = image.pixel(x, y).unwrap();
        let svg = svg_image.pixel(x, y).unwrap();
        assert_eq!(
            [svg.red(), svg.green(), svg.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "SVG {x},{y}"
        );
        assert_eq!(
            [p.red(), p.green(), p.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn cubic_promoted_clip_and_retained_match_chrome158() {
    fn certify(
        nodes: &mut [turbo_dom_layout::StyledNode],
        path: &mut Vec<usize>,
        ids: &mut Vec<turbo_dom_layout::layout_snapshot::SourceIdentity>,
    ) {
        use turbo_dom_layout::layout_snapshot::{SourceId, SourceIdentity};
        for (index, node) in nodes.iter_mut().enumerate() {
            path.push(index);
            ids.push(SourceIdentity {
                id: SourceId(ids.len() as u64 + 1),
                path: path.clone(),
            });
            if let turbo_dom_layout::StyledNode::Element(element) = node {
                element.style = element
                    .style
                    .clone()
                    .with_native_clip_context_from(&element.style, 1.0);
                certify(&mut element.children, path, ids);
            }
            path.pop();
        }
    }

    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-curve-promoted-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "02ba2c10e0c6c69785508c2d83332c6fe88ba1d7dad28cc82d8c732d698e628a"
    );
    let tree = turbo_dom_layout::parse_html_tree(html);
    let mut styled = turbo_dom_layout::style_html_tree(
        &tree,
        "",
        400.0,
        &turbo_dom_layout::HtmlOptions::default(),
    );
    let mut identities = Vec::new();
    certify(&mut styled, &mut Vec::new(), &mut identities);
    let fonts = turbo_dom_layout::FontRegistry::new();
    let decoded = turbo_dom_raster::PaintImages::default();
    let resolver = turbo_dom_raster::PaintImageResolver(&decoded);
    let images = turbo_dom_layout::ImageCtx {
        resolver: &resolver,
        body_height: None,
    };
    let inputs = turbo_dom_layout::layout_snapshot::SnapshotInputs {
        width: 400.0,
        height: 400.0,
        fonts: &fonts,
        images: &images,
    };
    let scene = turbo_dom_raster::PreparedPaintScene::from_styled(
        &styled,
        &identities,
        &inputs,
        std::collections::HashMap::default(),
    )
    .unwrap();
    let png = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .png()
        .unwrap();
    let image = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let svg = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .svg()
        .unwrap();
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
    let mut svg_image = resvg::tiny_skia::Pixmap::new(400, 400).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut svg_image.as_mut(),
    );
    for (x, y, red) in [
        (30, 30, false),
        (80, 40, false),
        (80, 60, true),
        (30, 100, true),
        (140, 100, true),
        (80, 110, true),
        (145, 60, false),
    ] {
        let p = image.pixel(x, y).unwrap();
        let svg = svg_image.pixel(x, y).unwrap();
        assert_eq!(
            [svg.red(), svg.green(), svg.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "SVG {x},{y}"
        );
        assert_eq!(
            [p.red(), p.green(), p.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
    let direct = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .rgba()
        .unwrap();
    let owner = turbo_dom_raster::SceneOwner::new();
    let canvas = turbo_dom_raster::CanvasDescriptor {
        width: 400,
        height: 400,
        scale: 1.0,
        background: turbo_dom_layout::Rgba::new(0, 255, 255, 255),
    };
    let prepared =
        turbo_dom_raster::PreparedScene::new(&owner, std::rc::Rc::new(scene), canvas).unwrap();
    let mut retained =
        turbo_dom_raster::RetainedRenderer::new(turbo_dom_raster::RetainedRenderConfig::default())
            .unwrap();
    retained
        .present(prepared, &turbo_dom_raster::UpdateRequest::default())
        .unwrap();
    let actual = retained
        .readback(turbo_dom_raster::DevicePixelRect {
            x: 0,
            y: 0,
            width: 400,
            height: 400,
        })
        .unwrap();
    assert_eq!(actual.rgba(), direct.rgba());
}

#[test]
fn smooth_paths_match_chrome158() {
    fn certify(
        nodes: &mut [turbo_dom_layout::StyledNode],
        path: &mut Vec<usize>,
        ids: &mut Vec<turbo_dom_layout::layout_snapshot::SourceIdentity>,
    ) {
        use turbo_dom_layout::layout_snapshot::{SourceId, SourceIdentity};
        for (index, node) in nodes.iter_mut().enumerate() {
            path.push(index);
            ids.push(SourceIdentity {
                id: SourceId(ids.len() as u64 + 1),
                path: path.clone(),
            });
            if let turbo_dom_layout::StyledNode::Element(element) = node {
                element.style = element
                    .style
                    .clone()
                    .with_native_clip_context_from(&element.style, 1.0);
                certify(&mut element.children, path, ids);
            }
            path.pop();
        }
    }

    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-smooth-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "08ea238d2dc8b3ef9fcbb3a2d5a35880a8364f58abcd15bce77245077ca87e56"
    );
    let tree = turbo_dom_layout::parse_html_tree(html);
    let mut styled = turbo_dom_layout::style_html_tree(
        &tree,
        "",
        400.0,
        &turbo_dom_layout::HtmlOptions::default(),
    );
    let mut identities = Vec::new();
    certify(&mut styled, &mut Vec::new(), &mut identities);
    let fonts = turbo_dom_layout::FontRegistry::new();
    let decoded = turbo_dom_raster::PaintImages::default();
    let resolver = turbo_dom_raster::PaintImageResolver(&decoded);
    let images = turbo_dom_layout::ImageCtx {
        resolver: &resolver,
        body_height: None,
    };
    let inputs = turbo_dom_layout::layout_snapshot::SnapshotInputs {
        width: 400.0,
        height: 400.0,
        fonts: &fonts,
        images: &images,
    };
    let scene = turbo_dom_raster::PreparedPaintScene::from_styled(
        &styled,
        &identities,
        &inputs,
        std::collections::HashMap::default(),
    )
    .unwrap();
    let png = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .png()
        .unwrap();
    let image = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let svg = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .svg()
        .unwrap();
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
    let mut svg_image = resvg::tiny_skia::Pixmap::new(400, 400).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut svg_image.as_mut(),
    );
    for (x, y, red) in [
        (30, 30, false),
        (40, 60, true),
        (50, 90, true),
        (80, 70, true),
        (100, 70, false),
        (120, 60, false),
        (120, 100, true),
        (170, 30, false),
        (180, 70, true),
        (190, 90, true),
        (220, 70, true),
        (240, 70, false),
        (260, 70, false),
        (270, 100, false),
    ] {
        let p = image.pixel(x, y).unwrap();
        let svg = svg_image.pixel(x, y).unwrap();
        assert_eq!(
            [svg.red(), svg.green(), svg.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "SVG {x},{y}"
        );
        assert_eq!(
            [p.red(), p.green(), p.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn zero_radius_arc_clip_matches_chrome158() {
    fn certify(
        nodes: &mut [turbo_dom_layout::StyledNode],
        path: &mut Vec<usize>,
        ids: &mut Vec<turbo_dom_layout::layout_snapshot::SourceIdentity>,
    ) {
        use turbo_dom_layout::layout_snapshot::{SourceId, SourceIdentity};
        for (index, node) in nodes.iter_mut().enumerate() {
            path.push(index);
            ids.push(SourceIdentity {
                id: SourceId(ids.len() as u64 + 1),
                path: path.clone(),
            });
            if let turbo_dom_layout::StyledNode::Element(element) = node {
                element.style = element
                    .style
                    .clone()
                    .with_native_clip_context_from(&element.style, 1.0);
                certify(&mut element.children, path, ids);
            }
            path.pop();
        }
    }

    use sha2::Digest;
    let html = include_str!("fixtures/clip-path-zero-arc-chrome158.html");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(html.as_bytes())),
        "23c5abe2eb20eff2a84e3ffd3b0338e7f0560c89fdc655ce9481cf734f9cab38"
    );
    let tree = turbo_dom_layout::parse_html_tree(html);
    let mut styled = turbo_dom_layout::style_html_tree(
        &tree,
        "",
        400.0,
        &turbo_dom_layout::HtmlOptions::default(),
    );
    let mut identities = Vec::new();
    certify(&mut styled, &mut Vec::new(), &mut identities);
    let fonts = turbo_dom_layout::FontRegistry::new();
    let decoded = turbo_dom_raster::PaintImages::default();
    let resolver = turbo_dom_raster::PaintImageResolver(&decoded);
    let images = turbo_dom_layout::ImageCtx {
        resolver: &resolver,
        body_height: None,
    };
    let inputs = turbo_dom_layout::layout_snapshot::SnapshotInputs {
        width: 400.0,
        height: 400.0,
        fonts: &fonts,
        images: &images,
    };
    let scene = turbo_dom_raster::PreparedPaintScene::from_styled(
        &styled,
        &identities,
        &inputs,
        std::collections::HashMap::default(),
    )
    .unwrap();
    let png = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .png()
        .unwrap();
    let image = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let svg = scene
        .screenshot(400, 400, turbo_dom_layout::Rgba::new(0, 255, 255, 255), 1.0)
        .unwrap()
        .svg()
        .unwrap();
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
    let mut svg_image = resvg::tiny_skia::Pixmap::new(400, 400).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut svg_image.as_mut(),
    );
    for (x, y, red) in [
        (30, 30, true),
        (140, 30, false),
        (140, 90, false),
        (30, 90, true),
    ] {
        let p = image.pixel(x, y).unwrap();
        let svg = svg_image.pixel(x, y).unwrap();
        assert_eq!(
            [svg.red(), svg.green(), svg.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "SVG {x},{y}"
        );
        assert_eq!(
            [p.red(), p.green(), p.blue()],
            if red { [255, 0, 0] } else { [0, 255, 255] },
            "{x},{y}"
        );
    }
}

#[test]
fn unsupported_path_clip_reports_unavailable_across_capture_apis() {
    let html = "<body style='margin:0'><div style='width:100px;height:80px;background:red;clip-path:path(&quot;M0 0 A20 20 0 0 1 50 50 Z&quot;)'></div></body>";
    let viewport = Viewport {
        width: 200,
        height: 200,
    };
    let expected = "vector clip representation unavailable";
    assert_eq!(screenshot_png(html, viewport).unwrap_err(), expected);
    assert_eq!(
        turbo_dom_raster::screenshot_svg(html, viewport).unwrap_err(),
        expected
    );
    let prepared = turbo_dom_raster::PreparedScreenshot::new(
        html,
        "",
        viewport,
        &turbo_dom_raster::ImageAssets::new(),
        &turbo_dom_raster::ScreenshotOptions::default(),
    );
    assert_eq!(prepared.rgba().unwrap_err(), expected);
    assert_eq!(prepared.png().unwrap_err(), expected);
    assert_eq!(prepared.svg().unwrap_err(), expected);
    assert_eq!(prepared.rgba_with_work().err().unwrap(), expected);
    assert_eq!(
        prepared
            .paint_region(turbo_dom_raster::ScreenshotRect {
                x: 0.0,
                y: 0.0,
                width: 20.0,
                height: 20.0
            })
            .err()
            .unwrap(),
        expected
    );
    assert_eq!(
        prepared
            .region(turbo_dom_raster::ScreenshotRect {
                x: 0.0,
                y: 0.0,
                width: 20.0,
                height: 20.0
            })
            .unwrap_err(),
        expected
    );
    let scene = turbo_dom_raster::PreparedPaintScene::from_html(
        html,
        "",
        viewport,
        &turbo_dom_raster::ImageAssets::new(),
        &turbo_dom_raster::ScreenshotOptions::default(),
    )
    .unwrap();
    assert_eq!(
        scene
            .screenshot(200, 200, turbo_dom_layout::Rgba::new(0, 0, 0, 0), 1.0)
            .unwrap()
            .png()
            .unwrap_err(),
        expected
    );
    let owner = turbo_dom_raster::SceneOwner::new();
    let canvas = turbo_dom_raster::CanvasDescriptor {
        width: 200,
        height: 200,
        scale: 1.0,
        background: turbo_dom_layout::Rgba::new(0, 0, 0, 0),
    };
    assert!(
        matches!(turbo_dom_raster::PreparedScene::new(&owner,std::rc::Rc::new(scene),canvas),Err(turbo_dom_raster::RenderError::Paint(s)) if s == expected)
    );
}

#[test]
fn raw_snapshot_with_path_refuses_paint_without_metadata() {
    fn identities(
        nodes: &[turbo_dom_layout::StyledNode],
        path: &mut Vec<usize>,
        out: &mut Vec<SourceIdentity>,
    ) {
        for (index, node) in nodes.iter().enumerate() {
            path.push(index);
            out.push(SourceIdentity {
                id: SourceId(out.len() as u64 + 1),
                path: path.clone(),
            });
            if let turbo_dom_layout::StyledNode::Element(element) = node {
                identities(&element.children, path, out);
            }
            path.pop();
        }
    }

    fn certify(nodes: &mut [turbo_dom_layout::StyledNode]) {
        for node in nodes {
            if let turbo_dom_layout::StyledNode::Element(element) = node {
                element.style = element
                    .style
                    .clone()
                    .with_native_clip_context_from(&element.style, 1.0);
                certify(&mut element.children);
            }
        }
    }

    use turbo_dom_layout::layout_snapshot::{SnapshotInputs, SourceId, SourceIdentity};
    let html = "<body><div style='width:100px;height:80px;clip-path:path(&quot;M0 0 L50 0 L0 50 Z&quot;)'></div></body>";
    let tree = turbo_dom_layout::parse_html_tree(html);
    let mut styled = turbo_dom_layout::style_html_tree(
        &tree,
        "",
        200.0,
        &turbo_dom_layout::HtmlOptions::default(),
    );
    let mut ids = Vec::new();
    identities(&styled, &mut Vec::new(), &mut ids);
    let fonts = turbo_dom_layout::FontRegistry::new();
    let decoded = turbo_dom_raster::PaintImages::default();
    let resolver = turbo_dom_raster::PaintImageResolver(&decoded);
    let images = turbo_dom_layout::ImageCtx {
        resolver: &resolver,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    let polygon_tree = turbo_dom_layout::parse_html_tree("<body><div style='width:100px;height:80px;clip-path:polygon(0 0,100% 0,0 100%)'></div></body>");
    let polygon_styled = turbo_dom_layout::style_html_tree(
        &polygon_tree,
        "",
        200.0,
        &turbo_dom_layout::HtmlOptions::default(),
    );
    let mut polygon_ids = Vec::new();
    identities(&polygon_styled, &mut Vec::new(), &mut polygon_ids);
    let polygon_snapshot = turbo_dom_layout::layout_snapshot::snapshot_styled_tree(
        &polygon_styled,
        &polygon_ids,
        &inputs,
        &mut turbo_dom_layout::Diagnostics::default(),
    )
    .unwrap();
    assert!(polygon_snapshot.has_unavailable_vector_clips());
    let incomplete_polygon = turbo_dom_raster::PreparedPaintScene::from_styled(
        &polygon_styled,
        &[],
        &inputs,
        std::collections::HashMap::default(),
    )
    .unwrap();
    assert_eq!(
        incomplete_polygon
            .screenshot(200, 200, turbo_dom_layout::Rgba::new(0, 0, 0, 0), 1.0)
            .unwrap()
            .png()
            .unwrap_err(),
        "vector clip representation unavailable"
    );
    let polygon_scene = turbo_dom_raster::PreparedPaintScene::new(
        polygon_snapshot,
        turbo_dom_raster::PaintSceneResources::default(),
    )
    .unwrap();
    assert_eq!(
        polygon_scene
            .screenshot(200, 200, turbo_dom_layout::Rgba::new(0, 0, 0, 0), 1.0)
            .unwrap()
            .png()
            .unwrap_err(),
        "vector clip representation unavailable"
    );
    let snapshot = turbo_dom_layout::layout_snapshot::snapshot_styled_tree(
        &styled,
        &ids,
        &inputs,
        &mut turbo_dom_layout::Diagnostics::default(),
    )
    .unwrap();
    assert!(snapshot.has_unavailable_vector_clips());
    let scene = turbo_dom_raster::PreparedPaintScene::new(
        snapshot,
        turbo_dom_raster::PaintSceneResources::default(),
    )
    .unwrap();
    assert_eq!(
        scene
            .screenshot(200, 200, turbo_dom_layout::Rgba::new(0, 0, 0, 0), 1.0)
            .unwrap()
            .png()
            .unwrap_err(),
        "vector clip representation unavailable"
    );
    let canvas = turbo_dom_raster::CanvasDescriptor {
        width: 200,
        height: 200,
        scale: 1.0,
        background: turbo_dom_layout::Rgba::new(0, 0, 0, 0),
    };
    assert!(
        matches!(turbo_dom_raster::PreparedScene::new(&turbo_dom_raster::SceneOwner::new(),std::rc::Rc::new(scene),canvas),Err(turbo_dom_raster::RenderError::Paint(s)) if s == "vector clip representation unavailable")
    );
    certify(&mut styled);
    let incomplete = turbo_dom_raster::PreparedPaintScene::from_styled(
        &styled,
        &[],
        &inputs,
        std::collections::HashMap::default(),
    )
    .unwrap();
    assert_eq!(
        incomplete
            .screenshot(200, 200, turbo_dom_layout::Rgba::new(0, 0, 0, 0), 1.0)
            .unwrap()
            .png()
            .unwrap_err(),
        "vector clip representation unavailable"
    );
}
