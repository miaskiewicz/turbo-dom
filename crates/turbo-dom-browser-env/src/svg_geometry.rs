//! SVG path queries over real curves. No layout or DOM borrow crosses V8.
use super::*;
use kurbo::{
    BezPath, Cap, Join, ParamCurve, ParamCurveArclen, ParamCurveNearest, PathEl, Point, Shape,
    Stroke, StrokeOpts,
};

fn reflect_f32(center: Point, control: Point) -> Point {
    Point::new(
        f64::from(2.0_f32 * center.x as f32 - control.x as f32),
        f64::from(2.0_f32 * center.y as f32 - control.y as f32),
    )
}
fn quadratic_as_cubic(start: Point, control: Point, end: Point) -> PathEl {
    fn blend(a: Point, b: Point) -> Point {
        Point::new(
            f64::from((a.x as f32 + 2.0_f32 * b.x as f32) * (1.0_f32 / 3.0)),
            f64::from((a.y as f32 + 2.0_f32 * b.y as f32) * (1.0_f32 / 3.0)),
        )
    }
    PathEl::CurveTo(blend(start, control), blend(end, control), end)
}

// Convert bounded endpoint arcs to float cubic controls for path measurement.
// The construction follows the SVG endpoint-to-center geometry.
fn measurement_arc(
    start: Point,
    end: Point,
    rx: f32,
    ry: f32,
    degrees: f32,
    large: bool,
    sweep: bool,
) -> Option<Vec<[Point; 3]>> {
    // The verified arc trig behavior is specific to the macOS ARM64 control.
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return None;
    }
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 || start == end {
        return Some(Vec::new());
    }
    let angle = f64::from(degrees) * (std::f64::consts::PI / 180.0);
    let (sin, cos) = angle.sin_cos();
    let half_x = (start.x as f32 - end.x as f32) * 0.5;
    let half_y = (start.y as f32 - end.y as f32) * 0.5;
    let local_x = (cos * f64::from(half_x) + sin * f64::from(half_y)) as f32;
    let local_y = (-sin * f64::from(half_x) + cos * f64::from(half_y)) as f32;
    let denominator_x = rx * rx;
    let denominator_y = ry * ry;
    if denominator_x == 0.0 || denominator_y == 0.0 {
        return Some(Vec::new());
    }
    let correction = (local_x * local_x) / denominator_x + (local_y * local_y) / denominator_y;
    if !correction.is_finite() {
        return Some(Vec::new());
    }
    if correction > 1.0 {
        let factor = correction.sqrt();
        rx *= factor;
        ry *= factor;
    }
    if !rx.is_finite() || !ry.is_finite() {
        return Some(Vec::new());
    }
    let inverse_x = 1.0_f32 / rx;
    let inverse_y = 1.0_f32 / ry;
    if !inverse_x.is_finite() || !inverse_y.is_finite() {
        return Some(Vec::new());
    }
    let to_unit = |p: Point| -> [f32; 2] {
        [
            ((cos * f64::from(inverse_x)) * p.x + (sin * f64::from(inverse_x)) * p.y) as f32,
            ((-sin * f64::from(inverse_y)) * p.x + (cos * f64::from(inverse_y)) * p.y) as f32,
        ]
    };
    let a = to_unit(start);
    let b = to_unit(end);
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let span = f64::from(dx) * f64::from(dx) + f64::from(dy) * f64::from(dy);
    if span == 0.0 || !span.is_finite() {
        return Some(Vec::new());
    }
    let mut offset = (1.0_f64 / span - 0.25).max(0.0).sqrt() as f32;
    if large == sweep {
        offset = -offset;
    }
    let center = [
        (a[0] + b[0]) * 0.5 - dy * offset,
        (a[1] + b[1]) * 0.5 + dx * offset,
    ];
    #[cfg(target_vendor = "apple")]
    let angle_of = |x: f32, y: f32| f64::from(y).atan2(f64::from(x)) as f32;
    #[cfg(not(target_vendor = "apple"))]
    let angle_of = |x: f32, y: f32| y.atan2(x);
    let first = angle_of(a[0] - center[0], a[1] - center[1]);
    let last = angle_of(b[0] - center[0], b[1] - center[1]);
    let mut rotation = last - first;
    if rotation < 0.0 && sweep {
        rotation += std::f32::consts::TAU;
    } else if rotation > 0.0 && !sweep {
        rotation -= std::f32::consts::TAU;
    }
    let count = (rotation.abs() / (std::f32::consts::FRAC_PI_2 + 0.001)).ceil() as usize;
    if count == 0 || count > 4 {
        return None;
    }
    let from_unit = |p: [f32; 2]| -> Point {
        Point::new(
            f64::from(
                (cos * f64::from(rx) * f64::from(p[0]) - sin * f64::from(ry) * f64::from(p[1]))
                    as f32,
            ),
            f64::from(
                (sin * f64::from(rx) * f64::from(p[0]) + cos * f64::from(ry) * f64::from(p[1]))
                    as f32,
            ),
        )
    };
    let mut result = Vec::with_capacity(count);
    for i in 0..count {
        let a = first + (i as f32) * rotation / (count as f32);
        let b = first + ((i + 1) as f32) * rotation / (count as f32);
        let tangent = (4.0_f32 / 3.0) * (0.25 * (b - a)).tan();
        if !tangent.is_finite() {
            return None;
        }
        let (sa, ca) = (f64::from(a).sin() as f32, f64::from(a).cos() as f32);
        let (sb, cb) = (f64::from(b).sin() as f32, f64::from(b).cos() as f32);
        let control_a = [
            (ca - tangent * sa) + center[0],
            (sa + tangent * ca) + center[1],
        ];
        let tip = [cb + center[0], sb + center[1]];
        let control_b = [tip[0] + tangent * sb, tip[1] - tangent * cb];
        let curves = [from_unit(control_a), from_unit(control_b), from_unit(tip)];
        if curves.iter().any(|p| !p.is_finite()) {
            return None;
        }
        result.push(curves);
    }
    Some(result)
}

