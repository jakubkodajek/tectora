//! Boxes in the plan, `[lowest x, lowest y, highest x, highest y]`.

use crate::geom::poly::Poly;
use crate::predicates::V2;

fn of(points: impl Iterator<Item = V2>) -> [f64; 4] {
    points.fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |m, q| [m[0].min(q.x), m[1].min(q.y), m[2].max(q.x), m[3].max(q.y)],
    )
}

/// The box of points: lowest and highest `x` and `y`.
pub(crate) fn boxed(points: &[V2]) -> [f64; 4] {
    of(points.iter().copied())
}

/// The box of an outline: lowest and highest `x` and `y`.
pub(crate) fn span(p: &Poly) -> [f64; 4] {
    of(p.iter().map(|(q, _)| *q))
}

/// The box of a polygon in space, in plan: lowest and highest `x` and `y`.
pub fn plan_box(poly: &[[f64; 3]]) -> [f64; 4] {
    of(poly.iter().map(|q| V2::new(q[0], q[1])))
}

/// Two boxes lie more than `by` apart.
pub(crate) fn apart(m: &[f64; 4], o: &[f64; 4], by: f64) -> bool {
    m[0] > o[2] + by || o[0] > m[2] + by || m[1] > o[3] + by || o[1] > m[3] + by
}
