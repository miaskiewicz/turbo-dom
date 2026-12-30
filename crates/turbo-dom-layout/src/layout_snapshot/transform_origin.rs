//! Pure `transform-origin` composition for chained 2D CSS transforms.
//!
//! Chrome centers a composed `transform` matrix `M` about a per-box pivot `o`
//! (the resolved `transform-origin`): the effective matrix applied to a
//! point `p` is `o + M(p - o)`. As a 3×3 column-vector product this is
//! `T(+o) · M · T(-o)` — the same identity the task's row-vector phrasing
//! (`T(-origin) · M · T(+origin)`) writes in reverse. The offset snaps to
//! Chrome's `LayoutUnit` 1/64 px grid before the chain evaluates.
//!
//! Scope: a pure function, not a style hook. The fixed-containing admission
//! stays in [`super::fixed_containing`]; routing the composed matrix through
//! this module from that admission is a separate rebase step.

/// A `transform-origin` component resolved from the CSS value.
///
/// `calc(a% + bpx)` collapses to [`Length::Calc`]; the other authored shapes
/// map 1:1 (`<length>` → [`Length::Px`], `<percentage>` → [`Length::Pct`]).
/// Keywords (`left`/`right`/`top`/`bottom`/`center`) land as
/// [`Length::Pct`] at the parser; see [`parse_transform_origin`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length {
    /// An absolute px length.
    Px(f32),
    /// A percentage of the resolve basis.
    Pct(f32),
    /// `calc(pct% + px)` — a simple percent-plus-px shape only.
    Calc {
        /// Percent part (unitless `%`, 50.0 means 50%).
        pct: f32,
        /// Px part.
        px: f32,
    },
}

impl Length {
    /// Resolve this length against a px `basis` to a used px value.
    #[must_use]
    pub fn resolve(self, basis: f32) -> f32 {
        match self {
            Length::Px(v) => v,
            Length::Pct(p) => p / 100.0 * basis,
            Length::Calc { pct, px } => pct / 100.0 * basis + px,
        }
    }
}

/// A row-major 3×3 affine matrix. The bottom row is always `[0, 0, 1]`; the
/// top two rows carry the 2D linear + translate components that CSS composes
/// as `matrix(a, b, c, d, e, f)` (column-major: `a`, `b`, `c`, `d`, `tx`,
/// `ty`). Row-major reading of this type: `[a c tx, b d ty, 0 0 1]`.
pub type Mat3x3 = [f64; 9];

/// The 3×3 identity.
pub const IDENTITY: Mat3x3 = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

/// Compose a 2D transform matrix with a `transform-origin` pivot.
///
/// Returns `T(+o) · transform_matrix · T(-o)`, with `o = (ox, oy)` resolved
/// against `box_size` and snapped to Chrome's `LayoutUnit` 1/64 px grid.
#[must_use]
pub fn transform_with_origin(
    transform_matrix: Mat3x3,
    origin: (Length, Length),
    box_size: (f32, f32),
) -> Mat3x3 {
    let ox = snap_layout_unit(f64::from(origin.0.resolve(box_size.0)));
    let oy = snap_layout_unit(f64::from(origin.1.resolve(box_size.1)));
    multiply(
        multiply(translation(ox, oy), transform_matrix),
        translation(-ox, -oy),
    )
}

/// Parse a CSS `transform-origin` string into its `(x, y)` lengths.
///
/// Accepts the one- or two-position shapes `<position>` and
/// `<position> <position>`, plus an optional third `<length>` z-coord that
/// must resolve to `0`. Supports the five axis keywords
/// (`left`/`center`/`right`/`top`/`bottom`), `<length>` in px, `<percentage>`,
/// and `calc(<lp> + <lp>)` / `calc(<lp> - <lp>)` where each operand is a
/// `<length>` or `<percentage>`. Returns `None` on an unsupported shape or
/// a non-zero depth coord — the depth narrowing stays planar, matching the
/// already-landed 3D admission.
#[must_use]
pub fn parse_transform_origin(s: &str) -> Option<(Length, Length)> {
    let tokens = split_origin_tokens(s)?;
    if tokens.is_empty() || tokens.len() > 3 {
        return None;
    }
    let tokens: Vec<&str> = tokens.iter().map(String::as_str).collect();
    if tokens.len() == 3 {
        let z = parse_length(tokens[2])?;
        if !is_zero(z) {
            return None;
        }
    }
    let planar = &tokens[..tokens.len().min(2)];
    resolve_origin(planar)
}

