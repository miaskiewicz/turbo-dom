//! Public-API-only replay, also usable on the unchanged stock source.
use sha2::{Digest, Sha256};
use turbo_dom_raster::{screenshot_png_with_assets, ImageAssets, Viewport};

fn save_pair(scene: usize, actual: &[u8], expected: &[u8]) {
    if let Some(directory) = std::env::var_os("TURBO_DOM_STOCK_2D_DIAGNOSTICS") {
        let directory = std::path::PathBuf::from(directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join(format!("scene{scene}-actual.png")), actual).unwrap();
        std::fs::write(directory.join(format!("scene{scene}-chrome.png")), expected).unwrap();
    }
}

fn differences(actual: &tiny_skia::Pixmap, expected: &tiny_skia::Pixmap) -> usize {
    assert_eq!((actual.width(), actual.height()), (320, 240));
    assert_eq!((expected.width(), expected.height()), (320, 240));
    let actual = actual.data().as_chunks::<4>().0;
    let expected = expected.data().as_chunks::<4>().0;
    assert_eq!((actual.len(), expected.len()), (76800, 76800));
    actual.iter().zip(expected).filter(|(a, b)| a != b).count()
}

fn stock_serialized_2d_replay_compares_complete_chrome_frames() {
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
    assert_eq!(data["viewport"], serde_json::json!([320, 240]));
    assert_eq!(data["deviceScaleFactor"], 1);
    let cases = data["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 70);
    let mut scenes = std::collections::BTreeSet::new();
    let mut mismatched_pixels = 0;
    for case in cases {
        let scene = usize::try_from(case["sourceScene"].as_u64().unwrap()).unwrap();
        assert!(scenes.insert(scene));
        let html = case["html"].as_str().unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(html.as_bytes())),
            case["htmlSha256"].as_str().unwrap()
        );
        let actual = screenshot_png_with_assets(
            html,
            "",
            Viewport {
                width: 320,
                height: 240,
            },
            &ImageAssets::new(),
            false,
        )
        .unwrap();
        let expected: Vec<_> = case["png"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| u8::try_from(n.as_u64().unwrap()).unwrap())
            .collect();
        assert_eq!(
            format!("{:x}", Sha256::digest(&expected)),
            case["pngSha256"].as_str().unwrap()
        );
        save_pair(scene, &actual, &expected);
        let count = differences(
            &tiny_skia::Pixmap::decode_png(&actual).unwrap(),
            &tiny_skia::Pixmap::decode_png(&expected).unwrap(),
        );
        println!(
            "STOCK_SERIALIZED_FRAME {}",
            serde_json::json!({"scene": scene, "comparedPixels": 76800, "mismatchedPixels": count})
        );
        mismatched_pixels += count;
    }
    let expected_scenes: std::collections::BTreeSet<_> =
        (0..140).filter(|index| (index / 2) % 2 == 0).collect();
    assert_eq!(scenes, expected_scenes);
    assert_eq!(
        mismatched_pixels, 0,
        "all70 stock2D fullRGBA frames; no tolerance or crop"
    );
}

fn main() {
    stock_serialized_2d_replay_compares_complete_chrome_frames();
}
