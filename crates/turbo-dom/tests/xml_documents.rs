//! Native XML parsing against the pinned browser oracle, without a V8 host.
use serde_json::{json, Value};
use std::fmt::Write as _;
use turbo_dom::rtdom::{xml_documents, Handle, Tree};

fn dump(tree: &Tree, node: Handle) -> Value {
    let kind = tree.node_type_id(node);
    let name = match kind {
        1 => tree.qualified_name(node).unwrap().to_owned(),
        7 => tree.processing_instruction_target(node).unwrap().to_owned(),
        10 => tree.doctype_name(node).unwrap().to_owned(),
        3 => "#text".into(),
        4 => "#cdata-section".into(),
        8 => "#comment".into(),
        9 => "#document".into(),
        _ => panic!("unexpected node kind {kind}"),
    };
    let mut row = vec![json!(kind), json!(name)];
    match kind {
        1 => row.extend([
            json!(tree.namespace_uri(node)),
            json!(tree.prefix(node)),
            json!(tree.local_name(node)),
            json!(tree.qualified_name(node)),
            json!(tree
                .attributes_namespaced(node)
                .iter()
                .map(|a| json!([
                    a.qualified_name.as_str(),
                    a.namespace.as_deref(),
                    a.prefix.as_deref(),
                    a.local_name.as_str(),
                    a.value.as_str()
                ]))
                .collect::<Vec<_>>()),
        ]),
        10 => row.extend([
            json!(name),
            json!(tree.doctype_public_id(node).unwrap_or_default()),
            json!(tree.doctype_system_id(node).unwrap_or_default()),
        ]),
        7 => row.extend([json!(name), json!(tree.node_value(node).unwrap())]),
        9 => {}
        _ => row.push(json!(tree.node_value(node).unwrap())),
    }
    if matches!(kind, 1 | 9) {
        row.push(json!(tree
            .children(node)
            .into_iter()
            .map(|child| dump(tree, child))
            .collect::<Vec<_>>()));
    }
    json!(row)
}

#[test]
fn xml_document_trees_match_chrome_156() {
    let cases: Vec<(String, String)> =
        serde_json::from_str(include_str!("controls/xml/cases.json")).unwrap();
    let control: Value = serde_json::from_str(include_str!(
        "../../turbo-dom-browser-env/src/xml_documents_chrome156.json"
    ))
    .unwrap();
    assert_eq!(control["browser"], "Chrome/156.0.8078.47");
    assert_eq!(cases.len(), 85);
    assert_eq!(
        control["probeSha256"],
        format!(
            "{:x}",
            <sha2::Sha256 as sha2::Digest>::digest(include_bytes!(
                "../../turbo-dom-browser-env/src/xml_documents_probe.js"
            ))
        )
    );
    for (name, source) in cases {
        let parsed = xml_documents::parse(&source);
        assert_eq!(
            dump(&parsed.tree, parsed.tree.root()),
            control["result"][&name]["tree"],
            "{name}: {source}"
        );
    }
}

#[test]
fn entity_amplification_is_bounded() {
    let mut source = String::from("<!DOCTYPE r [<!ENTITY l0 \"lol\">");
    for level in 1..=9 {
        let reference = format!("&l{};", level - 1);
        write!(source, "<!ENTITY l{level} \"{}\">", reference.repeat(10)).unwrap();
    }
    source.push_str("]><r>&l9;</r>");
    let started = std::time::Instant::now();
    let parsed = xml_documents::parse(&source);
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    let text = parsed.tree.text_content(parsed.tree.root());
    assert!(text.contains("Entity too big"), "{text}");
    assert!(text.len() < 4096, "{}", text.len());
    let parsed = xml_documents::parse(
        "<!DOCTYPE r [<!ENTITY a \"lol\"><!ENTITY b \"&a;&a;\">]><r>&b;&b;</r>",
    );
    let text = parsed.tree.text_content(parsed.tree.root());
    assert_eq!(text, "lollollollol");
}

