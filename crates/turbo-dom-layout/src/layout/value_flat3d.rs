//! Affine-3D lists projected only for caller-certified flat contexts.
#[cfg(test)]
use super::multiply;
use super::{
    function, normalized_transform, parse_calculated_angle, parse_calculated_number,
    parse_length_pct, strip_ascii_case_suffix, transform_functions, BoxStyle, ComputedStyle,
    LengthPct, NativeTransform, DEFAULT_FONT_SIZE,
};

type Matrix4 = [f64; 16];
const IDENTITY4: Matrix4 = [
    1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
];

fn multiply4(a: Matrix4, b: Matrix4) -> Option<Matrix4> {
    let mut out = [0.; 16];
    for column in 0..4 {
        for row in 0..4 {
            out[column * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[column * 4 + k]).sum();
        }
    }
    out.iter().all(|n| n.is_finite()).then_some(out)
}

fn embedded(matrix: [f64; 6]) -> Matrix4 {
    let [a, b, c, d, e, f] = matrix;
    [a, b, 0., 0., c, d, 0., 0., 0., 0., 1., 0., e, f, 0., 1.]
}

pub(crate) fn css_number(value: &str) -> Option<f64> {
    if let Ok(number) = value.parse::<f64>() {
        let bound = f64::from(f32::MAX);
        return number.is_finite().then(|| number.clamp(-bound, bound));
    }
    parse_calculated_number(value).filter(|n| n.is_finite())
}

fn scale_number(value: &str) -> Option<f64> {
    css_number(value).map(|number| f64::from(number as f32))
}

fn affine_matrix3d(args: &[&str]) -> Option<Matrix4> {
    let matrix: Matrix4 = args
        .iter()
        .map(|value| css_number(value))
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()?;
    // Keep positive homogeneous W until final projection and inverse admission.
    if matrix[3] != 0. || matrix[7] != 0. || matrix[11] != 0. || matrix[15] <= 0. {
        return None;
    }
    Some(matrix)
}

fn absolute(value: &str, fs: f32) -> Option<f64> {
    let LengthPct::Px(value) = parse_length_pct(value, fs)? else {
        return None;
    };
    value.is_finite().then_some(f64::from(value))
}

fn axis_rotation(args: &[&str], axis: Option<usize>) -> Option<Matrix4> {
    let (vector, degrees) = if let Some(axis) = axis {
        let [angle] = args else {
            return None;
        };
        let mut vector = [0.; 3];
        vector[axis] = 1.;
        (vector, flat_angle(angle)?)
    } else {
        let [x, y, z, angle] = args else {
            return None;
        };
        (
            [scale_number(x)?, scale_number(y)?, scale_number(z)?],
            flat_angle(angle)?,
        )
    };
    let largest = vector.iter().map(|n| n.abs()).fold(0., f64::max);
    if largest == 0. {
        return Some(IDENTITY4);
    }
    let vector = vector.map(|n| n / largest);
    let norm = vector.iter().map(|n| n * n).sum::<f64>().sqrt();
    let [x, y, z] = vector.map(|n| n / norm);
    let (s, c) = degrees.to_radians().sin_cos();
    let t = 1. - c;
    Some([
        x * x * t + c,
        y * x * t + z * s,
        z * x * t - y * s,
        0.,
        x * y * t - z * s,
        y * y * t + c,
        z * y * t + x * s,
        0.,
        x * z * t + y * s,
        y * z * t - x * s,
        z * z * t + c,
        0.,
        0.,
        0.,
        0.,
        1.,
    ])
}

fn flat_angle(value: &str) -> Option<f64> {
    if let Some(degrees) = parse_calculated_angle(value) {
        return degrees.is_finite().then(|| degrees.rem_euclid(360.));
    }
    if css_number(value) == Some(0.) {
        return Some(0.);
    }
    for (unit, factor) in [
        ("deg", 1.),
        ("grad", 0.9),
        ("rad", 180. / std::f64::consts::PI),
        ("turn", 360.),
    ] {
        if let Some(number) = strip_ascii_case_suffix(value, unit) {
            let degrees = css_number(number)? * factor;
            return degrees.is_finite().then(|| degrees.rem_euclid(360.));
        }
    }
    None
}

