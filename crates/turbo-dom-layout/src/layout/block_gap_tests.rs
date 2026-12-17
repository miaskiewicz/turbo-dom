//! Focused checks for replaced geometry and failed fixed-owner refinement.
use super::*;
use crate::tag::Tag;
use crate::{ComputedStyle, StyledElement, StyledNode};

fn element(tag: &str, pairs: &[(&str, &str)]) -> StyledNode {
    StyledNode::Element(StyledElement {
        tag: Tag::Html(tag.into()),
        attrs: Vec::new(),
        style: ComputedStyle::from_pairs(pairs.iter().copied()),
        children: Vec::new(),
        source: None,
    })
}

fn find(fragment: &Fragment, node: NodeId) -> Option<&Fragment> {
    if fragment.node_id == node {
        Some(fragment)
    } else {
        fragment.children.iter().find_map(|child| find(child, node))
    }
}

#[test]
fn translated_svg_viewport_is_a_stacking_context() {
    let (tree, snapshot, _) = crate::live::testing::layout(
        "<svg id=frame style='display:block;width:100px;height:80px;translate:5px 7px'></svg>",
        "",
        (200.0, 200.0),
        Some(1.0),
    );
    let source = crate::live::testing::id(&tree, "#frame");
    let node =
        snapshot.fragments()[snapshot.source(source).unwrap().fragment_indices[0]].layout_node_id;
    let viewport = find(snapshot.galley(), node).unwrap();
    assert_eq!((viewport.width, viewport.height), (100.0, 80.0));
    assert!(viewport.establishes_stacking_context);
}

#[test]
fn compound_image_without_fixed_children_keeps_border_and_image_boxes() {
    let root = super::super::boxgen::build_box_tree(&[element(
        "img",
        &[
            ("display", "block"),
            ("transform", "translate(4px, 6px) scale(2)"),
            ("padding", "3px"),
        ],
    )]);
    let BoxKind::Block(children) = &root.kind else {
        panic!("document block");
    };
    let image = &children[0];
    let style = resolve_box_style(
        &image.style,
        ResolveCtx {
            parent_font_size: 16.0,
            cb_width: 200.0,
        },
    );
    let sized = SizedImage {
        width: 20.0,
        height: 10.0,
        placement: ImagePlacement {
            name: "picture.png".into(),
            intrinsic_w: 20,
            intrinsic_h: 10,
            has_alpha: true,
            tint: None,
            orientation: crate::image::Orientation::IDENTITY,
        },
    };
    let fragment = live_image_fragment(image, 11.0, 13.0, &sized, &style);
    assert_eq!((fragment.width, fragment.height), (26.0, 16.0));
    assert_eq!(fragment.children.len(), 1);
    let paint = &fragment.children[0];
    assert_eq!(
        (paint.x, paint.y, paint.width, paint.height),
        (14.0, 16.0, 20.0, 10.0)
    );
    assert!(matches!(paint.content, FragmentContent::Image(_)));
}

#[test]
fn missing_fixed_owner_rejects_refinement_instead_of_accepting_partial_metrics() {
    let root = super::super::boxgen::build_box_tree(&[element(
        "div",
        &[("display", "block"), ("height", "20px")],
    )]);
    let result = layout_tree_live_refined(
        &root,
        (200.0, 200.0),
        &FontRegistry::new(),
        &ImageCtx::none(),
        &mut Diagnostics::default(),
        TextLayoutPolicy::default(),
        &[NodeId(u32::MAX)].into_iter().collect(),
    );
    assert!(result.is_none());
}
