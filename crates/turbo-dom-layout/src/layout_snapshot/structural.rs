//! Bounded light-DOM source evidence, independent of layout and paint.
use std::collections::BTreeSet;
use turbo_dom::{Handle, Tree};

use super::{LayerCaptureIdentity, SourceId};

/// Why a requested structural source cannot be captured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LayerStructuralOmission {
    ForeignDocument,
    MissingSource,
    DetachedOrShadow,
    UnsupportedNode,
    BudgetExceeded,
    ForeignNamespace,
    TemplateContents,
    NoscriptSerialization,
    NamespacedAttributes,
}

/// Structural data for one source. Raw text is a whole text node, not rendered text.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LayerStructuralContent {
    OuterHtmlUtf16(Vec<u16>),
    RawTextUtf16(Vec<u16>),
    Unavailable(LayerStructuralOmission),
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerStructuralSource {
    pub source_id: u64,
    pub content: LayerStructuralContent,
}

/// An owned structural-only result. Labels and revision observations are host-supplied.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerStructuralSnapshot {
    pub identity: LayerCaptureIdentity,
    pub sources: Vec<LayerStructuralSource>,
    pub requests_truncated: bool,
    pub rendered_text_available: bool,
    pub styles_available: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LayerStructuralError {
    #[error("structural document identity does not match the host document")]
    ForeignDocument,
    #[error("structural capture revision is stale")]
    StaleRevision,
}

/// Capture structural content without style, layout, paint, script or event execution.
/// The host must provide the current physical document and its trustworthy revision;
/// equality of caller-supplied labels is not an independent freshness proof. Handles
/// must still be live and connected to this tree's root. At most 1,024 requests are
/// examined, 256 unique sources returned, 10,000 nodes visited and 65,536 UTF-16
/// units retained; each source is capped at 4,096 units and 512 subtree nodes.
#[must_use = "structural capture can fail on stale or foreign identity"]
pub fn capture_layer_structural_sources(
    tree: &Tree,
    document: u32,
    identity: LayerCaptureIdentity,
    observed_revision: u64,
    requests: &[SourceId],
    max_sources: usize,
    max_units: usize,
) -> Result<LayerStructuralSnapshot, LayerStructuralError> {
    if identity.document_id != u64::from(document) {
        return Err(LayerStructuralError::ForeignDocument);
    }
    if identity.revision != observed_revision {
        return Err(LayerStructuralError::StaleRevision);
    }
    let mut remaining_nodes = 10_000usize;
    let mut remaining_units = max_units.min(65_536);
    let mut seen = BTreeSet::new();
    let mut sources = Vec::new();
    let mut truncated = requests.len() > 1024;
    for &source in requests.iter().take(1024) {
        if !seen.insert(source) {
            continue;
        }
        if sources.len() >= max_sources.min(256) {
            truncated = true;
            break;
        }
        let content = capture_source(
            tree,
            document,
            source,
            &mut remaining_nodes,
            &mut remaining_units,
        );
        sources.push(LayerStructuralSource {
            source_id: source.0,
            content,
        });
    }
    Ok(LayerStructuralSnapshot {
        identity,
        sources,
        requests_truncated: truncated,
        rendered_text_available: false,
        styles_available: false,
    })
}

