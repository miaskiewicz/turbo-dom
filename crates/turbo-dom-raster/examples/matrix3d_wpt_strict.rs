//! Complete original matrix3d WPT relations; unsupported depth remains explicit.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use turbo_dom_raster::{screenshot_png, Viewport};

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn original(name: &str) -> &'static str {
    macro_rules! files {
        ($($file:literal),+ $(,)?) => { match name {
            $($file => include_str!(concat!("../tests/fixtures/wpt-matrix3d/", $file)),)+
            _ => panic!("unknown original resource {name}"),
        }};
    }
    files!(
        "transform3d-matrix3d-001.html",
        "transform3d-matrix3d-001-ref.html",
        "transform3d-matrix3d-002.html",
        "transform3d-matrix3d-002-ref.html",
        "transform3d-matrix3d-003.html",
        "transform3d-matrix3d-003-ref.html",
        "transform3d-matrix3d-004.html",
        "transform3d-matrix3d-004-ref.html",
        "transform3d-matrix3d-005.html",
        "transform3d-matrix3d-005-ref.html",
        "transform-lime-square-ref.html",
    )
}

fn inputs() -> (Value, Value) {
    let manifest: Value = serde_json::from_slice(include_bytes!(
        "../tests/fixtures/wpt-matrix3d/manifest.json"
    ))
    .unwrap();
    let oracle: Value = serde_json::from_slice(include_bytes!(
        "../tests/fixtures/wpt-matrix3d/chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    assert_eq!(
        oracle["collectorSha256"],
        sha(include_bytes!(
            "../../../scripts/matrix3d-reftest-chrome-control.mjs"
        ))
    );
    assert_eq!(
        oracle["manifestSha256"],
        sha(include_bytes!(
            "../tests/fixtures/wpt-matrix3d/manifest.json"
        ))
    );
    for (name, expected) in manifest["resources"].as_object().unwrap() {
        assert_eq!(sha(original(name).as_bytes()), *expected);
        assert_eq!(oracle["resources"][name]["sourceSha256"], *expected);
    }
    assert_eq!(manifest["cases"].as_array().unwrap().len(), 5);
    for case in oracle["cases"].as_array().unwrap() {
        for relation in case["relations"].as_array().unwrap() {
            assert_eq!(relation["pass"], true, "Chrome original WPT {case}");
            assert_eq!(relation["comparedPixels"], 480_000);
        }
    }
    (manifest, oracle)
}

fn pixels(html: &str) -> tiny_skia::Pixmap {
    tiny_skia::Pixmap::decode_png(
        &screenshot_png(
            html,
            Viewport {
                width: 800,
                height: 600,
            },
        )
        .unwrap(),
    )
    .unwrap()
}

fn recorded(oracle: &Value, name: &str) -> tiny_skia::Pixmap {
    let resource = &oracle["resources"][name];
    let png: Vec<_> = resource["png"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| u8::try_from(n.as_u64().unwrap()).unwrap())
        .collect();
    assert_eq!(sha(&png), resource["pngSha256"]);
    tiny_skia::Pixmap::decode_png(&png).unwrap()
}

fn equal(actual: &tiny_skia::Pixmap, expected: &tiny_skia::Pixmap, fuzzy: bool) -> bool {
    assert_eq!(
        (actual.width(), actual.height()),
        (expected.width(), expected.height())
    );
    let mut changed = 0;
    let mut maximum = 0;
    for (actual, expected) in actual
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.data().as_chunks::<4>().0)
    {
        changed += usize::from(actual != expected);
        for (a, b) in actual.iter().zip(expected) {
            maximum = maximum.max(a.abs_diff(*b));
        }
    }
    changed <= if fuzzy { 980 } else { 0 } && maximum <= if fuzzy { 100 } else { 0 }
}

fn report(case: &Value, mode: &str, pass: bool) {
    println!(
        "WPT_MATRIX3D_RESULT {}",
        json!({"source":case["source"],"mode":mode,"pass":pass,"status":if pass {"PASS"} else {"FAIL"},"domExpansionCredit":0})
    );
    assert!(pass, "strict diagnostic: {mode} {}", case["source"]);
}

