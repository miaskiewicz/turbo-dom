//! Chrome 158 fixture gate for the pure `compose_preserve_3d` composer.
//!
//! Each fixture case names an outer owner at (40, 30) sized 100x80 with
//! transform-origin 0 0, optional `middle` and `inner` wrappers (each
//! with `transform-origin: 0 0` baked into the probe), and a
//! `position:fixed` leaf at `left:5px;top:7px` size 20x10. The test
//! parses every `transform:` chain into a 4x4 matrix and feeds the
//! ancestor chain (outermost → innermost) and an identity leaf
//! transform into `compose_preserve_3d`. Admitted cases match Chrome's
//! `getBoundingClientRect` within 1/64 px; rejected cases return
//! `None`, and the `classify_preserve_3d` diagnostic reports the exact
//! typed reason.
//!
//! The owner's origin (40, 30) is added to every corner after the
//! composed 2D affine is applied, since the composer input is the
//! chain's transform matrix relative to the owner's `transform-origin`
//! anchor and not its layout position.

use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use turbo_dom_layout::layout_snapshot::{
    classify_preserve_3d, compose_preserve_3d, Preserve3dMat3x3, Preserve3dMat4x4,
    Preserve3dTransformStyle, PreserveClassification, PRESERVE_3D_IDENTITY_4X4,
};

const OWNER_X: f64 = 40.0;
const OWNER_Y: f64 = 30.0;
const LEAF_X: f64 = 5.0;
const LEAF_Y: f64 = 7.0;
const LEAF_W: f64 = 20.0;
const LEAF_H: f64 = 10.0;
const TOLERANCE: f64 = 1.0 / 64.0;

const EXPECTED_REJECTIONS: &[(&str, PreserveClassification)] = &[
    (
        "preserve3d-rotateY-rejected",
        PreserveClassification::NonPlanarRotation,
    ),
    (
        "preserve3d-rotateX-rejected",
        PreserveClassification::NonPlanarRotation,
    ),
    (
        "preserve3d-chain-x-rotation-rejected",
        PreserveClassification::NonPlanarRotation,
    ),
    (
        "preserve3d-perspective-rejected",
        PreserveClassification::PerspectiveWRow,
    ),
];

#[test]
fn preserve_3d_nested_matches_chrome158() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/fixed-preserve-3d-nested-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/preserve-3d-nested-chrome-control.mjs"
            ))
        )
    );
    let cases = oracle["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    let rejections: std::collections::BTreeMap<_, _> =
        EXPECTED_REJECTIONS.iter().copied().collect();
    let mut seen_ids = BTreeSet::new();
    for case in cases {
        let id = case["id"].as_str().unwrap();
        assert!(seen_ids.insert(id.to_owned()), "duplicate id {id}");
        let chain = ancestor_chain_for(case);
        let chrome = case["rect"].as_array().unwrap();
        if let Some(&reason) = rejections.get(id) {
            let composed = compose_preserve_3d(&chain, PRESERVE_3D_IDENTITY_4X4);
            assert!(composed.is_none(), "{id}: rejected case must return None");
            assert_eq!(
                classify_preserve_3d(&chain, PRESERVE_3D_IDENTITY_4X4),
                reason,
                "{id}: unexpected rejection reason",
            );
        } else {
            let composed = compose_preserve_3d(&chain, PRESERVE_3D_IDENTITY_4X4)
                .unwrap_or_else(|| panic!("{id}: admitted case must return Some"));
            let world = world_bbox(composed);
            for (axis, (actual, want)) in ["x", "y", "w", "h"]
                .iter()
                .zip(world.iter().zip(chrome.iter()))
            {
                let want = want.as_f64().unwrap();
                assert!(
                    (actual - want).abs() < TOLERANCE,
                    "{id} {axis}: {actual} vs {want} (|Δ|={})",
                    (actual - want).abs()
                );
            }
        }
    }
}

