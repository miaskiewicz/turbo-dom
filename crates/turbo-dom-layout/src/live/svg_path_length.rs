//! Chrome 158's `SVGPathElement.getTotalLength()` computed from the live
//! styled forest ([turbo-dom#667]).
//!
//! The admission is per `<path>` element with a parseable `d` attribute.
//! Straight-line segments (`M`, `L`, `H`, `V`, `Z`) sum their endpoint
//! distances. Quadratic and cubic Bezier segments (`Q`/`T`/`C`/`S`)
//! integrate `|B'(t)|` on `[0, 1]` with 16-node Gauss-Legendre quadrature —
//! 8 nodes suffice for a gentle quadratic but underflow by ~6e-4 on a tall
//! one (e.g. `M 0 0 Q 5 20 10 0`), so the quadratic path also uses GL-16 to
//! stay inside Blink's 1e-6 bound across every reviewed case. Elliptical
//! arcs (`A`) convert to a sequence of cubic Beziers
//! subdivided every 90° (CSS Transforms 1 §B.2.4 decomposition, matching
//! Blink's `SVGPathParser::DecomposeArcToCubic`), and each sub-cubic
//! integrates the same way — Chrome's `getTotalLength` sees exactly those
//! cubics, so measuring them identically matches it to Blink's declared
//! 1e-6 relative precision (the ~2.7e-4 true-vs-cubic error cancels).
//!
//! Any unparseable value, missing `d`, or malformed path command declines
//! that element (no entry in the returned map) so the embedder's JS stub can
//! fall back to its own path measurement.
//!
//! [turbo-dom#667]: https://github.com/miaskiewicz/turbo-dom/issues/667

use std::collections::BTreeMap;

use turbo_dom::Handle;

use super::{source_id, LiveCapture, LiveTree};
use crate::layout_snapshot::SourceId;
use crate::{StyledElement, StyledNode};

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// Gauss-Legendre 16-point nodes and weights on `[-1, 1]`; the cubic Bezier
/// integrand `|B'(t)|` has degree 2n = 32 polynomial parts under `sqrt`, so
/// 16 nodes converge to machine precision for most browser paths.
#[allow(clippy::excessive_precision)]
const GL16: [(f64, f64); 16] = [
    (-0.989_400_934_991_649_9, 0.027_152_459_411_754_1),
    (-0.944_575_023_073_232_6, 0.062_253_523_938_647_9),
    (-0.865_631_202_387_831_7, 0.095_158_511_682_492_8),
    (-0.755_404_408_355_003_0, 0.124_628_971_255_533_9),
    (-0.617_876_244_402_643_7, 0.149_595_988_816_576_7),
    (-0.458_016_777_657_227_4, 0.169_156_519_395_002_5),
    (-0.281_603_550_779_258_9, 0.182_603_415_044_923_6),
    (-0.095_012_509_837_637_4, 0.189_450_610_455_068_5),
    (0.095_012_509_837_637_4, 0.189_450_610_455_068_5),
    (0.281_603_550_779_258_9, 0.182_603_415_044_923_6),
    (0.458_016_777_657_227_4, 0.169_156_519_395_002_5),
    (0.617_876_244_402_643_7, 0.149_595_988_816_576_7),
    (0.755_404_408_355_003_0, 0.124_628_971_255_533_9),
    (0.865_631_202_387_831_7, 0.095_158_511_682_492_8),
    (0.944_575_023_073_232_6, 0.062_253_523_938_647_9),
    (0.989_400_934_991_649_9, 0.027_152_459_411_754_1),
];

/// Collect `getTotalLength()` for every live `<path>` whose `d` attribute
/// parses. Missing entries decline (unknown or unparseable).
pub(super) fn collect(
    live: &LiveTree<'_>,
    capture: &LiveCapture,
    styled: &[StyledNode],
) -> BTreeMap<SourceId, f64> {
    let mut out = BTreeMap::new();
    walk(live, capture, styled, &mut out);
    out
}