fn split_origin_tokens(s: &str) -> Option<Vec<String>> {
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut depth = 0_i32;
    for ch in s.chars() {
        step_origin_token(ch, &mut depth, &mut current, &mut tokens)?;
    }
    if depth != 0 {
        return None;
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    Some(tokens)
}

fn step_origin_token(
    ch: char,
    depth: &mut i32,
    current: &mut String,
    tokens: &mut Vec<String>,
) -> Option<()> {
    match ch {
        '(' => {
            *depth += 1;
            current.push(ch);
        }
        ')' => {
            *depth -= 1;
            if *depth < 0 {
                return None;
            }
            current.push(ch);
        }
        c if c.is_whitespace() && *depth == 0 => {
            if !current.is_empty() {
                tokens.push(std::mem::take(current));
            }
        }
        _ => current.push(ch),
    }
    Some(())
}

fn snap_layout_unit(px: f64) -> f64 {
    (px * 64.0).round() / 64.0
}

fn translation(tx: f64, ty: f64) -> Mat3x3 {
    [1.0, 0.0, tx, 0.0, 1.0, ty, 0.0, 0.0, 1.0]
}

fn multiply(a: Mat3x3, b: Mat3x3) -> Mat3x3 {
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

fn is_zero(l: Length) -> bool {
    match l {
        Length::Px(v) => v == 0.0,
        Length::Pct(p) => p == 0.0,
        Length::Calc { pct, px } => pct == 0.0 && px == 0.0,
    }
}

fn resolve_origin(tokens: &[&str]) -> Option<(Length, Length)> {
    let mut x: Option<Length> = None;
    let mut y: Option<Length> = None;
    let mut positional: Vec<Length> = Vec::new();
    for tok in tokens {
        classify(tok, &mut x, &mut y, &mut positional)?;
    }
    let mut pos = positional.into_iter();
    Some((
        x.or_else(|| pos.next()).unwrap_or(Length::Pct(50.0)),
        y.or_else(|| pos.next()).unwrap_or(Length::Pct(50.0)),
    ))
}

fn classify(
    tok: &str,
    x: &mut Option<Length>,
    y: &mut Option<Length>,
    positional: &mut Vec<Length>,
) -> Option<()> {
    match tok.to_ascii_lowercase().as_str() {
        "left" => *x = Some(Length::Pct(0.0)),
        "right" => *x = Some(Length::Pct(100.0)),
        "top" => *y = Some(Length::Pct(0.0)),
        "bottom" => *y = Some(Length::Pct(100.0)),
        "center" => positional.push(Length::Pct(50.0)),
        _ => positional.push(parse_length(tok)?),
    }
    Some(())
}

fn parse_length(s: &str) -> Option<Length> {
    let s = s.trim();
    if let Some(inner) = s
        .strip_prefix("calc(")
        .or_else(|| s.strip_prefix("CALC("))
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return parse_calc(inner);
    }
    parse_atom(s)
}

fn parse_atom(s: &str) -> Option<Length> {
    let s = s.trim();
    if s == "0" {
        return Some(Length::Px(0.0));
    }
    if let Some(n) = s.strip_suffix('%') {
        return n.trim().parse::<f32>().ok().map(Length::Pct);
    }
    if let Some(n) = s.strip_suffix("px") {
        return n.trim().parse::<f32>().ok().map(Length::Px);
    }
    None
}

fn parse_calc(inner: &str) -> Option<Length> {
    let inner = inner.trim();
    if let Some(v) = parse_atom(inner) {
        return Some(v);
    }
    let idx = find_calc_operator(inner)?;
    let bytes = inner.as_bytes();
    let left = parse_atom(inner[..idx].trim())?;
    let right = parse_atom(inner[idx + 1..].trim())?;
    let sign = if bytes[idx] == b'-' { -1.0 } else { 1.0 };
    Some(combine(left, right, sign))
}

fn find_calc_operator(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    (1..bytes.len().saturating_sub(1)).find(|&i| is_calc_operator(bytes, i))
}

fn is_calc_operator(bytes: &[u8], i: usize) -> bool {
    let c = bytes[i];
    (c == b'+' || c == b'-') && bytes[i - 1] == b' ' && bytes[i + 1] == b' '
}

fn combine(a: Length, b: Length, sign: f32) -> Length {
    let (apct, apx) = split(a);
    let (bpct, bpx) = split(b);
    let pct = apct + sign * bpct;
    let px = apx + sign * bpx;
    if pct == 0.0 {
        Length::Px(px)
    } else if px == 0.0 {
        Length::Pct(pct)
    } else {
        Length::Calc { pct, px }
    }
}

fn split(l: Length) -> (f32, f32) {
    match l {
        Length::Px(v) => (0.0, v),
        Length::Pct(p) => (p, 0.0),
        Length::Calc { pct, px } => (pct, px),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_resolve_maps_authored_shapes_to_px() {
        assert!((Length::Px(10.0).resolve(100.0) - 10.0).abs() < 1e-6);
        assert!((Length::Pct(25.0).resolve(100.0) - 25.0).abs() < 1e-6);
        let calc = Length::Calc {
            pct: 50.0,
            px: 10.0,
        };
        assert!((calc.resolve(100.0) - 60.0).abs() < 1e-6);
    }

    #[test]
    fn parse_transform_origin_keywords_lengths_percentages() {
        assert_eq!(
            parse_transform_origin("left top"),
            Some((Length::Pct(0.0), Length::Pct(0.0)))
        );
        assert_eq!(
            parse_transform_origin("right bottom"),
            Some((Length::Pct(100.0), Length::Pct(100.0)))
        );
        assert_eq!(
            parse_transform_origin("center center"),
            Some((Length::Pct(50.0), Length::Pct(50.0)))
        );
        assert_eq!(
            parse_transform_origin("20px 10px"),
            Some((Length::Px(20.0), Length::Px(10.0)))
        );
        assert_eq!(
            parse_transform_origin("30% 70%"),
            Some((Length::Pct(30.0), Length::Pct(70.0)))
        );
    }

    #[test]
    fn parse_transform_origin_keyword_length_mixes_follow_axis() {
        // `left 50px`: `left` sets x; the lone positional 50px fills y.
        assert_eq!(
            parse_transform_origin("left 50px"),
            Some((Length::Pct(0.0), Length::Px(50.0)))
        );
        // `20px top`: `top` sets y; 20px fills x.
        assert_eq!(
            parse_transform_origin("20px top"),
            Some((Length::Px(20.0), Length::Pct(0.0)))
        );
    }

    #[test]
    fn parse_transform_origin_accepts_simple_calc() {
        assert_eq!(
            parse_transform_origin("calc(50% - 10px) calc(50% + 5px)"),
            Some((
                Length::Calc {
                    pct: 50.0,
                    px: -10.0
                },
                Length::Calc {
                    pct: 50.0,
                    px: 5.0
                }
            ))
        );
        // Degenerate shapes collapse: calc(0% + 10px) -> Length::Px(10).
        assert_eq!(
            parse_transform_origin("calc(0% + 10px) calc(50% + 0px)"),
            Some((Length::Px(10.0), Length::Pct(50.0)))
        );
    }

    #[test]
    fn parse_transform_origin_admits_planar_zero_z_only() {
        assert_eq!(
            parse_transform_origin("50% 50% 0"),
            Some((Length::Pct(50.0), Length::Pct(50.0)))
        );
        assert_eq!(parse_transform_origin("50% 50% 10px"), None);
        assert_eq!(parse_transform_origin("50% 50% -1px"), None);
    }

    #[test]
    fn parse_transform_origin_rejects_bad_shapes() {
        assert_eq!(parse_transform_origin(""), None);
        assert_eq!(parse_transform_origin("a b c d"), None);
        assert_eq!(parse_transform_origin("10em 10em"), None);
        assert_eq!(parse_transform_origin("calc(50% * 2)"), None);
    }

    #[test]
    fn transform_with_origin_identity_is_a_noop_about_any_origin() {
        let out = transform_with_origin(
            IDENTITY,
            (Length::Pct(37.0), Length::Px(19.0)),
            (80.0, 60.0),
        );
        for (a, b) in out.iter().zip(IDENTITY.iter()) {
            assert!((a - b).abs() < 1e-9);
        }
    }

    #[test]
    fn transform_with_origin_rotation_about_origin_leaves_origin_fixed() {
        // 90° rotation as 3×3 row-major: [[0 -1 0][1 0 0][0 0 1]]
        let rot_90 = [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let origin = (Length::Pct(50.0), Length::Pct(50.0));
        let m = transform_with_origin(rot_90, origin, (100.0, 80.0));
        // Apply to the resolved origin (50,40): should fix the point.
        let (ox, oy) = (50.0, 40.0);
        let x = m[0] * ox + m[1] * oy + m[2];
        let y = m[3] * ox + m[4] * oy + m[5];
        assert!((x - ox).abs() < 1e-6, "x: {x}");
        assert!((y - oy).abs() < 1e-6, "y: {y}");
    }

    #[test]
    fn layout_unit_snap_rounds_to_one_sixty_fourth_px() {
        // 0.5 px is on the grid; stays itself.
        assert!((snap_layout_unit(0.5) - 0.5).abs() < 1e-12);
        // 0.123 px → closest multiple of 1/64 = 8/64 = 0.125.
        assert!((snap_layout_unit(0.123) - 0.125).abs() < 1e-12);
    }
}
