//! CSS Transforms 2 §4.1 2D composition of the `translate`, `rotate`, and
//! `scale` individual transform properties. Chrome 158 applies them in that
//! order (translate, then rotate, then scale) BEFORE `transform:`. This slice
//! is a pure parser + composer: it never reads box metrics, so `%` on
//! `translate`, `calc()`, `var()`, or any 3D form returns `None` and the
//! fixed-containing predicate stays narrow.

use crate::ComputedStyle;
use std::f64::consts::PI;

/// A 3×3 affine matrix in row-major order. For a 2D affine the bottom row is
/// always `[0.0, 0.0, 1.0]`.
pub type Mat3x3 = [[f64; 3]; 3];

/// Compose `translate` × `rotate` × `scale` (CSS Transforms 2 §4.1).
/// Returns `None` if every property is at its initial value, or if any
/// value falls outside the 2D slice this module admits.
#[must_use]
pub fn individual_transform_matrix(style: &ComputedStyle) -> Option<Mat3x3> {
    let translate = parse_translate(style.get("translate"))?;
    let angle = parse_rotate(style.get("rotate"))?;
    let scale = parse_scale(style.get("scale"))?;
    if translate == (0.0, 0.0) && angle == 0.0 && scale == (1.0, 1.0) {
        return None;
    }
    Some(compose(translate, angle, scale))
}

fn compose((tx, ty): (f64, f64), angle: f64, (sx, sy): (f64, f64)) -> Mat3x3 {
    // T · R · S applied to a column vector: scale first (innermost), rotate,
    // then translate. The resulting matrix maps a local-box point to the
    // parent's pre-`transform:` space.
    let (sin, cos) = angle.sin_cos();
    [
        [cos * sx, -sin * sy, tx],
        [sin * sx, cos * sy, ty],
        [0.0, 0.0, 1.0],
    ]
}

fn parse_translate(value: Option<&str>) -> Option<(f64, f64)> {
    let Some(trimmed) = normalize(value) else {
        return Some((0.0, 0.0));
    };
    let mut parts = trimmed.split_ascii_whitespace();
    let x = parse_px(parts.next()?)?;
    let y = parts.next().map_or(Some(0.0), parse_px)?;
    // A third value means `translate: X Y Z`, which is 3D and out of scope.
    if parts.next().is_some() {
        return None;
    }
    Some((x, y))
}

fn parse_rotate(value: Option<&str>) -> Option<f64> {
    let Some(trimmed) = normalize(value) else {
        return Some(0.0);
    };
    let tokens: Vec<&str> = trimmed.split_ascii_whitespace().collect();
    let (angle_token, axis_tokens) = tokens.split_last()?;
    let angle = parse_angle_rad(angle_token)?;
    rotate_axis_sign(axis_tokens).map(|sign| sign * angle)
}

fn rotate_axis_sign(tokens: &[&str]) -> Option<f64> {
    match tokens.len() {
        0 => Some(1.0),
        1 => rotate_single_axis(tokens[0]),
        3 => axis_triplet_z_sign(tokens[0], tokens[1], tokens[2]),
        _ => None,
    }
}

fn rotate_single_axis(token: &str) -> Option<f64> {
    // `x` and `y` exist as CSS keywords but take the owner out of a 2D slice;
    // only `z` stays in scope. Any other token is a parse error.
    if token.eq_ignore_ascii_case("z") {
        Some(1.0)
    } else {
        None
    }
}

fn axis_triplet_z_sign(x: &str, y: &str, z: &str) -> Option<f64> {
    // `parse_bare_number` already filters non-finite values. Any non-zero
    // x or y component tilts the axis out of the plane.
    let x = parse_bare_number(x)?;
    let y = parse_bare_number(y)?;
    let z = parse_bare_number(z)?;
    let on_plane = x == 0.0 && y == 0.0 && z != 0.0;
    on_plane.then_some(if z > 0.0 { 1.0 } else { -1.0 })
}

fn parse_scale(value: Option<&str>) -> Option<(f64, f64)> {
    let Some(trimmed) = normalize(value) else {
        return Some((1.0, 1.0));
    };
    let mut parts = trimmed.split_ascii_whitespace();
    let x = parse_bare_number(parts.next()?)?;
    let y = parts.next().map_or(Some(x), parse_bare_number)?;
    // A third value means `scale: X Y Z`, 3D: out of scope.
    if parts.next().is_some() {
        return None;
    }
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    Some((x, y))
}

/// Strip whitespace and treat `""`, `none`, `initial`, and `unset` as
/// "no non-initial value set". Returns `Some(trimmed)` otherwise.
fn normalize(value: Option<&str>) -> Option<&str> {
    let value = value?.trim();
    if value.is_empty() {
        return None;
    }
    let lower = value.to_ascii_lowercase();
    if matches!(lower.as_str(), "none" | "initial" | "unset") {
        return None;
    }
    Some(value)
}

