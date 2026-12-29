//! Real typed document trees. No markup rewriting or geometry providers.
use super::raster::{PaintImages, PreparedPaintScene};
use turbo_dom_layout::layout_snapshot::{SnapshotInputs, SourceId, SourceIdentity};
use turbo_dom_layout::turbo_dom::Tree;
use turbo_dom_layout::{FontRegistry, HtmlOptions, ImageCtx, Rgba, StyledNode};

fn identities(nodes: &[StyledNode], path: &mut Vec<usize>, output: &mut Vec<SourceIdentity>) {
    for (index, node) in nodes.iter().enumerate() {
        path.push(index);
        let source = match node {
            StyledNode::Element(element) => element.source,
            StyledNode::Text(text) => text.source,
        }
        .expect("Every styled node came from this real document tree");
        output.push(SourceIdentity {
            id: SourceId(u64::from(source.raw())),
            path: path.clone(),
        });
        if let StyledNode::Element(element) = node {
            identities(&element.children, path, output);
        }
        path.pop();
    }
}

pub fn paint(tree: &Tree) -> Result<Vec<u8>, String> {
    turbo_dom_layout::set_media_viewport_height(1200.0);
    let styled = turbo_dom_layout::style_html_tree(tree, "", 800.0, &HtmlOptions::default());
    let mut sources = Vec::new();
    identities(&styled, &mut Vec::new(), &mut sources);
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &turbo_dom_layout::image::NoImages,
        body_height: None,
    };
    let input = SnapshotInputs {
        width: 800.0,
        height: 1200.0,
        fonts: &fonts,
        images: &images,
    };
    let _root_font =
        turbo_dom_layout::root_font_scope(turbo_dom_layout::document_root_font_px(&styled));
    let scene = PreparedPaintScene::from_styled(&styled, &sources, &input, PaintImages::new())?;
    scene
        .screenshot(
            800,
            1200,
            Rgba {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            },
            1.0,
        )?
        .png()
}

pub fn xml(source: &str) -> Result<Vec<u8>, String> {
    let parsed = turbo_dom_layout::turbo_dom::rtdom::xml_documents::parse(source);
    if !parsed.well_formed {
        return Err("Original XML reference failed genuine XML parsing".into());
    }
    assert_xml_tree(&parsed.tree);
    paint(&parsed.tree)
}

pub fn assert_xml_tree(tree: &Tree) {
    assert_eq!(tree.compat_mode(), "CSS1Compat");
    let doctype = tree
        .handles()
        .find(|&node| tree.doctype_name(node) == Some("html"))
        .expect("Original reference doctype retained");
    assert_eq!(
        tree.doctype_public_id(doctype),
        Some("-//W3C//DTD XHTML 1.0 Strict//EN")
    );
    assert_eq!(
        tree.doctype_system_id(doctype),
        Some("http://www.w3.org/TR/xhtml1/DTD/xhtml1-strict.dtd")
    );
    assert!(tree.handles().any(|node| tree.node_type_id(node) == 4));
    let root = tree.query_selector("html").unwrap();
    assert_eq!(
        tree.namespace_uri(root),
        Some("http://www.w3.org/1999/xhtml")
    );
}