/// ATTLIST defaults cannot amplify: a default inserts each declared entity's replacement
/// text once, verbatim (Chrome 156; the control's `attlistDefault*` rows), so ten levels
/// of ten references, a self-referencing entity and a defaulted namespace declaration
/// (the pre-parse rewrite) each finish at once. What a default can still multiply — one
/// large entity referenced many times, per element — stops at the expansion budget (10x
/// the source plus 1 MB) with a `<parsererror>` (Chrome builds such a document; this
/// native parser stops instead).
#[test]
fn attlist_default_amplification_is_bounded() {
    let mut laughs = String::from("<!DOCTYPE r [<!ENTITY l0 \"lol\">");
    for level in 1..=9 {
        let reference = format!("&l{};", level - 1);
        write!(laughs, "<!ENTITY l{level} \"{}\">", reference.repeat(10)).unwrap();
    }
    let l8 = "&l8;".repeat(10);
    let self_reference = "<!DOCTYPE r [<!ENTITY e \"&e;&e;\">";
    let cases = [
        (
            format!("{laughs}<!ATTLIST r a CDATA \"&l9;\">]><r/>"),
            l8.clone(),
        ),
        (
            format!("{laughs}<!ATTLIST r xmlns:p CDATA \"&l9;\">]><r/>"),
            l8,
        ),
        (
            format!("{self_reference}<!ATTLIST r a CDATA \"&e;\">]><r/>"),
            "&e;&e;".to_owned(),
        ),
        (
            format!("{self_reference}<!ATTLIST r xmlns:p CDATA \"&e;\">]><r><p:c/></r>"),
            "&e;&e;".to_owned(),
        ),
    ];
    for (source, expected) in cases {
        let started = std::time::Instant::now();
        let parsed = xml_documents::parse(&source);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "{source}"
        );
        assert!(parsed.well_formed, "{source}");
        let root = *parsed.tree.children(parsed.tree.root()).last().unwrap();
        assert_eq!(parsed.tree.attributes(root)[0].1, expected);
    }
    let big = "x".repeat(100_000);
    // within the budget: 50 x 10 KB = 500 KB of defaults from a ~10 KB source
    let source = format!(
        "<!DOCTYPE r [<!ENTITY e \"{}\"><!ATTLIST r a CDATA \"{}\">]><r/>",
        &big[..10_000],
        "&e;".repeat(50)
    );
    let parsed = xml_documents::parse(&source);
    assert!(parsed.well_formed);
    let root = *parsed.tree.children(parsed.tree.root()).last().unwrap();
    assert_eq!(parsed.tree.get_attribute(root, "a").unwrap().len(), 500_000);
    // over it: 1000 x 100 KB (one default, a namespace default, per element)
    let over = [
        format!(
            "<!DOCTYPE r [<!ENTITY e \"{big}\"><!ATTLIST r a CDATA \"{}\">]><r/>",
            "&e;".repeat(1000)
        ),
        format!(
            "<!DOCTYPE r [<!ENTITY e \"{big}\"><!ATTLIST r xmlns:p CDATA \"{}\">]><r/>",
            "&e;".repeat(1000)
        ),
        format!(
            "<!DOCTYPE r [<!ENTITY e \"{big}\"><!ATTLIST s a CDATA \"&e;\">]><r>{}</r>",
            "<s/>".repeat(1000)
        ),
    ];
    for source in over {
        let started = std::time::Instant::now();
        let parsed = xml_documents::parse(&source);
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
        assert!(!parsed.well_formed);
        let text = parsed.tree.text_content(parsed.tree.root());
        assert!(
            text.contains("Entity too big"),
            "{}",
            &text[..text.len().min(2000)]
        );
        // what was built before the error stays within the budget
        assert!(text.len() < 12 * source.len() + 1_000_000, "{}", text.len());
    }
}

