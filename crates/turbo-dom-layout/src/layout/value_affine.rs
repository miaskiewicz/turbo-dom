//! Preserve native 2D CSS transform precision separately from PDF float matrices.
// An extension of `value` (its tests use the parent's items too): glob-import the parent.
#[allow(clippy::wildcard_imports)]
use super::*;

#[path = "value_flat3d.rs"]
mod flat;
pub(crate) use flat::{
    css_number as flat_css_number, function_supported as flat_function_supported,
    origin_supported as flat_origin_supported, project as native_flat_transform,
};

#[derive(Debug, Clone, Copy)]
pub(crate) struct NativeTransform {
    pub(crate) matrix: [f64; 6],
    pub(crate) origin: [f64; 2],
}
const IDENTITY: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

pub(crate) fn native_transform(
    style: &ComputedStyle,
    bs: &BoxStyle,
    width: f32,
    height: f32,
) -> Option<NativeTransform> {
    let value = normalized_transform(style.get("transform")?);
    if is_none_keyword(&value) {
        return None;
    }
    Some(NativeTransform {
        matrix: matrix_for_list(&value, bs.font_size, [width, height])?,
        origin: [
            f64::from(bs.transform_origin.0.resolve(width).unwrap_or(width / 2.0)),
            f64::from(
                bs.transform_origin
                    .1
                    .resolve(height)
                    .unwrap_or(height / 2.0),
            ),
        ],
    })
}

fn matrix_for_list(value: &str, fs: f32, size: [f32; 2]) -> Option<[f64; 6]> {
    let mut matrix = IDENTITY;
    let mut any = false;
    for (name, args) in transform_functions(value) {
        let next = function(&name, &args, fs, size)?;
        matrix = multiply(matrix, next);
        any = true;
    }
    any.then_some(matrix)
}

// RawTransform cannot represent cross-axis percentage translations. Keep that
// case for the size-aware native evaluator; never approximate the new list path.
pub(super) fn raw_embedded_matrix_list(value: &str, fs: f32) -> Option<RawTransform> {
    if value.contains('%') {
        return None;
    }
    let matrix = matrix_for_list(value, fs, [0.0, 0.0])?.map(|value| value as f32);
    if !matrix.iter().all(|value| value.is_finite()) {
        return None;
    }
    Some(RawTransform {
        linear: [matrix[0], matrix[1], matrix[2], matrix[3]],
        tx: LengthPct::Px(matrix[4]),
        ty: LengthPct::Px(matrix[5]),
    })
}

