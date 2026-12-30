//! Queue guards use actual native boxes built from a live styled document.
use super::*;
use crate::live::{self, testing, LiveOptions, LiveStyle, LiveTree};

fn inspect_document<T>(body: &str, inspect: impl FnOnce(&LayoutBox) -> T) -> T {
    let html = format!("<!doctype html><html style='display:block'><head style='display:none'></head><body style='display:block;margin:0'>{body}</body></html>");
    let tree = turbo_dom::Tree::parse(&html);
    let children = testing::light_children(&tree);
    let captured = testing::capture_light(&tree, &children);
    let provider = |node| children.get(&node).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: LiveTree {
            tree: &tree,
            document: testing::DOCUMENT,
            children: &provider,
        },
        origins: &[],
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
    };
    let fonts = crate::test_support::fixture_fonts();
    let images = ImageCtx::none();
    let inputs = crate::layout_snapshot::SnapshotInputs {
        width: 320.,
        height: 240.,
        fonts: &fonts,
        images: &images,
    };
    let mut result = None;
    let _capture = live::snapshot(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1. },
        |styled| {
            result = Some(inspect(&super::super::boxgen::build_box_tree(styled)));
            Ok(())
        },
        &inputs,
        &mut Diagnostics::default(),
    );
    result.expect("the real post-cascade hook ran before snapshot admission")
}

#[test]
fn affine_flat_3d_queue_walks_real_flex_grid_table_and_atomic_boxes() {
    let body = concat!(
        "<div style='display:flex'><div style='display:block'></div></div>",
        "<div style='display:grid'><div style='display:block'></div></div>",
        "<table style='display:table'><tbody style='display:table-row-group'><tr style='display:table-row'><td style='display:table-cell'>cell</td></tr></tbody></table>",
        "<div style='display:block'>text<span style='display:inline-block;width:5px;height:5px'></span></div>",
        "<li style='display:list-item;list-style-type:disc'>item</li>",
    );
    inspect_document(body, |root| {
        let mut kinds = [0; 5];
        let mut atomic = 0;
        assert!(inspect_flat_tree(root, |box_| {
            let index = match &box_.kind {
                BoxKind::Block(_) => 0,
                BoxKind::Flex(_) => 1,
                BoxKind::Grid(_) => 2,
                BoxKind::Table(_) => 3,
                BoxKind::Lines(_) | BoxKind::Marker(_) => 4,
            };
            kinds[index] += 1;
            let mut queue = Vec::new();
            assert!(queue_flat_children(box_, &mut queue, 256));
            if let BoxKind::Lines(items) = &box_.kind {
                let count = items
                    .iter()
                    .filter(|item| matches!(item, InlineItem::Atomic(_)))
                    .count();
                atomic += count;
                assert_eq!(queue_flat_children(box_, &mut Vec::new(), 0), count == 0);
            }
            true
        }));
        assert!(kinds.into_iter().all(|count| count > 0), "{kinds:?}");
        assert!(atomic > 0);
    });
}

#[test]
fn affine_flat_3d_queue_rejects_real_oversized_document_and_stops_visit() {
    for (count, admitted) in [(8, true), (257, false)] {
        let body = "<div style='display:block'></div>".repeat(count);
        inspect_document(&body, |root| {
            assert_eq!(inspect_flat_tree(root, |_| true), admitted, "{count}");
            assert!(!inspect_flat_tree(root, |_| false));
        });
    }
}

fn count_images(fragment: &Fragment) -> usize {
    usize::from(matches!(fragment.content, FragmentContent::Image(_)))
        + fragment.children.iter().map(count_images).sum::<usize>()
}

#[test]
fn affine_flat_3d_real_marker_and_static_image_paths_keep_finite_layout() {
    struct Pixel;
    impl crate::ImageResolver for Pixel {
        fn resolve(&self, name: &str) -> Option<&[u8]> {
            (name == "pixel")
                .then_some(include_bytes!("../../tests/fixtures/svg-raster/pixel.png").as_slice())
        }
    }
    let tree = turbo_dom::Tree::parse("<body><t-marker style='display:block'></t-marker><img src=pixel style='display:block;width:12px;height:8px'><img src=pixel style='display:block;width:12px;height:8px;transform:translate(2px,3px)'><img src=missing style='display:block;width:9px;height:6px;transform:translate(2px,3px)'></body>");
    let classify = |name: &str| {
        (name == "t-marker").then_some(crate::MarkerKind {
            id: 8,
            inline: false,
        })
    };
    let input = crate::style::StyleInput {
        view: crate::style::TreeView::new(&tree).markers(&classify),
        roots: crate::style::Roots::Document,
    };
    let cascade = crate::build_cascade(
        "",
        "html,body{display:block;margin:0}head{display:none}",
        crate::style::TokenSet::default(),
    );
    let styled = crate::style_input(&input, &cascade, &crate::style::StyleOptions::default());
    let root = super::super::boxgen::build_box_tree(&styled);
    let mut markers = 0;
    assert!(inspect_flat_tree(&root, |box_| {
        if matches!(box_.kind, BoxKind::Marker(_)) {
            markers += 1;
            assert!(queue_flat_children(box_, &mut Vec::new(), 0));
        }
        true
    }));
    assert_eq!(markers, 1);
    let fonts = crate::test_support::fixture_fonts();
    let images = crate::ImageCtx {
        resolver: &Pixel,
        body_height: None,
    };
    let galley =
        crate::layout_with_images(&styled, 320., &fonts, &images, &mut Diagnostics::default());
    assert!(galley.width.is_finite() && galley.height.is_finite());
    assert_eq!(count_images(&galley), 2);
}

#[test]
fn affine_flat_3d_orthogonal_extent_uses_real_vertical_box_tree() {
    inspect_document(
        "<div style='display:block;writing-mode:vertical-rl;height:30px'>X</div>",
        |root| {
            let fonts = crate::test_support::fixture_fonts();
            let mut measured = 0;
            assert!(inspect_flat_tree(root, |box_| {
                if box_.style.get("writing-mode") == Some("vertical-rl") {
                    let extent = super::super::writing::orthogonal_extent(box_, &fonts);
                    assert!(extent.is_finite() && extent > 0.);
                    measured += 1;
                }
                true
            }));
            assert!(measured > 0);
        },
    );
}
