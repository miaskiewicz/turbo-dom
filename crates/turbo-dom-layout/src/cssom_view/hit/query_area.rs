use crate::layout_snapshot::Rect;

type Point = [f64; 2];

/// A point hit has a one-CSS-pixel query, after PointF/layout-unit conversion.
/// Retain its common intersection: independently intersecting each ancestor can
/// hit two clips whose common region is empty. Unclipped queries allocate nothing.
#[derive(Default)]
pub(super) struct QueryArea {
    point: Point,
    polygon: Vec<Point>,
    scratch: Vec<Point>,
    started: bool,
    work: usize,
    extended: bool,
}

const WORK_LIMIT: usize = crate::live::MAX_NODES * 16;

impl QueryArea {
    pub(super) fn reset(&mut self, point: Point) {
        self.point = point;
        self.polygon.clear();
        self.scratch.clear();
        self.started = false;
        self.extended = false;
    }

    pub(super) fn extended(&self) -> bool {
        self.extended
    }

    pub(super) fn intersect(
        &mut self,
        rect: Rect,
        [a, b, c, d, e, f]: [f64; 6],
        translation: [f32; 2],
    ) -> Result<bool, String> {
        let determinant = a * d - b * c;
        if determinant == 0.0 || !determinant.is_finite() || rect.width == 0.0 || rect.height == 0.0
        {
            return Ok(false);
        }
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
        self.extended |= !super::contains(rect, [a, b, c, d, e, f], translation, self.point);
        if !self.started {
            self.polygon.extend(square(self.point));
            self.started = true;
        }
        for index in 0..4 {
            // work starts at zero and is updated only after this fit check.
            // Each edge visits n vertices and emits at most 2n, bounding both
            // buffers by the same budget; reset reuses them across candidates.
            if self.polygon.len() > WORK_LIMIT - self.work {
                return Err("native hit clip query budget exceeded".into());
            }
            self.work += self.polygon.len();
            clip_edge(
                &self.polygon,
                &mut self.scratch,
                corners[index],
                corners[(index + 1) % 4],
                determinant.signum(),
            );
            std::mem::swap(&mut self.polygon, &mut self.scratch);
            if self.polygon.is_empty() {
                return Ok(false);
            }
        }
        Ok(has_area(&self.polygon))
    }
}

pub(super) fn square(point: Point) -> [Point; 4] {
    let [x, y] = point.map(|value| (f64::from(value as f32) * 64.0).floor() / 64.0);
    [[x, y], [x + 1.0, y], [x + 1.0, y + 1.0], [x, y + 1.0]]
}

fn subtract(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn clip_edge(input: &[Point], output: &mut Vec<Point>, from: Point, to: Point, winding: f64) {
    output.clear();
    // The initial square is nonempty; intersect returns at the first empty edge.
    let mut previous = input[input.len() - 1];
    let edge = subtract(to, from);
    let mut previous_distance = cross(edge, subtract(previous, from)) * winding;
    for &current in input {
        let distance = cross(edge, subtract(current, from)) * winding;
        if (distance >= 0.0) != (previous_distance >= 0.0) {
            let ratio = previous_distance / (previous_distance - distance);
            output.push([
                previous[0] + ratio * (current[0] - previous[0]),
                previous[1] + ratio * (current[1] - previous[1]),
            ]);
        }
        if distance >= 0.0 {
            output.push(current);
        }
        previous = current;
        previous_distance = distance;
    }
}

fn has_area(polygon: &[Point]) -> bool {
    // The square starts with four vertices. A half-plane yields zero, all n,
    // or k retained + two crossings per retained component (including boundary
    // duplicates), hence at least three. intersect returns immediately on zero.
    let origin = polygon[0];
    polygon[1..]
        .windows(2)
        .map(|pair| cross(subtract(pair[0], origin), subtract(pair[1], origin)))
        .sum::<f64>()
        .abs()
        > 0.0
}