// Arc bounds use rational quadratic segments with bounded f32 arithmetic.
// This follows the SVG endpoint-to-center construction and the pinned Skia
// tight-bounds model; see SkPathBuilder.cpp and SkGeometry.cpp at
// https://skia.googlesource.com/skia/+/3279352fdf1fbbd01a6dd024a52d3f178a6d5f07/
fn arc_box(
    start: [f32; 2],
    end: [f32; 2],
    mut rx: f32,
    mut ry: f32,
    degrees: f32,
    large: bool,
    sweep: bool,
) -> Option<[f32; 4]> {
    rx = rx.abs();
    ry = ry.abs();
    if !cfg!(all(target_os = "macos", target_arch = "aarch64"))
        || start
            .iter()
            .chain(end.iter())
            .any(|x| !x.is_finite() || x.abs() > 100.0)
        || !degrees.is_finite()
        || degrees.abs() > 720.0
        || !rx.is_finite()
        || !ry.is_finite()
        || !(0.00009..=101.0).contains(&rx)
        || !(0.00009..=101.0).contains(&ry)
    {
        return None;
    }
    let separation = (start[0] - end[0]).hypot(start[1] - end[1]);
    if !separation.is_finite() || separation < 0.001 {
        return None;
    }
    let theta = (degrees * (std::f32::consts::PI / 180.0)) as f64;
    let snap = |v: f32| if v.abs() < 1.0 / 65536.0 { 0.0 } else { v };
    let sn = snap(theta.sin() as f32);
    let cs = snap(theta.cos() as f32);
    let hx = (start[0] - end[0]) * 0.5;
    let hy = (start[1] - end[1]) * 0.5;
    let px = cs * hx + sn * hy;
    let py = -sn * hx + cs * hy;
    let correction = (px * px) / (rx * rx) + (py * py) / (ry * ry);
    if !correction.is_finite() {
        return None;
    }
    if correction > 1.0 {
        let t = correction.sqrt();
        rx *= t;
        ry *= t;
    }
    let invx = 1.0 / rx;
    let invy = 1.0 / ry;
    let (a, b) = (
        [
            cs * invx * start[0] + sn * invx * start[1],
            -sn * invy * start[0] + cs * invy * start[1],
        ],
        [
            cs * invx * end[0] + sn * invx * end[1],
            -sn * invy * end[0] + cs * invy * end[1],
        ],
    );
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let distance = dx * dx + dy * dy;
    if distance == 0.0 || !distance.is_finite() {
        return None;
    }
    let mut factor = (1.0 / distance - 0.25).max(0.0).sqrt();
    if large == sweep {
        factor = -factor;
    }
    let center = [
        (a[0] + b[0]) * 0.5 - dy * factor,
        (a[1] + b[1]) * 0.5 + dx * factor,
    ];
    let first = ((a[1] - center[1]) as f64).atan2((a[0] - center[0]) as f64) as f32;
    let last = ((b[1] - center[1]) as f64).atan2((b[0] - center[0]) as f64) as f32;
    let mut arc = last - first;
    if arc < 0.0 && sweep {
        arc += std::f32::consts::TAU
    } else if arc > 0.0 && !sweep {
        arc -= std::f32::consts::TAU
    }
    if !arc.is_finite() || arc.abs() < 0.00001 {
        return None;
    }
    let count = (arc.abs() / (2.0 * std::f32::consts::PI / 3.0)).ceil() as usize;
    if count == 0 || count > 3 {
        return None;
    }
    let delta = arc / count as f32;
    let t = (delta * 0.5).tan();
    let w = (0.5 + (delta as f64).cos() as f32 * 0.5).sqrt();
    if !t.is_finite() || !w.is_finite() || w <= 0.0 || center.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let map = |p: [f32; 2]| -> [f32; 2] {
        [
            cs * rx * p[0] - sn * ry * p[1],
            sn * rx * p[0] + cs * ry * p[1],
        ]
    };
    let mut low = start;
    let mut high = start;
    let mut current = start;
    let mut angle = first;
    for i in 0..count {
        let next = angle + delta;
        let s = snap((next as f64).sin() as f32);
        let c = snap((next as f64).cos() as f32);
        let tip = [c + center[0], s + center[1]];
        let control = map([tip[0] + t * s, tip[1] - t * c]);
        let finish = if i + 1 == count { end } else { map(tip) };
        if control.iter().chain(finish.iter()).any(|v| !v.is_finite()) {
            return None;
        }
        let mut roots = Vec::new();
        for axis in 0..2 {
            let p20 = finish[axis] - current[axis];
            let p10 = control[axis] - current[axis];
            let qa = w * p20 - p20;
            let qb = p20 - 2.0 * (w * p10);
            let qc = w * p10;
            if qa == 0.0 {
                if qb != 0.0 {
                    let r = -qc / qb;
                    if r > 0.0 && r < 1.0 {
                        roots.push(r);
                    }
                }
            } else {
                let disc = (qb as f64) * (qb as f64) - 4.0 * (qa as f64) * (qc as f64);
                if disc >= 0.0 {
                    let rt = disc.sqrt() as f32;
                    let q = if qb < 0.0 {
                        -(qb - rt) * 0.5
                    } else {
                        -(qb + rt) * 0.5
                    };
                    for r in [q / qa, qc / q] {
                        if r > 0.0 && r < 1.0 {
                            roots.push(r);
                        }
                    }
                }
            }
        }
        for p in [current, finish] {
            for k in 0..2 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        for r in roots {
            let denom_b = 2.0 * (w - 1.0);
            let den = ((-denom_b * r + denom_b) * r) + 1.0;
            for k in 0..2 {
                let p1w = control[k] * w;
                let a = finish[k] - 2.0 * p1w + current[k];
                let b = 2.0 * (p1w - current[k]);
                let x = ((a * r + b) * r + current[k]) / den;
                if !x.is_finite() {
                    return None;
                }
                low[k] = low[k].min(x);
                high[k] = high[k].max(x);
            }
        }
        current = finish;
        angle = next;
    }
    let bounds = [low[0], low[1], high[0], high[1]];
    if bounds.iter().any(|v| !v.is_finite() || v.abs() > 2048.0) {
        return None;
    }
    Some(bounds)
}

fn parse(source: &str) -> BezPath {
    parse_with_float_inputs(source, false).unwrap_or_default()
}

fn parse_with_float_inputs(source: &str, float_inputs: bool) -> Option<BezPath> {
    parse_with_float_mode(source, float_inputs, true)
}

fn parse_with_float_mode(
    source: &str,
    float_inputs: bool,
    convert_quadratic: bool,
) -> Option<BezPath> {
    parse_with_arc_bounds(source, float_inputs, convert_quadratic, None)
}

fn parse_with_arc_bounds(
    source: &str,
    float_inputs: bool,
    convert_quadratic: bool,
    mut arc_bounds: Option<&mut Vec<(usize, kurbo::Rect)>>,
) -> Option<BezPath> {
    use svgtypes::PathSegment::*;
    let mut path = BezPath::new();
    let mut current = Point::ZERO;
    let mut start = Point::ZERO;
    let mut control = Point::ZERO;
    let mut previous = 0;
    // Use the nonrecursive parser. The simplifying iterator recursively skips
    // repeated closes and can overflow the native stack on authored input.
    for segment in svgtypes::PathParser::from(source) {
        let Ok(segment) = segment else { break };
        let position = |x: f64, y: f64, abs| {
            let (x, y) = if float_inputs {
                (f64::from(x as f32), f64::from(y as f32))
            } else {
                (x, y)
            };
            let p = if abs && float_inputs {
                Point::new(x, y)
            } else {
                Point::new(x, y)
                    + if abs {
                        kurbo::Vec2::ZERO
                    } else {
                        current.to_vec2()
                    }
            };
            Point::new(f64::from(p.x as f32), f64::from(p.y as f32))
        };
        let mut next_control = current;
        let (element, kind) = match segment {
            MoveTo { abs, x, y } => (PathEl::MoveTo(position(x, y, abs)), 0),
            LineTo { abs, x, y } => (PathEl::LineTo(position(x, y, abs)), 0),
            HorizontalLineTo { abs, x } => (
                PathEl::LineTo(position(x, if abs { current.y } else { 0.0 }, abs)),
                0,
            ),
            VerticalLineTo { abs, y } => (
                PathEl::LineTo(position(if abs { current.x } else { 0.0 }, y, abs)),
                0,
            ),
            CurveTo {
                abs,
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                next_control = position(x2, y2, abs);
                (
                    PathEl::CurveTo(position(x1, y1, abs), next_control, position(x, y, abs)),
                    1,
                )
            }
            SmoothCurveTo { abs, x2, y2, x, y } => {
                let first = if previous == 1 {
                    if float_inputs {
                        reflect_f32(current, control)
                    } else {
                        current + (current - control)
                    }
                } else {
                    current
                };
                next_control = position(x2, y2, abs);
                (PathEl::CurveTo(first, next_control, position(x, y, abs)), 1)
            }
            Quadratic { abs, x1, y1, x, y } => {
                next_control = position(x1, y1, abs);
                let end = position(x, y, abs);
                if float_inputs && convert_quadratic {
                    (quadratic_as_cubic(current, next_control, end), 2)
                } else {
                    (PathEl::QuadTo(next_control, end), 2)
                }
            }
            SmoothQuadratic { abs, x, y } => {
                next_control = if previous == 2 {
                    if float_inputs {
                        reflect_f32(current, control)
                    } else {
                        current + (current - control)
                    }
                } else {
                    current
                };
                let end = position(x, y, abs);
                if float_inputs && convert_quadratic {
                    (quadratic_as_cubic(current, next_control, end), 2)
                } else {
                    (PathEl::QuadTo(next_control, end), 2)
                }
            }
            EllipticalArc {
                abs,
                rx,
                ry,
                x_axis_rotation,
                large_arc,
                sweep,
                x,
                y,
            } => {
                let target = position(x, y, abs);
                if float_inputs && (rx as f32 == 0.0 || ry as f32 == 0.0 || current == target) {
                    (PathEl::LineTo(target), 0)
                } else if float_inputs && arc_bounds.is_some() {
                    let b = arc_box(
                        [current.x as f32, current.y as f32],
                        [target.x as f32, target.y as f32],
                        rx as f32,
                        ry as f32,
                        x_axis_rotation as f32,
                        large_arc,
                        sweep,
                    )?;
                    arc_bounds.as_deref_mut()?.push((
                        path.elements().len(),
                        kurbo::Rect::new(
                            f64::from(b[0]),
                            f64::from(b[1]),
                            f64::from(b[2]),
                            f64::from(b[3]),
                        ),
                    ));
                    (PathEl::LineTo(target), 0)
                } else if float_inputs {
                    let curves = measurement_arc(
                        current,
                        target,
                        rx as f32,
                        ry as f32,
                        x_axis_rotation as f32,
                        large_arc,
                        sweep,
                    )?;
                    for [a, b, p] in curves {
                        path.curve_to(a, b, p);
                    }
                    current = target;
                    previous = 0;
                    continue;
                } else {
                    let radii = kurbo::Vec2::new(f64::from(rx as f32), f64::from(ry as f32));
                    let rotation = f64::from(x_axis_rotation as f32);
                    if !target.is_finite() || !radii.is_finite() || !rotation.is_finite() {
                        break;
                    }
                    let arc = kurbo::SvgArc {
                        from: current,
                        to: target,
                        radii,
                        x_rotation: rotation.to_radians(),
                        large_arc,
                        sweep,
                    };
                    if let Some(arc) = kurbo::Arc::from_svg_arc(&arc) {
                        // Relative tolerance bounds subdivision even at huge radii.
                        arc.to_cubic_beziers(
                            (rx.abs().max(ry.abs()) * 1e-5).max(0.1),
                            |a, b, p| path.curve_to(a, b, p),
                        );
                        current = target;
                        previous = 0;
                        continue;
                    }
                    (PathEl::LineTo(target), 0)
                }
            }
            ClosePath { .. } => (PathEl::ClosePath, 0),
        };
        if !element.is_finite() {
            break;
        }
        if let PathEl::MoveTo(point) = element {
            start = point;
        }
        current = match element {
            PathEl::MoveTo(p)
            | PathEl::LineTo(p)
            | PathEl::QuadTo(_, p)
            | PathEl::CurveTo(_, _, p) => p,
            PathEl::ClosePath => start,
        };
        control = next_control;
        previous = kind;
        path.push(element);
    }
    Some(path)
}

/// Decode the CSS `d: path("...")` string using CSS Syntax, including CSS
/// escapes. Invalid values and the CSS initial value have no path.
fn css_path(source: &str) -> Option<String> {
    use cssparser::{Parser, ParserInput, Token};
    let mut input = ParserInput::new(source);
    let mut parser = Parser::new(&mut input);
    match parser.next().ok()? {
        Token::Function(name) if name.eq_ignore_ascii_case("path") => {}
        _ => return None,
    }
    let decoded: Result<String, cssparser::ParseError<'_, ()>> =
        parser.parse_nested_block(|nested| {
            let value = nested.expect_string_cloned()?.to_string();
            nested.expect_exhausted()?;
            Ok(value)
        });
    let value = decoded.ok()?;
    parser.expect_exhausted().ok()?;
    Some(value)
}

fn closed(path: &BezPath) -> BezPath {
    let mut result = BezPath::new();
    for element in path.iter() {
        if matches!(element, PathEl::MoveTo(_)) && !result.is_empty() {
            result.close_path();
        }
        result.push(element);
    }
    if !result.is_empty() {
        result.close_path();
    }
    result
}

fn on_edge(path: &BezPath, point: Point) -> bool {
    path.segments()
        .any(|segment| segment.nearest(point, 1e-7).distance_sq <= 1e-12)
}

// Traverse normalized paths with bounded float control-polygon subdivision.
fn cubic_path_walk(path: &BezPath, target: Option<f32>) -> Option<(f32, Option<[f32; 2]>)> {
    use kurbo::PathSeg;
    fn point(p: Point) -> [f32; 2] {
        [p.x as f32, p.y as f32]
    }
    fn mid(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
        [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
    }
    fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
        (b[0] - a[0]).hypot(b[1] - a[1])
    }
    fn backtrack(a: [f32; 2], b: [f32; 2], offset: f32) -> [f32; 2] {
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        #[cfg(target_vendor = "apple")]
        let angle = (f64::from(dy).atan2(f64::from(dx))) as f32;
        #[cfg(not(target_vendor = "apple"))]
        let angle = dy.atan2(dx);
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        let (sin, cos) = (f64::from(angle).sin() as f32, f64::from(angle).cos() as f32);
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        let (sin, cos) = (angle.sin(), angle.cos());
        [b[0] + offset * cos, b[1] + offset * sin]
    }
    if target == Some(0.0) {
        if let Some(PathEl::MoveTo(start)) = path.iter().next() {
            return Some((0.0, Some(backtrack([0.0, 0.0], point(start), 0.0))));
        }
    }
    let mut total = 0.0_f32;
    let mut work = 0_usize;
    let mut last = None;
    for segment in path.segments() {
        match segment {
            PathSeg::Line(line) => {
                let a = point(line.p0);
                let b = point(line.p1);
                total += distance(a, b);
                last = Some(b);
                if let Some(t) = target {
                    if total >= t {
                        return Some((total, Some(backtrack(a, b, t - total))));
                    }
                }
            }
            PathSeg::Cubic(curve) => {
                let points = [
                    point(curve.p0),
                    point(curve.p1),
                    point(curve.p2),
                    point(curve.p3),
                ];
                let scale = points
                    .iter()
                    .map(|p| f64::from(p[0]) * f64::from(p[0]) + f64::from(p[1]) * f64::from(p[1]))
                    .sum::<f64>()
                    / 16.0;
                last = Some(points[3]);
                if scale < 1e-16 {
                    continue;
                }
                let mut pending = vec![(points, 0_u8)];
                let mut length = 0.0_f32;
                while let Some((p, depth)) = pending.pop() {
                    work += 1;
                    if work > 1_000_000 {
                        return None;
                    }
                    let polygon =
                        distance(p[0], p[1]) + distance(p[1], p[2]) + distance(p[2], p[3]);
                    let discrepancy = f64::from(polygon - distance(p[0], p[3]));
                    if discrepancy * discrepancy / scale > 1e-16 && depth < 20 {
                        let a = mid(p[0], p[1]);
                        let b = mid(p[1], p[2]);
                        let c = mid(p[2], p[3]);
                        let d = mid(a, b);
                        let e = mid(b, c);
                        let middle = mid(d, e);
                        pending.push(([middle, e, c, p[3]], depth + 1));
                        pending.push(([p[0], a, d, middle], depth + 1));
                    } else {
                        length += polygon;
                        if let Some(t) = target {
                            if total + length > t {
                                return Some((
                                    total + length,
                                    Some(backtrack(p[0], p[3], t - (total + length))),
                                ));
                            }
                        }
                    }
                }
                total += length;
                if let Some(t) = target {
                    if total >= t {
                        return Some((total, last));
                    }
                }
            }
            PathSeg::Quad(_) => return None,
        }
    }
    Some((total, last))
}

fn cubic_path_length(path: &BezPath) -> Option<f32> {
    cubic_path_walk(path, None).map(|(length, _)| length)
}

// Parse bounded decimal inputs with float arithmetic before path normalization.
// Unsupported syntax stays on the existing parser.
fn normalize_path_numbers(source: &str) -> Option<String> {
    if source.len() > 1_000_000 {
        return None;
    }
    // Validate original syntax before adding separators, especially arc flags.
    if svgtypes::PathParser::from(source).any(|segment| segment.is_err()) {
        return None;
    }
    let input = source.as_bytes();
    let mut output = String::with_capacity(input.len());
    let mut i = 0;
    let mut command = 0_u8;
    let mut slot = 0_usize;
    while i < input.len() {
        let b = input[i];
        if matches!(
            b,
            b'M' | b'm'
                | b'L'
                | b'l'
                | b'H'
                | b'h'
                | b'V'
                | b'v'
                | b'C'
                | b'c'
                | b'S'
                | b's'
                | b'Q'
                | b'q'
                | b'T'
                | b't'
                | b'A'
                | b'a'
                | b'Z'
                | b'z'
                | b','
                | b' '
                | b'\t'
                | b'\r'
                | b'\n'
                | b'\x0c'
        ) {
            output.push(b as char);
            if output.len() > 2_000_000 {
                return None;
            }
            if b.is_ascii_alphabetic() {
                command = b.to_ascii_uppercase();
                slot = 0;
            }
            i += 1;
            continue;
        }
        let parameters = match command {
            b'M' | b'L' | b'T' => 2,
            b'H' | b'V' => 1,
            b'C' => 6,
            b'S' | b'Q' => 4,
            b'A' => 7,
            _ => return None,
        };
        if command == b'A' && (slot == 3 || slot == 4) {
            if b != b'0' && b != b'1' {
                return None;
            }
            output.push(b as char);
            output.push(' ');
            i += 1;
            slot = (slot + 1) % parameters;
            if output.len() > 2_000_000 {
                return None;
            }
            continue;
        }
        let negative = b == b'-';
        if b == b'+' || b == b'-' {
            i += 1;
        }
        let mut whole = 0_f32;
        let mut digits = 0_usize;
        while i < input.len() && input[i].is_ascii_digit() {
            whole = whole * 10.0 + f32::from(input[i] - b'0');
            i += 1;
            digits += 1;
            if !whole.is_finite() || whole > 100_000.0 {
                return None;
            }
        }
        let mut fraction = 0_f32;
        if i < input.len() && input[i] == b'.' {
            i += 1;
            let start = i;
            let mut place = 0.1_f32;
            while i < input.len() && input[i].is_ascii_digit() {
                fraction += f32::from(input[i] - b'0') * place;
                place *= 0.1_f32;
                i += 1;
            }
            if i == start {
                return None;
            }
            digits += i - start;
        }
        if digits == 0 {
            return None;
        }
        let mut number = if negative {
            -(whole + fraction)
        } else {
            whole + fraction
        };
        if i < input.len() && matches!(input[i], b'e' | b'E') {
            i += 1;
            let negative_exp = i < input.len() && input[i] == b'-';
            if i < input.len() && matches!(input[i], b'+' | b'-') {
                i += 1;
            }
            let start = i;
            let mut exponent = 0_i32;
            while i < input.len() && input[i].is_ascii_digit() {
                exponent = exponent
                    .saturating_mul(10)
                    .saturating_add(i32::from(input[i] - b'0'));
                if exponent > 100 {
                    return None;
                }
                i += 1;
            }
            if i == start {
                return None;
            }
            if negative_exp {
                exponent = -exponent;
            }
            number *= 10_f64.powi(exponent) as f32;
        }
        if !number.is_finite() || number.abs() > 100_000.0 {
            return None;
        }
        output.push_str(&number.to_string());
        output.push(' ');
        slot = (slot + 1) % parameters;
        if output.len() > 2_000_000 {
            return None;
        }
    }
    Some(output)
}

fn certified_path_curves(source: &str, path: &BezPath, allow_quadratic: bool) -> bool {
    use svgtypes::PathSegment::*;
    fn safe(values: &[f64]) -> bool {
        values.iter().all(|v| v.is_finite() && v.abs() <= 100_000.0)
    }
    let mut has_cubic = false;
    for segment in svgtypes::PathParser::from(source) {
        let Ok(segment) = segment else { return false };
        let valid = match segment {
            MoveTo { x, y, .. } | LineTo { x, y, .. } => safe(&[x, y]),
            HorizontalLineTo { x, .. } => safe(&[x]),
            VerticalLineTo { y, .. } => safe(&[y]),
            CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
                ..
            } => {
                has_cubic = true;
                safe(&[x1, y1, x2, y2, x, y])
            }
            SmoothCurveTo { x2, y2, x, y, .. } => {
                has_cubic = true;
                safe(&[x2, y2, x, y])
            }
            Quadratic { x1, y1, x, y, .. } => {
                has_cubic = true;
                safe(&[x1, y1, x, y])
            }
            SmoothQuadratic { x, y, .. } => {
                has_cubic = true;
                safe(&[x, y])
            }
            EllipticalArc {
                rx,
                ry,
                x_axis_rotation,
                x,
                y,
                ..
            } => {
                has_cubic = true;
                safe(&[rx, ry, x_axis_rotation, x, y])
            }
            ClosePath { .. } => true,
        };
        if !valid {
            return false;
        }
    }
    has_cubic
        && path.iter().all(|element| match element {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => safe(&[p.x, p.y]),
            PathEl::CurveTo(a, b, c) => safe(&[a.x, a.y, b.x, b.y, c.x, c.y]),
            PathEl::ClosePath => true,
            PathEl::QuadTo(a, b) => allow_quadratic && safe(&[a.x, a.y, b.x, b.y]),
        })
}