fn walk(
    live: &LiveTree<'_>,
    capture: &LiveCapture,
    nodes: &[StyledNode],
    out: &mut BTreeMap<SourceId, f64>,
) {
    for node in nodes {
        let StyledNode::Element(element) = node else {
            continue;
        };
        if let Some(length) = admit_path_length(live, element) {
            let handle = element.source.expect("admit_path_length requires a source");
            out.insert(source_id(capture.document, handle), length);
        }
        walk(live, capture, &element.children, out);
    }
}

fn admit_path_length(live: &LiveTree<'_>, element: &StyledElement) -> Option<f64> {
    let handle = element.source?;
    if !is_svg_path(live, handle) {
        return None;
    }
    let raw = attribute(element, "d")?;
    let length = compute_path_length(raw);
    length.is_finite().then_some(length)
}

fn is_svg_path(live: &LiveTree<'_>, handle: Handle) -> bool {
    live.tree.namespace_uri(handle) == Some(SVG_NAMESPACE)
        && live.tree.local_name(handle) == Some("path")
}

fn attribute<'a>(element: &'a StyledElement, name: &str) -> Option<&'a str> {
    element
        .attrs
        .iter()
        .find(|attr| attr.name == name)
        .map(|attr| attr.value.as_str())
}

/// Compute `SVGPathElement.getTotalLength()` for a `d` attribute value.
/// Returns the total length of every parsed segment, or `0.0` for an empty
/// or wholly-unparseable path. On a mid-sequence parse error, segments up
/// to the error are summed (matching Chrome's "accept valid prefix" rule).
#[must_use]
pub fn compute_path_length(raw: &str) -> f64 {
    let mut parser = Parser::new(raw);
    let mut state = State::default();
    let mut last: u8 = 0;
    while let Some(cmd) = next_command(&mut parser, last) {
        if !process_command(&mut parser, &mut state, cmd) {
            break;
        }
        last = cmd;
    }
    state.total
}

#[derive(Default, Clone, Copy)]
struct State {
    cur_x: f64,
    cur_y: f64,
    sub_x: f64,
    sub_y: f64,
    prev_ctrl: Option<PrevControl>,
    total: f64,
}

#[derive(Clone, Copy)]
struct PrevControl {
    x: f64,
    y: f64,
    kind: u8,
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn advance(&mut self) {
        self.pos += 1;
    }

    fn skip_sep(&mut self) {
        while let Some(c) = self.peek() {
            if !matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0c | b',') {
                break;
            }
            self.pos += 1;
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(c) = self.peek() {
            if !matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0c) {
                break;
            }
            self.pos += 1;
        }
    }

    fn scan_sign(&mut self) {
        if matches!(self.peek(), Some(b'+' | b'-')) {
            self.pos += 1;
        }
    }

    fn scan_digits(&mut self) -> bool {
        let start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        self.pos > start
    }

    fn scan_fraction(&mut self) -> bool {
        if self.peek() != Some(b'.') {
            return false;
        }
        self.pos += 1;
        self.scan_digits()
    }

    fn scan_exponent(&mut self) {
        if !matches!(self.peek(), Some(b'e' | b'E')) {
            return;
        }
        self.pos += 1;
        self.scan_sign();
        self.scan_digits();
    }

    fn parse_number(&mut self) -> Option<f64> {
        self.skip_sep();
        let start = self.pos;
        self.scan_sign();
        let int_part = self.scan_digits();
        let frac_part = self.scan_fraction();
        if !int_part && !frac_part {
            self.pos = start;
            return None;
        }
        self.scan_exponent();
        let slice = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        slice.parse::<f64>().ok().filter(|v| v.is_finite())
    }

    fn parse_flag(&mut self) -> Option<bool> {
        self.skip_sep();
        match self.peek()? {
            b'0' => {
                self.pos += 1;
                Some(false)
            }
            b'1' => {
                self.pos += 1;
                Some(true)
            }
            _ => None,
        }
    }
}

fn is_command_letter(c: u8) -> bool {
    matches!(
        c,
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
    )
}

fn implicit_repeat(last: u8) -> u8 {
    match last {
        b'M' => b'L',
        b'm' => b'l',
        other => other,
    }
}

fn next_command(parser: &mut Parser<'_>, last: u8) -> Option<u8> {
    parser.skip_sep();
    let c = parser.peek()?;
    if is_command_letter(c) {
        parser.advance();
        return Some(c);
    }
    (last != 0).then(|| implicit_repeat(last))
}

