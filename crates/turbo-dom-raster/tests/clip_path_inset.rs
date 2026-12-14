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