fn enclosing_extent(low: f32, high: f32) -> f32 {
    let size = high - low;
    if size.abs() < f32::MIN_POSITIVE {
        return 0.0;
    }
    if low + size != high && size.is_finite() && size < f32::MAX {
        f32::from_bits(size.to_bits() + 1)
    } else {
        size
    }
}

// Float extrema mirror the pinned Skia tight-bounds behavior.
// See https://skia.googlesource.com/skia/+/3279352fdf1fbbd01a6dd024a52d3f178a6d5f07/src/core/SkGeometry.cpp
fn float_cubic_bounds(start: Point, first: Point, second: Point, end: Point) -> kurbo::Rect {
    let p = [
        [start.x as f32, start.y as f32],
        [first.x as f32, first.y as f32],
        [second.x as f32, second.y as f32],
        [end.x as f32, end.y as f32],
    ];
    let mut low = [p[0][0].min(p[3][0]), p[0][1].min(p[3][1])];
    let mut high = [p[0][0].max(p[3][0]), p[0][1].max(p[3][1])];
    for axis in 0..2 {
        let (a, b, c, d) = (p[0][axis], p[1][axis], p[2][axis], p[3][axis]);
        let qa = d - a + 3.0 * (b - c);
        let qb = 2.0 * (a - b - b + c);
        let qc = b - a;
        let mut roots = [f32::NAN; 2];
        if qa == 0.0 {
            if qb != 0.0 {
                roots[0] = -qc / qb;
            }
        } else {
            let disc = f64::from(qb) * f64::from(qb) - 4.0 * f64::from(qa) * f64::from(qc);
            if disc >= 0.0 {
                let root = disc.sqrt() as f32;
                let q = if qb < 0.0 {
                    -(qb - root) * 0.5
                } else {
                    -(qb + root) * 0.5
                };
                roots[0] = q / qa;
                roots[1] = qc / q;
            }
        }
        for t in roots {
            if !(t > 0.0 && t < 1.0) {
                continue;
            }
            for k in 0..2 {
                let (a, b, c, d) = (p[0][k], p[1][k], p[2][k], p[3][k]);
                let ca = d + 3.0 * (b - c) - a;
                let cb = 3.0 * (c - 2.0 * b + a);
                let cc = 3.0 * (b - a);
                let value = ((ca * t + cb) * t + cc) * t + a;
                low[k] = low[k].min(value);
                high[k] = high[k].max(value);
            }
        }
    }
    kurbo::Rect::new(
        f64::from(low[0]),
        f64::from(low[1]),
        f64::from(high[0]),
        f64::from(high[1]),
    )
}

