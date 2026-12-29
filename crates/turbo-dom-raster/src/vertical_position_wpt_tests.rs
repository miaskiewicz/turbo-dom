//! Original orthogonal/bordered-positioning WPTs, complete Chrome 158 pixels.
use crate::{screenshot_png, Viewport};
use serde_json::Value;
use sha2::{Digest, Sha256};

const SOURCES: [(&str, &str, &str); 3] = [
    (
        "abs-pos-border-offset-001.html",
        include_str!("../tests/fixtures/wpt-vertical-position/abs-pos-border-offset-001.html"),
        include_str!("../tests/fixtures/wpt-vertical-position/abs-pos-border-offset-001-ref.html"),
    ),
    (
        "abs-pos-border-offset-002.html",
        include_str!("../tests/fixtures/wpt-vertical-position/abs-pos-border-offset-002.html"),
        include_str!("../tests/fixtures/wpt-vertical-position/abs-pos-border-offset-002-ref.html"),
    ),
    (
        "abs-pos-border-offset-003.html",
        include_str!("../tests/fixtures/wpt-vertical-position/abs-pos-border-offset-003.html"),
        include_str!("../tests/fixtures/wpt-vertical-position/abs-pos-border-offset-003-ref.html"),
    ),
];

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn recorded_png(case: &Value, name: &str) -> tiny_skia::Pixmap {
    let bytes: Vec<u8> = case[name]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_u64().unwrap().try_into().unwrap())
        .collect();
    assert_eq!(sha(&bytes), case[format!("{name}Sha256")]);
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
        .zip(expected.data().as_chunks::<4>().0.iter())
        .filter(|(a, b)| a != b)
        .count()
}

#[test]
fn vertical_position_original_wpt_complete_pixels_match_chrome158() {
    let manifest = include_bytes!("../tests/fixtures/wpt-vertical-position/manifest.json");
    let oracle: Value = serde_json::from_str(include_str!(
        "../tests/fixtures/wpt-vertical-position/chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    assert_eq!(
        oracle["chromeExecutableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(oracle["manifestSha256"], sha(manifest));
    assert_eq!(
        oracle["collectorSha256"],
        sha(include_bytes!(
            "../../../scripts/vertical-reftest-chrome-control.mjs"
        ))
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 3);
    let mut failures = Vec::new();
    for (name, html, reference) in SOURCES {
        let case = oracle["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["source"] == name)
            .unwrap();
        assert_eq!(case["sourceSha256"], sha(html.as_bytes()));
        assert_eq!(case["referenceSha256"], sha(reference.as_bytes()));
        assert_eq!(case["comparedPixels"], 960_000);
        assert_eq!(case["pass"], true);
        let expected = recorded_png(case, "referencePng");
        assert_eq!(differences(&recorded_png(case, "sourcePng"), &expected), 0);
        for (label, input) in [("source", html), ("reference", reference)] {
            let png = screenshot_png(
                input,
                Viewport {
                    width: 800,
                    height: 1200,
                },
            )
            .unwrap();
            let actual = tiny_skia::Pixmap::decode_png(&png).unwrap();
            let count = differences(&actual, &expected);
            if count != 0 {
                failures.push(format!("{name} {label}: {count} / 960000 pixels differ"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Explicit npm matrix runner supplies snapshots from genuine fresh adapter realms.
#[test]
#[ignore = "run via npm conformance:vertical-position with a hashed raster unit binary"]
fn vertical_position_npm_snapshots_match_chrome158() {
    let directory = std::path::PathBuf::from(
        std::env::var_os("TURBO_DOM_VERTICAL_WPT_SNAPSHOTS")
            .expect("explicit npm snapshot directory required"),
    );
    let rows: Vec<Value> =
        serde_json::from_slice(&std::fs::read(directory.join("snapshots.json")).unwrap()).unwrap();
    let oracle: Value = serde_json::from_str(include_str!(
        "../tests/fixtures/wpt-vertical-position/chrome158.json"
    ))
    .unwrap();
    assert_eq!(rows.len(), 12);
    let mut seen = std::collections::BTreeSet::new();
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
        let expected = recorded_png(case, "referencePng");
        for (file, identity, source_hash) in [
            ("snapshot", "identity", "sourceSha256"),
            ("referenceSnapshot", "referenceIdentity", "referenceSha256"),
        ] {
            let html = std::fs::read_to_string(row[file].as_str().unwrap()).unwrap();
            let record = &row[identity];
            assert_eq!(record["sourceSha256"], case[source_hash]);
            assert_eq!(record["snapshotSha256"], sha(html.as_bytes()));
            assert_eq!(record["parser"], parser);
            assert_eq!(record["mode"], mode);
            assert_eq!(record["genuineParser"], true);
            assert_eq!(record["ownedRealm"], true);
            assert_eq!(record["doctype"], "html");
            assert!(html.starts_with("<!doctype html>"));
            let actual = snapshot_pixels(&html);
            assert_eq!(
                differences(&actual, &expected),
                0,
                "{parser}/{mode}/{name}/{file}"
            );
            if file == "snapshot" {
                let negative = html.replace(
                    "</style>",
                    ".abspos,.item{background:red!important}</style>",
                );
                assert!(negative != html, "negative control must alter the snapshot");
                assert!(
                    differences(&snapshot_pixels(&negative), &expected) > 0,
                    "pixel error must reach the checker"
                );
            }
        }
    }
}

fn snapshot_pixels(html: &str) -> tiny_skia::Pixmap {
    let png = screenshot_png(
        html,
        Viewport {
            width: 800,
            height: 1200,
        },
    )
    .unwrap();
    tiny_skia::Pixmap::decode_png(&png).unwrap()
}