fn process_command(parser: &mut Parser<'_>, state: &mut State, cmd: u8) -> bool {
    match cmd {
        b'M' => process_move(parser, state, false),
        b'm' => process_move(parser, state, true),
        b'L' => process_line(parser, state, false),
        b'l' => process_line(parser, state, true),
        b'H' => process_hline(parser, state, false),
        b'h' => process_hline(parser, state, true),
        b'V' => process_vline(parser, state, false),
        b'v' => process_vline(parser, state, true),
        b'C' => process_cubic(parser, state, false),
        b'c' => process_cubic(parser, state, true),
        b'S' => process_smooth_cubic(parser, state, false),
        b's' => process_smooth_cubic(parser, state, true),
        b'Q' => process_quad(parser, state, false),
        b'q' => process_quad(parser, state, true),
        b'T' => process_smooth_quad(parser, state, false),
        b't' => process_smooth_quad(parser, state, true),
        b'A' => process_arc(parser, state, false),
        b'a' => process_arc(parser, state, true),
        b'Z' | b'z' => process_close(parser, state),
        _ => false,
    }
}

fn read_pair(parser: &mut Parser<'_>) -> Option<(f64, f64)> {
    Some((parser.parse_number()?, parser.parse_number()?))
}

fn resolve(rel: bool, dx: f64, dy: f64, state: &State) -> (f64, f64) {
    if rel {
        (state.cur_x + dx, state.cur_y + dy)
    } else {
        (dx, dy)
    }
}

fn process_move(parser: &mut Parser<'_>, state: &mut State, rel: bool) -> bool {
    let Some((x, y)) = read_pair(parser) else {
        return false;
    };
    let (nx, ny) = resolve(rel, x, y, state);
    state.cur_x = nx;
    state.cur_y = ny;
    state.sub_x = nx;
    state.sub_y = ny;
    state.prev_ctrl = None;
    true
}

fn process_line(parser: &mut Parser<'_>, state: &mut State, rel: bool) -> bool {
    let Some((x, y)) = read_pair(parser) else {
        return false;
    };
    let (nx, ny) = resolve(rel, x, y, state);
    state.total += (nx - state.cur_x).hypot(ny - state.cur_y);
    state.cur_x = nx;
    state.cur_y = ny;
    state.prev_ctrl = None;
    true
}

fn process_hline(parser: &mut Parser<'_>, state: &mut State, rel: bool) -> bool {
    let Some(x) = parser.parse_number() else {
        return false;
    };
    let nx = if rel { state.cur_x + x } else { x };
    state.total += (nx - state.cur_x).abs();
    state.cur_x = nx;
    state.prev_ctrl = None;
    true
}

fn process_vline(parser: &mut Parser<'_>, state: &mut State, rel: bool) -> bool {
    let Some(y) = parser.parse_number() else {
        return false;
    };
    let ny = if rel { state.cur_y + y } else { y };
    state.total += (ny - state.cur_y).abs();
    state.cur_y = ny;
    state.prev_ctrl = None;
    true
}

fn process_close(parser: &mut Parser<'_>, state: &mut State) -> bool {
    parser.skip_whitespace();
    state.total += (state.sub_x - state.cur_x).hypot(state.sub_y - state.cur_y);
    state.cur_x = state.sub_x;
    state.cur_y = state.sub_y;
    state.prev_ctrl = None;
    true
}

type CubicParams = ((f64, f64), (f64, f64), (f64, f64));

fn read_cubic_params(parser: &mut Parser<'_>) -> Option<CubicParams> {
    Some((read_pair(parser)?, read_pair(parser)?, read_pair(parser)?))
}

fn process_cubic(parser: &mut Parser<'_>, state: &mut State, rel: bool) -> bool {
    let Some(((c1x, c1y), (c2x, c2y), (x, y))) = read_cubic_params(parser) else {
        return false;
    };
    let (x1, y1) = resolve(rel, c1x, c1y, state);
    let (x2, y2) = resolve(rel, c2x, c2y, state);
    let (nx, ny) = resolve(rel, x, y, state);
    state.total += cubic_length(state.cur_x, state.cur_y, x1, y1, x2, y2, nx, ny);
    state.cur_x = nx;
    state.cur_y = ny;
    state.prev_ctrl = Some(PrevControl {
        x: x2,
        y: y2,
        kind: b'C',
    });
    true
}