/// Specified attribute values (#268) insert an entity's replacement text once, verbatim,
/// like Chrome (the control's `attributeEntity*` rows), and share the ATTLIST defaults'
/// expansion budget (10x the source plus 1 MB): one large entity referenced many times,
/// in one value or across elements, stops with a `<parsererror>` (Chrome builds such a
/// document; this native parser stops instead), while values within it still expand.
#[test]
fn specified_attribute_expansion_is_bounded() {
    let big = "x".repeat(100_000);
    let source = format!(
        "<!DOCTYPE r [<!ENTITY e \"{}\">]><r a=\"{}\"/>",
        &big[..10_000],
        "&e;".repeat(50)
    );
    let parsed = xml_documents::parse(&source);
    assert!(parsed.well_formed);
    let root = *parsed.tree.children(parsed.tree.root()).last().unwrap();
    assert_eq!(parsed.tree.get_attribute(root, "a").unwrap().len(), 500_000);
    let over = [
        format!(
            "<!DOCTYPE r [<!ENTITY e \"{big}\">]><r a=\"{}\"/>",
            "&e;".repeat(1000)
        ),
        format!(
            "<!DOCTYPE r [<!ENTITY e \"{big}\">]><r>{}</r>",
            "<s a=\"&e;\"/>".repeat(1000)
        ),
        format!(
            "<!DOCTYPE r [<!ENTITY e \"{big}\"><!ATTLIST s b CDATA \"&e;\">]><r>{}</r>",
            "<s a=\"&e;\"/>".repeat(1000)
        ),
        // an element an entity spells once and the content repeats
        format!(
            "<!DOCTYPE r [<!ENTITY e \"{big}\"><!ENTITY s '<s a=\"&e;\"/>'>]><r>{}</r>",
            "&s;".repeat(1000)
        ),
    ];
    for source in over {
        let started = std::time::Instant::now();
        let parsed = xml_documents::parse(&source);
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
        assert!(!parsed.well_formed);
        let text = parsed.tree.text_content(parsed.tree.root());
        assert!(
            text.contains("Entity too big"),
            "{}",
            &text[..text.len().min(2000)]
        );
        // what was built before the error stays within the budget
        assert!(text.len() < 12 * source.len() + 1_000_000, "{}", text.len());
    }
}

#[test]
fn xml_fragments_inherit_and_override_namespace_scope() {
    let mut parsed =
        xml_documents::parse("<r xmlns='urn:r' xmlns:p='urn:p'><c xmlns:p='urn:c'/></r>");
    let root = parsed.tree.children(parsed.tree.root())[0];
    let context = parsed.tree.children(root)[0];
    let nodes = xml_documents::parse_fragment(
        &mut parsed.tree,
        context,
        "text<p:n xml:lang='en'/><n xmlns=''/><z:q z:a='v'/><!--tail-->",
    )
    .unwrap();
    assert_eq!(nodes.len(), 5);
    assert_eq!(parsed.tree.node_value(nodes[0]).as_deref(), Some("text"));
    assert_eq!(parsed.tree.namespace_uri(nodes[1]), Some("urn:c"));
    assert_eq!(parsed.tree.namespace_uri(nodes[2]), None);
    assert_eq!(parsed.tree.namespace_uri(nodes[3]), None);
    assert_eq!(parsed.tree.qualified_name(nodes[3]), Some("z:q"));
    assert_eq!(parsed.tree.get_attribute(nodes[3], "z:a"), Some("v"));
    assert_eq!(parsed.tree.node_value(nodes[4]).as_deref(), Some("tail"));
    let inherited = xml_documents::parse_fragment(&mut parsed.tree, context, "<n/>").unwrap();
    assert_eq!(parsed.tree.namespace_uri(inherited[0]), Some("urn:r"));
    assert!(xml_documents::parse_fragment(&mut parsed.tree, context, "<n>").is_none());
    assert!(xml_documents::parse_fragment(&mut parsed.tree, context, "<n a='1' a='2'/>").is_none());
}

#[test]
fn malformed_dtds_fail_without_hanging() {
    for source in [
        "<!DOCTYPE",
        "<!DOCTYPE r [",
        "<!DOCTYPE r [<!ELEMENT r",
        "<!DOCTYPE r [ %missing; ]><r/>",
    ] {
        let parsed = xml_documents::parse(source);
        assert!(!parsed.well_formed, "{source}");
        assert!(parsed
            .tree
            .text_content(parsed.tree.root())
            .contains("error"));
    }
    let parsed = xml_documents::parse("<?xml-stylesheet href='a'?><r/>");
    assert!(parsed.well_formed);
    assert_eq!(parsed.declaration, None);
}

#[test]
fn fragment_namespace_values_keep_escaped_characters() {
    let mut tree = Tree::empty_xml_document();
    let context = tree.create_element_namespace_units(
        Some(&"urn:a>\t\n\r<&\"".encode_utf16().collect::<Vec<_>>()),
        &"p:r".encode_utf16().collect::<Vec<_>>(),
    );
    let nodes = xml_documents::parse_fragment(&mut tree, context, "<p:n/>").unwrap();
    assert_eq!(tree.namespace_uri(nodes[0]), Some("urn:a>\t\n\r<&\""));
}
