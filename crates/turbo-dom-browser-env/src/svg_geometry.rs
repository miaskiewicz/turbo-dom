//! SVG path queries over real curves. No layout or DOM borrow crosses V8.
use super::*;
use kurbo::{
    BezPath, Cap, Join, ParamCurve, ParamCurveArclen, ParamCurveNearest, PathEl, Point, Shape,
    Stroke, StrokeOpts,
};

fn parse(source: &str) -> BezPath {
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
            let p = Point::new(x, y)
                + if abs {
                    kurbo::Vec2::ZERO
                } else {
                    current.to_vec2()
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
                    current + (current - control)
                } else {
                    current
                };
                next_control = position(x2, y2, abs);
                (PathEl::CurveTo(first, next_control, position(x, y, abs)), 1)
            }
            Quadratic { abs, x1, y1, x, y } => {
                next_control = position(x1, y1, abs);
                (PathEl::QuadTo(next_control, position(x, y, abs)), 2)
            }
            SmoothQuadratic { abs, x, y } => {
                next_control = if previous == 2 {
                    current + (current - control)
                } else {
                    current
                };
                (PathEl::QuadTo(next_control, position(x, y, abs)), 2)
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

struct Query<'a> {
    op: i32,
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
    let path = parse(&source);
    let point = Point::new(x, y);
    match op {
        0 => vec![path.perimeter(1e-6)],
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
