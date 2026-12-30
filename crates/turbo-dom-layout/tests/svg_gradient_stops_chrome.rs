//! `<linearGradient>` / `<radialGradient>` resolution through the live-DOM snapshot
//! against an independent Chrome 158 observation (miaskiewicz/turbo-dom#667).
use std::collections::HashMap;

use serde_json::Value;
use sha2::{Digest, Sha256};
use turbo_dom::rtdom::query::{match_for_cascade, CascadeSelector, LiveNavigator};
use turbo_dom::rtdom::tree::NodeType;
use turbo_dom::{Handle, Tree};
use turbo_dom_layout::layout_snapshot::{LayoutSnapshot, SnapshotInputs, SourceId};
use turbo_dom_layout::live::svg_gradient::{
    SvgGradient, SvgGradientEndpoints, SvgGradientKind, SvgGradientLength, SvgGradientLengthUnit,
    SvgGradientSpread, SvgGradientUnits,
};
use turbo_dom_layout::live::{
    self, LiveOptions, LiveStyle, LiveTree, MatchedTarget, OriginRules, PreMatched,
};
use turbo_dom_layout::style::{self, CascadeOrigin};
use turbo_dom_layout::{Diagnostics, FontRegistry, ImageCtx, ImageResolver};

const ORACLE: &str = include_str!("fixtures/svg_gradient_stops_chrome158.json");
const CASES: &str = include_str!("fixtures/svg_gradient_stops_cases.json");
const DOCUMENT: u32 = 1;
const LIVE_UA: &str =
    "html,body{display:block}body{margin:8px;font-family:serif}head,style,script,title,meta,link,base,noscript{display:none}";

struct NoImages;
impl ImageResolver for NoImages {
    fn resolve(&self, _: &str) -> Option<&[u8]> {
        None
    }
}

fn targets(tree: &Tree, rule: &style::LeveledRule) -> Vec<MatchedTarget> {
    let nav = LiveNavigator(tree);
    tree.handles()
        .filter(|&h| tree.node_type(h) == NodeType::Element)
        .filter_map(|h| {
            let specificity = rule
                .rule
                .selectors
                .selectors()
                .iter()
                .filter(|selector| match_for_cascade(&nav, h, selector))
                .map(CascadeSelector::specificity)
                .max()?;
            Some(MatchedTarget {
                source: live::source_id(DOCUMENT, h),
                specificity,
            })
        })
        .collect()
}

fn prematch(tree: &Tree) -> [(CascadeOrigin, Vec<PreMatched>); 2] {
    let mut cascade = style::build_cascade_with_width("", "", style::TokenSet::default(), 200.0);
    let start = cascade.rules.len();
    cascade.rules.extend(
        style::parse_stylesheet(LIVE_UA)
            .rules
            .into_iter()
            .enumerate()
            .map(|(i, rule)| style::LeveledRule {
                level: 0,
                order: start + i,
                rule,
            }),
    );
    cascade.rules.sort_by_key(|rule| (rule.level, rule.order));
    let mut origins = [
        (CascadeOrigin::UserAgent, Vec::new()),
        (CascadeOrigin::Author, Vec::new()),
    ];
    for rule in &cascade.rules {
        origins[usize::from(rule.level > 0)].1.push(PreMatched {
            depth: 0,
            declarations: rule.rule.declarations.clone(),
            targets: targets(tree, rule),
        });
    }
    origins
}

