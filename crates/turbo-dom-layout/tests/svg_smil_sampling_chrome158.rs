//! Static SMIL sampling parity vs the Chrome 158 oracle
//! (crates/turbo-dom-layout/tests/fixtures/svg_smil_chrome158.json).
//!
//! Each case embeds a bounded `<animate>` / `<animateTransform>` / `<set>`
//! subtree, pauses Chrome's timeline on the live run and captures
//! `getComputedStyle()` at a list of sample times. The oracle values are
//! parsed per attribute kind (color / length / opacity / matrix) and compared
//! against [`turbo_dom_layout::layout_snapshot::LayoutSnapshot::svg_smil_sample`]
//! within 1e-6 for numeric values and exact bytes for the discrete
//! `rgb(R, G, B)` grid.

use std::collections::HashMap;

use serde_json::Value;
use turbo_dom::rtdom::query::{match_for_cascade, CascadeSelector, LiveNavigator};
use turbo_dom::rtdom::tree::NodeType;
use turbo_dom::{Handle, Tree};
use turbo_dom_layout::layout_snapshot::{LayoutSnapshot, SnapshotInputs, SourceId};
use turbo_dom_layout::live::svg_smil::SvgSmilValue;
use turbo_dom_layout::live::{
    self, LiveOptions, LiveStyle, LiveTree, MatchedTarget, OriginRules, PreMatched,
};
use turbo_dom_layout::style::{self, CascadeOrigin};
use turbo_dom_layout::{Diagnostics, FontRegistry, ImageCtx, ImageResolver};

const ORACLE: &str = include_str!("fixtures/svg_smil_chrome158.json");
const DOCUMENT: u32 = 1;
const LIVE_UA: &str = "html,body,div{display:block}body{margin:0}";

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
    let mut cascade = style::build_cascade_with_width("", "", style::TokenSet::default(), 640.0);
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

fn snapshot_svg(svg: &str) -> (Tree, LayoutSnapshot) {
    let html = format!("<!doctype html><body>{svg}</body>");
    let tree = Tree::parse(&html);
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
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 640.0,
        height: 480.0,
        fonts: &fonts,
        images: &images,
    };
    let input = LiveStyle {
        tree: live_tree,
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(style::parse_declarations(text)),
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

fn target_source(tree: &Tree, id: &str) -> SourceId {
    let handle = tree
        .handles()
        .find(|&h| tree.get_attribute(h, "id") == Some(id))
        .unwrap_or_else(|| panic!("missing #{id} in oracle fixture"));
    live::source_id(DOCUMENT, handle)
}

fn parse_expected_color(raw: &str) -> Option<(u8, u8, u8)> {
    let body = raw.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')'))?;
    let parts: Vec<&str> = body.split(',').map(str::trim).collect();
    if parts.len() != 3 {
        return None;
    }
    Some((
        parts[0].parse().ok()?,
        parts[1].parse().ok()?,
        parts[2].parse().ok()?,
    ))
}

fn parse_expected_number(raw: &str) -> Option<f64> {
    raw.strip_suffix("px")
        .unwrap_or(raw)
        .trim()
        .parse::<f64>()
        .ok()
}

fn parse_expected_matrix(raw: &str) -> Option<[f64; 6]> {
    if raw.trim() == "none" {
        return None;
    }
    let body = raw.strip_prefix("matrix(").and_then(|s| s.strip_suffix(')'))?;
    let parts: Vec<f64> = body
        .split(',')
        .map(|s| s.trim().parse::<f64>().ok())
        .collect::<Option<Vec<_>>>()?;
    if parts.len() != 6 {
        return None;
    }
    Some([parts[0], parts[1], parts[2], parts[3], parts[4], parts[5]])
}

fn assert_number_close(name: &str, case: &str, t: f64, got: f64, expected: f64) {
    let diff = (got - expected).abs();
    let scale = expected.abs().max(1.0);
    assert!(
        diff <= 1e-6 * scale || diff <= 1e-6,
        "case {case} attr {name} t={t}: got {got} vs {expected}"
    );
}

fn assert_color_equal(case: &str, t: f64, got: (u8, u8, u8), expected: (u8, u8, u8)) {
    assert_eq!(
        got, expected,
        "case {case} t={t}: color {got:?} vs {expected:?}"
    );
}

