//! Flat XML tree records shared by the napi and wasm parser bindings.
use turbo_dom_core::rtdom::{Handle, Tree};

#[cfg_attr(feature = "napi-bind", napi_derive::napi(object))]
#[cfg_attr(
    feature = "wasm-bind",
    derive(serde::Serialize),
    serde(rename_all = "camelCase")
)]
pub struct XmlAttribute {
    pub name: String,
    pub namespace: Option<String>,
    pub value: String,
}
#[cfg_attr(feature = "napi-bind", napi_derive::napi(object))]
#[cfg_attr(
    feature = "wasm-bind",
    derive(serde::Serialize),
    serde(rename_all = "camelCase")
)]
pub struct XmlNode {
    pub parent: i32,
    pub node_type: u32,
    pub name: String,
    pub namespace: Option<String>,
    pub value: String,
    pub public_id: String,
    pub system_id: String,
    pub attributes: Vec<XmlAttribute>,
}
#[cfg_attr(feature = "napi-bind", napi_derive::napi(object))]
#[cfg_attr(
    feature = "wasm-bind",
    derive(serde::Serialize),
    serde(rename_all = "camelCase")
)]
pub struct XmlResult {
    pub nodes: Vec<XmlNode>,
    pub declaration: Option<String>,
    pub well_formed: bool,
}
pub struct UnitAttribute {
    pub name_units: Vec<u32>,
    pub namespace: Option<String>,
    pub value_units: Vec<u32>,
}
pub struct UnitNode {
    pub parent: i32,
    pub node_type: u32,
    pub name_units: Vec<u32>,
    pub namespace: Option<String>,
    pub value_units: Vec<u32>,
    pub attributes: Vec<UnitAttribute>,
}
pub struct UnitResult {
    pub nodes: Vec<UnitNode>,
}
fn wide(units: Vec<u16>) -> Vec<u32> {
    units.into_iter().map(u32::from).collect()
}
fn unit_record(tree: &Tree, node: Handle, parent: i32) -> UnitNode {
    let kind = tree.node_type_id(node);
    let name = match kind {
        1 => tree.qualified_name_utf16(node),
        7 => tree.processing_instruction_target_utf16(node),
        10 => tree.doctype_name_utf16(node),
        _ => None,
    }
    .unwrap_or_default();
    UnitNode {
        parent,
        node_type: u32::from(kind),
        name_units: wide(name),
        namespace: tree.namespace_uri(node).map(str::to_owned),
        value_units: wide(tree.node_value_utf16(node).unwrap_or_default()),
        attributes: if kind == 10 {
            [
                tree.doctype_public_id_utf16(node),
                tree.doctype_system_id_utf16(node),
            ]
            .into_iter()
            .map(|value| UnitAttribute {
                name_units: Vec::new(),
                namespace: None,
                value_units: wide(value.unwrap_or_default()),
            })
            .collect()
        } else if kind == 1 {
            tree.attributes_units(node)
                .into_iter()
                .map(|attribute| UnitAttribute {
                    name_units: wide(attribute.qualified_name),
                    namespace: attribute
                        .namespace
                        .map(|units| String::from_utf16_lossy(&units)),
                    value_units: wide(attribute.value),
                })
                .collect()
        } else {
            Vec::new()
        },
    }
}
fn flatten_units(tree: &Tree, root: Handle) -> UnitResult {
    let mut nodes = Vec::new();
    let mut pending = vec![(root, -1)];
    while let Some((node, parent)) = pending.pop() {
        let index = i32::try_from(nodes.len()).expect("parser tree cannot exceed i32 index space");
        nodes.push(unit_record(tree, node, parent));
        for child in tree.children(node).into_iter().rev() {
            pending.push((child, index));
        }
    }
    UnitResult { nodes }
}