fn function(name: &str, args: &[&str], fs: f32, size: [f32; 2]) -> Option<[f64; 6]> {
    match name {
        "translate" | "translatex" | "translatey" | "translate3d" => {
            Some(translate(name, args, fs, size))
        }
        "scale" | "scale3d" | "scalex" | "scaley" => Some(scale(name, args)),
        "rotate" | "rotatez" => Some(rotation(args)),
        "rotate3d" => planar_rotate3d(args),
        "skew" | "skewx" | "skewy" => Some(skew(name, args)),
        "matrix" => matrix(args),
        "matrix3d" => planar_matrix3d(args),
        _ => None,
    }
}
fn number(args: &[&str], index: usize, default: f64) -> f64 {
    args.get(index)
        .and_then(|value| {
            value
                .parse()
                .ok()
                .or_else(|| parse_calculated_number(value))
        })
        .unwrap_or(default)
}
fn length(value: Option<&&str>, fs: f32, basis: f32) -> f64 {
    value
        .and_then(|value| parse_length_pct(value, fs))
        .and_then(|value| value.resolve(basis))
        .map_or(0.0, f64::from)
}
fn translate(name: &str, args: &[&str], fs: f32, size: [f32; 2]) -> [f64; 6] {
    // `translate3d(x, y, z)` with a finite z translates along the z-axis; with
    // no perspective in scope that has no visible effect, so the 2D affine is
    // exactly `translate(x, y)` (CSS Transforms 2 §3.2). The paint path
    // separately flags any 3D-form transform as lossy
    // (`has_unavailable_3d_transform_paint`); here we keep the (x, y) affine
    // so geometry stays sound, matching Chrome without perspective.
    let mut out = IDENTITY;
    if name == "translatey" {
        out[5] = length(args.first(), fs, size[1]);
    } else {
        out[4] = length(args.first(), fs, size[0]);
        out[5] = length(args.get(1), fs, size[1]);
    }
    out
}
fn scale(name: &str, args: &[&str]) -> [f64; 6] {
    let x = number(args, 0, 1.0);
    let (a, d) = match name {
        "scalex" => (x, 1.0),
        "scaley" => (1.0, x),
        _ => (x, number(args, 1, x)),
    };
    [a, 0.0, 0.0, d, 0.0, 0.0]
}
fn angle(args: &[&str], normalize: bool) -> f64 {
    let Some(value) = args.first() else {
        return 0.0;
    };
    if let Some(degrees) = parse_calculated_angle(value) {
        return if normalize {
            degrees.rem_euclid(360.0)
        } else {
            degrees
        }
        .to_radians();
    }
    let units = [
        ("deg", std::f64::consts::PI / 180.0),
        ("grad", std::f64::consts::PI / 200.0),
        ("rad", 1.0),
        ("turn", std::f64::consts::TAU),
    ];
    for (unit, factor) in units {
        if let Some(value) = strip_ascii_case_suffix(value, unit) {
            return value.parse::<f64>().unwrap_or(0.0) * factor;
        }
    }
    value.parse::<f64>().unwrap_or(0.0).to_radians()
}
fn rotation(args: &[&str]) -> [f64; 6] {
    let (s, c) = angle(args, true).sin_cos();
    [c, s, -s, c, 0.0, 0.0]
}
// A `rotate3d(x, y, z, angle)` is 2D-equivalent only on the z-axis
// (x = y = 0, finite z != 0). The sign of z selects the direction.
fn planar_rotate3d(args: &[&str]) -> Option<[f64; 6]> {
    let [x, y, z, angle_arg] = <[&str; 4]>::try_from(args).ok()?;
    let parse_axis = |value: &str| {
        value
            .parse::<f64>()
            .ok()
            .or_else(|| parse_calculated_number(value))
            .filter(|number| number.is_finite())
    };
    let x = parse_axis(x)?;
    let y = parse_axis(y)?;
    let z = parse_axis(z)?;
    if x != 0.0 || y != 0.0 || z == 0.0 {
        return None;
    }
    let sign = z.signum();
    let (s, c) = angle(&[angle_arg], true).sin_cos();
    let signed = sign * s;
    Some([c, signed, -signed, c, 0.0, 0.0])
}
fn skew(name: &str, args: &[&str]) -> [f64; 6] {
    let mut out = IDENTITY;
    if name != "skewy" {
        out[2] = angle(args, false).tan();
    }
    if name == "skewy" {
        out[1] = angle(args, false).tan();
    } else if name == "skew" && args.len() > 1 {
        out[1] = angle(&args[1..], false).tan();
    }
    out
}
fn matrix(args: &[&str]) -> Option<[f64; 6]> {
    let values = args
        .iter()
        .map(|value| {
            value
                .parse::<f64>()
                .ok()
                .or_else(|| parse_calculated_number(value))
        })
        .collect::<Option<Vec<_>>>()?;
    values.try_into().ok()
}
// Accept only the exact embedding of a 2D affine matrix in CSS column-major
// order. Checking both directions of the z coupling keeps nested composition
// sound; this is not a projection of arbitrary 3D geometry.
pub(crate) fn planar_matrix3d(args: &[&str]) -> Option<[f64; 6]> {
    let values: [f64; 16] = args
        .iter()
        .map(|value| {
            value
                .parse::<f64>()
                .ok()
                .or_else(|| parse_calculated_number(value))
        })
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()?;
    if !values.iter().all(|value| value.is_finite()) {
        return None;
    }
    let depth = [
        values[2], values[3], values[6], values[7], values[8], values[9], values[10], values[11],
        values[14], values[15],
    ];
    if depth != [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0] {
        return None;
    }
    Some([
        values[0], values[1], values[4], values[5], values[12], values[13],
    ])
}

