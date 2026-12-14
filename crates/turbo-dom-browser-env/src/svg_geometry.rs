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

fn parse(source: &str) -> BezPath {
    parse_with_float_inputs(source, false)
}

fn parse_with_float_inputs(source: &str, float_inputs: bool) -> BezPath {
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
                if float_inputs {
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
                if float_inputs {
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
                    arc.to_cubic_beziers((rx.abs().max(ry.abs()) * 1e-5).max(0.1), |a, b, p| {
                        path.curve_to(a, b, p)
                    });
                    current = target;
                    previous = 0;
                    continue;
                }
                (PathEl::LineTo(target), 0)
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
    path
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

// A bounded adaptive control-polygon estimate for absolute cubic paths.
// This uses float coordinates and accumulation to match the browser controls.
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
        [b[0] + offset * angle.cos(), b[1] + offset * angle.sin()]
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
fn normalize_cubic_decimals(source: &str) -> Option<String> {
    if source.len() > 1_000_000 {
        return None;
    }
    let input = source.as_bytes();
    let mut output = String::with_capacity(input.len());
    let mut i = 0;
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
            i += 1;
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
        if output.len() > 2_000_000 {
            return None;
        }
    }
    Some(output)
}

fn certified_cubic(source: &str, path: &BezPath) -> bool {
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
            ClosePath { .. } => true,
            _ => false,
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
            PathEl::QuadTo(_, _) => false,
        })
}

struct Query<'a> {
    op: i32,
    is_path: bool,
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
    let width = f64::from(width as f32).max(0.0).min(f64::from(f32::MAX));
    let candidate = if is_path && (op == 0 || op == 1) {
        normalize_cubic_decimals(source).and_then(|normalized| {
            let path = parse_with_float_inputs(&normalized, true);
            certified_cubic(&normalized, &path).then_some(path)
        })
    } else {
        None
    };
    let use_cubic = candidate.is_some();
    let path = candidate.unwrap_or_else(|| parse(source));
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
            let bounds = path.bounding_box();
            vec![bounds.x0, bounds.y0, bounds.width(), bounds.height()]
        }
        5 => {
            let mut bounds = path.segments().next().map(|_| path.bounding_box());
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
                |bounds| vec![bounds.x0, bounds.y0, bounds.width(), bounds.height(), 1.0],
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
