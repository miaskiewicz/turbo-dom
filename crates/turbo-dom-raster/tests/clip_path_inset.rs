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
