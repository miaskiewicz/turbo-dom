use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use turbo_dom::rtdom::Tree;

fn units(source: &str) -> Vec<u16> {
    source.encode_utf16().collect()
}

#[test]
fn scoped_matching_uses_the_supplied_element_and_keeps_raw_units() {
    let oracle: Value =
        serde_json::from_str(include_str!("fixtures/scoped-utf16-chrome158.json")).unwrap();
    assert_eq!(
        oracle["browserVersion"],
        "Google Chrome for Testing 158.0.8127.88"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!("fixtures/scoped-utf16-probe.html"))
        )
    );
    let mut tree = Tree::parse("<section id=scope><div class=target><span id=nested></span></div></section><aside id=other><div></div></aside>");
    let scope = tree.query_selector("#scope").unwrap();
    let other = tree.query_selector("#other").unwrap();
    let target = tree.query_selector(".target").unwrap();
    let nested = tree.query_selector("#nested").unwrap();
    let mut results = vec![
        tree.matches_units_scoped(target, &units(":scope > .target"), scope),
        tree.matches_units_scoped(target, &units(":scope > .target"), other),
        tree.matches_units_scoped(nested, &units(":scope > span"), scope),
        tree.matches_units_scoped(nested, &units(":scope span"), scope),
        tree.matches_units_scoped(scope, &units(":scope"), scope),
        tree.matches_units_scoped(scope, &units(":scope"), target),
        tree.matches_units_scoped(target, &units("missing, :scope > .target"), scope),
    ];
    assert!(!tree.matches_units_scoped(target, &units(":scope > ["), scope));
    // Raw DOM strings keep an isolated surrogate distinct from U+FFFD.
    tree.set_attribute_ns_utf16(target, None, "data-value", &[0xd800]);
    let selector = [units(":scope > [data-value='"), vec![0xd800], units("']")].concat();
    results.extend([
        tree.matches_units_scoped(target, &selector, scope),
        tree.matches_units_scoped(target, &units(":scope > [data-value='�']"), scope),
        tree.matches_units_scoped(target, &selector, other),
    ]);
    assert_eq!(json!(results), oracle["results"]);
}