fn depth_translation(name: &str, args: &[&str], fs: f32, size: [f32; 2]) -> Option<Matrix4> {
    let mut out = IDENTITY4;
    if name == "translatez" {
        let [z] = args else {
            return None;
        };
        out[14] = absolute(z, fs)?;
    } else {
        let [x, y, z] = args else {
            return None;
        };
        out[12] = f64::from(parse_length_pct(x, fs)?.resolve(size[0])?);
        out[13] = f64::from(parse_length_pct(y, fs)?.resolve(size[1])?);
        out[14] = absolute(z, fs)?;
    }
    out.iter().all(|n| n.is_finite()).then_some(out)
}

fn depth_scale(name: &str, args: &[&str]) -> Option<Matrix4> {
    let mut out = IDENTITY4;
    if name == "scalez" {
        let [z] = args else {
            return None;
        };
        out[10] = scale_number(z)?;
    } else {
        let [x, y, z] = args else {
            return None;
        };
        out[0] = scale_number(x)?;
        out[5] = scale_number(y)?;
        out[10] = scale_number(z)?;
    }
    Some(out)
}

fn function4(name: &str, args: &[&str], fs: f32, size: [f32; 2]) -> Option<Matrix4> {
    match name {
        "matrix3d" => affine_matrix3d(args),
        "rotatex" => axis_rotation(args, Some(0)),
        "rotatey" => axis_rotation(args, Some(1)),
        "rotate3d" => axis_rotation(args, None),
        "translatez" | "translate3d" => depth_translation(name, args, fs, size),
        "scalez" | "scale3d" => depth_scale(name, args),
        "matrix" => used_matrix(args),
        "scale" | "scalex" | "scaley" => used_planar_scale(name, args),
        _ => Some(embedded(function(name, args, fs, size)?)),
    }
}

fn used_matrix(args: &[&str]) -> Option<Matrix4> {
    let matrix: [f64; 6] = args
        .iter()
        .map(|value| css_number(value))
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()?;
    Some(embedded(matrix))
}

fn used_planar_scale(name: &str, args: &[&str]) -> Option<Matrix4> {
    let first = scale_number(args.first()?)?;
    let (x, y) = match name {
        "scalex" => (first, 1.),
        "scaley" => (1., first),
        _ => (
            first,
            args.get(1)
                .map_or(Some(first), |value| scale_number(value))?,
        ),
    };
    Some(embedded([x, 0., 0., y, 0., 0.]))
}

fn list4(value: &str, fs: f32, size: [f32; 2]) -> Option<Matrix4> {
    let mut matrix = IDENTITY4;
    let mut any = false;
    for (name, args) in transform_functions(value) {
        matrix = multiply4(matrix, function4(&name, &args, fs, size)?)?;
        any = true;
    }
    any.then_some(matrix)
}

// Origin application is done in 4D before projection, never by dropping origin-z.
fn project_with_origin(matrix: Matrix4, origin: [f64; 3]) -> Option<[f64; 6]> {
    let mut forward = IDENTITY4;
    let mut backward = IDENTITY4;
    for index in 0..3 {
        forward[12 + index] = origin[index];
        backward[12 + index] = -origin[index];
    }
    let matrix = multiply4(multiply4(forward, matrix)?, backward)?;
    if !full_affine_inverse_available(matrix) {
        return None;
    }
    let w = matrix[15];
    let out = [
        matrix[0] / w,
        matrix[1] / w,
        matrix[4] / w,
        matrix[5] / w,
        matrix[12] / w,
        matrix[13] / w,
    ];
    let determinant = out[0] * out[3] - out[1] * out[2];
    if !determinant.is_finite() || determinant.abs() < 1e-12 {
        return None;
    }
    // Both geometry and the f32 raster contract must be representable.
    // A finite f32 cast also rejects nonfinite normalized values.
    out.iter().all(|n| (*n as f32).is_finite()).then_some(out)
}

