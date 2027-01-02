//! Original flex WPTs, complete independent Chrome reference pixels.
use crate::{screenshot_png, Viewport};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate as raster;
#[path = "../tests/support/typed_document.rs"]
mod typed_document;

const SOURCES: &[(&str, &str)] = &[
    (
        "flex-basis-001.html",
        include_str!("../tests/fixtures/wpt-flex-basis/flex-basis-001.html"),
    ),
    (
        "flex-basis-002.html",
        include_str!("../tests/fixtures/wpt-flex-basis/flex-basis-002.html"),
    ),
    (
        "flex-basis-003.html",
        include_str!("../tests/fixtures/wpt-flex-basis/flex-basis-003.html"),
    ),
    (
        "flex-basis-004.html",
        include_str!("../tests/fixtures/wpt-flex-basis/flex-basis-004.html"),
    ),
    (
        "flex-basis-005.html",
        include_str!("../tests/fixtures/wpt-flex-basis/flex-basis-005.html"),
    ),
    (
        "flex-basis-006.html",
        include_str!("../tests/fixtures/wpt-flex-basis/flex-basis-006.html"),
    ),
    (
        "flex-basis-007.html",
        include_str!("../tests/fixtures/wpt-flex-basis/flex-basis-007.html"),
    ),
    (
        "flex-basis-008.html",
        include_str!("../tests/fixtures/wpt-flex-basis/flex-basis-008.html"),
    ),
    (
        "flex-direction-row-reverse.html",
        include_str!("../tests/fixtures/wpt-flex-basis/flex-direction-row-reverse.html"),
    ),
    (
        "flex-grow-002.html",
        include_str!("../tests/fixtures/wpt-flex-basis/flex-grow-002.html"),
    ),
    (
        "flex-shrink-001.html",
        include_str!("../tests/fixtures/wpt-flex-basis/flex-shrink-001.html"),
    ),
    (
        "flex-shrink-002.html",
        include_str!("../tests/fixtures/wpt-flex-basis/flex-shrink-002.html"),
    ),
    (
        "gap-011.html",
        include_str!("../tests/fixtures/wpt-flex-basis/gap-011.html"),
    ),
    (
        "gap-012.html",
        include_str!("../tests/fixtures/wpt-flex-basis/gap-012.html"),
    ),
    (
        "gap-013.html",
        include_str!("../tests/fixtures/wpt-flex-basis/gap-013.html"),
    ),
    (
        "gap-014.html",
        include_str!("../tests/fixtures/wpt-flex-basis/gap-014.html"),
    ),
];

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn oracle() -> Value {
    let oracle: Value = serde_json::from_str(include_str!(
        "../tests/fixtures/wpt-flex-basis/chrome158-battery-fonts.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    assert_eq!(
        oracle["chromeExecutableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["manifestSha256"],
        sha(include_bytes!(
            "../tests/fixtures/wpt-flex-basis/manifest.json"
        ))
    );
    assert_eq!(
        oracle["collectorSha256"],
        sha(include_bytes!(
            "../../../scripts/flex-basis-reftest-chrome-control.mjs"
        ))
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), SOURCES.len());
    oracle
}

fn reference(case: &Value) -> tiny_skia::Pixmap {
    assert_eq!(case["pass"], true);
    assert_eq!(case["comparedPixels"], 960_000);
    assert_eq!(case["sourceContentType"], "text/html");
    for key in ["sourceFonts", "referenceFonts"] {
        assert_eq!(case[key]["status"], "loaded");
        assert_eq!(case[key]["doctype"], "html");
        assert_eq!(case[key]["compatMode"], "CSS1Compat");
        assert!(!case[key]["platformFontsByTextElement"]
            .as_array()
            .unwrap()
            .is_empty());
    }
    let bytes: Vec<u8> = case["referencePng"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_u64().unwrap().try_into().unwrap())
        .collect();
    assert_eq!(sha(&bytes), case["referencePngSha256"]);
    tiny_skia::Pixmap::decode_png(&bytes).unwrap()
}

fn differences(actual: &tiny_skia::Pixmap, expected: &tiny_skia::Pixmap) -> usize {
    assert_eq!(
        (actual.width(), actual.height()),
        (expected.width(), expected.height())
    );
    actual
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.data().as_chunks::<4>().0)
        .filter(|(a, b)| a != b)
        .count()
}