fn ancestor_chain_for(
    case: &serde_json::Value,
) -> Vec<(Preserve3dMat4x4, Preserve3dTransformStyle)> {
    let mut chain = Vec::new();
    for key in ["owner", "middle", "inner"] {
        let Some(value) = case.get(key) else {
            continue;
        };
        chain.push(parse_step(value.as_str().unwrap()));
    }
    chain
}

fn parse_step(decl: &str) -> (Preserve3dMat4x4, Preserve3dTransformStyle) {
    let mut transform = "";
    let mut style = Preserve3dTransformStyle::Flat;
    for part in decl.split(';') {
        let part = part.trim();
        if let Some(v) = part.strip_prefix("transform:") {
            transform = v.trim();
        } else if let Some(v) = part.strip_prefix("transform-style:") {
            style = match v.trim() {
                "preserve-3d" => Preserve3dTransformStyle::Preserve3d,
                "flat" => Preserve3dTransformStyle::Flat,
                other => panic!("unknown transform-style: {other}"),
            };
        }
    }
    let matrix =
        parse_transform_chain(transform).unwrap_or_else(|| panic!("transform parse: {transform}"));
    (matrix, style)
}

fn parse_transform_chain(value: &str) -> Option<Preserve3dMat4x4> {
    let mut remaining = value.trim();
    let mut m = PRESERVE_3D_IDENTITY_4X4;
    while !remaining.is_empty() {
        let (next, rest) = read_function(remaining)?;
        m = multiply(m, next);
        remaining = rest;
    }
    Some(m)
}

fn read_function(s: &str) -> Option<(Preserve3dMat4x4, &str)> {
    let open = s.find('(')?;
    let name = s[..open].trim().to_ascii_lowercase();
    let after = &s[open + 1..];
    let close = after.find(')')?;
    let args: Vec<&str> = after[..close].split(',').map(str::trim).collect();
    let matrix = build_function(&name, &args)?;
    Some((matrix, after[close + 1..].trim_start()))
}

fn build_function(name: &str, args: &[&str]) -> Option<Preserve3dMat4x4> {
    build_translate(name, args)
        .or_else(|| build_scale(name, args))
        .or_else(|| build_rotate(name, args))
        .or_else(|| build_perspective(name, args))
}

fn build_translate_2d(args: &[&str]) -> Option<Preserve3dMat4x4> {
    let x = parse_px(args.first()?)?;
    let y = parse_px(args.get(1).copied().unwrap_or("0"))?;
    Some(translate3d(x, y, 0.0))
}

fn build_translate_3d(args: &[&str]) -> Option<Preserve3dMat4x4> {
    let x = parse_px(args.first()?)?;
    let y = parse_px(args.get(1)?)?;
    let z = parse_px(args.get(2)?)?;
    Some(translate3d(x, y, z))
}

fn build_translate(name: &str, args: &[&str]) -> Option<Preserve3dMat4x4> {
    match name {
        "translate" => build_translate_2d(args),
        "translate3d" => build_translate_3d(args),
        _ => None,
    }
}

fn build_scale_2d(args: &[&str]) -> Option<Preserve3dMat4x4> {
    let x = parse_num(args.first()?)?;
    let y = args.get(1).copied().map_or(Some(x), parse_num)?;
    Some(scale3d(x, y, 1.0))
}

fn build_scale_3d(args: &[&str]) -> Option<Preserve3dMat4x4> {
    let x = parse_num(args.first()?)?;
    let y = parse_num(args.get(1)?)?;
    let z = parse_num(args.get(2)?)?;
    Some(scale3d(x, y, z))
}

fn build_scale(name: &str, args: &[&str]) -> Option<Preserve3dMat4x4> {
    match name {
        "scale" => build_scale_2d(args),
        "scale3d" => build_scale_3d(args),
        _ => None,
    }
}

fn build_rotate_3d(args: &[&str]) -> Option<Preserve3dMat4x4> {
    let x = parse_num(args.first()?)?;
    let y = parse_num(args.get(1)?)?;
    let z = parse_num(args.get(2)?)?;
    let angle = parse_angle(args.get(3)?)?;
    Some(rotate_axis(x, y, z, angle))
}