fn full_affine_inverse_available(matrix: Matrix4) -> bool {
    let [a, b, c, d, e, f, g, h, i] = [
        matrix[0], matrix[4], matrix[8], matrix[1], matrix[5], matrix[9], matrix[2], matrix[6],
        matrix[10],
    ];
    let determinant =
        (a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)) * matrix[15];
    // gfx::Matrix44 requires its raw determinant to remain normal as float.
    matrix[15] > 0. && (determinant as f32).is_normal()
}

pub(crate) fn project(
    style: &ComputedStyle,
    bs: &BoxStyle,
    width: f32,
    height: f32,
) -> Option<NativeTransform> {
    let value = normalized_transform(style.get("transform")?);
    let matrix = list4(&value, bs.font_size, [width, height])?;
    if !origin_supported(style, bs.font_size) {
        return None;
    }
    let z = style
        .get("transform-origin")
        .and_then(|value| value.split_ascii_whitespace().nth(2))
        .map_or(Some(0.0), |value| absolute(value, bs.font_size))?;
    let origin = [
        f64::from(bs.transform_origin.0.resolve(width)?),
        f64::from(bs.transform_origin.1.resolve(height)?),
        z,
    ];
    Some(NativeTransform {
        matrix: project_with_origin(matrix, origin)?,
        origin: [0.0, 0.0],
    })
}

// The grammar guard in fixed_containing validates every function's CSS syntax;
// this witness separately rules out a projective homogeneous row.
pub(crate) fn function_supported(name: &str, args: &[&str]) -> bool {
    function4(name, args, DEFAULT_FONT_SIZE, [1.0, 1.0]).is_some()
}

pub(crate) fn origin_supported(style: &ComputedStyle, fs: f32) -> bool {
    let Some(value) = style.get("transform-origin") else {
        return true;
    };
    let parts: Vec<_> = value.split_ascii_whitespace().collect();
    match parts.as_slice() {
        [one] => {
            position_length(one, fs) || ["left", "right", "top", "bottom", "center"].contains(one)
        }
        [x, y] => origin_xy(x, y, fs),
        [x, y, z] => origin_xy(x, y, fs) && absolute(z, fs).is_some(),
        _ => false,
    }
}

fn position_length(value: &str, fs: f32) -> bool {
    parse_length_pct(value, fs)
        .and_then(|length| length.resolve(1.0))
        .is_some_and(f32::is_finite)
}

fn origin_xy(x: &str, y: &str, fs: f32) -> bool {
    ((["left", "right", "center"].contains(&x) || position_length(x, fs))
        && (["top", "bottom", "center"].contains(&y) || position_length(y, fs)))
        || (["top", "bottom", "center"].contains(&x) && ["left", "right", "center"].contains(&y))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn affine_flat_3d_list_keeps_depth_until_the_flat_boundary() {
        let project =
            |css| project_with_origin(list4(css, 16., [100., 80.]).unwrap(), [0.; 3]).unwrap();
        let sin = 60_f64.to_radians().sin();
        let cos = 60_f64.to_radians().cos();
        assert_eq!(
            project("rotateY(60deg) translateZ(20px)"),
            [cos, 0., 0., 1., sin * 20., 0.]
        );
        assert_eq!(
            project("translateZ(20px) rotateY(60deg)"),
            [cos, 0., 0., 1., 0., 0.]
        );
        assert_eq!(
            project("rotateX(60deg) translateZ(20px)"),
            [1., 0., 0., cos, 0., -sin * 20.]
        );
        let nested = multiply(project("rotateY(60deg)"), project("translateZ(20px)"));
        assert_eq!(nested, [cos, 0., 0., 1., 0., 0.]);
    }
    #[test]
    fn affine_flat_3d_homogeneous_scale_and_nonzero_origin_use_real_4d_math() {
        let matrix = list4(
            "matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,2)",
            16.,
            [100., 80.],
        )
        .unwrap();
        assert_eq!(
            project_with_origin(matrix, [50., 40., 0.]),
            Some([0.5, 0., 0., 0.5, 25., 20.])
        );
        let matrix = list4("rotateX(60deg)", 16., [100., 80.]).unwrap();
        let projection = project_with_origin(matrix, [0., 0., 20.]).unwrap();
        assert_eq!(projection[5], 60_f64.to_radians().sin() * 20.);
    }
}