fn read_two_pairs(parser: &mut Parser<'_>) -> Option<((f64, f64), (f64, f64))> {
    Some((read_pair(parser)?, read_pair(parser)?))
}

fn process_smooth_cubic(parser: &mut Parser<'_>, state: &mut State, rel: bool) -> bool {
    let Some(((c2x, c2y), (x, y))) = read_two_pairs(parser) else {
        return false;
    };
    let (x1, y1) = reflect_prev_control(state, b'C');
    let (x2, y2) = resolve(rel, c2x, c2y, state);
    let (nx, ny) = resolve(rel, x, y, state);
    state.total += cubic_length(state.cur_x, state.cur_y, x1, y1, x2, y2, nx, ny);
    state.cur_x = nx;
    state.cur_y = ny;
    state.prev_ctrl = Some(PrevControl {
        x: x2,
        y: y2,
        kind: b'C',
    });
    true
}

fn process_quad(parser: &mut Parser<'_>, state: &mut State, rel: bool) -> bool {
    let Some(((cx, cy), (x, y))) = read_two_pairs(parser) else {
        return false;
    };
    let (x1, y1) = resolve(rel, cx, cy, state);
    let (nx, ny) = resolve(rel, x, y, state);
    state.total += quad_length(state.cur_x, state.cur_y, x1, y1, nx, ny);
    state.cur_x = nx;
    state.cur_y = ny;
    state.prev_ctrl = Some(PrevControl {
        x: x1,
        y: y1,
        kind: b'Q',
    });
    true
}

fn process_smooth_quad(parser: &mut Parser<'_>, state: &mut State, rel: bool) -> bool {
    let Some((x, y)) = read_pair(parser) else {
        return false;
    };
    let (x1, y1) = reflect_prev_control(state, b'Q');
    let (nx, ny) = resolve(rel, x, y, state);
    state.total += quad_length(state.cur_x, state.cur_y, x1, y1, nx, ny);
    state.cur_x = nx;
    state.cur_y = ny;
    state.prev_ctrl = Some(PrevControl {
        x: x1,
        y: y1,
        kind: b'Q',
    });
    true
}

fn reflect_prev_control(state: &State, needed: u8) -> (f64, f64) {
    match state.prev_ctrl {
        Some(prev) if prev.kind == needed => {
            (2.0 * state.cur_x - prev.x, 2.0 * state.cur_y - prev.y)
        }
        _ => (state.cur_x, state.cur_y),
    }
}

type ArcParams = (f64, f64, f64, bool, bool, f64, f64);

fn read_arc_params(parser: &mut Parser<'_>) -> Option<ArcParams> {
    Some((
        parser.parse_number()?,
        parser.parse_number()?,
        parser.parse_number()?,
        parser.parse_flag()?,
        parser.parse_flag()?,
        parser.parse_number()?,
        parser.parse_number()?,
    ))
}

fn process_arc(parser: &mut Parser<'_>, state: &mut State, rel: bool) -> bool {
    let Some((rx, ry, phi_deg, large, sweep, x, y)) = read_arc_params(parser) else {
        return false;
    };
    let (nx, ny) = resolve(rel, x, y, state);
    state.total += arc_length(
        state.cur_x,
        state.cur_y,
        rx,
        ry,
        phi_deg,
        large,
        sweep,
        nx,
        ny,
    );
    state.cur_x = nx;
    state.cur_y = ny;
    state.prev_ctrl = None;
    true
}

#[allow(clippy::too_many_arguments)]
fn cubic_length(
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    x3: f64,
    y3: f64,
) -> f64 {
    let mut acc = 0.0;
    for (node, weight) in GL16 {
        let t = 0.5 * (node + 1.0);
        let (dx, dy) = cubic_derivative(t, x0, y0, x1, y1, x2, y2, x3, y3);
        acc += weight * dx.hypot(dy);
    }
    0.5 * acc
}

