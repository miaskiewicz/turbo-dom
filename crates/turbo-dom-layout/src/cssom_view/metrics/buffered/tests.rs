use super::*;
use crate::cssom_view::metrics::element_geometry;
use crate::live::testing;

const SENTINEL: Rect = Rect {
    x: -123.0,
    y: -456.0,
    width: -789.0,
    height: -321.0,
};

fn assert_parity(snapshot: &LayoutSnapshot, id: SourceId) {
    let expected = element_geometry(snapshot, id).unwrap();
    let mut output = vec![SENTINEL; expected.rects.len() + 2];
    let actual = element_geometry_into(snapshot, id, &mut output).unwrap();
    assert_eq!(actual.bounds, expected.bounds);
    assert_eq!(actual.client, expected.client);
    assert_eq!(actual.offset, expected.offset);
    assert_eq!(actual.rect_count, expected.rects.len());
    assert_eq!(&output[..actual.rect_count], expected.rects);
    assert_eq!(&output[actual.rect_count..], &[SENTINEL; 2]);
    let exact = element_geometry_into(snapshot, id, &mut output[..actual.rect_count]).unwrap();
    assert_eq!(exact, actual);
    if actual.rect_count != 0 {
        let mut short = vec![SENTINEL; actual.rect_count - 1];
        assert_eq!(
            element_geometry_into(snapshot, id, &mut short),
            Err(GeometryReadError::BufferTooSmall {
                required: actual.rect_count,
            })
        );
        assert!(short.iter().all(|rect| *rect == SENTINEL));
    }
}

#[test]
fn blocks_replaced_transformed_and_excluded_match_the_old_api() {
    let (tree, snapshot, _) = testing::layout_with_fixture_fonts(
        "<!doctype html><div id=box style='width:40.25px;height:25.5px;border:3px solid;padding:4px;transform:translate(11px,13px) rotate(15deg)'></div><img id=image style='width:25px;height:17px'><div id=zero style='width:0;height:0'></div><div id=hidden style='display:none'>hidden</div>",
        "", (400.0, 300.0), Some(1.0),
    );
    for selector in ["#box", "#image", "#zero", "#hidden"] {
        assert_parity(&snapshot, testing::id(&tree, selector));
    }
    let hidden = testing::id(&tree, "#hidden");
    assert!(snapshot.source(hidden).unwrap().excluded_from_layout);
    let mut output = [SENTINEL; 1];
    assert_eq!(
        element_geometry_into(&snapshot, hidden, &mut output)
            .unwrap()
            .rect_count,
        0
    );
    assert_eq!(output, [SENTINEL]);
}

#[test]
fn multiline_inline_fragments_keep_order_local_offsets_and_capacity() {
    let (tree, snapshot, _) = testing::layout_with_fixture_fonts(
        "<!doctype html><div style='width:100px;font-family:Fira Code;font-size:16px;line-height:24px'><span id=inline style='padding:0 2px;transform:translate(2px,3px)'>abc<br>def<br>ghi</span></div>",
        "", (400.0, 300.0), Some(1.0),
    );
    let id = testing::id(&tree, "#inline");
    let legacy = element_geometry(&snapshot, id).unwrap();
    assert!(legacy.rects.len() >= 3);
    assert!(snapshot
        .source(id)
        .unwrap()
        .fragment_indices
        .iter()
        .any(|&i| {
            snapshot.fragments()[i]
                .used_box
                .is_some_and(|used| used.inline_fragment)
        }));
    assert_parity(&snapshot, id);
}