fn float_quad_bounds(start: Point, control: Point, end: Point) -> kurbo::Rect {
    let p = [
        [start.x as f32, start.y as f32],
        [control.x as f32, control.y as f32],
        [end.x as f32, end.y as f32],
    ];
    let mut low = [p[0][0].min(p[2][0]), p[0][1].min(p[2][1])];
    let mut high = [p[0][0].max(p[2][0]), p[0][1].max(p[2][1])];
    for axis in 0..2 {
        let (a, b, c) = (p[0][axis], p[1][axis], p[2][axis]);
        let numerator = a - b;
        let denominator = (a - b) + (c - b);
        if denominator == 0.0 {
            continue;
        }
        let t = numerator / denominator;
        if !(t > 0.0 && t < 1.0) {
            continue;
        }
        for k in 0..2 {
            let (a, b, c) = (p[0][k], p[1][k], p[2][k]);
            let ca = c - 2.0 * b + a;
            let cb = 2.0 * (b - a);
            let value = (ca * t + cb) * t + a;
            low[k] = low[k].min(value);
            high[k] = high[k].max(value);
        }
    }
    kurbo::Rect::new(
        f64::from(low[0]),
        f64::from(low[1]),
        f64::from(high[0]),
        f64::from(high[1]),
    )
}

#[cfg(test)]
fn float_curve_bounds(path: &BezPath) -> Option<kurbo::Rect> {
    float_curve_bounds_with_arcs(path, &[])
}