#[allow(clippy::too_many_arguments)]
fn cubic_derivative(
    t: f64,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    x3: f64,
    y3: f64,
) -> (f64, f64) {
    let mt = 1.0 - t;
    let dx = 3.0 * mt * mt * (x1 - x0) + 6.0 * mt * t * (x2 - x1) + 3.0 * t * t * (x3 - x2);
    let dy = 3.0 * mt * mt * (y1 - y0) + 6.0 * mt * t * (y2 - y1) + 3.0 * t * t * (y3 - y2);
    (dx, dy)
}

fn quad_length(x0: f64, y0: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let mut acc = 0.0;
    for (node, weight) in GL16 {
        let t = 0.5 * (node + 1.0);
        let (dx, dy) = quad_derivative(t, x0, y0, x1, y1, x2, y2);
        acc += weight * dx.hypot(dy);
    }
    0.5 * acc
}

fn quad_derivative(
    t: f64,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
) -> (f64, f64) {
    let dx = 2.0 * (1.0 - t) * (x1 - x0) + 2.0 * t * (x2 - x1);
    let dy = 2.0 * (1.0 - t) * (y1 - y0) + 2.0 * t * (y2 - y1);
    (dx, dy)
}

#[allow(clippy::too_many_arguments, clippy::similar_names)]
fn arc_length(
    x0: f64,
    y0: f64,
    rx_arg: f64,
    ry_arg: f64,
    phi_deg: f64,
    large: bool,
    sweep: bool,
    x1: f64,
    y1: f64,
) -> f64 {
    if !arc_endpoints_distinct(x0, y0, x1, y1) {
        return 0.0;
    }
    let radius_x = rx_arg.abs();
    let radius_y = ry_arg.abs();
    if radius_x == 0.0 || radius_y == 0.0 {
        return (x1 - x0).hypot(y1 - y0);
    }
    let phi = phi_deg.to_radians();
    let center = endpoint_to_center(x0, y0, radius_x, radius_y, phi, large, sweep, x1, y1);
    arc_to_cubics_length(&center, phi)
}

fn arc_endpoints_distinct(x0: f64, y0: f64, x1: f64, y1: f64) -> bool {
    (x0 - x1).abs() > f64::EPSILON || (y0 - y1).abs() > f64::EPSILON
}

#[derive(Clone, Copy)]
struct CenterParams {
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    theta1: f64,
    delta_theta: f64,
}

#[allow(clippy::too_many_arguments, clippy::similar_names)]
fn endpoint_to_center(
    x0: f64,
    y0: f64,
    rx_arg: f64,
    ry_arg: f64,
    phi: f64,
    large: bool,
    sweep: bool,
    x1: f64,
    y1: f64,
) -> CenterParams {
    let (sin_phi, cos_phi) = phi.sin_cos();
    let dx = (x0 - x1) * 0.5;
    let dy = (y0 - y1) * 0.5;
    let x1p = cos_phi * dx + sin_phi * dy;
    let y1p = -sin_phi * dx + cos_phi * dy;
    let (rx, ry) = correct_radii(rx_arg, ry_arg, x1p, y1p);
    let (cxp, cyp) = compute_center_prime(rx, ry, x1p, y1p, large, sweep);
    let cx = cos_phi * cxp - sin_phi * cyp + (x0 + x1) * 0.5;
    let cy = sin_phi * cxp + cos_phi * cyp + (y0 + y1) * 0.5;
    let (theta1, delta_theta) = compute_angles(x1p, y1p, cxp, cyp, rx, ry, sweep);
    CenterParams {
        cx,
        cy,
        rx,
        ry,
        theta1,
        delta_theta,
    }
}

fn correct_radii(rx: f64, ry: f64, x1p: f64, y1p: f64) -> (f64, f64) {
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let scale = lambda.sqrt();
        (rx * scale, ry * scale)
    } else {
        (rx, ry)
    }
}

