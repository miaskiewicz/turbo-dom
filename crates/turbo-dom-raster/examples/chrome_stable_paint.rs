//! Compare a freshly recorded Stable control with producer layout and PNG samples.
//! Usage: `cargo run -p turbo-dom-raster --example chrome_stable_paint -- CONTROL_DIR`
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, env, fs, path::Path};
use turbo_dom_layout::{layout_boxes, Diagnostics, FontRegistry};
use turbo_dom_raster::{screenshot_png_with_opts, ImageAssets, Viewport};

const IDS: [&str; 5] = [
    "caption-top",
    "clip-partial",
    "clip-descendants",
    "icb-fixed-bottom-right",
    "paint-round-border",
];
const CORPUS_SHA: &str = "d48653f7e5d2e47b9bb71408c84c7c38da453fa16e5b8e03edc6c50593be14de";
const FONT_SHA: &str = "9caef765d2e891c10dd73658894f01e660fe0c1c83e0bda7d6edf561d8f623d4";
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn main() {
    let directory = env::args()
        .nth(1)
        .expect("pass a captured control directory");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let control: Value =
        serde_json::from_slice(&fs::read(Path::new(&directory).join("control.json")).unwrap())
            .unwrap();
    let pin: Value = serde_json::from_slice(
        &fs::read(root.join("scripts/agent/chrome-oracle-pin.json")).unwrap(),
    )
    .unwrap();
    let corpus =
        fs::read(root.join("crates/turbo-dom-raster/tests/fixtures/paint_chrome156.json")).unwrap();
    let source: Value = serde_json::from_slice(&corpus).unwrap();
    let font =
        fs::read(root.join(
            "crates/turbo-dom-layout/assets/fonts/liberation-serif/LiberationSerif-Regular.ttf",
        ))
        .unwrap();
    let collector = fs::read(root.join("tools/parity/render/chrome-stable-paint.mjs")).unwrap();
    assert_eq!(sha(&corpus), CORPUS_SHA);
    assert_eq!(sha(&font), FONT_SHA);
    assert_eq!(control["sourceCorpusSha256"], CORPUS_SHA);
    assert_eq!(control["fontSha256"], FONT_SHA);
    assert_eq!(control["collectorSha256"], sha(&collector));
    assert_eq!(control["chrome"], pin["version"]);
    assert_eq!(control["channel"], "Stable");
    assert_eq!(control["platform"], "mac-arm64");
    assert_eq!(control["binarySha256"], pin["executable_sha256"]);
    assert_eq!(
        control["runtime"]["product"],
        format!("Chrome/{}", pin["version"].as_str().unwrap())
    );
    assert_eq!(control["runtime"]["jsVersion"], pin["v8_version"]);
    assert_eq!(control["viewport"], serde_json::json!([1280, 800]));
    assert_eq!(control["deviceScaleFactor"], 1);
    let cases = control["cases"].as_array().unwrap();
    assert_eq!(cases.len(), IDS.len());
    let source_cases = source["cases"].as_array().unwrap();
    let fonts = FontRegistry::new();
    let mut checks = 0;
    for (case, expected_id) in cases.iter().zip(IDS) {
        assert_eq!(case["id"], expected_id);
        let original = source_cases
            .iter()
            .find(|row| row["id"] == expected_id)
            .unwrap();
        assert_eq!(case["html"], original["html"]);
        assert_eq!(original["assets"], serde_json::json!([]));
        let probes = case["probes"].as_array().unwrap();
        let original_probes = original["probes"].as_array().unwrap();
        assert_eq!(probes.len(), original_probes.len());
        assert_ne!(probes.as_slice(), [] as [Value; 0]);
        let screenshot =
            fs::read(Path::new(&directory).join(format!("{expected_id}.png"))).unwrap();
        assert_eq!(sha(&screenshot), case["screenshotSha256"]);
        let chrome_pixels = tiny_skia::Pixmap::decode_png(&screenshot).unwrap();
        assert_eq!((chrome_pixels.width(), chrome_pixels.height()), (1280, 800));
        let html = case["html"].as_str().unwrap();
        let assets: ImageAssets = HashMap::new();
        let png = screenshot_png_with_opts(
            html,
            "",
            Viewport {
                width: 1280,
                height: 800,
            },
            &assets,
            false,
            false,
        )
        .unwrap();
        let pixmap = tiny_skia::Pixmap::decode_png(&png).unwrap();
        for (probe, original_probe) in probes.iter().zip(original_probes) {
            assert_eq!(probe["x"], original_probe["x"]);
            assert_eq!(probe["y"], original_probe["y"]);
            let pixel = pixmap
                .pixel(
                    probe["x"].as_u64().unwrap() as u32,
                    probe["y"].as_u64().unwrap() as u32,
                )
                .unwrap();
            let chrome_pixel = chrome_pixels
                .pixel(
                    probe["x"].as_u64().unwrap() as u32,
                    probe["y"].as_u64().unwrap() as u32,
                )
                .unwrap();
            assert_eq!(chrome_pixel.alpha(), 255, "expected opaque Chrome sample");
            assert_eq!(
                serde_json::json!([
                    chrome_pixel.red(),
                    chrome_pixel.green(),
                    chrome_pixel.blue()
                ]),
                probe["rgb"],
                "recorded pixel disagrees with PNG"
            );
            let actual = serde_json::json!([pixel.red(), pixel.green(), pixel.blue()]);
            assert_eq!(
                actual, probe["rgb"],
                "{expected_id} pixel {},{}",
                probe["x"], probe["y"]
            );
            checks += 1;
        }
        let boxes =
            layout_boxes(html, "", 1280.0, 800.0, &fonts, &mut Diagnostics::default()).unwrap();
        let expected_boxes = case["boxes"].as_array().unwrap();
        assert_eq!(
            expected_boxes.len(),
            original["boxes"].as_array().unwrap().len()
        );
        for (expected, original_box) in expected_boxes
            .iter()
            .zip(original["boxes"].as_array().unwrap())
        {
            let cid = expected["cid"].as_str().unwrap();
            assert_eq!(expected["cid"], original_box["cid"]);
            let actual = boxes.iter().find(|b| b.cid == cid).expect("missing box");
            for (field, value) in [
                ("x", actual.x),
                ("y", actual.y),
                ("width", actual.width),
                ("height", actual.height),
            ] {
                let wanted = expected[field].as_f64().unwrap() as f32;
                assert!(
                    (value - wanted).abs() <= 0.01,
                    "{expected_id} {cid}.{field}: {value} vs {wanted}"
                );
                checks += 1;
            }
        }
    }
    println!(
        "{} cases; {checks} pixel and geometry observations match Chrome {}",
        cases.len(),
        pin["version"]
    );
}