fn parse_px(value: &str) -> Option<f64> {
    if value == "0" {
        return Some(0.0);
    }
    let lower = value.to_ascii_lowercase();
    // Reject percent / calc() / var() / em / rem / viewport units — they
    // need box metrics or context this pure function does not see.
    if lower.contains('%') || lower.contains('(') {
        return None;
    }
    let number = lower.strip_suffix("px")?;
    let value: f64 = parse_bare_number(number)?;
    if !value.is_finite() || value.abs() > 1_000_000.0 {
        return None;
    }
    Some(value)
}

fn parse_bare_number(value: &str) -> Option<f64> {
    if value.contains('%') || value.contains('(') {
        return None;
    }
    let value: f64 = value.parse().ok()?;
    value.is_finite().then_some(value)
}

fn parse_angle_rad(value: &str) -> Option<f64> {
    let lower = value.to_ascii_lowercase();
    if lower.contains('(') {
        return None;
    }
    for (unit, factor) in [
        ("deg", PI / 180.0),
        ("grad", PI / 200.0),
        ("turn", 2.0 * PI),
        ("rad", 1.0),
    ] {
        if let Some(number) = lower.strip_suffix(unit) {
            let value: f64 = parse_bare_number(number)?;
            return value.is_finite().then_some(value * factor);
        }
    }
    // `0` is an angle (dimensionless zero is allowed in CSS angle grammar).
    let value: f64 = parse_bare_number(&lower)?;
    (value == 0.0).then_some(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(pairs: &[(&str, &str)]) -> ComputedStyle {
        ComputedStyle::from_pairs(pairs.iter().copied())
    }

    fn close(a: Mat3x3, b: Mat3x3) {
        for row in 0..3 {
            for col in 0..3 {
                assert!(
                    (a[row][col] - b[row][col]).abs() < 1e-10,
                    "[{row}][{col}] {} vs {}",
                    a[row][col],
                    b[row][col]
                );
            }
        }
    }

    #[test]
    fn empty_style_is_none() {
        assert!(individual_transform_matrix(&style(&[])).is_none());
    }

    #[test]
    fn all_initial_values_are_none() {
        for value in ["none", "initial", "unset", " ", ""] {
            let s = style(&[
                ("translate", value),
                ("rotate", value),
                ("scale", value),
            ]);
            assert!(
                individual_transform_matrix(&s).is_none(),
                "{value:?} should be identity"
            );
        }
    }

    #[test]
    fn identity_literal_values_are_none() {
        let s = style(&[("translate", "0px 0px"), ("rotate", "0deg"), ("scale", "1 1")]);
        assert!(individual_transform_matrix(&s).is_none());
    }

    #[test]
    fn translate_two_lengths() {
        let s = style(&[("translate", "10px 20px")]);
        let m = individual_transform_matrix(&s).unwrap();
        close(
            m,
            [[1.0, 0.0, 10.0], [0.0, 1.0, 20.0], [0.0, 0.0, 1.0]],
        );
    }

    #[test]
    fn translate_one_length_defaults_y_to_zero() {
        let m = individual_transform_matrix(&style(&[("translate", "12px")])).unwrap();
        assert_eq!(m[0][2], 12.0);
        assert_eq!(m[1][2], 0.0);
    }

    #[test]
    fn translate_negative_lengths() {
        let m =
            individual_transform_matrix(&style(&[("translate", "-5px -7px")])).unwrap();
        assert_eq!(m[0][2], -5.0);
        assert_eq!(m[1][2], -7.0);
    }

    #[test]
    fn translate_bare_zero_scalar() {
        let m = individual_transform_matrix(&style(&[("translate", "0 15px")])).unwrap();
        assert_eq!(m[0][2], 0.0);
        assert_eq!(m[1][2], 15.0);
    }

    #[test]
    fn translate_percent_is_rejected() {
        assert!(individual_transform_matrix(&style(&[("translate", "50% 0px")])).is_none());
    }

    #[test]
    fn translate_calc_is_rejected() {
        assert!(
            individual_transform_matrix(&style(&[("translate", "calc(10px + 1px)")])).is_none()
        );
    }

    #[test]
    fn translate_three_values_is_rejected() {
        assert!(
            individual_transform_matrix(&style(&[("translate", "1px 2px 3px")])).is_none()
        );
    }

    #[test]
    fn rotate_single_angle_in_degrees() {
        let m = individual_transform_matrix(&style(&[("rotate", "90deg")])).unwrap();
        assert!((m[0][0] - 0.0).abs() < 1e-10);
        assert!((m[0][1] - -1.0).abs() < 1e-10);
        assert!((m[1][0] - 1.0).abs() < 1e-10);
        assert!((m[1][1] - 0.0).abs() < 1e-10);
    }

    #[test]
    fn rotate_z_axis_keyword_matches_single_angle() {
        let a = individual_transform_matrix(&style(&[("rotate", "z 45deg")])).unwrap();
        let b = individual_transform_matrix(&style(&[("rotate", "45deg")])).unwrap();
        close(a, b);
    }

    #[test]
    fn rotate_x_or_y_axis_keyword_is_rejected() {
        assert!(individual_transform_matrix(&style(&[("rotate", "x 45deg")])).is_none());
        assert!(individual_transform_matrix(&style(&[("rotate", "y 45deg")])).is_none());
    }

    #[test]
    fn rotate_axis_triplet_positive_z_matches_single_angle() {
        let a = individual_transform_matrix(&style(&[("rotate", "0 0 1 45deg")])).unwrap();
        let b = individual_transform_matrix(&style(&[("rotate", "45deg")])).unwrap();
        close(a, b);
    }

    #[test]
    fn rotate_axis_triplet_negative_z_flips_angle() {
        let a = individual_transform_matrix(&style(&[("rotate", "0 0 -1 45deg")])).unwrap();
        let b = individual_transform_matrix(&style(&[("rotate", "-45deg")])).unwrap();
        close(a, b);
    }

    #[test]
    fn rotate_axis_triplet_off_z_axis_is_rejected() {
        assert!(individual_transform_matrix(&style(&[("rotate", "1 0 0 45deg")])).is_none());
        assert!(individual_transform_matrix(&style(&[("rotate", "0 1 1 45deg")])).is_none());
        assert!(individual_transform_matrix(&style(&[("rotate", "0 0 0 45deg")])).is_none());
    }

    #[test]
    fn rotate_angle_units() {
        let deg90 = individual_transform_matrix(&style(&[("rotate", "90deg")])).unwrap();
        let halfpi = individual_transform_matrix(&style(&[("rotate", "1.5707963267948966rad")]))
            .unwrap();
        let grad = individual_transform_matrix(&style(&[("rotate", "100grad")])).unwrap();
        let quarter = individual_transform_matrix(&style(&[("rotate", "0.25turn")])).unwrap();
        close(deg90, halfpi);
        close(deg90, grad);
        close(deg90, quarter);
    }

    #[test]
    fn scale_uniform_value_applies_to_both_axes() {
        let m = individual_transform_matrix(&style(&[("scale", "2")])).unwrap();
        assert!((m[0][0] - 2.0).abs() < 1e-10);
        assert!((m[1][1] - 2.0).abs() < 1e-10);
    }

    #[test]
    fn scale_two_values() {
        let m = individual_transform_matrix(&style(&[("scale", "2 3")])).unwrap();
        assert_eq!(m[0][0], 2.0);
        assert_eq!(m[1][1], 3.0);
    }

    #[test]
    fn scale_fractional_and_negative() {
        let m = individual_transform_matrix(&style(&[("scale", "-0.5 1.5")])).unwrap();
        assert_eq!(m[0][0], -0.5);
        assert_eq!(m[1][1], 1.5);
    }

    #[test]
    fn scale_three_values_is_rejected() {
        assert!(individual_transform_matrix(&style(&[("scale", "1 2 3")])).is_none());
    }

    #[test]
    fn scale_percent_is_rejected() {
        assert!(individual_transform_matrix(&style(&[("scale", "50%")])).is_none());
    }

    #[test]
    fn translate_rotate_scale_compose_in_chrome_order() {
        // Point (1, 0) under T(10,20) · R(90°) · S(2, 3):
        //   S(2,3)·(1,0) = (2, 0)
        //   R(90°)·(2,0) = (0, 2)
        //   T(10,20)·(0,2) = (10, 22)
        let m = individual_transform_matrix(&style(&[
            ("translate", "10px 20px"),
            ("rotate", "90deg"),
            ("scale", "2 3"),
        ]))
        .unwrap();
        let x = m[0][0] * 1.0 + m[0][1] * 0.0 + m[0][2];
        let y = m[1][0] * 1.0 + m[1][1] * 0.0 + m[1][2];
        assert!((x - 10.0).abs() < 1e-10);
        assert!((y - 22.0).abs() < 1e-10);
    }

    #[test]
    fn translate_rotate_only_leaves_scale_identity() {
        let m = individual_transform_matrix(&style(&[
            ("translate", "5px 7px"),
            ("rotate", "180deg"),
        ]))
        .unwrap();
        // Scale defaults to 1, rotate 180 flips both axes.
        assert!((m[0][0] - -1.0).abs() < 1e-10);
        assert!((m[1][1] - -1.0).abs() < 1e-10);
        assert!((m[0][2] - 5.0).abs() < 1e-10);
        assert!((m[1][2] - 7.0).abs() < 1e-10);
    }

    #[test]
    fn rotate_scale_only_leaves_translate_identity() {
        let m = individual_transform_matrix(&style(&[
            ("rotate", "0deg"),
            ("scale", "2 2"),
        ]))
        .unwrap();
        assert_eq!(m[0][0], 2.0);
        assert_eq!(m[1][1], 2.0);
        assert_eq!(m[0][2], 0.0);
        assert_eq!(m[1][2], 0.0);
    }

    #[test]
    fn mat3x3_bottom_row_is_affine_canonical() {
        let m = individual_transform_matrix(&style(&[("translate", "1px 2px")])).unwrap();
        assert_eq!(m[2], [0.0, 0.0, 1.0]);
    }
}
