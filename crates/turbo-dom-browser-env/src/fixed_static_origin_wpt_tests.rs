//! Original WPT DOM mutations followed by the real static screenshot entry point.
use super::*;
use turbo_dom_raster::{screenshot_png, Viewport};

const SOURCES: [&str; 2] = [
    include_str!("../../turbo-dom-raster/tests/fixtures/wpt-fixed-origin/transform-containing-block-dynamic-1a.html"),
    include_str!("../../turbo-dom-raster/tests/fixtures/wpt-fixed-origin/transform-containing-block-dynamic-1b.html"),
];
const REFERENCE: &str = include_str!(
    "../../turbo-dom-raster/tests/fixtures/wpt-fixed-origin/containing-block-dynamic-1-ref.html"
);

fn run(scope: &mut v8::PinScope, source: &str) -> String {
    let source = v8::String::new(scope, source).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope)
}

#[test]
fn fixed_static_origin_original_wpt_both_native_modes() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let viewport = Viewport {
        width: 400,
        height: 300,
    };
    let expected = screenshot_png(REFERENCE, viewport).unwrap();
    for mode in [DomConformance::Chrome158, DomConformance::Spec] {
        for (index, html) in SOURCES.into_iter().enumerate() {
            let context = v8::Context::new(scope, Default::default());
            let scope = &mut v8::ContextScope::new(scope, context);
            set_dom_conformance(scope, mode);
            install_independent_html_checked(scope, html);
            install_chrome158_surface(scope);
            let script = html
                .split_once("<script>")
                .unwrap()
                .1
                .split_once("</script>")
                .unwrap()
                .0;
            run(scope, script);
            assert_eq!(run(scope, "document.doctype.name"), "html");
            let captured = format!(
                "<!doctype html>{}",
                run(scope, "document.documentElement.outerHTML")
            );
            assert_eq!(
                screenshot_png(&captured, viewport).unwrap(),
                expected,
                "WPT {index}, {mode:?}"
            );
        }
    }
}

#[test]
fn vertical_position_original_wpt_both_native_modes() {
    const PAIRS: [(&str, &str); 3] = [
        (include_str!("../../turbo-dom-raster/tests/fixtures/wpt-vertical-position/abs-pos-border-offset-001.html"),
         include_str!("../../turbo-dom-raster/tests/fixtures/wpt-vertical-position/abs-pos-border-offset-001-ref.html")),
        (include_str!("../../turbo-dom-raster/tests/fixtures/wpt-vertical-position/abs-pos-border-offset-002.html"),
         include_str!("../../turbo-dom-raster/tests/fixtures/wpt-vertical-position/abs-pos-border-offset-002-ref.html")),
        (include_str!("../../turbo-dom-raster/tests/fixtures/wpt-vertical-position/abs-pos-border-offset-003.html"),
         include_str!("../../turbo-dom-raster/tests/fixtures/wpt-vertical-position/abs-pos-border-offset-003-ref.html")),
    ];
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let viewport = Viewport {
        width: 800,
        height: 1200,
    };
    for mode in [DomConformance::Chrome158, DomConformance::Spec] {
        for (index, (source, reference)) in PAIRS.into_iter().enumerate() {
            // Raster's paired unit separately pins this entire reference to Chrome.
            let expected = screenshot_png(reference, viewport).unwrap();
            for original in [source, reference] {
                let context = v8::Context::new(scope, Default::default());
                let scope = &mut v8::ContextScope::new(scope, context);
                set_dom_conformance(scope, mode);
                install_independent_html_checked(scope, original);
                install_chrome158_surface(scope);
                assert_eq!(dom_conformance(scope), mode);
                assert_eq!(run(scope, "document.doctype.name"), "html");
                let snapshot = format!(
                    "<!doctype html>{}",
                    run(scope, "document.documentElement.outerHTML")
                );
                assert_eq!(
                    screenshot_png(&snapshot, viewport).unwrap(),
                    expected,
                    "WPT {index}, {mode:?}"
                );
            }
        }
    }
}
