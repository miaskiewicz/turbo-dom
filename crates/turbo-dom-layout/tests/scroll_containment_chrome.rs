//! Chrome 158 control for the scroll-containment probe
//! (miaskiewicz/turbo-dom#670): each of the twelve cases in
//! `tests/fixtures/scroll_containment_chrome158.json` builds the same
//! `<div id=t>` as `scripts/scroll-containment-chrome-control.mjs`, captures a
//! live-tree [`LayoutSnapshot`], and asserts the probed
//! [`ScrollContainment`] round-trips each axis (`overscroll-behavior-*`,
//! `scroll-snap-type`, `scroll-padding-*`, `scroll-margin-*`, `contain`).
use serde_json::Value;
use turbo_dom_layout::layout::value::LengthPct;
use turbo_dom_layout::layout_snapshot::{
    snapshot_live_tree, ContainFlags, OverscrollBehavior, ScrollContainment, SnapAxis,
    SnapStrictness, SnapshotInputs, SourceId, SourceIdentity,
};
use turbo_dom_layout::test_support::literal::{parse_html, Node};
use turbo_dom_layout::{build_cascade, Diagnostics, FontRegistry, ImageCtx, NoImages};

fn capture(declarations: &str) -> ScrollContainment {
    let html = format!(
        "<div id=t style=\"overflow:auto;width:200px;height:120px;{declarations}\"></div>"
    );
    let nodes = parse_html(&html).unwrap();
    let identities = identity_path(&nodes);
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: Some(300.0),
    };
    let inputs = SnapshotInputs {
        width: 400.0,
        height: 300.0,
        fonts: &fonts,
        images: &images,
    };
    let snapshot = snapshot_live_tree(
        &turbo_dom_layout::test_support::literal::tree(&nodes).input(),
        &identities,
        &build_cascade("", "", turbo_dom_layout::style::TokenSet::default()),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    *snapshot.scroll_containment(SourceId(1)).unwrap()
}

/// Walk the parsed literal nodes to find the first `<div id=t>` and emit a
/// single identity (`SourceId(1)`) for it.
fn identity_path(nodes: &[Node]) -> Vec<SourceIdentity> {
    let mut path = Vec::new();
    let mut out = Vec::new();
    locate(nodes, &mut path, &mut out);
    out
}

fn locate(nodes: &[Node], path: &mut Vec<usize>, out: &mut Vec<SourceIdentity>) {
    for (index, node) in nodes.iter().enumerate() {
        path.push(index);
        if let Node::Element(element) = node {
            if element.attr("id") == Some("t") && out.is_empty() {
                out.push(SourceIdentity {
                    id: SourceId(1),
                    path: path.clone(),
                });
            }
            locate(&element.children, path, out);
        }
        path.pop();
    }
}

fn expected_overscroll(value: &str) -> OverscrollBehavior {
    match value {
        "contain" => OverscrollBehavior::Contain,
        "none" => OverscrollBehavior::None,
        _ => OverscrollBehavior::Auto,
    }
}

fn expected_snap(value: &str) -> (Option<SnapAxis>, SnapStrictness) {
    if value == "none" {
        return (None, SnapStrictness::Proximity);
    }
    let mut axis = None;
    let mut strictness = SnapStrictness::Proximity;
    for token in value.split_ascii_whitespace() {
        match token {
            "x" => axis = Some(SnapAxis::X),
            "y" => axis = Some(SnapAxis::Y),
            "block" => axis = Some(SnapAxis::Block),
            "inline" => axis = Some(SnapAxis::Inline),
            "both" => axis = Some(SnapAxis::Both),
            "mandatory" => strictness = SnapStrictness::Mandatory,
            "proximity" => strictness = SnapStrictness::Proximity,
            _ => {}
        }
    }
    (axis, strictness)
}

fn expected_edge(value: &str) -> LengthPct {
    if value == "auto" {
        return LengthPct::Auto;
    }
    if let Some(number) = value.strip_suffix("px") {
        return LengthPct::Px(number.parse().unwrap());
    }
    if let Some(number) = value.strip_suffix('%') {
        return LengthPct::Pct(number.parse().unwrap());
    }
    panic!("unexpected length {value:?}");
}