#[cfg(test)]
mod mixed_angle_case_tests {
    use super::list4;
    #[test]
    fn affine_flat_3d_mixed_angle_units_preserve_numeric_and_identifier_case() {
        for value in [
            "RoTaTeY(60DeG)",
            "rotateY(66.66666666666667GrAd)",
            "rotateY(1.0471975511965976RaD)",
            "rotateY(0.16666666666666666TuRn)",
            "rotateY(CaLc(30DeG + 30DEG))",
        ] {
            let matrix = list4(value, 16., [100., 80.]).unwrap();
            assert!((matrix[0] - 0.5).abs() < 1e-12, "{value}");
            assert!((matrix[8] - 3_f64.sqrt() / 2.).abs() < 1e-12, "{value}");
        }
        for value in [
            "rotateY(éDE)",
            "rotateY(D)",
            "rotateY(calc(var(--CaseSensitive) + 60DeG))",
        ] {
            assert!(list4(value, 16., [100., 80.]).is_none(), "{value}");
        }
    }
}

#[cfg(test)]
mod unit_gap_tests {
    use super::*;

    #[test]
    fn affine_flat_3d_mixed_planar_and_depth_lists_keep_order_and_percentages() {
        let flat =
            |text| project_with_origin(list4(text, 16., [100., 80.]).unwrap(), [0.; 3]).unwrap();
        assert_eq!(
            flat("translate(7px,9px) scaleZ(2)"),
            [1., 0., 0., 1., 7., 9.]
        );
        assert_eq!(
            flat("translate3d(50%,25%,20px) scaleZ(2)"),
            [1., 0., 0., 1., 50., 20.]
        );
        assert_eq!(
            flat("scale3d(2,3,4) translate3d(7px,9px,20px)"),
            [2., 0., 0., 3., 14., 27.]
        );
        assert_eq!(flat("rotate3d(0,0,0,60deg)"), [1., 0., 0., 1., 0., 0.]);
        assert_eq!(flat("rotateY(0)"), [1., 0., 0., 1., 0., 0.]);
    }

    #[test]
    fn affine_flat_3d_rejects_bad_primitive_arity_and_depth_percentages() {
        for (name, args) in [
            ("rotatex", vec![]),
            ("rotate3d", vec!["1", "2", "3"]),
            ("translatez", vec![]),
            ("translatez", vec!["20%"]),
            ("translate3d", vec!["1px", "2px"]),
            ("scalez", vec![]),
            ("scale3d", vec!["1", "2"]),
            ("matrix3d", vec!["1", "0"]),
        ] {
            assert!(
                function4(name, &args, 16., [100., 80.]).is_none(),
                "{name} {args:?}"
            );
        }
        assert!(list4("", 16., [100., 80.]).is_none());
        assert!(list4("perspective(100px)", 16., [100., 80.]).is_none());
    }

