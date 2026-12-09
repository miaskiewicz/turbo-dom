//! Platform globals (miaskiewicz/turbo-dom gap/platform-globals): URL, URLSearchParams,
//! TextEncoder and TextDecoder as window globals. The committed probe
//! (`platform_globals_probe.js`) exercises every branch — URL parsing of tricky inputs
//! (relative + base, special schemes, percent-encoding, IDNA, file/data URLs), every component
//! setter, the URL ↔ `searchParams` coupling, standalone URLSearchParams
//! (`application/x-www-form-urlencoded` round-trips, sort, iteration, 2-arg has/delete), and the
//! UTF-8 TextEncoder / TextDecoder (multibyte, lone surrogates, encodeInto, BOM, fatal, streaming).
//! The control (`platform_globals_chrome158.json`) is its result in branded Chrome 158.0.8127.108
//! (V8 15.8.62.84), captured on about:blank (`isSecureContext` false) — the binding's default
//! document context.

use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;

/// The whole surface the probe captures agrees with Chrome 158, section by section and field for
/// field.
#[test]
fn platform_globals_matches_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, include_str!("platform_globals_probe.js")).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let actual: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("platform_globals_chrome158.json")).unwrap();
    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("platform_globals_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap(),
        "the committed probe is the one Chrome ran"
    );
    assert_eq!(expected["browser"].as_str().unwrap(), "158.0.8127.108");
    // Compare section by section so a divergence names the exact group, then the exact field.
    let actual_map = actual.as_object().unwrap();
    let expected_map = expected["result"].as_object().unwrap();
    for (section, value) in expected_map {
        if let (Some(actual_section), Some(expected_section)) = (
            actual_map.get(section).and_then(|v| v.as_object()),
            value.as_object(),
        ) {
            for (field, expected_value) in expected_section {
                assert_eq!(
                    actual_section.get(field),
                    Some(expected_value),
                    "section {section}, field {field}"
                );
            }
        }
        assert_eq!(actual_map.get(section), Some(value), "section {section}");
    }
    assert_eq!(&actual, &expected["result"]);
    branch_coverage::save(scope);
    reset();
}

/// The URL component / query backend setters apply the change and return the result's
/// components, and — defensively — return `None` instead of panicking when the serialized
/// `href` does not re-parse (B7). `platform_globals.js` keeps the current components on `None`.
#[test]
fn url_backend_setters_apply_and_degrade_without_panicking() {
    // A well-formed href round-trips, so the setters return components JSON.
    let member = url_set_member("https://user@host.example:81/p?q#h", "hash", "frag")
        .expect("a round-tripping href applies the setter");
    let member: serde_json::Value = serde_json::from_str(&member).unwrap();
    assert_eq!(member["hash"], serde_json::json!("#frag"));
    assert_eq!(member["hostname"], serde_json::json!("host.example"));

    let cleared = url_set_query("https://host.example/p?stale=1", None)
        .expect("a round-tripping href applies the query setter");
    let cleared: serde_json::Value = serde_json::from_str(&cleared).unwrap();
    assert_eq!(cleared["search"], serde_json::json!(""));

    let set = url_set_query("https://host.example/p", Some("a=1&b=2"))
        .expect("a round-tripping href applies the query setter");
    let set: serde_json::Value = serde_json::from_str(&set).unwrap();
    assert_eq!(set["search"], serde_json::json!("?a=1&b=2"));

    // An unparsable `href` (never produced by the backend, but we must not panic on it) yields
    // `None` from both setters rather than aborting the isolate.
    assert_eq!(url_set_member("not a url", "hash", "x"), None);
    assert_eq!(url_set_query("not a url", Some("a=1")), None);
    assert_eq!(url_set_query("not a url", None), None);
}