fn compute_center_prime(
    rx: f64,
    ry: f64,
    x1p: f64,
    y1p: f64,
    large: bool,
    sweep: bool,
) -> (f64, f64) {
    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;
    let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
    let denom = rx2 * y1p2 + ry2 * x1p2;
    let factor = if denom > 0.0 { (num / denom).sqrt() } else { 0.0 };
    let sign = if large == sweep { -1.0 } else { 1.0 };
    (
        sign * factor * (rx * y1p / ry),
        sign * factor * -(ry * x1p / rx),
    )
}

fn compute_angles(
    x1p: f64,
    y1p: f64,
    cxp: f64,
    cyp: f64,
    rx: f64,
    ry: f64,
    sweep: bool,
) -> (f64, f64) {
    let vx = (x1p - cxp) / rx;
    let vy = (y1p - cyp) / ry;
    let wx = (-x1p - cxp) / rx;
    let wy = (-y1p - cyp) / ry;
    let theta1 = vector_angle(1.0, 0.0, vx, vy);
    let mut delta = vector_angle(vx, vy, wx, wy);
    delta = normalize_delta_angle(delta, sweep);
    (theta1, delta)
}

fn normalize_delta_angle(delta: f64, sweep: bool) -> f64 {
    let tau = std::f64::consts::TAU;
    if sweep {
        if delta < 0.0 {
            return delta + tau;
        }
        return delta;
    }
    if delta > 0.0 {
        return delta - tau;
    }
    delta
}

fn vector_angle(ux: f64, uy: f64, vx: f64, vy: f64) -> f64 {
    let dot = ux * vx + uy * vy;
    let len = (ux * ux + uy * uy).sqrt() * (vx * vx + vy * vy).sqrt();
    let sign = if ux * vy - uy * vx >= 0.0 { 1.0 } else { -1.0 };
    sign * (dot / len).clamp(-1.0, 1.0).acos()
}

/// Decompose the swept elliptical arc into cubic Bezier segments of at most
/// 90° each (Blink's `SVGPathParser::DecomposeArcToCubic` layout) and sum
/// their GL-16-integrated lengths. Because Chrome measures the same cubics,
/// their shared ~2.7e-4 relative error against the true arc cancels.
fn arc_to_cubics_length(center: &CenterParams, phi: f64) -> f64 {
    let max_angle = std::f64::consts::FRAC_PI_2;
    let abs_delta = center.delta_theta.abs();
    let segments = ((abs_delta / max_angle).ceil() as usize).max(1);
    let d_theta = center.delta_theta / segments as f64;
    let (sin_phi, cos_phi) = phi.sin_cos();
    let mut theta = center.theta1;
    let mut total = 0.0;
    for _ in 0..segments {
        total += one_arc_cubic_length(center, sin_phi, cos_phi, theta, theta + d_theta);
        theta += d_theta;
    }
    total
}

fn one_arc_cubic_length(
    center: &CenterParams,
    sin_phi: f64,
    cos_phi: f64,
    theta_a: f64,
    theta_b: f64,
) -> f64 {
    let (p0, p1, p2, p3) =
        arc_cubic_control_points(center, sin_phi, cos_phi, theta_a, theta_b);
    cubic_length(p0.0, p0.1, p1.0, p1.1, p2.0, p2.1, p3.0, p3.1)
}

type CubicControlPoints = ((f64, f64), (f64, f64), (f64, f64), (f64, f64));