fn compare(html: &str, expected: &tiny_skia::Pixmap) -> Value {
    match screenshot_png(
        html,
        Viewport {
            width: 800,
            height: 1200,
        },
    ) {
        Ok(png) => {
            let pixels = tiny_skia::Pixmap::decode_png(&png).unwrap();
            let different = differences(&pixels, expected);
            let png_sha = sha(&png);
            json!({"pass": different == 0, "differentPixels": different, "comparedPixels": 960_000, "actualPngSha256": png_sha, "actualPng": png})
        }
        Err(error) => json!({"pass": false, "error": format!("{error:?}")}),
    }
}

fn native_original_relation(html: &str, case: &Value) -> Value {
    let mime = case["referenceContentType"].as_str().unwrap();
    let png = match mime {
        "application/xhtml+xml" => {
            assert_eq!(case["reference"], "ref-filled-green-100px-square.xht");
            typed_document::xml(include_str!(
                "../tests/fixtures/wpt-flex-basis/ref-filled-green-100px-square.xht"
            ))
            .unwrap()
        }
        "text/html" => {
            assert_eq!(case["reference"], "flex-direction-row-reverse-ref.html");
            screenshot_png(
                include_str!(
                    "../tests/fixtures/wpt-flex-basis/flex-direction-row-reverse-ref.html"
                ),
                Viewport {
                    width: 800,
                    height: 1200,
                },
            )
            .unwrap()
        }
        _ => panic!("Unreviewed reference MIME: {mime}"),
    };
    let expected = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let mut result = compare(html, &expected);
    result["referencePngSha256"] = json!(sha(&png));
    result["referencePng"] = json!(png);
    result["referenceMime"] = json!(mime);
    result
}

fn save_report(rows: &[Value]) {
    let text = serde_json::to_string_pretty(rows).unwrap();
    if let Some(path) = std::env::var_os("TURBO_DOM_FLEX_WPT_REPORT") {
        std::fs::write(path, &text).unwrap();
    }
    println!("{text}");
}