const MAX_UNIT_WORDS: usize = 16_777_216;
fn namespace_code(namespace: Option<&str>) -> Result<u32, &'static str> {
    match namespace {
        None => Ok(0),
        Some("http://www.w3.org/1999/xhtml") => Ok(1),
        Some("http://www.w3.org/2000/svg") => Ok(2),
        Some("http://www.w3.org/1998/Math/MathML") => Ok(3),
        Some("http://www.w3.org/1999/xlink") => Ok(4),
        Some("http://www.w3.org/XML/1998/namespace") => Ok(5),
        Some("http://www.w3.org/2000/xmlns/") => Ok(6),
        _ => Err("Unsupported PI namespace"),
    }
}
fn pack_unit_attributes(
    output: &mut Vec<u32>,
    attributes: Vec<UnitAttribute>,
) -> Result<(), &'static str> {
    for attribute in attributes {
        output.extend([
            namespace_code(attribute.namespace.as_deref())?,
            u32::try_from(attribute.name_units.len()).map_err(|_| "PI attribute name too large")?,
            u32::try_from(attribute.value_units.len())
                .map_err(|_| "PI attribute value too large")?,
        ]);
        output.extend(attribute.name_units);
        output.extend(attribute.value_units);
        if output.len() > MAX_UNIT_WORDS {
            return Err("PI result too large");
        }
    }
    Ok(())
}
fn pack_units(result: UnitResult) -> Result<Vec<u32>, &'static str> {
    let mut output = vec![
        0x5049_3136,
        u32::try_from(result.nodes.len()).map_err(|_| "Too many PI nodes")?,
    ];
    for node in result.nodes {
        let parent = u32::try_from(i64::from(node.parent) + 1).map_err(|_| "Invalid PI parent")?;
        let lengths = [
            node.name_units.len(),
            node.value_units.len(),
            node.attributes.len(),
        ];
        output.extend([
            parent,
            node.node_type,
            namespace_code(node.namespace.as_deref())?,
            u32::try_from(lengths[0]).map_err(|_| "PI name too large")?,
            u32::try_from(lengths[1]).map_err(|_| "PI value too large")?,
            u32::try_from(lengths[2]).map_err(|_| "Too many PI attributes")?,
        ]);
        output.extend(node.name_units);
        output.extend(node.value_units);
        pack_unit_attributes(&mut output, node.attributes)?;
        if output.len() > MAX_UNIT_WORDS {
            return Err("PI result too large");
        }
    }
    Ok(output)
}

fn record(tree: &Tree, node: Handle, parent: i32) -> XmlNode {
    let node_type = tree.node_type_id(node);
    let name = match node_type {
        1 => tree.qualified_name(node),
        7 => tree.processing_instruction_target(node),
        10 => tree.doctype_name(node),
        _ => None,
    }
    .unwrap_or_default()
    .to_owned();
    XmlNode {
        parent,
        node_type: u32::from(node_type),
        name,
        namespace: tree.namespace_uri(node).map(str::to_owned),
        value: tree
            .character_data(node)
            .map_or_else(String::new, std::borrow::Cow::into_owned),
        public_id: tree.doctype_public_id(node).unwrap_or_default().to_owned(),
        system_id: tree.doctype_system_id(node).unwrap_or_default().to_owned(),
        attributes: if node_type == 1 {
            tree.attributes_namespaced(node)
                .into_iter()
                .map(|attribute| XmlAttribute {
                    name: attribute.qualified_name.to_string(),
                    namespace: attribute.namespace.map(|value| value.to_string()),
                    value: attribute.value.to_string(),
                })
                .collect()
        } else {
            Vec::new()
        },
    }
}
fn flatten(tree: &Tree, root: Handle, declaration: Option<String>, well_formed: bool) -> XmlResult {
    let mut nodes = Vec::new();
    let mut pending = vec![(root, -1)];
    while let Some((node, parent)) = pending.pop() {
        let index = i32::try_from(nodes.len()).expect("parser tree cannot exceed i32 index space");
        nodes.push(record(tree, node, parent));
        for child in tree.children(node).into_iter().rev() {
            pending.push((child, index));
        }
    }
    XmlResult {
        nodes,
        declaration,
        well_formed,
    }
}

