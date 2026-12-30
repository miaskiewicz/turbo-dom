//! `LayoutSnapshot::focus_ring_geometry` against Chrome 158
//! (miaskiewicz/turbo-dom#670). For each case in
//! `tests/fixtures/focus_ring_geometry_chrome158.json`, parses the Chrome markup,
//! captures a live snapshot, and checks that the probe's `BorderStyle`, offset,
//! width and resolved RGBA colour match Chrome's reported computed values and
//! that the ring's bounds grow from `LayoutSnapshot`'s border-box by
//! `outline-offset + outline-width` on each side (CSS UI 4 §5). `outline: auto`
//! is rejected (probe returns `None`).

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;
use turbo_dom_layout::layout_snapshot::{
    snapshot_live_tree, BorderStyle, FocusRingGeometry, GeometryKind, LayoutSnapshot, Rect,
    SnapshotInputs, SourceId, SourceIdentity,
};
use turbo_dom_layout::test_support::literal;
use turbo_dom_layout::test_support::literal::{parse_html, Node};
use turbo_dom_layout::{build_cascade, Diagnostics, FontRegistry, ImageCtx, NoImages};

const FIXTURE: &str = include_str!("fixtures/focus_ring_geometry_chrome158.json");

/// 0.1 px tolerance for geometry relationships: offset + width expansion is
/// integer-arithmetic once the border-box is laid out, so the only source of
/// drift is the font metrics the border-box is sized by. Chrome's reported
/// offset/width come as integer pixels in every case.
const TOL: f32 = 0.1;

fn fonts() -> &'static FontRegistry {
    static REGISTRY: OnceLock<FontRegistry> = OnceLock::new();
    REGISTRY.get_or_init(FontRegistry::new)
}

/// Pre-order source identities and a `data-cid` -> id index.
fn identities(
    nodes: &[Node],
    path: &mut Vec<usize>,
    out: &mut Vec<SourceIdentity>,
    names: &mut HashMap<String, SourceId>,
) {
    for (index, node) in nodes.iter().enumerate() {
        path.push(index);
        let id = SourceId(out.len() as u64 + 1);
        out.push(SourceIdentity {
            id,
            path: path.clone(),
        });
        if let Node::Element(element) = node {
            if let Some(cid) = element.attr("data-cid") {
                names.insert(cid.to_string(), id);
            }
            identities(&element.children, path, out, names);
        }
        path.pop();
    }
}

fn capture(markup: &str) -> (LayoutSnapshot, SourceId) {
    let nodes = parse_html(markup).expect("fixture markup parses");
    let mut ids = Vec::new();
    let mut names = HashMap::new();
    identities(&nodes, &mut Vec::new(), &mut ids, &mut names);
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let cascade = build_cascade("", "", turbo_dom_layout::style::TokenSet::default());
    let snapshot = snapshot_live_tree(
        &literal::tree(&nodes).input(),
        &ids,
        &cascade,
        &SnapshotInputs {
            width: 400.0,
            height: 300.0,
            fonts: fonts(),
            images: &images,
        },
        &mut Diagnostics::default(),
    )
    .expect("snapshot succeeds");
    let id = *names.get("h").expect("case has a `h` data-cid");
    (snapshot, id)
}

fn border_box(snapshot: &LayoutSnapshot, source: SourceId) -> Rect {
    let snap_source = snapshot.source(source).expect("source present");
    snap_source
        .fragment_indices
        .iter()
        .map(|&i| &snapshot.fragments()[i])
        .find(|fragment| {
            fragment.kind == GeometryKind::BorderBox && fragment.source_id == Some(source)
        })
        .expect("source has a border-box fragment")
        .rect
}

fn expect_style(label: &str) -> BorderStyle {
    match label {
        "solid" => BorderStyle::Solid,
        "dashed" => BorderStyle::Dashed,
        "dotted" => BorderStyle::Dotted,
        "double" => BorderStyle::Double,
        "groove" => BorderStyle::Groove,
        "ridge" => BorderStyle::Ridge,
        "inset" => BorderStyle::Inset,
        "outset" => BorderStyle::Outset,
        other => panic!("unexpected style keyword {other}"),
    }
}

fn parse_px(value: &str) -> f32 {
    value
        .trim_end_matches("px")
        .parse::<f32>()
        .unwrap_or_else(|_| panic!("expected a px length, got {value:?}"))
}

fn assert_bounds(name: &str, ring: &FocusRingGeometry, border: Rect) {
    let expand = ring.offset + ring.width;
    let expected = Rect {
        x: border.x - expand,
        y: border.y - expand,
        width: border.width + 2.0 * expand,
        height: border.height + 2.0 * expand,
    };
    for (actual, expected, axis) in [
        (ring.bounds.x, expected.x, "x"),
        (ring.bounds.y, expected.y, "y"),
        (ring.bounds.width, expected.width, "width"),
        (ring.bounds.height, expected.height, "height"),
    ] {
        assert!(
            (actual - expected).abs() <= TOL,
            "case {name}: bounds.{axis} = {actual}, expected {expected} \
             (border = {border:?}, offset = {offset}, width = {width})",
            offset = ring.offset,
            width = ring.width,
        );
    }
}

#[test]
fn chrome158_covers_each_admitted_style_and_rejects_auto() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("fixture parses");
    let cases = fixture["cases"].as_array().expect("fixture has cases");
    assert_eq!(cases.len(), 12, "fixture should ship 12 cases");
    let mut admitted_styles = std::collections::BTreeSet::new();
    let mut saw_auto_rejection = false;
    for case in cases {
        let name = case["name"].as_str().expect("case name");
        let markup = case["markup"].as_str().expect("markup");
        let (snapshot, id) = capture(markup);
        let ring = snapshot.focus_ring_geometry(id);
        let style_keyword = case["style"].as_str().expect("style keyword");
        if style_keyword == "auto" {
            assert!(
                ring.is_none(),
                "case {name}: expected `outline: auto` to be rejected, got {ring:?}"
            );
            saw_auto_rejection = true;
            continue;
        }
        let ring = ring.unwrap_or_else(|| panic!("case {name}: no focus ring"));
        let expected_style = expect_style(style_keyword);
        assert_eq!(ring.style, expected_style, "case {name}: style mismatch");
        let expected_offset = parse_px(case["offset"].as_str().expect("offset"));
        let expected_width = parse_px(case["width"].as_str().expect("width"));
        assert!(
            (ring.offset - expected_offset).abs() <= TOL,
            "case {name}: offset = {actual} vs Chrome {expected_offset}",
            actual = ring.offset,
        );
        assert!(
            (ring.width - expected_width).abs() <= TOL,
            "case {name}: width = {actual} vs Chrome {expected_width}",
            actual = ring.width,
        );
        let expected_hex = case["colorHex"].as_str().expect("colorHex");
        assert_eq!(
            ring.color_hex, expected_hex,
            "case {name}: color hex mismatch"
        );
        let border = border_box(&snapshot, id);
        assert_bounds(name, &ring, border);
        admitted_styles.insert(expected_style);
    }
    assert!(saw_auto_rejection, "fixture should include an auto case");
    let want: std::collections::BTreeSet<_> = [
        BorderStyle::Solid,
        BorderStyle::Dashed,
        BorderStyle::Dotted,
        BorderStyle::Double,
        BorderStyle::Groove,
        BorderStyle::Ridge,
        BorderStyle::Inset,
        BorderStyle::Outset,
    ]
    .into_iter()
    .collect();
    assert_eq!(
        admitted_styles, want,
        "fixture should cover every admitted outline-style"
    );
}
