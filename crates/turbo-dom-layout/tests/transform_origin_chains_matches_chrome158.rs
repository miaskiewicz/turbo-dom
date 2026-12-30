//! Chrome 158 fixture gate for the pure `transform_with_origin` composer.
//!
//! Replays each fixture case by building the owner's transform chain into a
//! 3×3 matrix, parsing its `transform-origin`, wrapping with
//! [`transform_with_origin`] (`T(+o) · M · T(-o)`), and comparing the
//! leaf's transformed world rect against Chrome's `getBoundingClientRect`.

use sha2::{Digest, Sha256};
use turbo_dom_layout::layout_snapshot::{
    parse_transform_origin, transform_with_origin, TransformMat3x3, TransformOriginLength,
    TRANSFORM_IDENTITY,
};

const OWNER_X: f64 = 40.0;
const OWNER_Y: f64 = 30.0;
const OWNER_W: f32 = 100.0;
const OWNER_H: f32 = 80.0;
const LEAF_X: f64 = 5.0;
const LEAF_Y: f64 = 7.0;
const LEAF_W: f64 = 20.0;
const LEAF_H: f64 = 10.0;
const TOLERANCE: f64 = 0.001;

#[test]
fn transform_origin_chains_matches_chrome158() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/fixed-transform-origin-chains-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/transform-origin-chains-chrome-control.mjs"
            ))
        )
    );
    let cases = oracle["cases"].as_array().unwrap();
    assert!(cases.len() >= 16, "want ≥16 cases, have {}", cases.len());
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let owner = case["owner"].as_str().unwrap();
        let chrome = case["rect"].as_array().unwrap();
        check_case(id, owner, chrome);
    }
}

fn check_case(id: &str, owner_css: &str, chrome: &[serde_json::Value]) {
    let (transform_css, origin_css) = split_owner_css(owner_css);
    let origin = parse_transform_origin(origin_css);
    if id == "origin-3d-nonzero-z-rejected" {
        assert!(origin.is_none(), "{id}: non-zero Z must reject");
        return;
    }
    let origin = origin.unwrap_or_else(|| panic!("{id}: origin parse"));
    let m = parse_transform_chain(transform_css).unwrap_or_else(|| panic!("{id}: chain parse"));
    let effective = transform_with_origin(m, origin, (OWNER_W, OWNER_H));
    let world = world_bbox(effective);
    for (axis, (actual, want)) in ["x", "y", "w", "h"].iter().zip(world.iter().zip(chrome.iter())) {
        let want = want.as_f64().unwrap();
        assert!(
            (actual - want).abs() < TOLERANCE,
            "{id} {axis}: {actual} vs {want}"
        );
    }
}

fn world_bbox(m: TransformMat3x3) -> [f64; 4] {
    let corners = [
        (LEAF_X, LEAF_Y),
        (LEAF_X + LEAF_W, LEAF_Y),
        (LEAF_X, LEAF_Y + LEAF_H),
        (LEAF_X + LEAF_W, LEAF_Y + LEAF_H),
    ];
    let mut xs = [0.0_f64; 4];
    let mut ys = [0.0_f64; 4];
    for (i, (x, y)) in corners.iter().enumerate() {
        xs[i] = OWNER_X + m[0] * x + m[1] * y + m[2];
        ys[i] = OWNER_Y + m[3] * x + m[4] * y + m[5];
    }
    let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min_y = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let max_y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    [min_x, min_y, max_x - min_x, max_y - min_y]
}

fn split_owner_css(owner_css: &str) -> (&str, &str) {
    let mut transform = "";
    let mut origin = "";
    for decl in owner_css.split(';') {
        let decl = decl.trim();
        if let Some(v) = decl.strip_prefix("transform:") {
            transform = v.trim();
        } else if let Some(v) = decl.strip_prefix("transform-origin:") {
            origin = v.trim();
        }
    }
    (transform, origin)
}

fn parse_transform_chain(value: &str) -> Option<TransformMat3x3> {
    let mut remaining = value.trim();
    let mut m = TRANSFORM_IDENTITY;
    while !remaining.is_empty() {
        let (next, rest) = read_function(remaining)?;
        m = multiply(m, next);
        remaining = rest;
    }
    Some(m)
}

fn read_function(s: &str) -> Option<(TransformMat3x3, &str)> {
    let open = s.find('(')?;
    let name = s[..open].trim().to_ascii_lowercase();
    let after = &s[open + 1..];
    let close = after.find(')')?;
    let args = after[..close].split(',').map(str::trim).collect::<Vec<_>>();
    let matrix = build_function(&name, &args)?;
    Some((matrix, after[close + 1..].trim_start()))
}

fn build_function(name: &str, args: &[&str]) -> Option<TransformMat3x3> {
    build_translate(name, args)
        .or_else(|| build_rotate(name, args))
        .or_else(|| build_scale(name, args))
        .or_else(|| build_skew(name, args))
        .or_else(|| build_matrix_fn(name, args))
}

fn build_translate(name: &str, args: &[&str]) -> Option<TransformMat3x3> {
    match name {
        "translate" => {
            let x = parse_px(args.first()?)?;
            let y = parse_px(args.get(1).copied().unwrap_or("0"))?;
            Some(translate(x, y))
        }
        "translatex" => Some(translate(parse_px(args.first()?)?, 0.0)),
        "translatey" => Some(translate(0.0, parse_px(args.first()?)?)),
        _ => None,
    }
}

