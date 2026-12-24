//! Plan geometry of a calculated roof that belongs to no roof core: faces
//! as plan polygons and planes, points in and near outlines, the face a
//! roof window lies on. The port, the own core's adapter and everything
//! that reads a result use the same functions.

use geo::{Coord, LineString, Polygon};

use crate::geom::{Point2, signed_area};
use crate::model::{RoofPart, RoofWindow};
use crate::result::{RoofFace, RoofGeometry};

const TOL: f64 = 1e-9;
/// Two planes whose numbers differ by less are the same.
const SAME: f64 = 1e-6;

/// Plan outline of a face.
pub(crate) fn plan(face: &RoofFace) -> Vec<Point2> {
    face.polygon
        .iter()
        .map(|p| Point2::new(p[0], p[1]))
        .collect()
}

/// Unit uphill direction in plan and `tan(pitch)` of a face's plane.
pub(crate) fn slope(face: &RoofFace) -> (Point2, f64) {
    let (mut nx, mut ny, mut nz) = (0.0, 0.0, 0.0);
    let poly = &face.polygon;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        nx += (a[1] - b[1]) * (a[2] + b[2]);
        ny += (a[2] - b[2]) * (a[0] + b[0]);
        nz += (a[0] - b[0]) * (a[1] + b[1]);
    }
    if nz < 0.0 {
        (nx, ny, nz) = (-nx, -ny, -nz);
    }
    let h = nx.hypot(ny);
    if h < TOL || nz < TOL {
        return (Point2::new(0.0, 0.0), 0.0);
    }
    (Point2::new(-nx / h, -ny / h), h / nz)
}

pub(crate) fn lerp3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [
        a[0] + t * (b[0] - a[0]),
        a[1] + t * (b[1] - a[1]),
        a[2] + t * (b[2] - a[2]),
    ]
}

pub(crate) fn inside(poly: &[Point2], p: Point2) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if p.x < x {
                c = !c;
            }
        }
    }
    c
}

/// Whether `p` lies inside the polygon or within `eps` of its outline.
pub(crate) fn on_or_inside(poly: &[Point2], p: Point2, eps: f64) -> bool {
    if inside(poly, p) {
        return true;
    }
    let n = poly.len();
    (0..n).any(|i| {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len2 = dx * dx + dy * dy;
        let t = if len2 > 0.0 {
            (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy) <= eps
    })
}

pub(crate) fn near_boundary(poly: &[Point2], p: Point2, tol: f64) -> bool {
    let n = poly.len();
    crate::work::tick(n);
    (0..n).any(|i| {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len2 = dx * dx + dy * dy;
        if len2 < 1e-18 {
            return a.distance(p) < tol;
        }
        let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0);
        Point2::new(a.x + t * dx, a.y + t * dy).distance(p) < tol
    })
}

/// Whether an outline never turns both left and right between consecutive
/// sides, in single precision and without the turn back into the first
/// corner: DACAD's convexity test for a chimney (FUN_00da6920).
pub fn turns_one_way(corners: &[Point2]) -> bool {
    let p: Vec<(f64, f64)> = corners
        .iter()
        .map(|c| (c.x as f32 as f64, c.y as f32 as f64))
        .collect();
    let n = p.len();
    let (mut left, mut right) = (0, 0);
    for i in 0..n.saturating_sub(1) {
        let (a, b, c) = (p[i], p[i + 1], p[(i + 2) % n]);
        let turn = (c.1 - b.1) * (b.0 - a.0) - (c.0 - b.0) * (b.1 - a.1);
        if turn > 0.0 {
            left += 1;
        } else if turn < 0.0 {
            right += 1;
        }
    }
    left == 0 || right == 0
}

