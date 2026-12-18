//! Preserve the existing fail-closed result on targets without numeric proof.
use kurbo::Point;

pub(super) fn measurement_arc(
    _start: Point,
    _end: Point,
    _rx: f32,
    _ry: f32,
    _degrees: f32,
    _large: bool,
    _sweep: bool,
) -> Option<Vec<[Point; 3]>> {
    None
}

pub(super) fn arc_box(
    _start: [f32; 2],
    _end: [f32; 2],
    _rx: f32,
    _ry: f32,
    _degrees: f32,
    _large: bool,
    _sweep: bool,
) -> Option<[f32; 4]> {
    None
}

pub(super) fn oval_measure(_geometry: [f64; 4], _target: f64) -> Option<(f32, [f32; 2])> {
    None
}

pub(super) fn rounded_rect_measure(_source: &str, _target: f64) -> Option<(f32, [f32; 2])> {
    None
}