fn build_rotate(name: &str, args: &[&str]) -> Option<TransformMat3x3> {
    if name != "rotate" {
        return None;
    }
    Some(rotation(parse_angle(args.first()?)?))
}

fn build_scale(name: &str, args: &[&str]) -> Option<TransformMat3x3> {
    match name {
        "scale" => Some(scale2(parse_num(args.first()?)?, scale_second(args)?)),
        "scalex" => Some(scale2(parse_num(args.first()?)?, 1.0)),
        "scaley" => Some(scale2(1.0, parse_num(args.first()?)?)),
        _ => None,
    }
}

fn build_skew(name: &str, args: &[&str]) -> Option<TransformMat3x3> {
    match name {
        "skew" => Some(skew(parse_angle(args.first()?)?, skew_second(args)?)),
        "skewx" => Some(skew(parse_angle(args.first()?)?, 0.0)),
        "skewy" => Some(skew(0.0, parse_angle(args.first()?)?)),
        _ => None,
    }
}

fn build_matrix_fn(name: &str, args: &[&str]) -> Option<TransformMat3x3> {
    if name != "matrix" {
        return None;
    }
    build_matrix(args)
}

fn scale_second(args: &[&str]) -> Option<f64> {
    args.get(1).map_or_else(|| parse_num(args.first()?), |v| parse_num(v))
}

fn skew_second(args: &[&str]) -> Option<f64> {
    args.get(1).map_or(Some(0.0), |v| parse_angle(v))
}

fn build_matrix(args: &[&str]) -> Option<TransformMat3x3> {
    if args.len() != 6 {
        return None;
    }
    let a = parse_num(args[0])?;
    let b = parse_num(args[1])?;
    let c = parse_num(args[2])?;
    let d = parse_num(args[3])?;
    let e = parse_num(args[4])?;
    let f = parse_num(args[5])?;
    Some([a, c, e, b, d, f, 0.0, 0.0, 1.0])
}

fn translate(tx: f64, ty: f64) -> TransformMat3x3 {
    [1.0, 0.0, tx, 0.0, 1.0, ty, 0.0, 0.0, 1.0]
}

fn rotation(theta: f64) -> TransformMat3x3 {
    let (s, c) = theta.sin_cos();
    [c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0]
}

fn scale2(sx: f64, sy: f64) -> TransformMat3x3 {
    [sx, 0.0, 0.0, 0.0, sy, 0.0, 0.0, 0.0, 1.0]
}

fn skew(ax: f64, ay: f64) -> TransformMat3x3 {
    [1.0, ax.tan(), 0.0, ay.tan(), 1.0, 0.0, 0.0, 0.0, 1.0]
}

fn multiply(a: TransformMat3x3, b: TransformMat3x3) -> TransformMat3x3 {
    let mut r = [0.0_f64; 9];
    for i in 0..3 {
        for j in 0..3 {
            let mut s = 0.0;
            for k in 0..3 {
                s += a[i * 3 + k] * b[k * 3 + j];
            }
            r[i * 3 + j] = s;
        }
    }
    r
}

fn parse_px(s: &str) -> Option<f64> {
    let s = s.trim();
    if s == "0" {
        return Some(0.0);
    }
    s.strip_suffix("px")?.parse::<f64>().ok()
}

fn parse_num(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok()
}

fn parse_angle(s: &str) -> Option<f64> {
    let s = s.trim();
    if let Some(n) = s.strip_suffix("deg") {
        return n.parse::<f64>().ok().map(f64::to_radians);
    }
    if let Some(n) = s.strip_suffix("rad") {
        return n.parse::<f64>().ok();
    }
    if let Some(n) = s.strip_suffix("turn") {
        return n
            .parse::<f64>()
            .ok()
            .map(|v| v * std::f64::consts::TAU);
    }
    if let Some(n) = s.strip_suffix("grad") {
        return n
            .parse::<f64>()
            .ok()
            .map(|v| v * std::f64::consts::PI / 200.0);
    }
    if s == "0" {
        return Some(0.0);
    }
    None
}

#[test]
fn transform_origin_length_resolves_against_box_size() {
    let origin = parse_transform_origin("30% 70%").unwrap();
    assert_eq!(
        origin,
        (
            TransformOriginLength::Pct(30.0),
            TransformOriginLength::Pct(70.0)
        )
    );
    assert!((origin.0.resolve(100.0) - 30.0).abs() < 1e-4);
    assert!((origin.1.resolve(80.0) - 56.0).abs() < 1e-4);
    let calc = parse_transform_origin("calc(50% - 10px) calc(50% + 5px)").unwrap();
    assert!((calc.0.resolve(100.0) - 40.0).abs() < 1e-4);
    assert!((calc.1.resolve(80.0) - 45.0).abs() < 1e-4);
}

#[test]
fn transform_origin_narrows_depth_to_planar() {
    // Zero-Z stays admissible; the planar 3D work already landed.
    assert!(parse_transform_origin("50% 50% 0").is_some());
    assert!(parse_transform_origin("50% 50% 0px").is_some());
    // Any non-zero Z coord is rejected, matching the depth narrowing
    // called for in turbo-dom#668 follow-up work.
    assert!(parse_transform_origin("50% 50% 1px").is_none());
    assert!(parse_transform_origin("50% 50% -0.5px").is_none());
    assert!(parse_transform_origin("50% 50% 1%").is_none());
}