/// Distance from `q` to the walls of `part` in plan.
pub(crate) fn outline_distance(part: &RoofPart, q: Point2) -> f64 {
    let o = part.outline();
    let n = o.len();
    (0..n)
        .map(|i| {
            let (a, b) = (o[i], o[(i + 1) % n]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let l2 = dx * dx + dy * dy;
            let t = if l2 > 0.0 {
                (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            q.distance(Point2::new(a.x + dx * t, a.y + dy * t))
        })
        .fold(f64::INFINITY, f64::min)
}

/// `z = a x + b y + c`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Plane {
    pub(crate) a: f64,
    pub(crate) b: f64,
    pub(crate) c: f64,
}

impl Plane {
    pub(crate) fn of(face: &RoofFace) -> Self {
        let (up, tan) = slope(face);
        let o = face.polygon[0];
        let (a, b) = (up.x * tan, up.y * tan);
        Plane {
            a,
            b,
            c: o[2] - a * o[0] - b * o[1],
        }
    }

    pub(crate) fn z(&self, p: Point2) -> f64 {
        self.a * p.x + self.b * p.y + self.c
    }

    pub(crate) fn sec(&self) -> f64 {
        (1.0 + self.a * self.a + self.b * self.b).sqrt()
    }

    pub(crate) fn same(&self, o: &Plane) -> bool {
        (self.a - o.a).abs() < SAME && (self.b - o.b).abs() < SAME && (self.c - o.c).abs() < SAME
    }
}

pub(crate) fn to_geo(poly: &[Point2]) -> Polygon<f64> {
    let mut pts: Vec<Coord<f64>> = poly.iter().map(|p| Coord { x: p.x, y: p.y }).collect();
    if let Some(&f) = pts.first() {
        pts.push(f);
    }
    Polygon::new(LineString::new(pts), vec![])
}

pub(crate) fn from_geo(poly: &Polygon<f64>) -> Vec<Point2> {
    let mut pts: Vec<Point2> = poly
        .exterior()
        .0
        .iter()
        .map(|c| Point2::new(c.x, c.y))
        .collect();
    pts.pop();
    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    pts
}

/// A roof window's outline in plan: `width` level along the face it sits
/// on and `height` up its slope (shortened by the pitch in plan), from the
/// lower left corner `(x, y)`. As the editor draws it; a window on no face
/// is drawn as if on a level roof.
pub fn window_outline(geos: &[RoofGeometry], w: &RoofWindow) -> Vec<Point2> {
    let (up, tan) = window_face(geos, w)
        .and_then(|(g, k)| geos.get(g)?.faces.get(k))
        .map(slope)
        .filter(|(up, _)| up.x.hypot(up.y) > 0.5)
        .unwrap_or((Point2::new(0.0, 1.0), 0.0));
    let along = Point2::new(up.y, -up.x);
    let h = w.height / (1.0 + tan * tan).sqrt();
    let at =
        |s: f64, t: f64| Point2::new(w.x + along.x * s + up.x * t, w.y + along.y * s + up.y * t);
    vec![at(0.0, 0.0), at(w.width, 0.0), at(w.width, h), at(0.0, h)]
}

/// The face a window sits on: (geometry, face) of the first face that
/// holds a point just inside the window's corner or, where the corner lies
/// exactly on a ridge, hip or valley so that no face does, of the first
/// face whose outline holds the corner itself.
///
/// DACAD keeps each window under the wall whose face it was placed on and
/// always takes its full width × height off that face, also where the
/// window lies across a line or on another face in plan (DACAD runs P2b and
/// a window record moved onto the opposite face, 2026-11-10). So a window
/// on the roof is never left out just because its corner is on a line.
pub(crate) fn window_face(geos: &[RoofGeometry], w: &RoofWindow) -> Option<(usize, usize)> {
    for (g, geo) in geos.iter().enumerate() {
        let hit = geo.faces.iter().position(|face| {
            let (up, _) = slope(face);
            let along = Point2::new(up.y, -up.x);
            let probe = |s: f64| {
                Point2::new(
                    w.x + 1e-4 * up.x + s * 1e-4 * along.x,
                    w.y + 1e-4 * up.y + s * 1e-4 * along.y,
                )
            };
            let poly = plan(face);
            crate::work::tick(poly.len());
            inside(&poly, probe(1.0)) || inside(&poly, probe(-1.0))
        });
        if let Some(k) = hit {
            return Some((g, k));
        }
    }
    let corner = Point2::new(w.x, w.y);
    geos.iter().enumerate().find_map(|(g, geo)| {
        geo.faces
            .iter()
            .position(|face| on_or_inside(&plan(face), corner, 1e-4))
            .map(|k| (g, k))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outline_with_an_inside_corner_turns_both_ways() {
        let of = |c: &[(f64, f64)]| -> Vec<Point2> {
            c.iter().map(|&(x, y)| Point2::new(x, y)).collect()
        };
        let mut square = of(&[(6.0, 2.0), (6.6, 2.0), (6.6, 2.6), (6.0, 2.6)]);
        assert!(turns_one_way(&square));
        square.reverse();
        assert!(turns_one_way(&square), "either way round");
        assert!(!turns_one_way(&of(&[
            (0.0, 0.0),
            (2.0, 0.0),
            (2.0, 1.0),
            (1.0, 1.0),
            (1.0, 2.0),
            (0.0, 2.0),
        ])));
        // The turn into the first corner, here the only one to the right,
        // is not looked at.
        assert!(turns_one_way(&of(&[
            (1.0, 0.5),
            (2.0, 0.0),
            (2.0, 2.0),
            (0.0, 2.0),
            (0.0, 0.0),
        ])));
    }
}