    #[test]
    fn affine_flat_3d_rejects_non_affine_nonfinite_and_unrepresentable_results() {
        for index in [3, 7, 11] {
            let mut values = IDENTITY4.map(|value| value.to_string());
            values[index] = "0.01".into();
            let args: Vec<_> = values.iter().map(String::as_str).collect();
            assert!(affine_matrix3d(&args).is_none(), "row {index}");
        }
        for text in [
            "matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,0)",
            "matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,-1)",
            "scale3d(NaN,1,1)",
        ] {
            assert!(list4(text, 16., [100., 80.]).is_none(), "{text}");
        }
        let overflowing_list = "scale3d(1e38,1,1) ".repeat(10);
        assert!(list4(&overflowing_list, 16., [100., 80.]).is_none());
        let huge_determinant = list4("scale3d(1e200,1e200,1)", 16., [100., 80.]).unwrap();
        assert!(project_with_origin(huge_determinant, [0.; 3]).is_none());
        let singular = list4("scale3d(0,1,1)", 16., [100., 80.]).unwrap();
        assert!(project_with_origin(singular, [0.; 3]).is_none());
        let overflow = list4(
            "scale3d(1e30,1e-30,1) scale3d(1e30,1e-30,1)",
            16.,
            [100., 80.],
        )
        .unwrap();
        assert!(project_with_origin(overflow, [0.; 3]).is_none());
    }

    #[test]
    fn affine_flat_3d_projection_checks_the_actual_origin_style() {
        let style = ComputedStyle::from_pairs([
            ("transform", "rotateY(60deg)"),
            ("transform-origin", "left top 20%"),
        ]);
        let bs = crate::layout::value::resolve_box_style(
            &style,
            crate::layout::value::ResolveCtx {
                parent_font_size: 16.,
                cb_width: 100.,
            },
        );
        assert!(project(&style, &bs, 100., 80.).is_none());
    }

    #[test]
    fn affine_flat_3d_origin_grammar_rejects_unproved_positions() {
        for value in ["left", "top", "20%", "top right", "bottom left 20px"] {
            let style = ComputedStyle::from_pairs([("transform-origin", value)]);
            assert!(origin_supported(&style, 16.), "{value}");
        }
        for value in [
            "",
            "left right",
            "top bottom",
            "left top 20%",
            "left right 0px",
            "left top 0px extra",
        ] {
            let style = ComputedStyle::from_pairs([("transform-origin", value)]);
            assert!(!origin_supported(&style, 16.), "{value}");
        }
        assert!(origin_supported(&ComputedStyle::default(), 16.));
    }
}

#[cfg(test)]
mod used_inverse_tests {
    use super::*;

    #[test]
    fn affine_flat_3d_css_number_and_primitive_types_keep_matrix_precision() {
        assert_eq!(css_number("1e100"), Some(f64::from(f32::MAX)));
        assert_eq!(css_number("-1e100"), Some(-f64::from(f32::MAX)));
        assert_eq!(css_number("1.0000000001"), Some(1.000_000_000_1));
        assert_eq!(css_number("calc(2 + 3)"), Some(5.));
        assert_eq!(css_number("calc(1e100 / 1e99)"), None);
        assert_eq!(css_number("not-a-number"), None);
        let primitive = list4("scaleZ(1e-20)", 16., [100., 80.]).unwrap();
        let explicit = list4(
            "matrix3d(1,0,0,0,0,1,0,0,0,0,1e-20,0,0,0,0,1)",
            16.,
            [100., 80.],
        )
        .unwrap();
        assert_eq!(primitive[10], f64::from(1e-20_f32));
        assert_eq!(explicit[10], 1e-20);
        assert_ne!(primitive[10], explicit[10]);
        let matrix = list4("matrix(1.0000000001,0,0,1,0,0)", 16., [100., 80.]).unwrap();
        assert_eq!(matrix[0], 1.000_000_000_1);
        assert_eq!(
            list4("scale(1.0000000001)", 16., [100., 80.]).unwrap()[0],
            1.
        );
    }

    fn scalar_matrix(value: &str) -> String {
        format!("matrix3d({value},0,0,0,0,{value},0,0,0,0,{value},0,0,0,0,{value})")
    }