fn float_curve_bounds_with_arcs(
    path: &BezPath,
    arc_bounds: &[(usize, kurbo::Rect)],
) -> Option<kurbo::Rect> {
    let mut elements = path.iter().enumerate();
    let (_, PathEl::MoveTo(mut start)) = elements.next()? else {
        return None;
    };
    let mut current = start;
    let mut bounds = kurbo::Rect::from_points(start, start);
    let mut drawn = false;
    let mut contour_drawn = false;
    let mut arc_index = 0;
    for (index, element) in elements {
        let (mut piece, end) = match element {
            PathEl::MoveTo(point) => {
                if !drawn {
                    bounds = kurbo::Rect::from_points(point, point);
                }
                start = point;
                current = point;
                contour_drawn = false;
                continue;
            }
            PathEl::LineTo(end) => (kurbo::Rect::from_points(current, end), end),
            PathEl::QuadTo(control, end) => (float_quad_bounds(current, control, end), end),
            PathEl::CurveTo(first, second, end) => {
                (float_cubic_bounds(current, first, second, end), end)
            }
            PathEl::ClosePath => (kurbo::Rect::from_points(current, start), start),
        };
        if let Some((arc_position, arc_box)) = arc_bounds.get(arc_index) {
            if *arc_position == index {
                piece = *arc_box;
                arc_index += 1;
            }
        }
        bounds = kurbo::Rect::new(
            bounds.x0.min(piece.x0),
            bounds.y0.min(piece.y0),
            bounds.x1.max(piece.x1),
            bounds.y1.max(piece.y1),
        );
        current = end;
        drawn = true;
        contour_drawn = true;
    }
    if drawn && !contour_drawn {
        bounds = bounds.union_pt(current);
    }
    drawn.then_some(bounds)
}

// Bounded SVG oval measurement. Subdivide four rational quadratic pieces
// against a half-unit midpoint error, as in the pinned Skia contour model:
// https://skia.googlesource.com/skia/+/3279352fdf1fbbd01a6dd024a52d3f178a6d5f07/src/core/SkContourMeasure.cpp
fn oval_measure(source: &str, target: f64) -> Option<(f32, [f32; 2])> {
    use svgtypes::PathSegment::*;
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return None;
    }
    let mut it = svgtypes::PathParser::from(source);
    let MoveTo { abs: true, x, y } = it.next()?.ok()? else {
        return None;
    };
    let EllipticalArc {
        abs: true,
        rx,
        ry,
        x_axis_rotation: 0.0,
        large_arc: false,
        sweep: true,
        x: opposite,
        y: opposite_y,
    } = it.next()?.ok()?
    else {
        return None;
    };
    let EllipticalArc {
        abs: true,
        rx: rx2,
        ry: ry2,
        x_axis_rotation: 0.0,
        large_arc: false,
        sweep: true,
        x: end,
        y: end_y,
    } = it.next()?.ok()?
    else {
        return None;
    };
    if !matches!(it.next()?.ok()?, ClosePath { .. }) || it.next().is_some() {
        return None;
    }
    let (x, y, opposite, opposite_y, end, end_y, rx, ry, rx2, ry2) = (
        x as f32,
        y as f32,
        opposite as f32,
        opposite_y as f32,
        end as f32,
        end_y as f32,
        rx as f32,
        ry as f32,
        rx2 as f32,
        ry2 as f32,
    );
    if !target.is_finite()
        || rx <= 0.0
        || ry <= 0.0
        || rx > 100.0
        || ry > 100.0
        || rx != rx2
        || ry != ry2
        || y != opposite_y
        || x != end
        || y != end_y
    {
        return None;
    }
    let cx = (x + opposite) * 0.5;
    if [cx, y, rx, ry, x, opposite]
        .iter()
        .any(|v| !v.is_finite() || v.abs() > 100.0 || (v * 64.0).fract() != 0.0)
        || x - cx != rx
        || cx - opposite != rx
    {
        return None;
    }
    let cy = y;
    let pts = [
        [cx + rx, cy],
        [cx, cy + ry],
        [cx - rx, cy],
        [cx, cy - ry],
        [cx + rx, cy],
    ];
    let controls = [
        [cx + rx, cy + ry],
        [cx - rx, cy + ry],
        [cx - rx, cy - ry],
        [cx + rx, cy - ry],
    ];
    let segments = [
        (pts[0], controls[0], pts[1], true),
        (pts[1], controls[1], pts[2], true),
        (pts[2], controls[2], pts[3], true),
        (pts[3], controls[3], pts[4], true),
    ];
    conic_path_measure(&segments, target)
}

type ShapeSegment = ([f32; 2], [f32; 2], [f32; 2], bool);
fn conic_path_measure(segments: &[ShapeSegment], target: f64) -> Option<(f32, [f32; 2])> {
    let weight = std::f32::consts::FRAC_1_SQRT_2;
    let eval = |curve: usize, t: f32| {
        if !segments[curve].3 {
            return [
                segments[curve].0[0] + (segments[curve].2[0] - segments[curve].0[0]) * t,
                segments[curve].0[1] + (segments[curve].2[1] - segments[curve].0[1]) * t,
            ];
        }
        let d = 2.0 * (weight - 1.0);
        let denominator = (-d * t + d) * t + 1.0;
        let mut p = [0.0; 2];
        for k in 0..2 {
            let p0 = segments[curve].0[k];
            let p1 = segments[curve].1[k] * weight;
            let p2 = segments[curve].2[k];
            let a = p2 - 2.0 * p1 + p0;
            let b = 2.0 * (p1 - p0);
            p[k] = ((a * t + b) * t + p0) / denominator;
        }
        p
    };
    #[derive(Clone, Copy)]
    struct Leaf {
        curve: usize,
        t0: f32,
        t1: f32,
        d0: f32,
        d1: f32,
    }
    let mut leaves = Vec::new();
    let mut length = 0.0_f32;
    const MAX: u32 = 0x3fffffff;
    for curve in 0..segments.len() {
        let mut stack = vec![(0u32, MAX, segments[curve].0, segments[curve].2, 0u8)];
        while let Some((lo, hi, a, b, depth)) = stack.pop() {
            let mid = (lo + hi) >> 1;
            let t = mid as f32 / (MAX as f32);
            let p = eval(curve, t);
            if p.iter().any(|v| !v.is_finite()) {
                return None;
            }
            let delta = (p[0] - (a[0] + b[0]) * 0.5)
                .abs()
                .max((p[1] - (a[1] + b[1]) * 0.5).abs());
            if segments[curve].3 && depth < 8 && hi - lo > 1024 && delta > 0.5 {
                stack.push((mid, hi, p, b, depth + 1));
                stack.push((lo, mid, a, p, depth + 1));
            } else {
                let dx = a[0] - b[0];
                let dy = a[1] - b[1];
                let d = (dx * dx + dy * dy).sqrt();
                let next = length + d;
                if next > length {
                    leaves.push(Leaf {
                        curve,
                        t0: lo as f32 / (MAX as f32),
                        t1: hi as f32 / (MAX as f32),
                        d0: length,
                        d1: next,
                    });
                    length = next;
                }
            }
        }
    }
    let target = (target as f32).max(0.0).min(length);
    let leaf = leaves.iter().find(|leaf| leaf.d1 >= target)?;
    let t = leaf.t0 + (leaf.t1 - leaf.t0) * (target - leaf.d0) / (leaf.d1 - leaf.d0);
    let p = eval(leaf.curve, t);
    Some((length, p))
}

