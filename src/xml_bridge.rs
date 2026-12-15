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
    let units: Vec<u16> = source.encode_utf16().collect();
    let fragment = tree.create_contextual_fragment_utf16(context, &units, false);
    flatten(&tree, fragment, None, true)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(tree.children(tree.root()).is_empty());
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