fn strict_case(case: &Value, source: &str, lookup: impl Fn(&str) -> String) -> bool {
    let actual = pixels(source);
    let mut pass = true;
    for relation in case["relations"].as_array().unwrap() {
        let reference = relation["reference"].as_str().unwrap();
        let fuzzy =
            case["source"] == "transform3d-matrix3d-001.html" && relation["relation"] == "match";
        let same = equal(&actual, &pixels(&lookup(reference)), fuzzy);
        let observed = same == (relation["relation"] == "match");
        println!(
            "WPT_MATRIX3D_ASSERT {}",
            json!({"source":case["source"],"reference":reference,"relation":relation["relation"],"pass":observed})
        );
        pass &= observed;
    }
    pass
}

fn matrix3d_original_wpt_strict_relations() {
    let (manifest, _) = inputs();
    for case in manifest["cases"].as_array().unwrap() {
        let name = case["source"].as_str().unwrap();
        report(
            case,
            "rust/spec",
            strict_case(case, original(name), |reference| original(reference).into()),
        );
    }
}

fn matrix3d_original_wpt_chrome_pixels() {
    let (manifest, oracle) = inputs();
    for case in manifest["cases"].as_array().unwrap() {
        let name = case["source"].as_str().unwrap();
        report(
            case,
            "rust/chrome",
            equal(
                &pixels(original(name)),
                &recorded(&oracle, name),
                name == "transform3d-matrix3d-001.html",
            ),
        );
    }
}

fn matrix3d_npm_mode_snapshots() {
    let directory = std::path::PathBuf::from(
        std::env::var_os("TURBO_DOM_MATRIX3D_WPT_SNAPSHOTS").expect("explicit snapshot directory"),
    );
    let rows: Vec<Value> =
        serde_json::from_slice(&std::fs::read(directory.join("snapshots.json")).unwrap()).unwrap();
    let (manifest, oracle) = inputs();
    assert_eq!(rows.len(), 20);
    let mut seen = std::collections::BTreeSet::new();
    for row in rows {
        let name = row["source"].as_str().unwrap();
        let parser = row["parser"].as_str().unwrap();
        let mode = row["mode"].as_str().unwrap();
        assert!(matches!(parser, "native" | "wasm"));
        assert!(matches!(mode, "spec" | "chrome"));
        assert!(seen.insert((name.to_owned(), parser.to_owned(), mode.to_owned())));
        let case = manifest["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["source"] == name)
            .unwrap();
        let files = row["files"].as_object().unwrap();
        let lookup = |file: &str| {
            let item = &files[file];
            let html = std::fs::read_to_string(item["snapshot"].as_str().unwrap()).unwrap();
            let identity = &item["identity"];
            assert_eq!(identity["sourceSha256"], sha(original(file).as_bytes()));
            assert_eq!(identity["snapshotSha256"], sha(html.as_bytes()));
            assert_eq!(identity["parser"], parser);
            assert_eq!(identity["mode"], mode);
            assert_eq!(identity["genuineParser"], true);
            assert_eq!(identity["ownedRealm"], true);
            assert!(html.starts_with("<!doctype html>"));
            html
        };
        let html = lookup(name);
        // Deliver every original relation in BOTH adapter modes. Chrome mode
        // additionally checks the independently rendered original source pixels.
        let relations_pass = strict_case(case, &html, lookup);
        let chrome_pass = mode != "chrome"
            || equal(
                &pixels(&html),
                &recorded(&oracle, name),
                name == "transform3d-matrix3d-001.html",
            );
        let pass = relations_pass & chrome_pass;
        report(case, &format!("npm-{parser}/{mode}"), pass);
    }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("spec") => matrix3d_original_wpt_strict_relations(),
        Some("chrome") => matrix3d_original_wpt_chrome_pixels(),
        Some("npm") => matrix3d_npm_mode_snapshots(),
        _ => panic!("choose spec, chrome or npm; npm requires real explicit mode snapshots"),
    }
}