#[test]
fn missing_non_element_svg_and_inline_errors_leave_the_buffer_unchanged() {
    let (tree, snapshot, _) = testing::layout_with_fixture_fonts(
        "<!doctype html><div id=box>text</div><svg width=60 height=40><circle id=circle cx=10 cy=10 r=5 /></svg><span id=unsupported style='vertical-align:middle'>middle</span>",
        "", (300.0, 200.0), Some(1.0),
    );
    let mut output = [SENTINEL; 4];
    assert_eq!(
        element_geometry_into(&snapshot, SourceId(u64::MAX), &mut output),
        Err(GeometryReadError::MissingSource)
    );
    let text = snapshot
        .sources()
        .iter()
        .find(|source| source.kind == SourceKind::Text)
        .unwrap();
    assert_eq!(
        element_geometry_into(&snapshot, text.id, &mut output),
        Err(GeometryReadError::NotElement)
    );
    assert_eq!(
        element_geometry_into(&snapshot, testing::id(&tree, "#circle"), &mut output),
        Err(GeometryReadError::UnsupportedSvg)
    );
    let unsupported = testing::id(&tree, "#unsupported");
    let expected = snapshot.unsupported_inline_geometry(unsupported).unwrap();
    let error = element_geometry_into(&snapshot, unsupported, &mut output).unwrap_err();
    let GeometryReadError::UnsupportedInline(actual) = error else {
        panic!("wrong inline error")
    };
    assert!(std::ptr::eq(actual, expected));
    assert_eq!(
        element_geometry(&snapshot, unsupported),
        Err(expected.to_string())
    );
    assert_eq!(output, [SENTINEL; 4]);
}

#[test]
fn genuine_generic_inline_without_border_provenance_keeps_the_fallback_error() {
    let (tree, snapshot, _) = testing::layout_with_fixture_fonts(
        "<!doctype html><span id=empty></span><span id=text>abc</span>",
        "",
        (200.0, 100.0),
        None,
    );
    for selector in ["#empty", "#text"] {
        let id = testing::id(&tree, selector);
        let mut output = [SENTINEL; 2];
        assert_eq!(
            element_geometry_into(&snapshot, id, &mut output),
            Err(GeometryReadError::MissingBorderFragments)
        );
        assert_eq!(
            element_geometry(&snapshot, id).unwrap_err(),
            "native live layout requires inline border/cluster provenance for this element"
        );
        assert_eq!(output, [SENTINEL; 2]);
    }
}

#[test]
fn union_rules_distinguish_zero_area_continuations_from_visible_bounds() {
    let first = Rect {
        x: 90.0,
        y: 80.0,
        width: 0.0,
        height: 0.0,
    };
    let line = Rect {
        x: 5.0,
        y: 6.0,
        width: 0.0,
        height: 10.0,
    };
    let flat = Rect {
        x: 3.0,
        y: 2.0,
        width: 8.0,
        height: 0.0,
    };
    let full = Rect {
        x: 20.0,
        y: 25.0,
        width: 4.0,
        height: 5.0,
    };
    assert_eq!(fragment_bounds(first, [first].into_iter(), false), first);
    assert_eq!(fragment_bounds(first, [first].into_iter(), true), first);
    assert_eq!(
        fragment_bounds(first, [first, line, flat].into_iter(), false),
        first
    );
    assert_eq!(
        fragment_bounds(first, [first, line].into_iter(), true),
        line
    );
    assert_eq!(
        fragment_bounds(first, [first, flat].into_iter(), true),
        flat
    );
    assert_eq!(
        fragment_bounds(first, [first, line, flat, full].into_iter(), false),
        full
    );
    assert_eq!(
        fragment_bounds(first, [first, line, flat, full].into_iter(), true),
        Rect {
            x: 3.0,
            y: 2.0,
            width: 21.0,
            height: 28.0
        }
    );
    assert_eq!(
        fragment_bounds(first, [line, full, flat, first].into_iter(), false),
        super::super::bounding_box(&[line, full, flat, first])
    );
}

#[test]
fn scalar_metric_guards_keep_rounding_and_reject_invalid_public_numbers() {
    for (value, expected) in [(0.0, 0), (0.49, 0), (0.5, 1), (12.75, 13)] {
        assert_eq!(metric(value), Ok(expected));
        assert_eq!(super::super::integer(value), Ok(expected));
    }
    for value in [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        -0.5,
        2_147_483_648.0,
    ] {
        assert_eq!(metric(value), Err(GeometryReadError::InvalidMetric));
        assert_eq!(
            super::super::integer(value).unwrap_err(),
            "native CSSOM metric is outside its integer range"
        );
    }
}