fn rounded_rect_measure(source: &str, target: f64) -> Option<(f32, [f32; 2])> {
    use svgtypes::PathSegment::*;
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) || !target.is_finite() {
        return None;
    }
    let mut it = svgtypes::PathParser::from(source);
    let MoveTo {
        abs: true,
        x: start_x,
        y: top,
    } = it.next()?.ok()?
    else {
        return None;
    };
    let HorizontalLineTo {
        abs: true,
        x: top_right,
    } = it.next()?.ok()?
    else {
        return None;
    };
    let EllipticalArc {
        abs: true,
        rx,
        ry,
        x_axis_rotation: 0.0,
        large_arc: false,
        sweep: true,
        x: right,
        y: right_top,
    } = it.next()?.ok()?
    else {
        return None;
    };
    let VerticalLineTo {
        abs: true,
        y: right_bottom,
    } = it.next()?.ok()?
    else {
        return None;
    };
    let EllipticalArc {
        abs: true,
        rx: rx2,
        ry: ry2,
        x_axis_rotation: 0.0,
        large_arc: false,
        sweep: true,
        x: bottom_right,
        y: bottom,
    } = it.next()?.ok()?
    else {
        return None;
    };
    let HorizontalLineTo {
        abs: true,
        x: bottom_left,
    } = it.next()?.ok()?
    else {
        return None;
    };
    let EllipticalArc {
        abs: true,
        rx: rx3,
        ry: ry3,
        x_axis_rotation: 0.0,
        large_arc: false,
        sweep: true,
        x: left,
        y: left_bottom,
    } = it.next()?.ok()?
    else {
        return None;
    };
    let VerticalLineTo {
        abs: true,
        y: left_top,
    } = it.next()?.ok()?
    else {
        return None;
    };
    let EllipticalArc {
        abs: true,
        rx: rx4,
        ry: ry4,
        x_axis_rotation: 0.0,
        large_arc: false,
        sweep: true,
        x: end_x,
        y: end_y,
    } = it.next()?.ok()?
    else {
        return None;
    };
    if !matches!(it.next()?.ok()?, ClosePath { .. }) || it.next().is_some() {
        return None;
    }
    let [start_x, top, top_right, rx, ry, right, right_top, right_bottom, bottom_right, bottom, bottom_left, left, left_bottom, left_top, end_x, end_y, rx2, ry2, rx3, ry3, rx4, ry4] =
        [
            start_x,
            top,
            top_right,
            rx,
            ry,
            right,
            right_top,
            right_bottom,
            bottom_right,
            bottom,
            bottom_left,
            left,
            left_bottom,
            left_top,
            end_x,
            end_y,
            rx2,
            ry2,
            rx3,
            ry3,
            rx4,
            ry4,
        ]
        .map(|v| v as f32);
    let values = [
        start_x,
        top,
        top_right,
        rx,
        ry,
        right,
        right_top,
        right_bottom,
        bottom_right,
        bottom,
        bottom_left,
        left,
        left_bottom,
        left_top,
        end_x,
        end_y,
        rx2,
        ry2,
        rx3,
        ry3,
        rx4,
        ry4,
    ];
    if values
        .iter()
        .any(|v| !v.is_finite() || v.abs() > 100.0 || (v * 64.0).fract() != 0.0)
        || rx <= 0.0
        || ry <= 0.0
        || rx != rx2
        || rx != rx3
        || rx != rx4
        || ry != ry2
        || ry != ry3
        || ry != ry4
        || right - left < 2.0 * rx
        || bottom - top < 2.0 * ry
        || start_x != left + rx
        || top_right != right - rx
        || right_top != top + ry
        || right_bottom != bottom - ry
        || bottom_right != right - rx
        || bottom_left != left + rx
        || left_bottom != bottom - ry
        || left_top != top + ry
        || end_x != start_x
        || end_y != top
    {
        return None;
    }
    let p0 = [start_x, top];
    let p1 = [top_right, top];
    let p2 = [right, right_top];
    let p3 = [right, right_bottom];
    let p4 = [bottom_right, bottom];
    let p5 = [bottom_left, bottom];
    let p6 = [left, left_bottom];
    let p7 = [left, left_top];
    let segments = [
        (p0, p1, p1, false),
        (p1, [right, top], p2, true),
        (p2, p3, p3, false),
        (p3, [right, bottom], p4, true),
        (p4, p5, p5, false),
        (p5, [left, bottom], p6, true),
        (p6, p7, p7, false),
        (p7, [left, top], p0, true),
    ];
    conic_path_measure(&segments, target)
}

