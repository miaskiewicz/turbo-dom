use serde_json::Value;
use sha2::{Digest, Sha256};
use turbo_dom::rtdom::Tree;

#[test]
fn zero_hash_attribute_name_keeps_its_value_and_chrome_enumeration_order() {
    let oracle: Value =
        serde_json::from_str(include_str!("fixtures/pi-zero-hash-chrome158.json")).unwrap();
    assert!(oracle["browser"].as_str().unwrap().contains("Chrome/158."));
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!("fixtures/pi-zero-hash-probe.html"))
        )
    );
    assert_eq!(
        oracle["browserVersion"],
        "Google Chrome for Testing 158.0.8127.88"
    );
    let mut tree = Tree::empty_xml_document();
    let pi = tree.create_processing_instruction("pi", oracle["source"].as_str().unwrap());
    // This valid name's low 24 hash bits are zero, the table's empty sentinel.
    let attrs = tree.processing_instruction_attributes(pi).unwrap();
    let names: Vec<_> = attrs
        .iter()
        .map(|(name, _)| String::from_utf16(name).unwrap())
        .collect();
    let values: Vec<_> = attrs
        .iter()
        .map(|(_, value)| String::from_utf16(value).unwrap())
        .collect();
    assert_eq!(serde_json::json!(names), oracle["names"]);
    assert_eq!(serde_json::json!(values), oracle["values"]);
    assert_eq!(tree.processing_instruction_attributes(pi), Some(attrs));
}