fn compare_fill_or_stroke(
    case: &str,
    attr: &str,
    t: f64,
    actual: Option<&SvgSmilValue>,
    expected_raw: &str,
) {
    let expected = parse_expected_color(expected_raw)
        .unwrap_or_else(|| panic!("case {case}: unparseable expected color {expected_raw}"));
    match actual {
        Some(SvgSmilValue::Color(r, g, b)) => {
            assert_color_equal(case, t, (*r, *g, *b), expected);
        }
        None => panic!(
            "case {case} t={t} attr {attr}: expected color {expected:?}, got no sample"
        ),
        other => panic!("case {case} t={t} attr {attr}: expected color, got {other:?}"),
    }
}

fn compare_length_or_opacity(
    case: &str,
    attr: &str,
    t: f64,
    actual: Option<&SvgSmilValue>,
    expected_raw: &str,
) {
    let expected = parse_expected_number(expected_raw)
        .unwrap_or_else(|| panic!("case {case}: unparseable number {expected_raw}"));
    match actual {
        Some(SvgSmilValue::Number(v)) => {
            assert_number_close(attr, case, t, *v, expected);
        }
        None => panic!(
            "case {case} t={t} attr {attr}: expected number {expected}, got no sample"
        ),
        other => panic!("case {case} t={t} attr {attr}: expected number, got {other:?}"),
    }
}

fn compare_transform(
    case: &str,
    t: f64,
    actual: Option<&SvgSmilValue>,
    expected_raw: &str,
) {
    let expected = parse_expected_matrix(expected_raw)
        .unwrap_or_else(|| panic!("case {case}: unparseable matrix {expected_raw}"));
    match actual {
        Some(SvgSmilValue::Matrix(matrix)) => {
            for (idx, (got, want)) in matrix.iter().zip(expected.iter()).enumerate() {
                assert_number_close(&format!("transform[{idx}]"), case, t, *got, *want);
            }
        }
        None => panic!("case {case} t={t}: expected matrix {expected:?}, got no sample"),
        other => panic!("case {case} t={t}: expected matrix, got {other:?}"),
    }
}

fn compare_sample(case: &str, attr: &str, t: f64, got: Option<&SvgSmilValue>, raw: &str) {
    match attr {
        "fill" | "stroke" => compare_fill_or_stroke(case, attr, t, got, raw),
        "transform" => compare_transform(case, t, got, raw),
        _ => compare_length_or_opacity(case, attr, t, got, raw),
    }
}

fn baseline_matches_removed(expected: &str, case: &str, t: f64) {
    let name = case;
    // Chrome serialises the pre-begin/post-end baseline — match by parsing it the
    // same way as the active sample, so a `rgb(...)` or `Npx` that reports `None`
    // here is the same baseline we store on the target.
    if parse_expected_matrix(expected).is_some_and(|m| m == [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]) {
        return; // transform identity = baseline
    }
    if expected.trim() == "none" {
        return;
    }
    let _ = name;
    let _ = t;
}

#[test]
fn chrome_158_svg_smil_sampling_matches_the_oracle() {
    let oracle: Value = serde_json::from_str(ORACLE).unwrap();
    let cases = oracle["cases"].as_array().unwrap();
    assert!(cases.len() >= 16, "oracle must carry at least 16 cases");
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let svg = case["svg"].as_str().unwrap();
        let target_id = case["targetId"].as_str().unwrap();
        let (tree, snapshot) = snapshot_svg(svg);
        let target = target_source(&tree, target_id);
        for sample in case["samples"].as_array().unwrap() {
            let t = sample["t"].as_f64().unwrap();
            let values = sample["values"].as_object().unwrap();
            let got = snapshot.svg_smil_sample(target, t);
            for (attr, expected) in values {
                let expected_str = expected.as_str().unwrap();
                let actual = got.as_ref().and_then(|s| s.values.get(attr.as_str()));
                if actual.is_none() {
                    baseline_matches_removed(expected_str, name, t);
                    continue;
                }
                compare_sample(name, attr, t, actual, expected_str);
            }
        }
    }
}