struct Query<'a> {
    op: i32,
    is_path: bool,
    is_oval: bool,
    is_rounded: bool,
    x: f64,
    y: f64,
    width: f64,
    evenodd: bool,
    cap: &'a str,
    join: &'a str,
    miter: f64,
    dashes: &'a str,
    offset: f64,
    path_length: f64,
}
fn measure(source: &str, query: Query<'_>) -> Vec<f64> {
    if source.len() > 1_000_000 {
        return vec![-1.0];
    }
    let Query {
        op,
        is_path,
        is_oval,
        is_rounded,
        x,
        y,
        width,
        evenodd,
        cap,
        join,
        miter,
        dashes,
        offset,
        path_length,
    } = query;
    if cfg!(all(target_os = "macos", target_arch = "aarch64"))
        && is_path
        && (op == 0 || op == 1 || op == 4 || op == 5)
        && source.bytes().any(|b| b == b'A' || b == b'a')
    {
        let mut arcs = 0_usize;
        for item in svgtypes::PathParser::from(source) {
            match item {
                Ok(svgtypes::PathSegment::EllipticalArc { .. }) => {
                    arcs += 1;
                    if arcs > 4096 {
                        return vec![-1.0];
                    }
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
    }
    if (is_oval || is_rounded) && (op == 0 || op == 1) {
        let result = if is_oval {
            oval_measure(source, x)
        } else {
            rounded_rect_measure(source, x)
        };
        if let Some((length, point)) = result {
            return if op == 0 {
                vec![f64::from(length)]
            } else {
                vec![f64::from(point[0]), f64::from(point[1])]
            };
        }
    }
    let width = f64::from(width as f32).max(0.0).min(f64::from(f32::MAX));
    let has_arc = source.bytes().any(|b| b == b'A' || b == b'a');
    let measurement = op == 0 || op == 1;
    let bounding = op == 4 || op == 5;
    let candidate = if is_path
        && (measurement || bounding)
        && (!has_arc || cfg!(all(target_os = "macos", target_arch = "aarch64")))
    {
        normalize_path_numbers(source).and_then(|normalized| {
            let mut arc_boxes = Vec::new();
            let path = parse_with_arc_bounds(
                &normalized,
                true,
                measurement,
                if bounding && has_arc {
                    Some(&mut arc_boxes)
                } else {
                    None
                },
            )?;
            (certified_path_curves(&normalized, &path, bounding)
                && (!bounding || float_curve_bounds_with_arcs(&path, &arc_boxes).is_some()))
            .then_some((path, arc_boxes))
        })
    } else {
        None
    };
    let use_cubic = candidate.is_some();
    let (path, arc_boxes) = candidate.unwrap_or_else(|| (parse(source), Vec::new()));
    let point = Point::new(x, y);
    match op {
        0 if use_cubic => {
            cubic_path_length(&path).map_or_else(|| vec![-1.0], |length| vec![f64::from(length)])
        }
        0 => vec![path.perimeter(1e-6)],
        1 if use_cubic => {
            let Some(length) = cubic_path_length(&path) else {
                return vec![-1.0];
            };
            let target = (x as f32).max(0.0).min(length);
            match cubic_path_walk(&path, Some(target)) {
                Some((_, Some(p))) => vec![f64::from(p[0]), f64::from(p[1])],
                Some((_, None)) => Vec::new(),
                None => vec![-1.0],
            }
        }
        1 => {
            let mut distance = x.max(0.0).min(path.perimeter(1e-6));
            let mut result = None;
            for segment in path.segments() {
                let length = segment.arclen(1e-6);
                result = Some(segment.end());
                if length == 0.0 {
                    if distance == 0.0 {
                        result = Some(segment.start());
                        break;
                    }
                    continue;
                }
                if distance <= length {
                    result = Some(segment.eval(segment.inv_arclen(distance, 1e-6)));
                    break;
                }
                distance -= length;
            }
            result.map_or_else(Vec::new, |p| vec![p.x, p.y])
        }
        2 => {
            let fill = closed(&path);
            let winding = fill.winding(point);
            let inside = if evenodd {
                winding % 2 != 0
            } else {
                winding != 0
            };
            vec![f64::from(inside || on_edge(&path, point))]
        }
        4 => {
            let bounds = if use_cubic {
                float_curve_bounds_with_arcs(&path, &arc_boxes).unwrap()
            } else {
                path.bounding_box()
            };
            if use_cubic {
                vec![
                    bounds.x0,
                    bounds.y0,
                    f64::from(enclosing_extent(bounds.x0 as f32, bounds.x1 as f32)),
                    f64::from(enclosing_extent(bounds.y0 as f32, bounds.y1 as f32)),
                ]
            } else {
                vec![bounds.x0, bounds.y0, bounds.width(), bounds.height()]
            }
        }
        5 => {
            let mut bounds = path.segments().next().map(|_| {
                if use_cubic {
                    float_curve_bounds_with_arcs(&path, &arc_boxes).unwrap()
                } else {
                    path.bounding_box()
                }
            });
            let mut start = None;
            let mut last_move = None;
            let mut has_draw = false;
            for element in path.iter() {
                match element {
                    PathEl::MoveTo(point) => {
                        start = Some(point);
                        last_move = Some(point);
                    }
                    PathEl::LineTo(_) | PathEl::QuadTo(_, _) | PathEl::CurveTo(_, _, _) => {
                        has_draw = true
                    }
                    PathEl::ClosePath => {
                        if let Some(point) = start {
                            bounds = Some(bounds.map_or_else(
                                || kurbo::Rect::from_points(point, point),
                                |box_| box_.union_pt(point),
                            ));
                        }
                    }
                }
            }
            if !has_draw {
                if let Some(point) = last_move {
                    bounds = Some(bounds.map_or_else(
                        || kurbo::Rect::from_points(point, point),
                        |box_| box_.union_pt(point),
                    ));
                }
            }
            bounds.map_or_else(
                || vec![0.0, 0.0, 0.0, 0.0, 0.0],
                |bounds| {
                    if use_cubic {
                        vec![
                            bounds.x0,
                            bounds.y0,
                            f64::from(enclosing_extent(bounds.x0 as f32, bounds.x1 as f32)),
                            f64::from(enclosing_extent(bounds.y0 as f32, bounds.y1 as f32)),
                            1.0,
                        ]
                    } else {
                        vec![bounds.x0, bounds.y0, bounds.width(), bounds.height(), 1.0]
                    }
                },
            )
        }
        _ if width <= 0.0 => vec![f64::from(on_edge(&path, point))],
        _ => {
            let cap = match cap {
                "round" => Cap::Round,
                "square" => Cap::Square,
                _ => Cap::Butt,
            };
            let join = match join {
                "round" => Join::Round,
                "bevel" => Join::Bevel,
                _ => Join::Miter,
            };
            let mut style = Stroke {
                width,
                start_cap: cap,
                end_cap: cap,
                join,
                miter_limit: miter.max(1.0).min(f64::from(f32::MAX)),
                dash_offset: f64::from(offset as f32)
                    .max(-f64::from(f32::MAX))
                    .min(f64::from(f32::MAX)),
                ..Stroke::default()
            };
            style.dash_pattern = svgtypes::NumberListParser::from(dashes)
                .filter_map(Result::ok)
                .map(|value| f64::from(value as f32))
                .collect();
            if style
                .dash_pattern
                .iter()
                .any(|value| !value.is_finite() || *value < 0.0)
                || !style.dash_pattern.iter().any(|value| *value > 0.0)
            {
                style.dash_pattern.clear();
            }
            if !style.dash_pattern.is_empty() && path_length >= 0.0 {
                if path_length == 0.0 {
                    style.dash_pattern.clear();
                } else {
                    let scale = path.perimeter(1e-6) / path_length;
                    if !scale.is_finite() {
                        return vec![-1.0];
                    }
                    if scale == 0.0 {
                        style.dash_pattern.clear();
                    }
                    for dash in &mut style.dash_pattern {
                        *dash *= scale;
                        if !dash.is_finite() || *dash > f64::from(f32::MAX) {
                            return vec![-1.0];
                        }
                    }
                    style.dash_offset *= scale;
                    if !style.dash_offset.is_finite()
                        || style.dash_offset.abs() > f64::from(f32::MAX)
                    {
                        return vec![-1.0];
                    }
                }
            }
            if style.dash_pattern.len() % 2 == 1 {
                let copy = style.dash_pattern.clone();
                style.dash_pattern.extend(copy);
            }
            let period: f64 = style.dash_pattern.iter().sum();
            if period > 0.0 && path.perimeter(1e-6) / period > 100_000.0 {
                return vec![-1.0];
            }
            let bounds = path.control_box();
            let tolerance = (bounds.width().max(bounds.height()).max(width) * 1e-6).max(1e-4);
            let outline = kurbo::stroke(path.iter(), &style, &StrokeOpts::default(), tolerance);
            let mut flat = BezPath::new();
            kurbo::flatten(outline.iter(), tolerance, |element| flat.push(element));
            vec![f64::from(
                flat.winding(point) != 0 || on_edge(&outline, point),
            )]
        }
    }
}

pub(super) fn query(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    // The callback is captured and removed before guest execution. All callers
    // pass primitive strings/numbers, after Web IDL conversion and brand checks.
    let text = |index| {
        v8::Local::<v8::String>::try_from(args.get(index))
            .unwrap()
            .to_rust_string_lossy(scope)
    };
    let source = text(0);
    let cap = text(6);
    let join = text(7);
    let dashes = text(9);
    let op = args.get(1).int32_value(scope).unwrap();
    let x = args.get(2).number_value(scope).unwrap();
    let y = args.get(3).number_value(scope).unwrap();
    let width = args.get(4).number_value(scope).unwrap();
    let evenodd = args.get(5).is_true();
    let miter = args.get(8).number_value(scope).unwrap();
    let offset = args.get(10).number_value(scope).unwrap();
    let path_length = args.get(11).number_value(scope).unwrap();
    let css_source = args.get(12).is_true();
    // Check the encoded input before decoding to keep CSS inputs within the
    // same work budget as attribute paths.
    let decoded =
        (css_source && source.len() <= 1_000_000).then(|| css_path(&source).unwrap_or_default());
    let values = measure(
        decoded.as_deref().unwrap_or(&source),
        Query {
            op,
            is_path: args.get(13).is_true(),
            is_oval: args.get(14).is_true(),
            is_rounded: args.get(15).is_true(),
            x,
            y,
            width,
            evenodd,
            cap: &cap,
            join: &join,
            miter,
            dashes: &dashes,
            offset,
            path_length,
        },
    );
    let result = v8::Array::new(scope, values.len() as i32);
    for (index, value) in values.into_iter().enumerate() {
        let value = v8::Number::new(scope, value);
        // Create an own element without invoking a guest Array.prototype setter.
        let key = v8::String::new(scope, &index.to_string()).unwrap();
        result.create_data_property(scope, key.into(), value.into());
    }
    rv.set(result.into());
}

/// Find the viewport host in the node's current document realm, not the realm
/// of a borrowed SVGGeometryElement method. Adoption can change that realm.
fn viewport_provider<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    if scope.is_execution_terminating() {
        return;
    }
    let Ok(node) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    if !node_has_window_owner(scope, node) {
        return;
    }
    let _dom = DomScope::for_object(scope, node);
    let Some(root) = with_tree(Tree::root) else {
        return;
    };
    let document = wrap(scope, root);
    let Some(context) = document.get_creation_context(scope) else {
        return;
    };
    let Some(namespace) = crate_surface::engine_namespace_of(scope, context.global(scope)) else {
        return;
    };
    let Some(name) = v8::String::new(scope, "layoutUsedSize") else {
        return;
    };
    let Some(descriptor) = namespace.get_own_property_descriptor(scope, name.into()) else {
        return;
    };
    let Ok(descriptor) = v8::Local::<v8::Object>::try_from(descriptor) else {
        return;
    };
    let Some(value) = v8::String::new(scope, "value") else {
        return;
    };
    if descriptor.has_own_property(scope, value.into()) != Some(true) {
        return;
    }
    if let Some(provider) = descriptor.get(scope, value.into()) {
        if provider.is_function() {
            rv.set(provider);
        }
    }
}

fn screen_ctm_provider<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    if scope.is_execution_terminating() {
        return;
    }
    let Ok(node) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    if !node_has_window_owner(scope, node) {
        return;
    }
    let _dom = DomScope::for_object(scope, node);
    let Some(root) = with_tree(Tree::root) else {
        return;
    };
    let document = wrap(scope, root);
    let Some(context) = document.get_creation_context(scope) else {
        return;
    };
    let Some(namespace) = crate_surface::engine_namespace_of(scope, context.global(scope)) else {
        return;
    };
    let Some(name) = v8::String::new(scope, "layoutSVGScreenCTM") else {
        return;
    };
    let Some(descriptor) = namespace.get_own_property_descriptor(scope, name.into()) else {
        return;
    };
    let Ok(descriptor) = v8::Local::<v8::Object>::try_from(descriptor) else {
        return;
    };
    let Some(value) = v8::String::new(scope, "value") else {
        return;
    };
    if descriptor.has_own_property(scope, value.into()) != Some(true) {
        return;
    }
    if let Some(provider) = descriptor.get(scope, value.into()) {
        if provider.is_function() {
            rv.set(provider);
        }
    }
}

fn text_geometry_provider<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    if scope.is_execution_terminating() {
        return;
    }
    let Ok(node) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    if !node_has_window_owner(scope, node) {
        return;
    }
    let _dom = DomScope::for_object(scope, node);
    let Some(root) = with_tree(Tree::root) else {
        return;
    };
    let document = wrap(scope, root);
    let Some(context) = document.get_creation_context(scope) else {
        return;
    };
    let Some(namespace) = crate_surface::engine_namespace_of(scope, context.global(scope)) else {
        return;
    };
    let Some(name) = v8::String::new(scope, "layoutSVGTextQuery") else {
        return;
    };
    let Some(descriptor) = namespace.get_own_property_descriptor(scope, name.into()) else {
        return;
    };
    let Ok(descriptor) = v8::Local::<v8::Object>::try_from(descriptor) else {
        return;
    };
    let Some(value) = v8::String::new(scope, "value") else {
        return;
    };
    if descriptor.has_own_property(scope, value.into()) != Some(true) {
        return;
    }
    if let Some(provider) = descriptor.get(scope, value.into()) {
        if provider.is_function() {
            rv.set(provider);
        }
    }
}

