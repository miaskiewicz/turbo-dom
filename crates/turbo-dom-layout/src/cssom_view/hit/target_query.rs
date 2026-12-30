//! Chrome 158 point hits use local query bounds for a border rectangle.
//! This admission is separate from the common ancestor clipping region.
use crate::layout_snapshot::Rect;

pub(super) fn intersects(
    rect: Rect,
    [a, b, c, d, e, f]: [f64; 6],
    translation: [f32; 2],
    point: [f64; 2],
) -> bool {
    let determinant = a * d - b * c;
    // Both Chrome's Matrix44 and AxisTransform2d require a normal float determinant.
    if !(determinant as f32).is_normal() {
        return false;
    }
    let mapped = super::query_area::square(point).map(|[x, y]| {
        let x = x + f64::from(translation[0]) - e;
        let y = y + f64::from(translation[1]) - f;
        [
            float_coordinate((d * x - c * y) / determinant - f64::from(rect.x)),
            float_coordinate((-b * x + a * y) / determinant - f64::from(rect.y)),
        ]
    });
    let [x, y] = [0, 1].map(|axis| enclosing(mapped.map(|point| point[axis])));
    rect.width > 0.0
        && rect.height > 0.0
        && x[0] < f64::from(rect.width)
        && x[1] > 0.0
        && y[0] < f64::from(rect.height)
        && y[1] > 0.0
}

fn float_coordinate(value: f64) -> f32 {
    // gfx::ClampFloatGeometry prevents non-finite FloatPoint coordinates.
    const LIMIT: f32 = (f32::MAX as f64 / 1_000_000.0) as f32;
    if value.is_nan() {
        0.0
    } else {
        value.clamp(-f64::from(LIMIT), f64::from(LIMIT)) as f32
    }
}

fn enclosing(values: [f32; 4]) -> [f64; 2] {
    let (low, high) = values
        .into_iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), value| {
            (low.min(value), high.max(value))
        });
    // QuadF::BoundingBox stores a float extent; RectF::right adds it back.
    let high = low + (high - low);
    // PhysicalRect::EnclosingRect stores both offset and extent in signed
    // 26.6 LayoutUnits. Saturation of the extent matters for near-singular maps.
    let start = (low * 64.0).floor() as i32;
    let end = (high * 64.0).ceil() as i32;
    let size = end.saturating_sub(start);
    [
        f64::from(start) / 64.0,
        f64::from(start.saturating_add(size)) / 64.0,
    ]
}
