//! Both rtdom fragment entry points compared structurally with Chrome Stable.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use turbo_dom::rtdom::serialize::serialize_inner;
use turbo_dom::rtdom::tree::NodeType;
use turbo_dom::{Handle, Tree};

const CONTROL_SHA: &str = "722e3836699f4225577e186e51b82f85581643130d3646296e1fb4616cb291bf";
const PROBE_SHA: &str = "ecbd5e2e7c7a1a6299ff8288f79ce241e6ce9dcd6a1aaceb486184bfe9054881";
const COLLECTOR_SHA: &str = "478bcc5d514707adf999cb3bfc04704b583b5e04b34588226c5f1093506499e4";
const IDS: [&str; 7] = [
    "select-input-option",
    "div-input-option",
    "select-input-option-text",
    "select-textarea-option",
    "select-option-input-option",
    "select-option-only",
    "select-nested-select",
];

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn structure(tree: &Tree, node: Handle) -> Value {
    match tree.node_type(node) {
        NodeType::Element => {
            let attributes: Vec<_> = tree.attributes_namespaced(node).into_iter().map(|a| {
                json!({"namespace": a.namespace.as_deref(), "name": a.qualified_name.as_str(), "value": a.value.as_str()})
            }).collect();
            let children: Vec<_> = tree
                .children(node)
                .into_iter()
                .map(|h| structure(tree, h))
                .collect();
            json!({"type":"element", "namespace":tree.namespace_uri(node),
                   "localName":tree.local_name(node).unwrap(), "attributes":attributes, "children":children})
        }
        NodeType::Text => json!({"type":"text", "value":tree.node_value(node).unwrap()}),
        NodeType::Comment => json!({"type":"comment", "value":tree.node_value(node).unwrap()}),
        other => panic!("unexpected node in Chrome fragment control: {other:?}"),
    }
}

#[test]
fn both_rtdom_fragment_paths_match_seven_chrome_stable_structures() {
    let bytes = include_bytes!("fixtures/select_fragment_chrome158.json");
    let probe = include_bytes!("../../../scripts/select-fragment-stable-probe.js");
    let collector = include_bytes!("../../../scripts/select-fragment-stable-control.mjs");
    assert_eq!(sha(bytes), CONTROL_SHA);
    assert_eq!(sha(probe), PROBE_SHA);
    assert_eq!(sha(collector), COLLECTOR_SHA);
    let receipt: Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(receipt["version"], "158.0.8127.88");
    assert_eq!(receipt["channel"], "Stable");
    assert_eq!(receipt["platform"], "mac-arm64");
    assert_eq!(receipt["runtime"]["product"], "Chrome/158.0.8127.88");
    assert_eq!(receipt["runtime"]["jsVersion"], "15.8.62.31");
    assert_eq!(
        receipt["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(receipt["probeSha256"], PROBE_SHA);
    assert_eq!(receipt["collectorSha256"], COLLECTOR_SHA);
    let cases = receipt["result"].as_array().unwrap();
    assert_eq!(cases.len(), IDS.len());
    let mut failures = Vec::new();
    for (case, expected_id) in cases.iter().zip(IDS) {
        assert_eq!(case["id"], expected_id);
        let html = case["html"].as_str().unwrap();
        let context = case["context"].as_str().unwrap();
        let mut tree = Tree::parse("");
        let element = tree.create_element(context);
        tree.set_inner_html(element, html);
        let utf16_context = tree.create_element(context);
        let units: Vec<u16> = html.encode_utf16().collect();
        let fragment = tree.create_contextual_fragment_utf16(utf16_context, &units, false);
        for (name, parent) in [
            ("set_inner_html", element),
            ("create_contextual_fragment_utf16", fragment),
        ] {
            let actual: Vec<_> = tree
                .children(parent)
                .into_iter()
                .map(|h| structure(&tree, h))
                .collect();
            let actual = Value::Array(actual);
            if actual != case["children"] {
                failures.push(format!(
                    "{expected_id}: {name} structure\n  native {actual}\n  Chrome {}",
                    case["children"]
                ));
            }
            let serialized = serialize_inner(&tree, parent);
            if serialized != case["serialized"].as_str().unwrap() {
                failures.push(format!(
                    "{expected_id}: {name} serialization\n  native {serialized:?}\n  Chrome {}",
                    case["serialized"]
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