pub fn parse(source: &str) -> XmlResult {
    let parsed = turbo_dom_core::rtdom::xml_documents::parse(source);
    flatten(
        &parsed.tree,
        parsed.tree.root(),
        parsed.declaration,
        parsed.well_formed,
    )
}

/// Parse an HTML document through the escaped PI transport.
pub fn parse_html_pi_document(source: &str) -> (XmlResult, &'static str) {
    let tree = Tree::parse_with_processing_instructions(source);
    let mode = tree.compat_mode();
    let result = flatten(&tree, tree.root(), None, true);
    (result, mode)
}

/// Parse an HTML fragment with Chrome's processing-instruction tokenizer.
pub fn parse_html_pi_fragment(
    source: &str,
    quirks: bool,
    form_ancestor: bool,
    context_name: &str,
    context_namespace: &str,
    context_encoding: Option<&str>,
) -> XmlResult {
    let units: Vec<u16> = source.encode_utf16().collect();
    let (tree, fragment) = pi_fragment_tree(
        &units,
        quirks,
        form_ancestor,
        context_name,
        context_namespace,
        context_encoding,
    );
    flatten(&tree, fragment, None, true)
}

pub fn parse_html_pi_fragment_units(
    source: &[u16],
    quirks: bool,
    form_ancestor: bool,
    context_name: &str,
    context_namespace: &str,
    context_encoding: Option<&str>,
) -> Result<Vec<u32>, &'static str> {
    if source.len() > 1_048_576 {
        return Err("PI source too large");
    }
    let (tree, fragment) = pi_fragment_tree(
        source,
        quirks,
        form_ancestor,
        context_name,
        context_namespace,
        context_encoding,
    );
    pack_units(flatten_units(&tree, fragment))
}

/// Parse an HTML document preserving all input UTF-16 code units.
pub fn parse_html_pi_document_units(source: &[u16]) -> Result<Vec<u32>, &'static str> {
    if source.len() > 1_048_576 {
        return Err("PI source too large");
    }
    let tree = Tree::parse_utf16_with_processing_instructions(source);
    let mut result = flatten_units(&tree, tree.root());
    result.nodes[0].value_units = tree.compat_mode().encode_utf16().map(u32::from).collect();
    pack_units(result)
}

fn pi_fragment_tree(
    source: &[u16],
    quirks: bool,
    form_ancestor: bool,
    context_name: &str,
    context_namespace: &str,
    context_encoding: Option<&str>,
) -> (Tree, Handle) {
    use turbo_dom_core::rtdom::tree::Namespace;
    let mut tree = Tree::parse(if quirks { "" } else { "<!doctype html>" });
    tree.set_processing_instructions(true);
    let namespace = match context_namespace {
        "svg" => Namespace::Svg,
        "math" => Namespace::MathMl,
        _ => Namespace::Html,
    };
    let context = tree.create_element_ns(context_name, namespace);
    if let Some(encoding) = context_encoding {
        tree.set_attribute(context, "encoding", encoding);
    }
    if form_ancestor {
        let form = tree.create_element_ns("form", Namespace::Html);
        tree.append_child(form, context);
    }
    let fragment = tree.create_contextual_fragment_utf16(context, source, false);
    (tree, fragment)
}

#[cfg(test)]
mod tests {
    #[test]
    fn attribute_wire_budget_rejects_an_oversized_result() {
        let mut output = vec![0; MAX_UNIT_WORDS];
        let attribute = UnitAttribute {
            name_units: vec![],
            value_units: vec![],
            namespace: None,
        };
        assert_eq!(
            pack_unit_attributes(&mut output, vec![attribute]),
            Err("PI result too large")
        );
    }

    use super::*;

