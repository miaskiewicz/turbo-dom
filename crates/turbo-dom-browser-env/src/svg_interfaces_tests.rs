//! Per-element SVG interfaces in the V8 binding (gap: svg-interfaces). Before this, every
//! svg:* element except `<svg>` got the generic `SVGElement` prototype, so
//! `svgPath instanceof SVGPathElement` was false and `el.constructor.name` was always
//! `"SVGElement"`. The binding now installs the common per-element SVG interfaces with Chrome's
//! identity: the leaf interfaces (`SVGPathElement`, `SVGGElement`, `SVGRectElement`,
//! `SVGCircleElement`, `SVGEllipseElement`, `SVGLineElement`, `SVGPolygonElement`,
//! `SVGPolylineElement`, `SVGUseElement`, `SVGTextElement`, `SVGTSpanElement`, `SVGDefsElement`,
//! `SVGImageElement`, `SVGClipPathElement`, `SVGLinearGradientElement`,
//! `SVGRadialGradientElement`, `SVGStopElement`, `SVGSymbolElement`, `SVGMarkerElement`,
//! `SVGMaskElement`, `SVGPatternElement`, `SVGStyleElement`, `SVGTitleElement`,
//! `SVGDescElement`), the intermediate interfaces that carry the shared members
//! (`SVGGraphicsElement`, `SVGGeometryElement`, `SVGTextContentElement`,
//! `SVGTextPositioningElement`, `SVGGradientElement`) and the honest typed-geometry value
//! stubs (`SVGRect`, `SVGMatrix`, `SVGLength`, `SVGAnimatedLength`, …).
//!
//! Element IDENTITY is the asserted contract: `constructor.name`, `@@toStringTag`, the full
//! prototype chain to `Element`, and the `instanceof` matrix are compared field for field
//! against branded Chrome 158.0.8127.108 (`svg_interfaces_chrome158.json`, captured over raw
//! CDP by `scripts/svg-interfaces-chrome-control.mjs` running the committed
//! `svg_interfaces_probe.js`). The typed geometry is a STUB where the binding has no layout, so
//! the stubs' *shapes* are asserted (`getBBox()` is an `SVGRect`, `getCTM()` an `SVGMatrix`, a
//! length attribute an `SVGAnimatedLength` whose `baseVal` is an `SVGLength`) but their resolved
//! VALUES are not pinned — see `svg_interface_geometry_value_divergence` for the one documented
//! difference: a percentage default length (gradient / mask) that Chrome refuses to resolve
//! without a viewport (`NotSupportedError`) reads as a plain `number` from the stub.

use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;

const PROBE: &str = include_str!("svg_interfaces_probe.js");
const CONTROL: &str = include_str!("svg_interfaces_chrome158.json");

/// The field whose value the honest geometry stub cannot match for a percentage default.
const STUB_VALUE_FIELD: &str = "baseValValueType";

fn run_probe(scope: &mut v8::PinScope) -> serde_json::Value {
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, PROBE).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap()
}

fn control() -> serde_json::Value {
    serde_json::from_str(CONTROL).unwrap()
}

/// The committed control was recorded from the committed probe in branded Chrome 158, with no
/// capture errors — so the oracle below really is what Chrome produced.
#[test]
fn control_is_branded_chrome158_of_the_committed_probe() {
    use sha2::Digest;
    let control = control();
    assert_eq!(control["browser"].as_str().unwrap(), "158.0.8127.108");
    assert_eq!(control["v8"].as_str().unwrap(), "15.8.62.84");
    assert_eq!(control["errors"], serde_json::json!([]));
    assert_eq!(
        control["probeSha256"].as_str().unwrap(),
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_interfaces_probe.js"))
        ),
        "the committed probe is the one Chrome ran"
    );
}

/// Every interface global the binding installs has Chrome's `constructor.name`, prototype
/// `@@toStringTag` and immediate prototype parent.
#[test]
fn interface_globals_match_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    let actual = run_probe(scope);
    let expected = &control()["result"];
    for (name, value) in expected["globals"].as_object().unwrap() {
        assert_eq!(
            actual["globals"].get(name),
            Some(value),
            "global interface {name}"
        );
    }
    branch_coverage::save(scope);
    reset();
}

