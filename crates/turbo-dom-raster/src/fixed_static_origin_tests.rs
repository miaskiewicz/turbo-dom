//! Independent Chrome 158 screenshot bounds for transformed fixed children.
use crate::{screenshot_png, Viewport};

fn color_bounds(pixels: &tiny_skia::Pixmap, color: [u8; 3]) -> [i64; 5] {
    let mut bounds = [
        i64::from(pixels.width()),
        i64::from(pixels.height()),
        -1,
        -1,
        0,
    ];
    for y in 0..pixels.height() {
        for x in 0..pixels.width() {
            let p = pixels.pixel(x, y).unwrap();
            if [p.red(), p.green(), p.blue()] == color && p.alpha() == 255 {
                bounds[0] = bounds[0].min(i64::from(x));
                bounds[1] = bounds[1].min(i64::from(y));
                bounds[2] = bounds[2].max(i64::from(x));
                bounds[3] = bounds[3].max(i64::from(y));
                bounds[4] += 1;
            }
        }
    }
    bounds
}

#[test]
fn fixed_static_origin_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let input = include_bytes!("../tests/fixtures/fixed-static-origin-inputs-v2.json");
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/fixed-static-origin-chrome158-v3.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    assert_eq!(
        oracle["sourceSha256"],
        format!("{:x}", Sha256::digest(input))
    );
    let mut failures = Vec::new();
    for case in oracle["cases"].as_array().unwrap() {
        let png = screenshot_png(
            case["html"].as_str().unwrap(),
            Viewport {
                width: 400,
                height: 220,
            },
        )
        .unwrap();
        let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
        for (name, color) in [("red", [255, 0, 0]), ("blue", [0, 0, 255])] {
            let got = serde_json::json!(color_bounds(&pixels, color));
            if got != case[name] {
                failures.push(format!(
                    "{} {name}: got {got}, expected {}",
                    case["id"], case[name]
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn fixed_static_origin_original_wpt_final_states_match_the_reference() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/fixed-static-origin-chrome158-v3.json"
    ))
    .unwrap();
    let cases = oracle["wpt"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    for case in cases {
        let paint = |name: &str| {
            screenshot_png(
                case[name].as_str().unwrap(),
                Viewport {
                    width: 400,
                    height: 300,
                },
            )
            .unwrap()
        };
        let actual = tiny_skia::Pixmap::decode_png(&paint("html")).unwrap();
        let reference = tiny_skia::Pixmap::decode_png(&paint("referenceHtml")).unwrap();
        assert!(
            actual.data() == reference.data(),
            "{}: red {:?}, green {:?}, reference green {:?}",
            case["name"],
            color_bounds(&actual, [255, 0, 0]),
            color_bounds(&actual, [0, 128, 0]),
            color_bounds(&reference, [0, 128, 0])
        );
    }
}
