//! Draft UNIT module under `layout_snapshot`. Inputs come from real parsed HTML.
use super::{snapshot_styled_tree, LayoutSnapshot, SnapshotInputs, SourceId, SourceIdentity};
use crate::{
    ComputedStyle, Diagnostics, FontRegistry, HtmlOptions, ImageCtx, NoImages, StyledNode,
};
use std::collections::BTreeMap;

type SourceStyles = BTreeMap<SourceId, ComputedStyle>;

fn collect(
    nodes: &[StyledNode],
    path: &mut Vec<usize>,
    identities: &mut Vec<SourceIdentity>,
    styles: &mut SourceStyles,
) {
    for (index, node) in nodes.iter().enumerate() {
        path.push(index);
        let source = match node {
            StyledNode::Element(element) => element.source,
            StyledNode::Text(text) => text.source,
        };
        if let Some(source) = source {
            let id = SourceId(u64::from(source.raw()));
            identities.push(SourceIdentity {
                id,
                path: path.clone(),
            });
            if let StyledNode::Element(element) = node {
                styles.insert(id, element.style.clone());
            }
        }
        if let StyledNode::Element(element) = node {
            collect(&element.children, path, identities, styles);
        }
        path.pop();
    }
}

fn document(
    html: &str,
) -> (
    crate::turbo_dom::Tree,
    Vec<StyledNode>,
    Vec<SourceIdentity>,
    SourceStyles,
) {
    let tree = crate::parse_html_tree(html);
    let forest = crate::style_html_tree(&tree, "", 160., &HtmlOptions::default());
    let mut ids = Vec::new();
    let mut styles = BTreeMap::new();
    collect(&forest, &mut Vec::new(), &mut ids, &mut styles);
    (tree, forest, ids, styles)
}

fn snapshot(forest: &[StyledNode], ids: &[SourceIdentity]) -> LayoutSnapshot {
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    snapshot_styled_tree(
        forest,
        ids,
        &SnapshotInputs {
            width: 160.,
            height: 100.,
            fonts: &fonts,
            images: &images,
        },
        &mut Diagnostics::default(),
    )
    .unwrap()
}

#[test]
fn real_partial_identity_capture_clears_all_optional_hit_proofs() {
    let (tree, forest, ids, styles) = document(
        "<!doctype html><body style='margin:0'><section id=branch><div id=target style='width:12px;height:8px'></div></section></body>",
    );
    let branch = SourceId(u64::from(tree.get_element_by_id("branch").unwrap().raw()));
    let target = SourceId(u64::from(tree.get_element_by_id("target").unwrap().raw()));
    let complete = snapshot(&forest, &ids);
    assert!(complete.matches_native_hit_style(target, &styles[&target]));
    // Selecting only some source identities is permitted by the public snapshot API.
    let partial: Vec<_> = ids
        .iter()
        .filter(|identity| identity.id != branch)
        .cloned()
        .collect();
    let partial = snapshot(&forest, &partial);
    let rect = crate::cssom_view::metrics::element_geometry(&partial, target)
        .unwrap()
        .bounds;
    assert_eq!([rect.width, rect.height], [12., 8.]);
    for (id, style) in &styles {
        assert!(
            !partial.matches_native_hit_style(*id, style),
            "no partial evidence survives"
        );
    }
}

#[test]
fn real_identity_count_boundary_keeps_geometry_without_over_budget_hit_proof() {
    let prefix =
        "<!doctype html><body style='margin:0'><div id=target style='width:12px;height:8px'></div>";
    let (_, _, base_ids, _) = document(&format!("{prefix}</body>"));
    for count in [4096usize, 4097] {
        assert!(base_ids.len() < count);
        let html = format!(
            "{prefix}{}</body>",
            "<i style='display:block;width:1px;height:1px'></i>".repeat(count - base_ids.len()),
        );
        let (tree, forest, ids, styles) = document(&html);
        assert_eq!(ids.len(), count);
        let target = SourceId(u64::from(tree.get_element_by_id("target").unwrap().raw()));
        let captured = snapshot(&forest, &ids);
        let rect = crate::cssom_view::metrics::element_geometry(&captured, target)
            .unwrap()
            .bounds;
        assert_eq!([rect.width, rect.height], [12., 8.]);
        assert_eq!(
            captured.matches_native_hit_style(target, &styles[&target]),
            count == 4096
        );
    }
}