    #[test]
    fn pi_document_units_preserve_doctype_mode_and_unpaired_data() {
        let mut source: Vec<u16> = "<!doctype html><?p ".encode_utf16().collect();
        source.push(0xd800);
        source.extend("?><html><body>x</body></html>".encode_utf16());
        let wire = parse_html_pi_document_units(&source).unwrap();
        assert_eq!(wire[0], 0x5049_3136);
        assert_eq!(wire[3], 9);
        assert!(wire.contains(&0xd800));
        assert!(wire.contains(&10));
        assert!(parse_html_pi_document_units(&vec![0; 1_048_577]).is_err());
    }

    #[test]
    fn pi_fragment_units_preserve_unpaired_data_and_bound_source() {
        let mut source: Vec<u16> = "<?p ".encode_utf16().collect();
        source.push(0xd800);
        source.extend("?><p a=\"".encode_utf16());
        source.push(0xdc00);
        source.extend("\">x</p>".encode_utf16());
        let wire = parse_html_pi_fragment_units(&source, false, false, "div", "", None).unwrap();
        assert_eq!(wire[0], 0x5049_3136);
        assert!(wire.contains(&0xd800));
        assert!(wire.contains(&0xdc00));
        assert!(
            parse_html_pi_fragment_units(&vec![0; 1_048_577], false, false, "div", "", None)
                .is_err()
        );
    }

    #[test]
    fn html_pi_fragment_respects_raw_text_and_comments() {
        let result = parse_html_pi_fragment(
            "<?p a=\"b\"?><!--?q?--><script>\"<?z?>\"</script>",
            false,
            false,
            "div",
            "",
            None,
        );
        assert_eq!(result.nodes[0].node_type, 11);
        assert!(result
            .nodes
            .iter()
            .any(|node| node.node_type == 7 && node.name == "p" && node.value == "a=\"b\""));
        assert!(result
            .nodes
            .iter()
            .any(|node| node.node_type == 8 && node.value == "?q?"));
        assert!(result
            .nodes
            .iter()
            .any(|node| node.node_type == 3 && node.value == "\"<?z?>\""));
    }

    #[test]
    fn empty_xml_tree_has_one_no_quirks_document_root() {
        let tree = Tree::empty_xml_document();
        assert_eq!(tree.node_count(), 1);
        assert_eq!(tree.node_type_id(tree.root()), 9);
        assert_eq!(tree.children(tree.root()), []);
        assert_eq!(tree.compat_mode(), "CSS1Compat");
    }

    #[test]
    fn xml_records_keep_namespaces_character_data_and_parent_indices() {
        let result = parse("<!DOCTYPE r><r xmlns=\"urn:x\" xmlns:p=\"urn:y\" p:a=\"v\"><?go x=\"1\"?><p:c><![CDATA[text]]></p:c><!--ok--></r>");
        assert!(result.well_formed);
        assert_eq!(result.nodes[0].node_type, 9);
        let root = result
            .nodes
            .iter()
            .position(|node| node.node_type == 1 && node.name == "r")
            .unwrap();
        assert_eq!(result.nodes[root].namespace.as_deref(), Some("urn:x"));
        assert!(result.nodes[root]
            .attributes
            .iter()
            .any(|attr| attr.name == "p:a"
                && attr.namespace.as_deref() == Some("urn:y")
                && attr.value == "v"));
        assert!(result.nodes.iter().any(|node| node.node_type == 7
            && node.name == "go"
            && node.value == "x=\"1\""
            && node.parent == root as i32));
        assert!(result
            .nodes
            .iter()
            .any(|node| node.node_type == 4 && node.value == "text"));
        assert!(result
            .nodes
            .iter()
            .any(|node| node.node_type == 8 && node.value == "ok"));
        assert!(result
            .nodes
            .iter()
            .any(|node| node.node_type == 10 && node.name == "r"));
    }

    #[test]
    fn malformed_xml_retains_parser_error_tree_and_declaration() {
        let result = parse("<?xml version=\"1.0\"?><root><child></root>");
        assert!(!result.well_formed);
        assert!(result
            .declaration
            .as_deref()
            .is_some_and(|value| value.contains("version")));
        assert!(result.nodes.iter().any(|node| node.name == "parsererror"));
    }
}