    #[test]
    fn affine_flat_3d_raw_homogeneous_weights_control_inverse_admission() {
        for (value, admitted) in [
            ("1e-100", false),
            ("1e-20", false),
            ("1e-10", false),
            ("1e-9", true),
            ("2", true),
            ("1e9", true),
            ("1e10", false),
            ("1e20", false),
        ] {
            let matrix = list4(&scalar_matrix(value), 16., [100., 80.]).unwrap();
            assert_eq!(matrix[15], value.parse::<f64>().unwrap());
            let projected = project_with_origin(matrix, [13., 17., 19.]);
            assert_eq!(projected.is_some(), admitted, "{value}");
            if admitted {
                assert_eq!(projected.unwrap(), [1., 0., 0., 1., 0., 0.]);
            }
        }
        let list = format!("{} {}", scalar_matrix("1e20"), scalar_matrix("1e-20"));
        let matrix = list4(&list, 16., [100., 80.]).unwrap();
        assert_eq!(matrix[15], 1.);
        assert_eq!(
            project_with_origin(matrix, [0.; 3]),
            Some([1., 0., 0., 1., 0., 0.])
        );
    }

    #[test]
    fn affine_flat_3d_used_scale_axis_and_invalid_matrix_inputs_are_explicit() {
        assert_eq!(list4("scaleZ(1e-100)", 16., [100., 80.]).unwrap()[10], 0.);
        assert_eq!(
            list4("scaleZ(1e100)", 16., [100., 80.]).unwrap()[10],
            f64::from(f32::MAX)
        );
        assert_eq!(
            list4("rotate3d(1e-100,0,0,60deg)", 16., [100., 80.]),
            Some(IDENTITY4)
        );
        assert!(list4("matrix(1,0)", 16., [100., 80.]).is_none());
        assert!(list4("scale()", 16., [100., 80.]).is_none());
        assert_eq!(list4("scaleX(2)", 16., [100., 80.]).unwrap()[0], 2.);
        assert_eq!(list4("scaleY(3)", 16., [100., 80.]).unwrap()[5], 3.);
        assert_eq!(list4("scale(2,3)", 16., [100., 80.]).unwrap()[5], 3.);
    }
}

#[cfg(test)]
mod normalized_inverse_gap_tests {
    use super::*;

    fn parsed_projection(value: &str) -> Option<NativeTransform> {
        let style =
            ComputedStyle::from_pairs([("transform", value), ("transform-origin", "0px 0px 0px")]);
        let bs = crate::layout::value::resolve_box_style(
            &style,
            crate::layout::value::ResolveCtx {
                parent_font_size: 16.,
                cb_width: 100.,
            },
        );
        project(&style, &bs, 100., 80.)
    }

    #[test]
    fn affine_flat_3d_four_authored_homogeneous_factors_reject_raw_w_underflow() {
        let part = "matrix3d(1e-100,0,0,0,0,1e-100,0,0,0,0,1e-100,0,0,0,0,1e-100)";
        let value = [part; 4].join(" ");
        let used = list4(&value, 16., [100., 80.]).unwrap();
        assert_eq!(used[15], 0.);
        assert!(used.iter().all(|n| n.is_finite()));
        assert!(parsed_projection(&value).is_none());
    }

    #[test]
    fn affine_flat_3d_finite_raw_inverse_rejects_normalized_xy_overflow() {
        let part = "matrix3d(1e38,0,0,0,0,1e38,0,0,0,0,1e-38,0,0,0,0,1e-38)";
        let value = [part; 4].join(" ");
        let used = list4(&value, 16., [100., 80.]).unwrap();
        assert!(full_affine_inverse_available(used));
        assert!(used.iter().all(|n| n.is_finite()));
        let x = used[0] / used[15];
        let y = used[5] / used[15];
        assert!(x.is_finite() && y.is_finite());
        assert!(!(x * y).is_finite());
        assert!(parsed_projection(&value).is_none());
    }
}
