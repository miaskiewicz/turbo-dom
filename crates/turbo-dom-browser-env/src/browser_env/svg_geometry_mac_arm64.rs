//! Geometry certified only against the macOS ARM64 Chrome control.
//! The parent selects this implementation with the same platform predicate as
//! the former fail-closed runtime guards. Other targets compile the None stubs.
use super::svg_geometry::conic_path_measure;
use kurbo::Point;

// Convert bounded endpoint arcs to float cubic controls for path measurement.
// The construction follows the SVG endpoint-to-center geometry.
pub(super) fn measurement_arc(
    start: Point,
    end: Point,
    rx: f32,
    ry: f32,
    degrees: f32,
    large: bool,
    sweep: bool,
) -> Option<Vec<[Point; 3]>> {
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
pub(super) fn arc_box(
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
    if start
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

// Bounded SVG oval measurement. Subdivide four rational quadratic pieces
// against a half-unit midpoint error, as in the pinned Skia contour model:
// https://skia.googlesource.com/skia/+/3279352fdf1fbbd01a6dd024a52d3f178a6d5f07/src/core/SkContourMeasure.cpp
pub(super) fn oval_measure(geometry: [f64; 4], target: f64) -> Option<(f32, [f32; 2])> {
    if !target.is_finite() {
        return None;
    }
    let [authored_cx, authored_cy, rx, ry] = geometry.map(|v| v as f32);
    if [authored_cx, authored_cy, rx, ry]
        .iter()
        .any(|v| !v.is_finite() || v.abs() > 100.0)
        || rx < 0.0001
        || ry < 0.0001
    {
        return None;
    }
    let left = authored_cx - rx;
    let right = authored_cx + rx;
    let top = authored_cy - ry;
    let bottom = authored_cy + ry;
    let cx = (left + right) * 0.5;
    let cy = (top + bottom) * 0.5;
    if [left, right, top, bottom]
        .iter()
        .any(|v| !v.is_finite() || v.abs() > 100.0)
        || left >= right
        || top >= bottom
    {
        return None;
    }
    let pts = [
        [right, cy],
        [cx, bottom],
        [left, cy],
        [cx, top],
        [right, cy],
    ];
    let controls = [[right, bottom], [left, bottom], [left, top], [right, top]];
    let segments = [
        (pts[0], controls[0], pts[1], true),
        (pts[1], controls[1], pts[2], true),
        (pts[2], controls[2], pts[3], true),
        (pts[3], controls[3], pts[4], true),
    ];
    conic_path_measure(&segments, target)
}

pub(super) fn rounded_rect_measure(source: &str, target: f64) -> Option<(f32, [f32; 2])> {
    use svgtypes::PathSegment::*;
    if !target.is_finite() {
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