fn expected_contain(value: &str) -> ContainFlags {
    if value == "none" {
        return ContainFlags::default();
    }
    let mut flags = ContainFlags::default();
    for token in value.split_ascii_whitespace() {
        match token {
            "layout" => flags.layout = true,
            "paint" => flags.paint = true,
            "style" => flags.style = true,
            "size" => flags.size = true,
            "strict" => {
                flags.layout = true;
                flags.paint = true;
                flags.style = true;
                flags.size = true;
            }
            "content" => {
                flags.layout = true;
                flags.paint = true;
                flags.style = true;
            }
            _ => {}
        }
    }
    flags
}

fn check_overscroll(id: &str, got: &ScrollContainment, style: &Value, out: &mut Vec<String>) {
    let want_x = expected_overscroll(style["overscrollBehaviorX"].as_str().unwrap());
    let want_y = expected_overscroll(style["overscrollBehaviorY"].as_str().unwrap());
    if got.overscroll_behavior_x != want_x {
        out.push(format!(
            "{id}: overscroll-behavior-x got {:?} want {:?}",
            got.overscroll_behavior_x, want_x
        ));
    }
    if got.overscroll_behavior_y != want_y {
        out.push(format!(
            "{id}: overscroll-behavior-y got {:?} want {:?}",
            got.overscroll_behavior_y, want_y
        ));
    }
}

fn check_snap(id: &str, got: &ScrollContainment, style: &Value, out: &mut Vec<String>) {
    let (want_axis, want_strict) = expected_snap(style["scrollSnapType"].as_str().unwrap());
    if got.scroll_snap_type.axis != want_axis || got.scroll_snap_type.strictness != want_strict {
        out.push(format!(
            "{id}: scroll-snap-type got {:?} want ({want_axis:?}, {want_strict:?})",
            got.scroll_snap_type
        ));
    }
}

fn check_edges(
    id: &str,
    label: &str,
    actual: [(&str, LengthPct); 4],
    keys: [(&str, &str); 4],
    style: &Value,
    out: &mut Vec<String>,
) {
    for ((side, got), (_, key)) in actual.iter().zip(keys.iter()) {
        let want = expected_edge(style[key].as_str().unwrap());
        if *got != want {
            out.push(format!("{id}: {label}-{side} got {got:?} want {want:?}"));
        }
    }
}

fn check_contain(id: &str, got: &ScrollContainment, style: &Value, out: &mut Vec<String>) {
    let want_contain = expected_contain(style["contain"].as_str().unwrap());
    if got.contain != want_contain {
        out.push(format!(
            "{id}: contain got {:?} want {want_contain:?}",
            got.contain
        ));
    }
}

fn check_case(id: &str, got: &ScrollContainment, style: &Value, out: &mut Vec<String>) {
    check_overscroll(id, got, style, out);
    check_snap(id, got, style, out);
    check_edges(
        id,
        "scroll-padding",
        [
            ("top", got.scroll_padding.top),
            ("right", got.scroll_padding.right),
            ("bottom", got.scroll_padding.bottom),
            ("left", got.scroll_padding.left),
        ],
        [
            ("top", "scrollPaddingTop"),
            ("right", "scrollPaddingRight"),
            ("bottom", "scrollPaddingBottom"),
            ("left", "scrollPaddingLeft"),
        ],
        style,
        out,
    );
    check_edges(
        id,
        "scroll-margin",
        [
            ("top", got.scroll_margin.top),
            ("right", got.scroll_margin.right),
            ("bottom", got.scroll_margin.bottom),
            ("left", got.scroll_margin.left),
        ],
        [
            ("top", "scrollMarginTop"),
            ("right", "scrollMarginRight"),
            ("bottom", "scrollMarginBottom"),
            ("left", "scrollMarginLeft"),
        ],
        style,
        out,
    );
    check_contain(id, got, style, out);
}

#[test]
fn probe_matches_chrome_158_scroll_containment_cases() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/scroll_containment_chrome158.json"
    );
    let fixture: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("the Chrome fixture")).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 12, "fixture holds the twelve #670 cases");
    let mut failures = Vec::new();
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let declarations = case["declarations"].as_str().unwrap();
        let got = capture(declarations);
        check_case(id, &got, &case["style"], &mut failures);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