/// Each common svg:* element constructs its own interface with Chrome's identity: constructor
/// name, `@@toStringTag`, `toString` tag, the full prototype chain up to `Element`, empty own
/// property set, and the `instanceof` matrix against every SVG interface. Compared field for
/// field; the honest geometry stubs' SHAPES are compared too, but the one resolved-value field
/// that legitimately diverges is excluded (asserted separately below).
#[test]
fn element_identity_matches_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    let actual = run_probe(scope);
    let expected = &control()["result"];
    for (tag, expected_element) in expected["elements"].as_object().unwrap() {
        let actual_element = actual["elements"]
            .get(tag)
            .unwrap_or_else(|| panic!("binding produced no row for <{tag}>"));
        for (field, want) in expected_element.as_object().unwrap() {
            if field == STUB_VALUE_FIELD {
                continue;
            }
            assert_eq!(actual_element.get(field), Some(want), "<{tag}>.{field}");
        }
    }
    // The cross-cutting identity facts (geometry subtree membership, the SVGElement fallback for
    // an unknown local name, HTML `rect` staying non-SVG) agree with Chrome.
    assert_eq!(actual["summary"], expected["summary"], "summary");
    branch_coverage::save(scope);
    reset();
}

/// The one documented stub divergence: reading a percentage-default length attribute's
/// `baseVal.value` throws `NotSupportedError` in Chrome (no viewport to resolve against), while
/// the honest stub — which has no layout and no percentage model — returns a plain `number`.
/// Non-percentage defaults read as `number` in both. The binding is internally consistent: its
/// stub never throws.
#[test]
fn svg_interface_geometry_value_divergence() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    let actual = run_probe(scope);
    let expected = &control()["result"];
    let mut divergent = Vec::new();
    let mut agreed = Vec::new();
    for (tag, expected_element) in expected["elements"].as_object().unwrap() {
        // Only the elements with a length attribute carry this field; the probe omits it for the
        // rest (path, g, text, …), so `get` returns None and they are skipped.
        let Some(want) = expected_element.get(STUB_VALUE_FIELD) else {
            continue;
        };
        let got = &actual["elements"][tag][STUB_VALUE_FIELD];
        // The honest stub always yields a resolvable numeric value, never a thrown error.
        assert_eq!(
            got.as_str(),
            Some("number"),
            "<{tag}> stub baseVal.value type"
        );
        if want.as_str() == Some("number") {
            agreed.push(tag.clone());
        } else {
            // Chrome refuses the percentage default; the stub returns a number.
            assert_eq!(
                want.as_str(),
                Some("NotSupportedError"),
                "<{tag}> expected Chrome divergence is the percentage NotSupportedError"
            );
            divergent.push(tag.clone());
        }
    }
    assert!(
        !agreed.is_empty(),
        "non-percentage length defaults should agree with Chrome as `number`"
    );
    // Exactly the percentage-default elements diverge: gradients and mask.
    divergent.sort();
    assert_eq!(
        divergent,
        vec![
            "linearGradient".to_owned(),
            "mask".to_owned(),
            "radialGradient".to_owned()
        ],
        "only the percentage-default length elements diverge"
    );
    branch_coverage::save(scope);
    reset();
}

/// F3: each intermediate interface prototype carries Chrome's FULL own-name set, in Chrome's
/// order (the bug that hid was that the intermediates had only getBBox/getCTM). SVGElement
/// carries ownerSVGElement / viewportElement as accessors.
#[test]
fn svg_intermediate_members_match_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    let actual = run_probe(scope);
    let expected = &control()["result"];
    for (name, want) in expected["intermediateProtoNames"].as_object().unwrap() {
        assert_eq!(
            actual["intermediateProtoNames"].get(name),
            Some(want),
            "{name} own-name set"
        );
    }
    assert_eq!(
        actual["svgElementMembers"], expected["svgElementMembers"],
        "SVGElement ownerSVGElement / viewportElement"
    );
    // Web IDL constants are on the interface OBJECT too, not only the prototype (Chrome:
    // SVGGradientElement.SVG_SPREADMETHOD_PAD === 1), with the same non-writable / enumerable /
    // non-configurable descriptor — otherwise the static side is an observable fingerprint tell.
    assert_eq!(
        actual["interfaceConstants"], expected["interfaceConstants"],
        "SVG interface-object (static-side) constants"
    );
    branch_coverage::save(scope);
    reset();
}

/// B2: the honest value stubs are FRESH per method call (getBBox / getCTM) and cached per element
/// for a length attribute — so `rect.width === rect.width`, a write persists on its own element,
/// and a different element is unaffected. Matches Chrome exactly (no shared mutable singleton).
#[test]
fn svg_value_stub_identity_matches_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    let actual = run_probe(scope);
    let expected = &control()["result"];
    assert_eq!(
        actual["valueIdentity"], expected["valueIdentity"],
        "SVG value stub identity / write-isolation"
    );
    branch_coverage::save(scope);
    reset();
}
