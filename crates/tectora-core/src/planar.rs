//! Plan geometry of a calculated roof that is not the roof core's: faces
//! as plan polygons and planes, points in and near outlines, the face a
//! roof window lies on. The core's adapter (`own/`) and everything
//! that reads a result use the same functions.

use geo::{Coord, LineString, Polygon};

use crate::geom::{Point2, signed_area};
use crate::model::{RoofPart, RoofWindow};
use crate::result::{RoofFace, RoofGeometry};

const TOL: f64 = 1e-9;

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
    outline_away(&part.outline(), q)
}

/// Distance from `q` to the sides of the outline `o`.
fn outline_away(o: &[Point2], q: Point2) -> f64 {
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
    window_laid_on(
        window_face(geos, w).and_then(|(g, k)| geos.get(g)?.faces.get(k)),
        w,
    )
}

/// [`window_outline`] of a window known to sit on `face`.
pub(crate) fn window_laid_on(face: Option<&RoofFace>, w: &RoofWindow) -> Vec<Point2> {
    let (up, tan) = face
        .map(slope)
        .filter(|(up, _)| up.x.hypot(up.y) > 0.5)
        .unwrap_or((Point2::new(0.0, 1.0), 0.0));
    let along = Point2::new(up.y, -up.x);
    let h = w.height / (1.0 + tan * tan).sqrt();
    let at =
        |s: f64, t: f64| Point2::new(w.x + along.x * s + up.x * t, w.y + along.y * s + up.y * t);
    vec![at(0.0, 0.0), at(w.width, 0.0), at(w.width, h), at(0.0, h)]
}

/// The face a window sits on as (geometry, face), chosen as the calculation
/// chooses it (`tectora_roof::Joined::window_plan`, `MODEL-019`; the two are
/// held together by `tests/window_edges.rs`): of the faces its corner lies on,
/// or of those nearest to it no farther than an object may lie past the roof
/// (`INP-006`), the one that holds most of the window. A dormer's face only
/// where the buildings' hold nothing of it. One with its foot on a ridge has a
/// face too, though nothing of it lies there.
pub(crate) fn window_face(geos: &[RoofGeometry], w: &RoofWindow) -> Option<(usize, usize)> {
    window_face_within(geos, w, STANDS)
}

/// How far from a face a window's corner may lie and still stand on it
/// (`INP-006`), with its end in every pose, as the core has it.
const STANDS: f64 = crate::own::WindowPlan::REACH + crate::own::POINT_EPS;

/// The plan a window is judged by (`INP-006`): as it is drawn
/// ([`window_outline`]), or one on no face as if it stood on the nearest.
pub(crate) fn window_judged(geos: &[RoofGeometry], w: &RoofWindow) -> Vec<Point2> {
    let host = window_face(geos, w).or_else(|| window_face_within(geos, w, f64::INFINITY));
    window_laid_on(host.and_then(|(g, k)| geos.get(g)?.faces.get(k)), w)
}

/// Whether `p`, a corner of a window, lies farther from every face than a
/// window may reach past the roof (`INP-006`).
pub(crate) fn corner_past(geos: &[RoofGeometry], p: Point2) -> bool {
    let mut faces = geos.iter().flat_map(|g| &g.faces);
    !faces.any(|f| corner_away(f, p, STANDS).is_some())
}

/// [`window_face`] with the faces up to `by` metres from the corner.
fn window_face_within(geos: &[RoofGeometry], w: &RoofWindow, by: f64) -> Option<(usize, usize)> {
    let corner = Point2::new(w.x, w.y);
    // By dormer or not: the faces near the corner with their distances.
    let mut near: [Vec<((usize, usize), f64)>; 2] = Default::default();
    for (g, geo) in geos.iter().enumerate() {
        for (k, face) in geo.faces.iter().enumerate() {
            if let Some(away) = corner_away(face, corner, by) {
                near[usize::from(face.edge == usize::MAX)].push(((g, k), away));
            }
        }
    }
    let [house, dormers] = near;
    let all = house.iter().chain(&dormers).copied().collect();
    let house = holds_most(geos, house, w);
    if dormers.is_empty() || house.is_some_and(|(_, held)| held > 0.0) {
        return house.map(|(at, _)| at);
    }
    let any = holds_most(geos, all, w);
    (any.filter(|(_, held)| *held > 0.0).or(house).or(any)).map(|(at, _)| at)
}

/// How far a window's corner `p` lies from `face`, 0 on it; `None` where that is
/// more than `by`.
fn corner_away(face: &RoofFace, p: Point2, by: f64) -> Option<f64> {
    let poly = plan(face);
    crate::work::tick(poly.len());
    let beyond = |of: fn(&Point2) -> f64| {
        poly.iter().all(|q| of(q) - of(&p) > by) || poly.iter().all(|q| of(&p) - of(q) > by)
    };
    if beyond(|q| q.x) || beyond(|q| q.y) {
        return None;
    }
    let away = if inside(&poly, p) {
        0.0
    } else {
        outline_away(&poly, p)
    };
    (away <= by).then_some(away)
}

/// Of the faces `near` a window's corner those it lies on, or as near to as to
/// the nearest: the one that holds most of the window, the first of equal ones,
/// and how much that is in the roof plane, m².
fn holds_most(
    geos: &[RoofGeometry],
    near: Vec<((usize, usize), f64)>,
    w: &RoofWindow,
) -> Option<((usize, usize), f64)> {
    use crate::check::clip;
    use geo::Area;
    let least = near.iter().map(|(_, d)| *d).fold(f64::INFINITY, f64::min);
    let sized = w.width > 0.0 && w.height > 0.0;
    let mut best: Option<((usize, usize), f64)> = None;
    for (at, _) in near
        .into_iter()
        .filter(|(_, d)| *d <= least + crate::own::WindowPlan::ON_LINE)
    {
        let face = &geos[at.0].faces[at.1];
        let laid = window_laid_on(Some(face), w);
        let tan = slope(face).1;
        let rise = tan.hypot(1.0);
        let held = if sized && tan > 0.0 {
            let (face, laid) = (clip::one(to_geo(&plan(face))), clip::one(to_geo(&laid)));
            clip::intersection(&face, &laid).unsigned_area() * rise
        } else {
            0.0
        };
        if best.is_none_or(|(_, most)| held > most) {
            best = Some((at, held));
        }
    }
    best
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
