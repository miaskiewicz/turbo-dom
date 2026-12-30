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