fn snapshot(html: &str) -> (Tree, LayoutSnapshot) {
    let tree = Tree::parse(html);
    let children: HashMap<Handle, Vec<Handle>> =
        tree.handles().map(|h| (h, tree.children(h))).collect();
    let provider = |h| children.get(&h).map_or(&[][..], Vec::as_slice);
    let live_tree = LiveTree {
        tree: &tree,
        document: DOCUMENT,
        children: &provider,
    };
    let captured = live::capture(&live_tree).unwrap();
    let origins = prematch(&tree);
    let origins: Vec<_> = origins
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let input = LiveStyle {
        tree: live_tree,
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(style::parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    let (snapshot, ()) = live::snapshot(
        &input,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    (tree, snapshot)
}

fn gradient_handle(tree: &Tree) -> Handle {
    tree.handles()
        .find(|&h| {
            matches!(
                tree.local_name(h),
                Some("linearGradient" | "radialGradient")
            )
        })
        .expect("a gradient element")
}

fn expect_unit(enum_tag: u64) -> SvgGradientLengthUnit {
    match enum_tag {
        1 => SvgGradientLengthUnit::Number,
        2 => SvgGradientLengthUnit::Percentage,
        other => panic!("unexpected SVGLength unitType {other}"),
    }
}

fn parse_rgb(css: &str) -> [u8; 3] {
    let body = css
        .trim()
        .strip_prefix("rgb(")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or_else(|| panic!("not rgb(): {css}"));
    let parts: Vec<u8> = body
        .split(',')
        .map(|s| s.trim().parse().unwrap())
        .collect();
    [parts[0], parts[1], parts[2]]
}

fn length_matches(got: SvgGradientLength, expected_value: f32, expected_unit: SvgGradientLengthUnit) -> bool {
    got.unit == expected_unit && (got.value - expected_value).abs() <= 1e-4
}

fn check_matrix(id: &str, got: Option<[f64; 6]>, expected: &Value) {
    match (got, expected.as_array()) {
        (None, None) => {}
        (Some(actual), Some(want)) => {
            for (index, wanted) in want.iter().enumerate() {
                let w = wanted.as_f64().unwrap();
                let tolerance = 1e-9f64.max(w.abs() * 1e-7);
                assert!(
                    (actual[index] - w).abs() <= tolerance,
                    "{id} transform[{index}]={}, chrome={w}",
                    actual[index]
                );
            }
        }
        _ => panic!("{id}: transform presence disagreed (got {got:?}, chrome {expected:?})"),
    }
}

fn check_endpoint_length(id: &str, label: &str, got: SvgGradientLength, value: f32, unit_tag: u64) {
    let expected_unit = expect_unit(unit_tag);
    assert!(
        length_matches(got, value, expected_unit),
        "{id} {label}: got {got:?}, chrome value={value} unit={unit_tag}"
    );
}

fn check_linear_endpoints(id: &str, got: &SvgGradientEndpoints, chrome: &Value) {
    let SvgGradientEndpoints::Linear { x1, y1, x2, y2 } = *got else {
        panic!("{id}: expected linear endpoints");
    };
    check_endpoint_length(
        id,
        "x1",
        x1,
        chrome["x1"].as_f64().unwrap() as f32,
        chrome["x1Unit"].as_u64().unwrap(),
    );
    check_endpoint_length(
        id,
        "y1",
        y1,
        chrome["y1"].as_f64().unwrap() as f32,
        chrome["y1Unit"].as_u64().unwrap(),
    );
    check_endpoint_length(
        id,
        "x2",
        x2,
        chrome["x2"].as_f64().unwrap() as f32,
        chrome["x2Unit"].as_u64().unwrap(),
    );
    check_endpoint_length(
        id,
        "y2",
        y2,
        chrome["y2"].as_f64().unwrap() as f32,
        chrome["y2Unit"].as_u64().unwrap(),
    );
}

fn check_radial_endpoints(id: &str, got: &SvgGradientEndpoints, chrome: &Value) {
    let SvgGradientEndpoints::Radial {
        cx,
        cy,
        r,
        fx,
        fy,
        fr,
    } = *got
    else {
        panic!("{id}: expected radial endpoints");
    };
    for (label, got, name) in [
        ("cx", cx, "cx"),
        ("cy", cy, "cy"),
        ("r", r, "r"),
        ("fx", fx, "fx"),
        ("fy", fy, "fy"),
        ("fr", fr, "fr"),
    ] {
        check_endpoint_length(
            id,
            label,
            got,
            chrome[name].as_f64().unwrap() as f32,
            chrome[format!("{name}Unit")].as_u64().unwrap(),
        );
    }
}

fn check_stops(id: &str, got: &SvgGradient, chrome: &Value) {
    let want = chrome.as_array().unwrap();
    assert_eq!(
        got.stops.len(),
        want.len(),
        "{id}: got {} stops, chrome {}",
        got.stops.len(),
        want.len()
    );
    for (index, (got, want)) in got.stops.iter().zip(want.iter()).enumerate() {
        let want_offset = want["offset"].as_f64().unwrap() as f32;
        assert!(
            (got.offset - want_offset).abs() <= 1e-6,
            "{id} stop[{index}].offset={} chrome={}",
            got.offset,
            want_offset
        );
        let rgb = parse_rgb(want["stopColor"].as_str().unwrap());
        assert_eq!(
            [got.color.r, got.color.g, got.color.b],
            rgb,
            "{id} stop[{index}] color: got {:?} chrome={:?}",
            [got.color.r, got.color.g, got.color.b],
            rgb
        );
        let want_opacity: f32 = want["stopOpacity"].as_str().unwrap().parse().unwrap();
        assert!(
            (got.stop_opacity - want_opacity).abs() <= 1e-6,
            "{id} stop[{index}] opacity={} chrome={}",
            got.stop_opacity,
            want_opacity
        );
    }
}

fn find_source(snapshot: &LayoutSnapshot, source: SourceId) -> &SvgGradient {
    snapshot
        .svg_gradient_stops(source)
        .unwrap_or_else(|| panic!("no gradient for source {source:?}"))
}

#[test]
fn live_svg_gradient_stops_match_independent_chrome158() {
    let oracle: Value = serde_json::from_str(ORACLE).unwrap();
    let cases: Value = serde_json::from_str(CASES).unwrap();
    assert_eq!(oracle["version"], "158.0.8127.88");
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 16);
    assert_eq!(cases.as_array().unwrap().len(), 16);
    assert_eq!(
        oracle["probeSHA256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/svg-gradient-stops-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(
        oracle["casesSHA256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "fixtures/svg_gradient_stops_cases.json"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let svg = case["svg"].as_str().unwrap();
        let html = format!("<!doctype html><body>{svg}</body>");
        let (tree, snap) = snapshot(&html);
        let handle = gradient_handle(&tree);
        let gradient = find_source(&snap, live::source_id(DOCUMENT, handle));

        let chrome = &case["observed"];
        let want_kind = match chrome["kind"].as_str().unwrap() {
            "linearGradient" => SvgGradientKind::Linear,
            "radialGradient" => SvgGradientKind::Radial,
            other => panic!("{id}: unexpected kind {other}"),
        };
        assert_eq!(gradient.kind, want_kind, "{id}: kind");

        let want_units = match chrome["gradientUnitsEnum"].as_u64().unwrap() {
            1 => SvgGradientUnits::UserSpaceOnUse,
            2 => SvgGradientUnits::ObjectBoundingBox,
            other => panic!("{id}: gradientUnits enum {other}"),
        };
        assert_eq!(gradient.units, want_units, "{id}: units");

        let want_spread = match chrome["spreadMethodEnum"].as_u64().unwrap() {
            1 => SvgGradientSpread::Pad,
            2 => SvgGradientSpread::Reflect,
            3 => SvgGradientSpread::Repeat,
            other => panic!("{id}: spread enum {other}"),
        };
        assert_eq!(gradient.spread, want_spread, "{id}: spread");

        check_matrix(id, gradient.transform, &chrome["gradientTransformMatrix"]);

        match want_kind {
            SvgGradientKind::Linear => {
                check_linear_endpoints(id, &gradient.endpoints, &chrome["endpoints"]);
            }
            SvgGradientKind::Radial => {
                check_radial_endpoints(id, &gradient.endpoints, &chrome["endpoints"]);
            }
        }

        check_stops(id, gradient, &chrome["stops"]);
    }
}
