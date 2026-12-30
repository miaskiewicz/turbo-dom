//! Genuine V8 HTML/XML documents, then complete native static pixels.
//! No layout-provider hooks or guest geometry replacements are installed.
#![cfg(feature = "host-internals")]

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Once;
use turbo_dom_browser_env::browser_env::{self, DomConformance};
use turbo_dom_browser_env::host_internals;
use turbo_dom_raster::{self as raster, decode_image};

#[path = "../../turbo-dom-raster/tests/support/typed_document.rs"]
mod typed_document;

const SOURCES: &[(&str, &str)] = &[
    (
        "flex-basis-001.html",
        include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-001.html"),
    ),
    (
        "flex-basis-002.html",
        include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-002.html"),
    ),
    (
        "flex-basis-003.html",
        include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-003.html"),
    ),
    (
        "flex-basis-004.html",
        include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-004.html"),
    ),
    (
        "flex-basis-005.html",
        include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-005.html"),
    ),
    (
        "flex-basis-006.html",
        include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-006.html"),
    ),
    (
        "flex-basis-007.html",
        include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-007.html"),
    ),
    (
        "flex-basis-008.html",
        include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-008.html"),
    ),
    (
        "flex-direction-row-reverse.html",
        include_str!(
            "../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-direction-row-reverse.html"
        ),
    ),
    (
        "flex-grow-002.html",
        include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-grow-002.html"),
    ),
    (
        "flex-shrink-001.html",
        include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-shrink-001.html"),
    ),
    (
        "flex-shrink-002.html",
        include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-shrink-002.html"),
    ),
    (
        "gap-011.html",
        include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/gap-011.html"),
    ),
    (
        "gap-012.html",
        include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/gap-012.html"),
    ),
    (
        "gap-013.html",
        include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/gap-013.html"),
    ),
    (
        "gap-014.html",
        include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/gap-014.html"),
    ),
];

fn paint_document(source: &str, mime: &str, mode: DomConformance) -> Vec<u8> {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        let platform = v8::new_default_platform(0, false).make_shared();
        v8::V8::initialize_platform(platform);
        v8::V8::initialize();
    });
    let isolate = &mut v8::Isolate::new(Default::default());
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    browser_env::set_dom_conformance(scope, mode);
    browser_env::install_independent_html(
        scope,
        if mime == "text/html" {
            source
        } else {
            "<!doctype html>"
        },
    );
    assert_eq!(browser_env::dom_conformance(scope), mode);
    let document = if mime == "text/html" {
        let key = v8::String::new(scope, "document").unwrap();
        context
            .global(scope)
            .get(scope, key.into())
            .unwrap()
            .to_object(scope)
            .unwrap()
    } else {
        let units: Vec<_> = source.encode_utf16().collect();
        let parsed = browser_env::parse_xml_document_units(scope, &units, mime);
        assert!(parsed.well_formed);
        parsed.document
    };
    let key = v8::String::new(scope, "wptDocument").unwrap();
    context
        .global(scope)
        .set(scope, key.into(), document.into());
    let check = format!("if(wptDocument.doctype.name!=='html'||wptDocument.contentType!=={mime:?}||wptDocument.compatMode!=='CSS1Compat'||window!==globalThis)throw Error('real typed DOM required');true");
    let code = v8::String::new(scope, &check).unwrap();
    assert!(v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    let png = {
        let _owner = host_internals::enter_document_of(scope, document);
        host_internals::with_tree(|tree| {
            if mime != "text/html" {
                typed_document::assert_xml_tree(tree);
            }
            typed_document::paint(tree).unwrap()
        })
        .unwrap()
    };
    browser_env::reset();
    png
}

#[test]
fn original_flex_wpt_browser_env_chrome_and_spec_complete_pixels() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/chrome158-battery-fonts.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    assert_eq!(
        oracle["collectorSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/flex-basis-reftest-chrome-control.mjs"
            ))
        )
    );
    let mut rows = Vec::new();
    for (mode, label) in [
        (DomConformance::Chrome158, "chrome-158"),
        (DomConformance::Spec, "spec"),
    ] {
        for (name, html) in SOURCES {
            let case = oracle["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|case| case["source"] == *name)
                .unwrap();
            assert_eq!(
                case["sourceSha256"],
                format!("{:x}", Sha256::digest(html.as_bytes()))
            );
            let png = paint_document(html, "text/html", mode);
            let mime = case["referenceContentType"].as_str().unwrap();
            let reference_source = match mime {
                "application/xhtml+xml" => {
                    assert_eq!(case["reference"], "ref-filled-green-100px-square.xht");
                    include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/ref-filled-green-100px-square.xht")
                }
                "text/html" => {
                    assert_eq!(case["reference"], "flex-direction-row-reverse-ref.html");
                    include_str!("../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-direction-row-reverse-ref.html")
                }
                _ => panic!("Unreviewed reference MIME: {mime}"),
            };
            let native_reference_png = paint_document(reference_source, mime, mode);
            if mime == "application/xhtml+xml" {
                assert_eq!(
                    native_reference_png,
                    typed_document::xml(reference_source).unwrap(),
                    "Browser-env XML tree must preserve direct XML reference rendering"
                );
            }
            let native_reference = decode_image(&native_reference_png).unwrap();
            let expected: Vec<u8> = case["referencePng"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap().try_into().unwrap())
                .collect();
            assert_eq!(
                case["referencePngSha256"],
                format!("{:x}", Sha256::digest(&expected))
            );
            let actual = decode_image(&png).unwrap();
            let expected = decode_image(&expected).unwrap();
            assert_eq!(
                (actual.width, actual.height),
                (expected.width, expected.height)
            );
            assert_eq!(actual.rgba.len(), 3_840_000);
            let differences = actual
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected.rgba.as_chunks::<4>().0)
                .filter(|(a, b)| a != b)
                .count();
            let original_differences = actual
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(native_reference.rgba.as_chunks::<4>().0)
                .filter(|(a, b)| a != b)
                .count();
            rows.push(json!({"source": name, "mode": label, "differentPixels": differences, "comparedPixels": 960_000, "pass": differences == 0, "sourcePng":png,"referencePng":native_reference_png,"referenceMime":mime,"nativeOriginalRelation":{"pass":original_differences==0,"differentPixels":original_differences,"comparedPixels":960_000}, "pipeline": "genuine browser-env typed document tree + native static raster; no live geometry claim"}));
        }
    }
    let report = serde_json::to_string_pretty(&rows).unwrap();
    if let Some(path) = std::env::var_os("TURBO_DOM_FLEX_BROWSER_ENV_REPORT") {
        std::fs::write(path, &report).unwrap();
    }
    println!("{report}");
    assert!(
        rows.iter().all(|row| row["pass"] == true),
        "Browser-env WPT snapshots differ from independent Chrome"
    );
}
