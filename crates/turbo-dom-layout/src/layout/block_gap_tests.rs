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

#[test]
fn zero_height_anchor_helper_distinguishes_in_flow_and_positioned_boxes() {
    let fonts = FontRegistry::new();
    let images = ImageCtx::none();
    let mut diags = Diagnostics::default();
    let mut ctx = Ctx {
        auto_min_nodes: HashMap::new(),
        writing: super::super::writing::WritingMode::default(),
        fonts: &fonts,
        images: &images,
        diags: &mut diags,
        abs_cb_x: 0.0,
        abs_cb_y: 0.0,
        abs_cb_w: 100.0,
        abs_cb_h: 0.0,
        abs_cb_h_known: true,
        cb_h: 0.0,
        cb_h_known: true,
        quirks_parent: None,
        root_w: 100.0,
        root_h: 100.0,
        icb_h: 100.0,
        abs_cb_icb: true,
        fixed_cb: None,
        fixed_heights: None,
        live_geometry: true,
        planar_static_safe: false,
        planar_live_enabled: false,
        flat_3d_enabled: false,
        will_change_owner_enabled: false,
        no_generated_content: false,

        flex_allocation_witness: None,
        fixed_descendants: HashMap::new(),
        used_metrics: Some(HashMap::new()),
        text_capture: None,
        html_font_metrics: false,
        html_font_scale: None,
        original_units: None,
        native_transforms: Some(HashMap::new()),
        table_rows: None,
        floats: Vec::new(),
        dropped_end_margins: HashSet::new(),
        sticky_pending: Vec::new(),
        sticky: super::super::sticky::StickyState::recording(true),
    };
    let mut style = resolve_box_style(
        &ComputedStyle::default(),
        ResolveCtx {
            parent_font_size: 16.0,
            cb_width: 100.0,
        },
    );
    // Test the helper's full input contract; callers normally pass positioned boxes.
    style.position = Position::Static;
    assert!(!can_anchor_bottom(&style, &ctx, 0.0));
    style.position = Position::Absolute;
    assert!(can_anchor_bottom(&style, &ctx, 0.0));
    ctx.abs_cb_h_known = false;
    assert!(!can_anchor_bottom(&style, &ctx, 0.0));
    style.position = Position::Fixed;
    assert!(can_anchor_bottom(&style, &ctx, 0.0));
    ctx.root_h = 0.0;
    assert!(!can_anchor_bottom(&style, &ctx, 0.0));
    ctx.fixed_cb = Some((0.0, 0.0, 100.0, 0.0));
    assert!(can_anchor_bottom(&style, &ctx, 0.0));
}