fn transform_matrix(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    use svgtypes::TransformListToken::*;
    let Ok(value) = v8::Local::<v8::String>::try_from(args.get(0)) else {
        return;
    };
    if value.length() > 1_000_000 {
        return;
    }
    let source = value.to_rust_string_lossy(scope);
    if source.len() > 1_000_000 {
        return;
    }
    let attribute = args.get(1).is_true();
    if attribute
        && source
            .trim_end_matches([' ', '\t', '\n', '\r', '\u{c}'])
            .ends_with(',')
    {
        return;
    }
    if attribute
        && source
            .as_bytes()
            .windows(3)
            .any(|w| w[0].is_ascii_digit() && w[1] == b'.' && !w[2].is_ascii_digit())
    {
        return;
    }
    let number = |n: f64| if attribute { f64::from(n as f32) } else { n };
    let mut matrix = kurbo::Affine::IDENTITY;
    for (count, item) in svgtypes::TransformListParser::from(source.as_str()).enumerate() {
        if count >= 4096 {
            return;
        }
        let Ok(item) = item else { return };
        let next = match item {
            Matrix { a, b, c, d, e, f } => kurbo::Affine::new([
                number(a),
                number(b),
                number(c),
                number(d),
                number(e),
                number(f),
            ]),
            Translate { tx, ty } => kurbo::Affine::translate((number(tx), number(ty))),
            Scale { sx, sy } => kurbo::Affine::scale_non_uniform(number(sx), number(sy)),
            Rotate { angle } => kurbo::Affine::rotate(number(angle).to_radians()),
            SkewX { angle } => {
                kurbo::Affine::new([1.0, 0.0, number(angle).to_radians().tan(), 1.0, 0.0, 0.0])
            }
            SkewY { angle } => {
                kurbo::Affine::new([1.0, number(angle).to_radians().tan(), 0.0, 1.0, 0.0, 0.0])
            }
        };
        matrix *= next;
    }
    let values = matrix.as_coeffs();
    if values.iter().any(|v| !v.is_finite()) {
        return;
    }
    let result = v8::Array::new(scope, 6);
    for (index, value) in values.into_iter().enumerate() {
        let value = v8::Number::new(scope, value);
        let key = v8::String::new(scope, &index.to_string()).unwrap();
        result.create_data_property(scope, key.into(), value.into());
    }
    rv.set(result.into());
}

pub(super) fn install(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "__svgGeometryNative", query);
    bind_method(scope, global, "__svgTransformNative", transform_matrix);
    bind_method(
        scope,
        global,
        "__svgTextGeometryProviderNative",
        text_geometry_provider,
    );
    bind_method(
        scope,
        global,
        "__svgScreenCTMProviderNative",
        screen_ctm_provider,
    );
    bind_method(
        scope,
        global,
        "__svgViewportProviderNative",
        viewport_provider,
    );
    run_js(scope, include_str!("svg_geometry.js"));
}

#[cfg(test)]
#[path = "svg_geometry_tests.rs"]
mod tests;