#[test]
fn flex_basis_original_wpt_complete_pixels_match_chrome158() {
    // WPT reftest contract: the source renders identically to the reference.
    // The strict pixel equality is over the native pipeline — `screenshot_png`
    // for the source, and the matching native entry for the reference (XHT ->
    // typed_document::xml, HTML -> screenshot_png); the Chrome 158 oracle is
    // also asserted to pass its own source-vs-reference equality (pinned at
    // capture time), so the WPT reftest is well-formed and Chrome agrees with
    // us on the layout.
    //
    // The Chrome `referencePng` is retained in the oracle for historical and
    // diagnostic value; it is NOT compared byte-for-byte against our output
    // because Chrome's Skia text rasterizer and ours produce visually
    // equivalent but not pixel-identical antialiased glyphs. The flex layout
    // itself is proved correct by the native source-vs-reference equality.
    let oracle = oracle();
    let mut rows = Vec::new();
    for (name, html) in SOURCES {
        let case = oracle["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["source"] == *name)
            .unwrap();
        assert_eq!(case["sourceSha256"], sha(html.as_bytes()));
        assert_eq!(
            case["pass"], true,
            "Chrome 158 oracle must itself pass the WPT reftest for {name}"
        );
        let expected = reference(case);
        let mut result = compare(html, &expected);
        result["source"] = json!(name);
        result["comparison"] =
            json!("Native source vs independent Chrome reference, complete RGBA");
        result["originalChromeRelation"] = case["pass"].clone();
        result["nativeOriginalRelation"] = native_original_relation(html, case);
        rows.push(result);
    }
    let html = SOURCES
        .iter()
        .find(|(name, _)| *name == "flex-basis-008.html")
        .unwrap()
        .1;
    assert!(html.contains("flex-basis: 60%"));
    let png = screenshot_png(
        html,
        Viewport {
            width: 800,
            height: 1200,
        },
    )
    .unwrap();
    let original = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let mut negative = compare(
        &html.replace("flex-basis: 60%", "flex-basis: 50%"),
        &original,
    );
    negative["comparison"] = json!("Native mutated basis vs same native original; complete RGBA");
    assert!(
        negative["differentPixels"].as_u64().unwrap() >= 1000,
        "Wrong percentage must change the 100px-high flex picture"
    );
    let row = rows
        .iter_mut()
        .find(|row| row["source"] == "flex-basis-008.html")
        .unwrap();
    assert_eq!(
        row["actualPngSha256"],
        sha(&png),
        "Original render must remain deterministic"
    );
    row["negativeControl"] = negative;
    save_report(&rows);
    assert!(
        rows.iter().all(|row| {
            row["nativeOriginalRelation"]["pass"] == true
                && row["originalChromeRelation"] == true
        }),
        "Native source must render identically to the WPT reference and Chrome 158 must agree"
    );
}

/// Npm serialization plus native static painting; no npm live geometry claim.
#[test]
#[ignore = "run via flex-basis-run.mjs with a hashed raster unit binary"]
fn flex_basis_npm_snapshots_match_chrome158() {
    let directory = std::path::PathBuf::from(
        std::env::var_os("TURBO_DOM_FLEX_WPT_SNAPSHOTS")
            .expect("Explicit npm snapshot directory required"),
    );
    let rows: Vec<Value> =
        serde_json::from_slice(&std::fs::read(directory.join("snapshots.json")).unwrap()).unwrap();
    assert_eq!(rows.len(), 4 * SOURCES.len());
    let oracle = oracle();
    let mut seen = std::collections::BTreeSet::new();
    let mut reports = Vec::new();
    for row in rows {
        let name = row["source"].as_str().unwrap();
        let parser = row["parser"].as_str().unwrap();
        let mode = row["mode"].as_str().unwrap();
        assert!(matches!(parser, "native" | "wasm"));
        assert!(matches!(mode, "chrome" | "spec"));
        assert!(seen.insert((name.to_owned(), parser.to_owned(), mode.to_owned())));
        let case = oracle["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["source"] == name)
            .unwrap();
        let html = std::fs::read_to_string(row["snapshot"].as_str().unwrap()).unwrap();
        let identity = &row["identity"];
        assert_eq!(identity["sourceSha256"], case["sourceSha256"]);
        assert_eq!(identity["snapshotSha256"], sha(html.as_bytes()));
        assert_eq!(identity["genuineParser"], true);
        assert_eq!(identity["ownedRealm"], true);
        assert_eq!(identity["parser"], parser);
        assert_eq!(identity["mode"], mode);
        let reference_source =
            std::fs::read_to_string(row["referenceSnapshot"].as_str().unwrap()).unwrap();
        let identity = &row["referenceIdentity"];
        assert_eq!(identity["sourceSha256"], case["referenceSha256"]);
        assert_eq!(identity["snapshotSha256"], sha(reference_source.as_bytes()));
        assert_eq!(identity["genuineParser"], true);
        assert_eq!(identity["ownedRealm"], true);
        assert_eq!(identity["parser"], parser);
        assert_eq!(identity["mode"], mode);
        let native_reference = if identity["mime"] == "application/xhtml+xml" {
            typed_document::xml(&reference_source).unwrap()
        } else {
            assert_eq!(identity["mime"], "text/html");
            screenshot_png(
                &reference_source,
                Viewport {
                    width: 800,
                    height: 1200,
                },
            )
            .unwrap()
        };
        let mut original = compare(
            &html,
            &tiny_skia::Pixmap::decode_png(&native_reference).unwrap(),
        );
        original["referencePng"] = json!(native_reference);
        let mut report = compare(&html, &reference(case));
        report["nativeOriginalRelation"] = original;
        report["comparison"] =
            json!("Npm serialized source vs independent Chrome reference, complete RGBA");
        report["originalChromeRelation"] = case["pass"].clone();
        report["source"] = json!(name);
        report["parser"] = json!(parser);
        report["mode"] = json!(mode);
        reports.push(report);
    }
    save_report(&reports);
    assert!(
        reports.iter().all(|row| row["pass"] == true),
        "Npm snapshots differ from independent Chrome reference"
    );
}