fn capture_source(
    tree: &Tree,
    document: u32,
    source: SourceId,
    remaining_nodes: &mut usize,
    remaining_units: &mut usize,
) -> LayerStructuralContent {
    use LayerStructuralContent::{OuterHtmlUtf16, RawTextUtf16, Unavailable};
    use LayerStructuralOmission as Omission;
    if source.0 >> 32 != u64::from(document) {
        return Unavailable(Omission::ForeignDocument);
    }
    let node = Handle::from_raw(source.0 as u32);
    if !tree.is_live(node) {
        return Unavailable(Omission::MissingSource);
    }
    if let Err(reason) = attached_source(tree, node, remaining_nodes) {
        return Unavailable(reason);
    }
    let limit = (*remaining_units).min(4096);
    let units = match tree.node_type_id(node) {
        1 => {
            if let Err(reason) = html_preflight(tree, node, remaining_nodes, limit) {
                return Unavailable(reason);
            }
            turbo_dom::rtdom::serialize::serialize_outer_utf16(tree, node)
        }
        3 | 4 => {
            if tree
                .node_value_borrowed(node)
                .is_none_or(|value| value.len() > limit)
            {
                return Unavailable(Omission::BudgetExceeded);
            }
            let Some(units) = tree.node_value_utf16(node) else {
                return Unavailable(Omission::UnsupportedNode);
            };
            units
        }
        _ => return Unavailable(Omission::UnsupportedNode),
    };
    if units.len() > limit {
        return Unavailable(Omission::BudgetExceeded);
    }
    *remaining_units -= units.len();
    if tree.node_type_id(node) == 1 {
        OuterHtmlUtf16(units)
    } else {
        RawTextUtf16(units)
    }
}

fn attached_source(
    tree: &Tree,
    node: Handle,
    remaining_nodes: &mut usize,
) -> Result<(), LayerStructuralOmission> {
    use LayerStructuralOmission as Omission;
    let mut ancestor = node;
    let mut depth = 0usize;
    while ancestor != tree.root() {
        if *remaining_nodes == 0 || depth >= 256 {
            return Err(Omission::BudgetExceeded);
        }
        *remaining_nodes -= 1;
        depth += 1;
        let Some(parent) = tree.parent(ancestor) else {
            return Err(Omission::DetachedOrShadow);
        };
        ancestor = parent;
    }
    Ok(())
}

fn serializable_element(tree: &Tree, node: Handle) -> Result<(), LayerStructuralOmission> {
    use LayerStructuralOmission as Omission;
    if tree.node_type_id(node) == 1 {
        if tree.namespace_uri(node) != Some("http://www.w3.org/1999/xhtml") {
            return Err(Omission::ForeignNamespace);
        }
        match tree.local_name(node) {
            Some("template") => return Err(Omission::TemplateContents),
            Some("noscript") => return Err(Omission::NoscriptSerialization),
            _ => {}
        }
    }
    Ok(())
}

fn serializable_attributes(
    tree: &Tree,
    node: Handle,
    attribute_count: usize,
) -> Result<(), LayerStructuralOmission> {
    use LayerStructuralOmission as Omission;
    if attribute_count > 128 {
        return Err(Omission::BudgetExceeded);
    }
    if tree.has_namespaced_attributes(node) {
        return Err(Omission::NamespacedAttributes);
    }
    Ok(())
}

