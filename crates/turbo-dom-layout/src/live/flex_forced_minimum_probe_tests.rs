//! Independent full-geometry diagnostics. Failures are retained, never XFAILs.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn keep_forced_observation(observation: &Value, known_only: bool) -> bool {
    !known_only || observation["category"] != "unproved"
}

fn forced_minimum_geometry_report(known_only: bool) -> Value {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/flex-674-forced-min-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["chrome"]["version"], "158.0.8127.88");
    assert_eq!(
        oracle["chrome"]["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["collectorSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/flex-674-forced-min-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["caseCount"], 27);
    assert_eq!(oracle["observationCount"], 54);
    let observations = oracle["observations"].as_array().unwrap();
    assert_eq!(observations.len(), 54);
    let mut seen = std::collections::BTreeSet::new();
    let mut rows = Vec::new();
    for observation in observations {
        let source = observation["html"].as_str().unwrap();
        let source_sha = format!("{:x}", Sha256::digest(source.as_bytes()));
        assert_eq!(observation["sourceSha256"], source_sha);
        assert_eq!(observation["contentType"], "text/html");
        assert_eq!(observation["compatMode"], "CSS1Compat");
        assert!(observation["blockedRequests"]
            .as_array()
            .unwrap()
            .is_empty());
        let id = observation["id"].as_str().unwrap();
        let dpr = observation["dpr"].as_u64().unwrap();
        assert!(matches!(dpr, 1 | 2));
        assert!(seen.insert((id.to_owned(), dpr)));
        if !keep_forced_observation(observation, known_only) {
            continue;
        }
        let tree = crate::parse_html_tree(source);
        let captured = super::flex_intrinsic_wpt_tests::adversarial_snapshot_at_scale(&tree, 1.0);
        let (snapshot, styles) = match captured {
            Ok(value) => value,
            Err(error) => {
                rows.push(json!({"id":id,"dpr":dpr,"nativeScale":1.0,"sourceSha256":source_sha,"category":observation["category"],"pass":false,"nativeError":error.to_string()}));
                continue;
            }
        };
        let mut nodes = Vec::new();
        let mut differences = Vec::new();
        for expected in observation["nodes"].as_array().unwrap() {
            let name = expected["id"].as_str().unwrap();
            let handle = tree.get_element_by_id(name).unwrap();
            let source_id = super::source_id(super::testing::DOCUMENT, handle);
            let bounds = match crate::cssom_view::metrics::element_geometry(&snapshot, source_id) {
                Ok(value) => value.bounds,
                Err(error) => {
                    differences.push(format!("{name}: {error:?}"));
                    continue;
                }
            };
            let values = [
                ("x", bounds.x),
                ("y", bounds.y),
                ("width", bounds.width),
                ("height", bounds.height),
            ];
            for (axis, value) in values {
                let expected_value = expected["rect"][axis].as_f64().unwrap();
                if (f64::from(value) - expected_value).abs() > 0.001 {
                    differences.push(format!("{name} {axis}: {value} != {expected_value}"));
                }
            }
            let style = &styles[&source_id].style;
            nodes.push(json!({"id":name,"rect":{"x":bounds.x,"y":bounds.y,"width":bounds.width,"height":bounds.height},"capturedDisplay":style.get("display"),"capturedOrder":style.get("order"),"capturedMinWidth":style.get("min-width"),"capturedFontFamily":style.get("font-family")}));
        }
        rows.push(json!({"id":id,"dpr":dpr,"nativeScale":1.0,"sourceSha256":source_sha,"category":observation["category"],"pass":differences.is_empty(),"nodes":nodes,"differences":differences}));
    }
    assert_eq!(seen.len(), 54);
    assert_eq!(rows.len(), if known_only { 40 } else { 54 });
    let report = json!({"sourceLabel":std::env::var("TURBO_DOM_674_FORCED_MIN_SOURCE").unwrap_or_else(|_|"UNLABELLED".into()),"scope":"Actual Rust native live snapshot BCR bounds; no JS getter shim, no tolerance/crop/mask adjustment; not pixel or full issue acceptance.","observations":rows});
    if let Some(path) = std::env::var_os("TURBO_DOM_674_FORCED_MIN_REPORT") {
        std::fs::write(path, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    }
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    report
}

fn assert_forced_geometry(report: &Value) {
    assert!(
        report["observations"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["pass"] == true),
        "Independent forced-minimum controls have native failures"
    );
}

#[test]
fn forced_minimum_native_admitted_profiles_match_chrome158() {
    let report = forced_minimum_geometry_report(true);
    assert_forced_geometry(&report);
}

#[test]
fn forced_minimum_native_all_profiles_chrome158_diagnostics() {
    let report = forced_minimum_geometry_report(false);
    assert_forced_geometry(&report);
}