fn multiply(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn capture(value: &str) -> Option<NativeTransform> {
        let style = ComputedStyle::from_pairs([("transform", value), ("transform-origin", "0 0")]);
        let bs = resolve_box_style(
            &style,
            ResolveCtx {
                parent_font_size: 16.0,
                cb_width: 100.0,
            },
        );
        native_transform(&style, &bs, 100.0, 60.0)
    }
    #[test]
    fn native_css_matrix_composition_keeps_full_precision_and_function_order() {
        for (value, expected) in [
            ("translate(3px,4px)", [1.0, 0.0, 0.0, 1.0, 3.0, 4.0]),
            ("translateX(25%)", [1.0, 0.0, 0.0, 1.0, 25.0, 0.0]),
            ("translateY(50%)", [1.0, 0.0, 0.0, 1.0, 0.0, 30.0]),
            ("scale(2,3)", [2.0, 0.0, 0.0, 3.0, 0.0, 0.0]),
            ("scale3d(2,3,1)", [2.0, 0.0, 0.0, 3.0, 0.0, 0.0]),
            ("scaleX(2)", [2.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
            ("scaleY(3)", [1.0, 0.0, 0.0, 3.0, 0.0, 0.0]),
            ("matrix(2,0,0,3,4,5)", [2.0, 0.0, 0.0, 3.0, 4.0, 5.0]),
            (
                "scale(2) translate(3px,4px)",
                [2.0, 0.0, 0.0, 2.0, 6.0, 8.0],
            ),
        ] {
            let actual = capture(value).unwrap();
            assert_eq!(actual.matrix, expected);
            assert_eq!(actual.origin, [0.0, 0.0]);
        }
        let rotated = capture("rotate(10deg)").unwrap().matrix;
        assert_eq!(rotated[0], 10_f64.to_radians().cos());
        assert_ne!(rotated[0], f64::from(10_f32.to_radians().cos()));
        let skew = capture("skewY(15deg)").unwrap().matrix;
        assert_eq!(skew[1], 15_f64.to_radians().tan());
    }
    #[test]
    fn native_angle_units_and_unsupported_lists_preserve_explicit_absence() {
        for value in [
            "rotate(0.1rad)",
            "rotate(10grad)",
            "rotateZ(.1turn)",
            "rotate(10)",
            "rotate()",
            "translate3d(2px,3px,0)",
            // A finite z folds to the (x, y) affine without perspective
            // (matches Chrome's observed projection).
            "translate3d(2px,3px,1px)",
            "scale()",
            "translate(foo,0)",
        ] {
            assert!(capture(value).is_some(), "{value}");
        }
        for value in [
            "none",
            "",
            "unknown(1)",
            "matrix(2,3)",
            "matrix(foo,0,0,1,0,0)",
        ] {
            assert!(capture(value).is_none(), "{value}");
        }
        assert_eq!(angle(&[], true), 0.0);
        let style = ComputedStyle::from_pairs([("font-size", "16px")]);
        let bs = resolve_box_style(
            &style,
            ResolveCtx {
                parent_font_size: 16.0,
                cb_width: 100.0,
            },
        );
        assert!(native_transform(&style, &bs, 100.0, 60.0).is_none());
    }
    #[test]
    fn planar_rotate3d_matches_rotatez_on_the_z_axis_and_rejects_every_other_axis() {
        // A z-axis `rotate3d` must yield the exact same affine as `rotateZ`.
        let rotated = capture("rotate3d(0,0,1,30deg)").unwrap().matrix;
        let expected = capture("rotateZ(30deg)").unwrap().matrix;
        assert_eq!(rotated, expected);
        // A negative z flips the rotation direction (sin flips sign).
        let flipped = capture("rotate3d(0,0,-1,30deg)").unwrap().matrix;
        assert_eq!(flipped, capture("rotateZ(-30deg)").unwrap().matrix);
        // Any non-zero magnitude of z is still a z-axis rotation — the
        // axis is normalized; `rotate3d(0,0,2,45deg)` = `rotateZ(45deg)`.
        let scaled = capture("rotate3d(0,0,2,45deg)").unwrap().matrix;
        assert_eq!(scaled, capture("rotateZ(45deg)").unwrap().matrix);
        // Non-z axes, zero axes, and non-finite axes never project.
        for value in [
            "rotate3d(1,0,0,45deg)",
            "rotate3d(0,1,0,45deg)",
            "rotate3d(1,0,1,45deg)",
            "rotate3d(0,0,0,45deg)",
        ] {
            assert!(capture(value).is_none(), "{value}");
        }
        // `calc(...)` arguments remain supported on every axis component.
        let calc = capture("rotate3d(calc(0),calc(0),calc(1),30deg)")
            .unwrap()
            .matrix;
        assert_eq!(calc, expected);
    }
    #[test]
    fn embedded_matrix3d_preserves_values_composition_and_origin() {
        let transform = "matrix3d(2,.5,0,0,-.25,3,0,0,0,0,1,0,7,9,0,1)";
        assert_eq!(
            capture(transform).unwrap().matrix,
            [2.0, 0.5, -0.25, 3.0, 7.0, 9.0]
        );
        let ordered = capture(&format!("rotateZ(90deg) {transform} translate(2px,3px)")).unwrap();
        let expected =
            capture("rotateZ(90deg) matrix(2,.5,-.25,3,7,9) translate(2px,3px)").unwrap();
        assert_eq!(ordered.matrix, expected.matrix);
        let values = [
            "calc(1 + 1)",
            "0",
            "0",
            "0",
            "0",
            "3",
            "0",
            "0",
            "0",
            "0",
            "1",
            "0",
            "4",
            "5",
            "0",
            "1",
        ];
        assert_eq!(
            planar_matrix3d(&values),
            Some([2.0, 0.0, 0.0, 3.0, 4.0, 5.0])
        );
        let raw = transform_of(
            &ComputedStyle::from_pairs([("transform", &format!("matrix3d({})", values.join(",")))]),
            16.0,
        )
        .unwrap();
        assert_eq!(raw.linear, [2.0, 0.0, 0.0, 3.0]);
        assert_eq!(raw.tx, LengthPct::Px(4.0));
        assert_eq!(raw.ty, LengthPct::Px(5.0));
    }

    #[test]
    fn embedded_matrix3d_rejects_every_depth_perspective_and_nonfinite_component() {
        let identity = [
            "1", "0", "0", "0", "0", "1", "0", "0", "0", "0", "1", "0", "0", "0", "0", "1",
        ];
        for index in [2, 3, 6, 7, 8, 9, 10, 11, 14, 15] {
            let mut values = identity;
            values[index] = if index == 10 || index == 15 {
                ".99999999999"
            } else {
                ".00000000001"
            };
            assert!(planar_matrix3d(&values).is_none(), "index {index}");
            assert!(capture(&format!("matrix3d({})", values.join(","))).is_none());
        }
        for index in 0..16 {
            for invalid in ["NaN", "inf", "-inf", "1e999", "bad"] {
                let mut values = identity;
                values[index] = invalid;
                assert!(planar_matrix3d(&values).is_none());
            }
        }
        assert!(planar_matrix3d(&identity[..15]).is_none());
        assert!(raw_embedded_matrix_list("matrix3d(1)", 16.0).is_none());
    }
    #[test]
    fn embedded_matrix3d_raw_lists_compose_both_orders_without_loss_or_overflow() {
        let embedded = "matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,7,9,0,1)";
        for (prefix, suffix, expected) in [
            (
                "translate(10px,20px) ",
                "",
                [1.0, 0.0, 0.0, 1.0, 17.0, 29.0],
            ),
            (
                "",
                " translate(10px,20px)",
                [1.0, 0.0, 0.0, 1.0, 17.0, 29.0],
            ),
            ("scale(2) ", "", [2.0, 0.0, 0.0, 2.0, 14.0, 18.0]),
            ("", " scale(2)", [2.0, 0.0, 0.0, 2.0, 7.0, 9.0]),
        ] {
            let value = format!("{prefix}{embedded}{suffix}");
            let raw = transform_of(
                &ComputedStyle::from_pairs([("transform", value.as_str())]),
                16.0,
            )
            .unwrap();
            assert_eq!(
                raw.linear,
                [expected[0], expected[1], expected[2], expected[3]]
            );
            assert_eq!(raw.tx, LengthPct::Px(expected[4]));
            assert_eq!(raw.ty, LengthPct::Px(expected[5]));
            assert_eq!(capture(&value).unwrap().matrix, expected.map(f64::from));
        }
        for value in [
            format!("translate(10%,20%) {embedded}"),
            format!("perspective(10px) {embedded}"),
            format!("scale(1e30) scale(1e30) {embedded}"),
            "matrix3d(1e40,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1)".into(),
        ] {
            assert!(raw_embedded_matrix_list(&value, 16.0).is_none(), "{value}");
        }
        let percent = format!("translate(10%,20%) {embedded}");
        let legacy = transform_of(
            &ComputedStyle::from_pairs([("transform", percent.as_str())]),
            16.0,
        )
        .unwrap();
        assert_eq!(legacy.tx, LengthPct::Pct(10.0));
        assert_eq!(legacy.ty, LengthPct::Pct(20.0));
        assert!(transform_of(
            &ComputedStyle::from_pairs([(
                "transform",
                "matrix3d(1e40,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1)"
            )]),
            16.0
        )
        .is_none());
        assert!(raw_embedded_matrix_list("", 16.0).is_none());
        assert_eq!(
            capture(&format!("translate(10%,20%) {embedded}"))
                .unwrap()
                .matrix,
            [1.0, 0.0, 0.0, 1.0, 17.0, 21.0]
        );
    }
}