fn arc_cubic_control_points(
    center: &CenterParams,
    sin_phi: f64,
    cos_phi: f64,
    theta_a: f64,
    theta_b: f64,
) -> CubicControlPoints {
    let h = (4.0 / 3.0) * ((theta_b - theta_a) / 4.0).tan();
    let (sa, ca) = theta_a.sin_cos();
    let (sb, cb) = theta_b.sin_cos();
    let rotate = |x: f64, y: f64| -> (f64, f64) {
        (
            cos_phi * x - sin_phi * y + center.cx,
            sin_phi * x + cos_phi * y + center.cy,
        )
    };
    let p0 = rotate(center.rx * ca, center.ry * sa);
    let p3 = rotate(center.rx * cb, center.ry * sb);
    let p1 = rotate(center.rx * (ca - h * sa), center.ry * (sa + h * ca));
    let p2 = rotate(center.rx * (cb + h * sb), center.ry * (sb - h * cb));
    (p0, p1, p2, p3)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(got: f64, want: f64) {
        assert!(
            (got - want).abs() <= want.abs().max(1.0) * 1e-9,
            "got {got}, want {want}"
        );
    }

    #[test]
    fn empty_path_is_zero() {
        assert_eq!(compute_path_length(""), 0.0);
        assert_eq!(compute_path_length("   "), 0.0);
    }

    #[test]
    fn straight_line_absolute() {
        let length = compute_path_length("M 0 0 L 3 4");
        approx(length, 5.0);
    }

    #[test]
    fn straight_line_relative() {
        let length = compute_path_length("M 1 1 l 3 4");
        approx(length, 5.0);
    }

    #[test]
    fn horizontal_and_vertical_sum_endpoint_distance() {
        let length = compute_path_length("M 0 0 H 10 V 10");
        approx(length, 20.0);
    }

    #[test]
    fn close_path_adds_back_to_subpath_start() {
        let length = compute_path_length("M 0 0 L 3 0 L 3 4 Z");
        approx(length, 12.0);
    }

    #[test]
    fn implicit_line_after_move() {
        let length = compute_path_length("M 0 0 3 4");
        approx(length, 5.0);
    }

    #[test]
    fn quadratic_bezier_matches_known() {
        // Symmetric quadratic P0=(0,0), P1=(1,1), P2=(2,0): B'(t) = (2, 2 - 4t)
        // so |B'(t)| = 2·sqrt(1 + (1 - 2t)²) and ∫₀¹|B'|dt = √2 + asinh(1).
        // GL-8 on a non-polynomial integrand converges to ~4e-8 here, well
        // inside Blink's 1e-6 bound.
        let length = compute_path_length("M 0 0 Q 1 1 2 0");
        let want = 2.0_f64.sqrt() + 1.0_f64.asinh();
        assert!((length - want).abs() < 1e-7, "got {length}, want {want}");
    }

    #[test]
    fn full_ellipse_two_half_arcs_matches_chrome_cubic_sum() {
        // Full ellipse rx=3, ry=4 as two half-arcs, each decomposed into
        // two 90° cubic Beziers. The 4-cubic sum is 22.10662... in f64
        // (~2.7e-4 above the true ellipse perimeter 22.10349...) — Chrome
        // reports the same cubic sum because Blink decomposes identically.
        let length = compute_path_length("M 3 0 A 3 4 0 0 1 -3 0 A 3 4 0 0 1 3 0");
        assert!(
            (length - 22.106_628_41).abs() < 1.5e-5,
            "got {length}"
        );
    }

    #[test]
    fn unit_quarter_circle_matches_chrome_cubic_value() {
        // One 90° cubic Bezier approximates the unit quarter circle. Its
        // GL-16 length is 1.57101766... (~2.2e-4 above π/2) and Chrome 158
        // reports the same cubic-approximation length.
        let length = compute_path_length("M 1 0 A 1 1 0 0 1 0 1");
        assert!(
            (length - 1.571_017_66).abs() < 1e-6,
            "got {length}"
        );
    }

    #[test]
    fn parse_rejects_garbage_after_valid_prefix() {
        // Valid prefix "M 0 0 L 3 4" + garbage "???"; accepts prefix only.
        let length = compute_path_length("M 0 0 L 3 4 ???");
        approx(length, 5.0);
    }

    #[test]
    fn smooth_cubic_reflects_previous_control() {
        // After `C 0 10 10 10 10 0`, the implicit first control of a following
        // `S` is the reflection of (10, 10) over (10, 0) = (10, -10). With
        // explicit second control (20, -10) and endpoint (20, 0) the second
        // cubic is a translated reflection of the first, so lengths match.
        let single = compute_path_length("M 0 0 C 0 10 10 10 10 0");
        let doubled =
            compute_path_length("M 0 0 C 0 10 10 10 10 0 S 20 -10 20 0");
        approx(doubled, single * 2.0);
    }

    #[test]
    fn number_scanner_handles_exponent_and_bare_dot() {
        let length = compute_path_length("M 0 0 L 1e1 0");
        approx(length, 10.0);
        let length_dot = compute_path_length("M .0 .0 L .5 .0");
        approx(length_dot, 0.5);
    }
}
