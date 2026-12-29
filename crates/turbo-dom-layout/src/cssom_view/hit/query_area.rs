use crate::layout_snapshot::Rect;

/// Overflow clips intersect the CSS hit query, rather than its origin alone.
/// The query occupies one CSS pixel from a point floored to a 1/64 CSS-pixel
/// layout unit. Project both shapes: inverse bounding boxes lose corner misses.
pub(super) fn intersects(
    rect: Rect,
    [a, b, c, d, e, f]: [f64; 6],
    translation: [f32; 2],
    point: [f64; 2],
) -> bool {
    let determinant = a * d - b * c;
    if determinant == 0.0 || !determinant.is_finite() || rect.width == 0.0 || rect.height == 0.0 {
        return false;
    }
    let [x, y] = point.map(|value| (value * 64.0).floor() / 64.0 + 0.5);
    let corners = [
        [rect.x, rect.y],
        [rect.x + rect.width, rect.y],
        [rect.x + rect.width, rect.y + rect.height],
        [rect.x, rect.y + rect.height],
    ]
    .map(|[x, y]| {
        let (x, y) = (f64::from(x), f64::from(y));
        [
            a * x + c * y + e - f64::from(translation[0]),
            b * x + d * y + f - f64::from(translation[1]),
        ]
    });
    [[1.0, 0.0], [0.0, 1.0], [-b, a], [-d, c]]
        .into_iter()
        .all(|axis| overlaps(&corners, [x, y], axis))
}

fn overlaps(corners: &[[f64; 2]; 4], center: [f64; 2], [x, y]: [f64; 2]) -> bool {
    let (low, high) = corners
        .iter()
        .map(|point| point[0] * x + point[1] * y)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| {
            (low.min(value), high.max(value))
        });
    let middle = center[0] * x + center[1] * y;
    let radius = (x.abs() + y.abs()) * 0.5;
    low < middle + radius && high > middle - radius
}