fn build_rotate(name: &str, args: &[&str]) -> Option<Preserve3dMat4x4> {
    match name {
        "rotate" => Some(rotate_z(parse_angle(args.first()?)?)),
        "rotatex" => Some(rotate_x(parse_angle(args.first()?)?)),
        "rotatey" => Some(rotate_y(parse_angle(args.first()?)?)),
        "rotate3d" => build_rotate_3d(args),
        _ => None,
    }
}

fn build_perspective(name: &str, args: &[&str]) -> Option<Preserve3dMat4x4> {
    if name != "perspective" {
        return None;
    }
    let d = parse_px(args.first()?)?;
    let mut m = PRESERVE_3D_IDENTITY_4X4;
    m[3][2] = -1.0 / d;
    Some(m)
}

fn translate3d(tx: f64, ty: f64, tz: f64) -> Preserve3dMat4x4 {
    let mut m = PRESERVE_3D_IDENTITY_4X4;
    m[0][3] = tx;
    m[1][3] = ty;
    m[2][3] = tz;
    m
}

fn scale3d(sx: f64, sy: f64, sz: f64) -> Preserve3dMat4x4 {
    let mut m = PRESERVE_3D_IDENTITY_4X4;
    m[0][0] = sx;
    m[1][1] = sy;
    m[2][2] = sz;
    m
}

fn rotate_z(angle: f64) -> Preserve3dMat4x4 {
    let (s, c) = angle.sin_cos();
    [
        [c, -s, 0.0, 0.0],
        [s, c, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn rotate_x(angle: f64) -> Preserve3dMat4x4 {
    let (s, c) = angle.sin_cos();
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, c, -s, 0.0],
        [0.0, s, c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn rotate_y(angle: f64) -> Preserve3dMat4x4 {
    let (s, c) = angle.sin_cos();
    [
        [c, 0.0, s, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-s, 0.0, c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn rotate_axis(x: f64, y: f64, z: f64, angle: f64) -> Preserve3dMat4x4 {
    let len = (x * x + y * y + z * z).sqrt();
    let (nx, ny, nz) = (x / len, y / len, z / len);
    let (s, c) = angle.sin_cos();
    let t = 1.0 - c;
    [
        [
            t * nx * nx + c,
            t * nx * ny - s * nz,
            t * nx * nz + s * ny,
            0.0,
        ],
        [
            t * nx * ny + s * nz,
            t * ny * ny + c,
            t * ny * nz - s * nx,
            0.0,
        ],
        [
            t * nx * nz - s * ny,
            t * ny * nz + s * nx,
            t * nz * nz + c,
            0.0,
        ],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn multiply(a: Preserve3dMat4x4, b: Preserve3dMat4x4) -> Preserve3dMat4x4 {
    let mut out = [[0.0_f64; 4]; 4];
    for row in 0..4 {
        for col in 0..4 {
            let mut s = 0.0;
            for k in 0..4 {
                s += a[row][k] * b[k][col];
            }
            out[row][col] = s;
        }
    }
    out
}

fn world_bbox(m: Preserve3dMat3x3) -> [f64; 4] {
    let corners = [
        (LEAF_X, LEAF_Y),
        (LEAF_X + LEAF_W, LEAF_Y),
        (LEAF_X, LEAF_Y + LEAF_H),
        (LEAF_X + LEAF_W, LEAF_Y + LEAF_H),
    ];
    let mut xs = [0.0_f64; 4];
    let mut ys = [0.0_f64; 4];
    for (i, (x, y)) in corners.iter().enumerate() {
        xs[i] = OWNER_X + m[0][0] * x + m[0][1] * y + m[0][2];
        ys[i] = OWNER_Y + m[1][0] * x + m[1][1] * y + m[1][2];
    }
    let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min_y = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let max_y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    [min_x, min_y, max_x - min_x, max_y - min_y]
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
        return n.parse::<f64>().ok().map(|v| v * std::f64::consts::TAU);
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