fn html_preflight(
    tree: &Tree,
    root: Handle,
    remaining_nodes: &mut usize,
    unit_budget: usize,
) -> Result<(), LayerStructuralOmission> {
    use LayerStructuralOmission as Omission;
    let mut pending = vec![root];
    let mut nodes = 0usize;
    let mut estimate = 0usize;
    while let Some(node) = pending.pop() {
        if *remaining_nodes == 0 || nodes >= 512 {
            return Err(Omission::BudgetExceeded);
        }
        *remaining_nodes -= 1;
        nodes += 1;
        serializable_element(tree, node)?;
        let mut bytes = tree
            .qualified_name(node)
            .map_or(0, str::len)
            .saturating_mul(2)
            .saturating_add(tree.node_value_borrowed(node).map_or(0, str::len))
            .saturating_add(tree.processing_instruction_target(node).map_or(0, str::len))
            .saturating_add(tree.doctype_name(node).map_or(0, str::len));
        let attribute_count = tree.local_attributes(node).take(129).count();
        serializable_attributes(tree, node, attribute_count)?;
        tree.for_each_attr_full(node, |prefix, name, value| {
            bytes = bytes
                .saturating_add(prefix.len())
                .saturating_add(name.len())
                .saturating_add(value.len());
        });
        estimate = estimate
            .saturating_add(bytes.saturating_mul(6))
            .saturating_add(32)
            .saturating_add(attribute_count.saturating_mul(8));
        if estimate > unit_budget {
            return Err(Omission::BudgetExceeded);
        }
        let mut child = tree.first_child(node);
        while let Some(current) = child {
            if pending.len() >= (*remaining_nodes).min(512usize.saturating_sub(nodes)) {
                return Err(Omission::BudgetExceeded);
            }
            pending.push(current);
            child = tree.next_sibling(current);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::source_id;

    fn identity() -> LayerCaptureIdentity {
        LayerCaptureIdentity {
            snapshot_id: 1,
            frame_id: 2,
            document_id: 7,
            revision: 4,
        }
    }

    #[test]
    fn captures_owned_html_and_raw_utf16_with_revision_checks() {
        let mut tree = Tree::parse("<!doctype html><body><div id=a title='a&amp;b'>hi &lt;<!--x--><br><script>1 &lt; 2</script></div></body>");
        let node = tree.query_selector("#a").unwrap();
        let text = tree.create_text_node_utf16(&[u16::from(b'x'), 0xd800]);
        tree.append_child(node, text);
        let requests = [source_id(7, node), source_id(7, text), source_id(7, node)];
        let result =
            capture_layer_structural_sources(&tree, 7, identity(), 4, &requests, 10, 65_536)
                .unwrap();
        assert_eq!(result.sources.len(), 2);
        assert!(!result.rendered_text_available && !result.styles_available);
        assert!(
            matches!(&result.sources[0].content, LayerStructuralContent::OuterHtmlUtf16(units) if String::from_utf16_lossy(units).starts_with("<div id=\"a\" title=\"a&amp;b\">hi &lt;<!--x--><br><script>1 &lt; 2</script>"))
        );
        assert_eq!(
            result.sources[1].content,
            LayerStructuralContent::RawTextUtf16(vec![u16::from(b'x'), 0xd800])
        );
        #[cfg(feature = "serde")]
        {
            let json = serde_json::to_value(&result).unwrap();
            assert_eq!(json["identity"]["document_id"], 7);
            assert_eq!(json["rendered_text_available"], false);
            assert_eq!(
                json["sources"][1]["content"]["raw_text_utf16"],
                serde_json::json!([120, 55296])
            );
        }
        assert_eq!(
            capture_layer_structural_sources(&tree, 7, identity(), 5, &requests, 10, 65_536),
            Err(LayerStructuralError::StaleRevision)
        );
        assert_eq!(
            capture_layer_structural_sources(&tree, 8, identity(), 4, &requests, 10, 65_536),
            Err(LayerStructuralError::ForeignDocument)
        );
    }

    #[test]
    fn outer_html_matches_chrome158_void_escaping_comment_and_raw_text() {
        let tree = Tree::parse("<!doctype html><body><div id=a title='a&amp;b'>hi &lt;<!--x--><br><script type='text/plain'>1 &lt; 2</script></div></body>");
        let node = tree.query_selector("#a").unwrap();
        let result = capture_layer_structural_sources(
            &tree,
            7,
            identity(),
            4,
            &[source_id(7, node)],
            10,
            65_536,
        )
        .unwrap();
        let LayerStructuralContent::OuterHtmlUtf16(units) = &result.sources[0].content else {
            panic!("expected HTML");
        };
        assert_eq!(String::from_utf16_lossy(units), "<div id=\"a\" title=\"a&amp;b\">hi &lt;<!--x--><br><script type=\"text/plain\">1 &lt; 2</script></div>");
    }

    #[test]
    fn outer_html_preserves_style_raw_text_and_lone_surrogate_like_chrome158() {
        let mut tree =
            Tree::parse(r#"<body><div id=a><style>a&gt;b{content:"&"}</style></div></body>"#);
        let node = tree.query_selector("#a").unwrap();
        let text = tree.create_text_node_utf16(&[0xd800]);
        tree.append_child(node, text);
        let result = capture_layer_structural_sources(
            &tree,
            7,
            identity(),
            4,
            &[source_id(7, node)],
            10,
            65_536,
        )
        .unwrap();
        let LayerStructuralContent::OuterHtmlUtf16(units) = &result.sources[0].content else {
            panic!("expected HTML");
        };
        let mut expected: Vec<u16> = r#"<div id="a"><style>a&gt;b{content:"&"}</style>"#
            .encode_utf16()
            .collect();
        expected.push(0xd800);
        expected.extend("</div>".encode_utf16());
        assert_eq!(*units, expected);
    }

    #[test]
    fn exact_text_and_preflight_budget_boundaries() {
        let tree = Tree::parse("<body><div>ab</div></body>");
        let div = tree.query_selector("div").unwrap();
        let text = tree.first_child(div).unwrap();
        let exact =
            capture_layer_structural_sources(&tree, 7, identity(), 4, &[source_id(7, text)], 1, 2)
                .unwrap();
        assert_eq!(
            exact.sources[0].content,
            LayerStructuralContent::RawTextUtf16(vec![97, 98])
        );
        let short =
            capture_layer_structural_sources(&tree, 7, identity(), 4, &[source_id(7, text)], 1, 1)
                .unwrap();
        assert_eq!(
            short.sources[0].content,
            LayerStructuralContent::Unavailable(LayerStructuralOmission::BudgetExceeded)
        );
        let empty = Tree::parse("<body><div></div></body>");
        let div = empty.query_selector("div").unwrap();
        assert!(html_preflight(&empty, div, &mut 100, 68).is_ok());
        assert_eq!(
            html_preflight(&empty, div, &mut 0, 68),
            Err(LayerStructuralOmission::BudgetExceeded)
        );
        assert_eq!(
            html_preflight(&empty, div, &mut 100, 67),
            Err(LayerStructuralOmission::BudgetExceeded)
        );
    }

    #[test]
    fn detached_foreign_missing_and_unsupported_sources_are_explicit() {
        let mut tree = Tree::parse("<body><div id=a></div><svg id=s></svg><template id=t>hello</template><noscript id=n>hello</noscript></body>");
        let a = tree.query_selector("#a").unwrap();
        let parent = tree.parent(a).unwrap();
        tree.remove_child(parent, a);
        let svg = tree.query_selector("#s").unwrap();
        let template = tree.query_selector("#t").unwrap();
        let noscript = tree.query_selector("#n").unwrap();
        let requests = [
            source_id(7, a),
            source_id(8, svg),
            source_id(7, Handle::from_raw(u32::MAX)),
            source_id(7, svg),
            source_id(7, template),
            source_id(7, noscript),
        ];
        let result =
            capture_layer_structural_sources(&tree, 7, identity(), 4, &requests, 10, 65_536)
                .unwrap();
        let omissions: Vec<_> = result
            .sources
            .iter()
            .map(|source| source.content.clone())
            .collect();
        assert_eq!(
            omissions,
            vec![
                LayerStructuralContent::Unavailable(LayerStructuralOmission::DetachedOrShadow),
                LayerStructuralContent::Unavailable(LayerStructuralOmission::ForeignDocument),
                LayerStructuralContent::Unavailable(LayerStructuralOmission::MissingSource),
                LayerStructuralContent::Unavailable(LayerStructuralOmission::ForeignNamespace),
                LayerStructuralContent::Unavailable(LayerStructuralOmission::TemplateContents),
                LayerStructuralContent::Unavailable(LayerStructuralOmission::NoscriptSerialization),
            ]
        );
    }

    #[test]
    fn namespaced_attributes_and_foreign_descendants_are_explicit() {
        let mut tree = Tree::parse("<body><div id=a></div><div id=b><svg></svg></div></body>");
        let a = tree.query_selector("#a").unwrap();
        let b = tree.query_selector("#b").unwrap();
        tree.set_attribute_ns(a, Some("http://www.w3.org/1999/xlink"), "foo:href", "#x");
        let result = capture_layer_structural_sources(
            &tree,
            7,
            identity(),
            4,
            &[source_id(7, a), source_id(7, b)],
            10,
            65_536,
        )
        .unwrap();
        assert_eq!(
            result.sources[0].content,
            LayerStructuralContent::Unavailable(LayerStructuralOmission::NamespacedAttributes)
        );
        assert_eq!(
            result.sources[1].content,
            LayerStructuralContent::Unavailable(LayerStructuralOmission::ForeignNamespace)
        );
    }

    #[test]
    fn source_count_and_unit_limits_fail_closed() {
        let tree = Tree::parse("<body><div id=a>hello</div><div id=b>world</div></body>");
        let a = source_id(7, tree.query_selector("#a").unwrap());
        let b = source_id(7, tree.query_selector("#b").unwrap());
        let limited =
            capture_layer_structural_sources(&tree, 7, identity(), 4, &[a, b], 1, 65_536).unwrap();
        assert_eq!(limited.sources.len(), 1);
        assert!(limited.requests_truncated);
        let tiny = capture_layer_structural_sources(&tree, 7, identity(), 4, &[a], 1, 2).unwrap();
        assert_eq!(
            tiny.sources[0].content,
            LayerStructuralContent::Unavailable(LayerStructuralOmission::BudgetExceeded)
        );
        let repeated = vec![a; 1025];
        let result =
            capture_layer_structural_sources(&tree, 7, identity(), 4, &repeated, 256, 65_536)
                .unwrap();
        assert!(result.requests_truncated);
        assert_eq!(result.sources.len(), 1);
    }

    #[test]
    fn connected_sources_enforce_ancestor_attribute_and_pending_limits() {
        let omitted = LayerStructuralContent::Unavailable(LayerStructuralOmission::BudgetExceeded);
        let capture = |tree: &Tree, node| {
            capture_layer_structural_sources(
                tree,
                7,
                identity(),
                4,
                &[source_id(7, node)],
                1,
                65_536,
            )
            .unwrap()
            .sources
            .remove(0)
            .content
        };
        let mut deep = Tree::parse("<body><div id=root></div></body>");
        let mut leaf = deep.query_selector("#root").unwrap();
        for _ in 0..256 {
            let next = deep.create_element("div");
            deep.append_child(leaf, next);
            leaf = next;
        }
        assert_eq!(capture(&deep, leaf), omitted);

        let mut wide = Tree::parse("<body><div id=root></div></body>");
        let root = wide.query_selector("#root").unwrap();
        assert!(matches!(
            capture(&wide, root),
            LayerStructuralContent::OuterHtmlUtf16(_)
        ));
        for _ in 0..513 {
            let child = wide.create_comment("");
            wide.append_child(root, child);
        }
        assert_eq!(capture(&wide, root), omitted);

        let mut attrs = Tree::parse("<body><div></div></body>");
        let root = attrs.query_selector("div").unwrap();
        for index in 0..129 {
            attrs.set_attribute(root, &format!("a{index}"), "");
        }
        assert_eq!(attrs.local_attributes(root).count(), 129);
        assert_eq!(capture(&attrs, root), omitted);
    }

    #[test]
    fn connected_comment_is_an_explicit_unsupported_source() {
        let mut tree = Tree::parse("<body></body>");
        let body = tree.query_selector("body").unwrap();
        let comment = tree.create_comment("visible source node");
        tree.append_child(body, comment);
        let result = capture_layer_structural_sources(
            &tree,
            7,
            identity(),
            4,
            &[source_id(7, comment)],
            1,
            65_536,
        )
        .unwrap();
        assert_eq!(
            result.sources[0].content,
            LayerStructuralContent::Unavailable(LayerStructuralOmission::UnsupportedNode)
        );
    }
}
