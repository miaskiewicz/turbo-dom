//! Explicit strict research replay. Unsupported paint and pixel gaps remain failures.
use turbo_dom_raster::{screenshot_png_with_assets, ImageAssets, Viewport};

fn embedded_matrix3d_static_paint_matches_all_chrome_pixels() {
    let data: serde_json::Value = serde_json::from_str(include_str!(
        "../../turbo-dom-layout/tests/fixtures/embedded-matrix3d-chrome158.json"
    ))
    .unwrap();
    assert_eq!(data["browser"], "158.0.8127.88");
    let cases = data["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 72);
    for (index, case) in cases.iter().enumerate() {
        let png = screenshot_png_with_assets(
            case["html"].as_str().unwrap(),
            "",
            Viewport {
                width: 320,
                height: 240,
            },
            &ImageAssets::new(),
            false,
        )
        .unwrap();
        let actual = tiny_skia::Pixmap::decode_png(&png).unwrap();
        let expected_png: Vec<_> = case["png"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| u8::try_from(value.as_u64().unwrap()).unwrap())
            .collect();
        let expected = tiny_skia::Pixmap::decode_png(&expected_png).unwrap();
        assert_eq!((actual.width(), actual.height()), (320, 240));
        assert_eq!((expected.width(), expected.height()), (320, 240));
        let differences = actual
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(expected.data().as_chunks::<4>().0)
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(differences, 0, "case {index}: all 76800 pixels compared");
    }
}

fn save_flat_3d_diagnostic(index: usize, actual: &[u8], expected: &[u8]) {
    if let Some(directory) = std::env::var_os("TURBO_DOM_FLAT3D_DIAGNOSTICS") {
        let directory = std::path::PathBuf::from(directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join(format!("scene{index}-actual.png")), actual).unwrap();
        std::fs::write(directory.join(format!("scene{index}-chrome.png")), expected).unwrap();
    }
}

fn flat_3d_pixel_differences(
    actual: &tiny_skia::Pixmap,
    expected: &tiny_skia::Pixmap,
) -> Vec<(usize, [u8; 4], [u8; 4])> {
    actual
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.data().as_chunks::<4>().0)
        .enumerate()
        .filter_map(|(index, (a, b))| (a != b).then_some((index, *a, *b)))
        .collect()
}

fn affine_flat_3d_static_paint_compares_complete_chrome_frames() {
    let data: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../turbo-dom-layout/tests/fixtures/flat3d-origin-chrome158-r3.json"
    ))
    .unwrap();
    assert_eq!(data["browser"], "158.0.8127.88");
    let cases = data["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 140);
    let mut compared = 0;
    let mut mismatched_pixels = 0;
    for (index, case) in cases
        .iter()
        .enumerate()
        .filter(|(_, case)| case["preserve"] == false)
    {
        let actual_png = screenshot_png_with_assets(
            case["html"].as_str().unwrap(),
            "",
            Viewport {
                width: 320,
                height: 240,
            },
            &ImageAssets::new(),
            false,
        )
        .unwrap();
        let expected_png: Vec<_> = case["png"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| u8::try_from(n.as_u64().unwrap()).unwrap())
            .collect();
        save_flat_3d_diagnostic(index, &actual_png, &expected_png);
        let actual = tiny_skia::Pixmap::decode_png(&actual_png).unwrap();
        let expected = tiny_skia::Pixmap::decode_png(&expected_png).unwrap();
        assert_eq!((actual.width(), actual.height()), (320, 240));
        assert_eq!((expected.width(), expected.height()), (320, 240));
        let differences = flat_3d_pixel_differences(&actual, &expected);
        println!(
            "FLAT3D_FRAME {}",
            serde_json::json!({
                "scene": index, "width": 320, "height": 240,
                "comparedPixels": 76800, "mismatchedPixels": differences.len(),
                "firstDifferences": differences.iter().take(16).collect::<Vec<_>>()
            })
        );
        mismatched_pixels += differences.len();
        compared += 1;
    }
    assert_eq!(compared, 70);
    assert_eq!(
        mismatched_pixels, 0,
        "all70 completeRGBA frames; no tolerance or crop"
    );
}

fn affine_flat_3d_serialized_2d_replay_compares_complete_chrome_frames() {
    use sha2::{Digest, Sha256};
    let bytes = include_bytes!("../tests/fixtures/flat3d-serialized2d-chrome158-r1.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(bytes)),
        "fe64f706e73125cd01eb15c798aa15327209847c5082ef387010d86ba00b351f"
    );
    let data: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(data["browser"], "158.0.8127.88");
    assert_eq!(
        data["collectorSha256"],
        "6545d6dd888c884d80d1b436aa5765ca651015b1790d266c13d8d51d743ef2bf"
    );
    assert_eq!(
        data["chromeExecutableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    let cases = data["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 70);
    let mut scenes = std::collections::BTreeSet::new();
    let mut mismatched_pixels = 0;
    for case in cases {
        let index = usize::try_from(case["sourceScene"].as_u64().unwrap()).unwrap();
        assert!(scenes.insert(index));
        let actual_png = screenshot_png_with_assets(
            case["html"].as_str().unwrap(),
            "",
            Viewport {
                width: 320,
                height: 240,
            },
            &ImageAssets::new(),
            false,
        )
        .unwrap();
        let expected_png: Vec<_> = case["png"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| u8::try_from(n.as_u64().unwrap()).unwrap())
            .collect();
        save_flat_3d_diagnostic(index, &actual_png, &expected_png);
        let actual = tiny_skia::Pixmap::decode_png(&actual_png).unwrap();
        let expected = tiny_skia::Pixmap::decode_png(&expected_png).unwrap();
        assert_eq!((actual.width(), actual.height()), (320, 240));
        assert_eq!((expected.width(), expected.height()), (320, 240));
        let differences = flat_3d_pixel_differences(&actual, &expected);
        println!(
            "FLAT3D_SERIALIZED_FRAME {}",
            serde_json::json!({
                "scene": index, "width": 320, "height": 240,
                "comparedPixels": 76800, "mismatchedPixels": differences.len(),
                "firstDifferences": differences.iter().take(16).collect::<Vec<_>>()
            })
        );
        mismatched_pixels += differences.len();
    }
    let expected_scenes: std::collections::BTreeSet<_> =
        (0..140).filter(|index| (index / 2) % 2 == 0).collect();
    assert_eq!(scenes, expected_scenes);
    assert_eq!(
        mismatched_pixels, 0,
        "all70 exact serialized2D completeRGBA frames; no tolerance or crop"
    );
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("embedded") => embedded_matrix3d_static_paint_matches_all_chrome_pixels(),
        Some("original3d") => affine_flat_3d_static_paint_compares_complete_chrome_frames(),
        Some("serialized2d") => {
            affine_flat_3d_serialized_2d_replay_compares_complete_chrome_frames();
        }
        _ => panic!("choose embedded, original3d or serialized2d; known failures stay nonzero"),
    }
}
