//! The wall area of a job (DACAD's `Stena` group).

use super::alone::{only_part, without_objects};
use super::departure::depart;
use super::{Engine, cleaned, generate_project, with_tower_shafts};
use crate::geom::Point2;
use crate::model::{Project, RoofPart};
use crate::planar::{Plane, inside, plan};
use crate::result::RoofGeometry;

/// The wall area of the project (DACAD's `Stena` group): every roof that
/// [`generate_project`] gives has one. `None` for a flat roof and where a
/// building has no roof.
///
/// Where the standard calculation gives the roofs, the area is its wall
/// stage's. Where it stops and a building is calculated another way
/// ([`depart`]), that building's walls are measured under the roof it got
/// ([`wall_area_under`]), the same way the wall stage measures them.
pub fn wall_area(project: &Project) -> Option<f64> {
    wall_area_with(project, super::current_engine())
}

/// [`wall_area`] under the roofs the roof core `engine` gives
/// ([`super::generate_project_with`]). With [`Engine::Own`] every
/// building's walls are measured under the roof the own core gives it
/// standing alone ([`wall_area_under`], as the wall stage measures each
/// building before the roofs are joined), and there is no area where a
/// building of the job has no roof (`DEP-006`).
pub fn wall_area_with(project: &Project, engine: Engine) -> Option<f64> {
    if project.flat_roof {
        return None;
    }
    // Measured under the own core's roof are the walls it was calculated
    // for (MODEL-026).
    let walls = match engine {
        Engine::Own => crate::own::straighten(project).job,
        Engine::Port => std::borrow::Cow::Borrowed(project),
    };
    let (clean, _, _) = cleaned(&walls);
    if engine == Engine::Own {
        let roofs = crate::own::generate_or_say_why(&with_tower_shafts(&clean));
        if clean.parts.is_empty() || roofs.iter().any(|g| g.error.is_some()) {
            return None;
        }
        let mut total = 0.0;
        for k in 0..clean.parts.len() {
            let one = without_objects(&only_part(&clean, k));
            let geos = crate::own::generate_or_say_why(&one);
            let roof = geos.first().filter(|g| g.error.is_none())?;
            total += wall_area_under(&one.parts[0], roof, Engine::Own)?;
        }
        return total.is_finite().then_some(total);
    }
    if let Ok(a) = crate::engine::wall_area(&clean) {
        return Some(a);
    }
    // The buildings one by one: the wall stage measures every building
    // under its own roof, before the roofs are joined.
    let mut total = 0.0;
    for k in 0..clean.parts.len() {
        let one = without_objects(&only_part(&clean, k));
        total += port_wall_area_alone(&one)?;
    }
    (!clean.parts.is_empty() && total.is_finite()).then_some(total)
}

/// The wall area of the one building of `one` (without objects) by the
/// port: its wall stage, or under the roof a departure gives it.
fn port_wall_area_alone(one: &Project) -> Option<f64> {
    match crate::engine::wall_area(one) {
        Ok(a) => Some(a),
        Err(crate::engine::Failure::Dacad(e)) => {
            let geo = depart(one, e.kind)?;
            wall_area_under(&one.parts[0], &geo, Engine::Port)
        }
        Err(crate::engine::Failure::Ours(_)) => None,
    }
}

/// The wall stage's point tolerance, m.
const T: f64 = 0.01;

/// A corner of a face of the own core this near to a wall's line lies on it, m.
const ON_LINE: f64 = 1e-6;

/// Whether two points are one to the wall stage.
fn eq2(p: Point2, q: Point2) -> bool {
    (p.x - q.x).abs() < T && (p.y - q.y).abs() < T
}

/// The wall line from `a` to `b` against the outline `poly` of a face: the
/// line's ends (flags 1 and 2) and where the lines of the outline's sides
/// cross it (flag 0), in order. An end stays before a crossing at one place
/// with it.
///
/// The port's figures have the wall stage's order: by x, and by y where x is
/// one to [`T`]. On a wall a degree or less off the y axis points far apart
/// along it can have one x, and it mixes them up. The own core's is the order
/// along the wall, which no turn of the building changes (`MODEL-012`).
fn crossings((a, b): (Point2, Point2), poly: &[Point2], engine: Engine) -> Vec<(Point2, u8)> {
    let mut out = vec![(a, 1u8), (b, 2u8)];
    let m = poly.len();
    for i in 0..m {
        let (c, d) = (poly[i], poly[(i + 1) % m]);
        let den = (d.x - c.x) * (b.y - a.y) - (d.y - c.y) * (b.x - a.x);
        if den.abs() < 1e-9 {
            continue;
        }
        let t = ((a.x - c.x) * (b.y - a.y) - (a.y - c.y) * (b.x - a.x)) / den;
        let o = Point2::new(c.x + (d.x - c.x) * t, c.y + (d.y - c.y) * t);
        let within = o.x >= c.x.min(d.x) - T
            && o.x <= c.x.max(d.x) + T
            && o.y >= c.y.min(d.y) - T
            && o.y <= c.y.max(d.y) + T;
        if within && !out.iter().any(|&(q, f)| f == 0 && eq2(o, q)) {
            out.push((o, 0));
        }
    }
    // The wall stage sorts in bubble passes.
    let mut sort = |after: &dyn Fn(Point2, Point2) -> bool| {
        let mut swapped = true;
        while swapped {
            swapped = false;
            for i in 0..out.len() - 1 {
                if after(out[i].0, out[i + 1].0) {
                    out.swap(i, i + 1);
                    swapped = true;
                }
            }
        }
    };
    match engine {
        Engine::Port => {
            sort(&|p, q| q.x < p.x - T);
            sort(&|p, q| (q.x - p.x).abs() < T && q.y < p.y - T);
        }
        Engine::Own => {
            let len = a.distance(b).max(f64::MIN_POSITIVE);
            let (ux, uy) = ((b.x - a.x) / len, (b.y - a.y) / len);
            sort(&|p, q| (q.x - p.x) * ux + (q.y - p.y) * uy < -T);
        }
    }
    out
}

/// The area of the walls of `part` (counter-clockwise) from the ground up
/// to its roof `geo`, built the way DACAD's wall stage builds the wall
/// polygons from the core's result (`coresol/walls.rs`, which this
/// follows step by step on the roof's faces instead of the core SOL):
///
/// 1. every roof face against its own wall: the stretches of the wall
///    inside the face's outline, at the face's height;
/// 2. a sloped wall without a face of its own (in line with another wall,
///    or its plane joined with another's) against the faces in its plane;
/// 3. every wall still open (a gable; a face that does not cover its
///    wall) against the other faces in turn, until one covers it whole;
/// 4. stretches at the ground and outlines that repeat another's are
///    dropped; every stretch left stands down to z = 0.
///
/// Equal to the wall stage's area within 1e-3 m² on the catalogue roofs
/// (test `the_measured_wall_area_is_the_wall_stages`).
///
/// `engine` is whose roof it is. The port's stays as the wall stage measures
/// it. Under the own core's nothing depends on the pose of the building nor on
/// the order of the faces (`MODEL-012`): the stretches follow each other along
/// the wall ([`crossings`]), and in step 3 a face that covers the wall whole
/// goes before those that cover a part of it, the lowest first (a house's
/// overhang reaches over half a metre of a wing's side wall, which stands
/// under the wing's own roof).
pub(crate) fn wall_area_under(part: &RoofPart, geo: &RoofGeometry, engine: Engine) -> Option<f64> {
    let under = Under::of(part, geo, engine);
    let mut items = under.items();
    under.own_faces(&mut items);
    under.faces_in_their_plane(&mut items);
    under.other_faces(&mut items);
    for it in items.iter_mut() {
        it.segs.retain(|(p, q)| !(p[2].abs() < T && q[2].abs() < T));
    }
    drop_repeated(&mut items);
    let total: f64 = items
        .iter()
        .flat_map(|it| &it.segs)
        .map(|(p, q)| (p[2] + q[2]) / 2.0 * (q[0] - p[0]).hypot(q[1] - p[1]))
        .sum();
    (total.is_finite() && total > 0.0).then_some(total)
}

type P3 = [f64; 3];

/// Whether two points are one within `t` along each axis.
fn eq3(p: P3, q: P3, t: f64) -> bool {
    (0..3).all(|k| (p[k] - q[k]).abs() < t)
}

/// Whether `p` lies in `poly` or on its border.
fn on_or_in(poly: &[Point2], p: Point2) -> bool {
    inside(poly, p) || crate::planar::near_boundary(poly, p, T)
}

/// A wall face: every roof face with its wall, and every wall without a roof
/// face.
struct Item {
    wall: usize,
    own: Option<usize>,
    /// The wall's line as the wall stage takes it ([`Under::line_of`]).
    line: (Point2, Point2),
    segs: Vec<(P3, P3)>,
    ok: bool,
}

/// The walls of a part under its roof's faces.
struct Under<'a> {
    part: &'a RoofPart,
    pts: Vec<Point2>,
    /// The sloped faces: each with its wall, its plan and its plane.
    faces: Vec<(usize, Vec<Point2>, Plane)>,
    engine: Engine,
}

impl<'a> Under<'a> {
    fn of(part: &'a RoofPart, geo: &RoofGeometry, engine: Engine) -> Self {
        let pts = part.outline();
        let n = pts.len();
        let faces = geo
            .faces
            .iter()
            .filter(|f| f.edge < n && f.pitch_deg < 89.9 && f.polygon.len() >= 3)
            .map(|f| (f.edge, plan(f), Plane::of(f)))
            .collect();
        Under {
            part,
            pts,
            faces,
            engine,
        }
    }

    /// Where the line of a wall crosses the outline of face `j`.
    fn collect(&self, line: (Point2, Point2), j: usize) -> Vec<(Point2, u8)> {
        crossings(line, &self.faces[j].1, self.engine)
    }

    /// Walks a wall's list against face `j`, adding the stretches inside the
    /// face to `segs`; false when a stretch of the wall is not inside.
    fn walk(&self, segs: &mut Vec<(P3, P3)>, j: usize, list: &[(Point2, u8)]) -> bool {
        let (poly, plane) = (&self.faces[j].1, &self.faces[j].2);
        let (mut all, mut within, mut prev) = (true, false, Point2::new(0.0, 0.0));
        for &(cur, flag) in list {
            if within && !eq2(cur, prev) {
                let mid = Point2::new((cur.x + prev.x) / 2.0, (cur.y + prev.y) / 2.0);
                if !on_or_in(poly, mid) {
                    all = false;
                } else {
                    let (p, q) = (
                        [prev.x, prev.y, plane.z(prev)],
                        [cur.x, cur.y, plane.z(cur)],
                    );
                    let known = segs.iter().any(|&(a, b)| {
                        (eq3(p, a, T) && eq3(q, b, T)) || (eq3(p, b, T) && eq3(q, a, T))
                    });
                    if !eq3(p, q, T) && !known {
                        segs.push((p, q));
                    }
                }
            }
            if within && eq2(cur, prev) {
                continue;
            }
            if flag != 0 {
                within = !within;
            }
            prev = cur;
        }
        all
    }

    /// The line of wall `k` under its face `j`, and what of it is `claimed`.
    ///
    /// The core gives a wall with a roof face its line as far as the wall
    /// stands: past an inner corner it runs on under its own face until
    /// that face ends (a higher wing's side wall standing on the house's
    /// roof; the house wall over a lower wing's roof). Here: until the
    /// face's outline or the next corner of the building on the line, and
    /// no stretch twice.
    fn line_of(&self, claimed: &mut Vec<(Point2, Point2)>, k: usize, j: usize) -> (Point2, Point2) {
        let (part, pts) = (self.part, &self.pts);
        let n = pts.len();
        let (mut a, mut b) = (pts[k], pts[(k + 1) % n]);
        let poly = &self.faces[j].1;
        // The wall's end, the corner before or after it, the way out.
        for (end, from, beside, neighbour) in [
            (b, a, pts[(k + 2) % n], (k + 1) % n),
            (a, b, pts[(k + n - 1) % n], (k + n - 1) % n),
        ] {
            // Only a wall whose eave is higher than its neighbour's.
            if part.edges[k].eave_height < part.edges[neighbour].eave_height + T {
                continue;
            }
            let len = from.distance(end);
            let (ux, uy) = ((end.x - from.x) / len, (end.y - from.y) / len);
            // An inner corner: the neighbouring wall turns away to the
            // outside (the right of a counter-clockwise outline).
            let turn = ux * (beside.y - end.y) - uy * (beside.x - end.x);
            let inner = if end == b { turn < -1e-9 } else { turn > 1e-9 };
            if !inner {
                continue;
            }
            let along = |p: Point2| {
                (
                    (p.x - end.x) * ux + (p.y - end.y) * uy,
                    (p.x - end.x) * uy - (p.y - end.y) * ux,
                )
            };
            let mut stops: Vec<f64> = pts
                .iter()
                .map(|&p| along(p))
                .filter(|&(s, off)| s > T && off.abs() < T)
                .map(|(s, _)| s)
                .collect();
            let m = poly.len();
            for i in 0..m {
                let (c, d) = (along(poly[i]), along(poly[(i + 1) % m]));
                if (c.1 > 0.0) != (d.1 > 0.0) {
                    let sx = c.0 + (d.0 - c.0) * c.1 / (c.1 - d.1);
                    if sx > T {
                        stops.push(sx);
                    }
                }
                // Without an overhang the face ends at a corner on the line.
                if self.engine == Engine::Own && c.0 > T && c.1.abs() < ON_LINE {
                    stops.push(c.0);
                }
            }
            let Some(stop) = stops.into_iter().reduce(f64::min) else {
                continue;
            };
            let at = |t: f64| Point2::new(end.x + ux * t, end.y + uy * t);
            let mid = at(stop / 2.0);
            let free = !claimed
                .iter()
                .any(|&(p, q)| crate::planar::near_boundary(&[p, q], mid, T));
            if on_or_in(poly, mid) && free {
                claimed.push((end, at(stop)));
                if end == b {
                    b = at(stop);
                } else {
                    a = at(stop);
                }
            }
        }
        (a, b)
    }

    /// Wall `k`'s own first plane, where it is sloped.
    fn plane_of(&self, k: usize) -> Option<Plane> {
        let (part, pts) = (self.part, &self.pts);
        let n = pts.len();
        let e = &part.edges[k];
        let (a, b) = (pts[k], pts[(k + 1) % n]);
        let len = a.distance(b);
        if e.is_gable() || e.direction_rad.is_some() {
            return None;
        }
        let tan = e.pitch_deg.to_radians().tan();
        let (mx, my) = ((b.y - a.y) / len, -(b.x - a.x) / len);
        Some(Plane {
            a: -mx * tan,
            b: -my * tan,
            c: e.eave_height + tan * (e.overhang + mx * a.x + my * a.y),
        })
    }

    /// Whether face `j` lies in the plane `mine`.
    fn in_plane(&self, mine: &Plane, j: usize) -> bool {
        let f = &self.faces[j].2;
        (f.a - mine.a).abs() < T && (f.b - mine.b).abs() < T && (f.c - mine.c).abs() < T
    }

    /// The wall faces of the part, none measured yet.
    fn items(&self) -> Vec<Item> {
        let (pts, faces) = (&self.pts, &self.faces);
        let n = pts.len();
        let mut claimed: Vec<(Point2, Point2)> = Vec::new();
        let mut items: Vec<Item> = Vec::new();
        for k in 0..n {
            if pts[k].distance(pts[(k + 1) % n]) < 1e-9 {
                continue;
            }
            let own: Vec<usize> = (0..faces.len()).filter(|&j| faces[j].0 == k).collect();
            if own.is_empty() {
                // A sloped wall whose face another wall carries stands under
                // that face.
                let carried = self
                    .plane_of(k)
                    .and_then(|mine| (0..faces.len()).find(|&j| self.in_plane(&mine, j)));
                items.push(Item {
                    wall: k,
                    own: None,
                    line: carried.map_or((pts[k], pts[(k + 1) % n]), |j| {
                        self.line_of(&mut claimed, k, j)
                    }),
                    segs: Vec::new(),
                    ok: false,
                });
            }
            let line = own.first().map(|&j| self.line_of(&mut claimed, k, j));
            for j in own {
                items.push(Item {
                    wall: k,
                    own: Some(j),
                    line: line.unwrap_or((pts[k], pts[(k + 1) % n])),
                    segs: Vec::new(),
                    ok: false,
                });
            }
        }
        items
    }

    /// Every roof face against its own wall (step 1).
    fn own_faces(&self, items: &mut [Item]) {
        for it in items.iter_mut() {
            if let Some(j) = it.own {
                let list = self.collect(it.line, j);
                if list.len() > 2 {
                    it.ok = self.walk(&mut it.segs, j, &list);
                }
            }
        }
    }

    /// A sloped wall without a face of its own against the faces in its plane
    /// (step 2).
    fn faces_in_their_plane(&self, items: &mut [Item]) {
        for it in items.iter_mut().filter(|it| it.own.is_none()) {
            let Some(mine) = self.plane_of(it.wall) else {
                continue;
            };
            for j in 0..self.faces.len() {
                if !self.in_plane(&mine, j) {
                    continue;
                }
                let list = self.collect(it.line, j);
                if list.len() != 2 && self.walk(&mut it.segs, j, &list) {
                    it.ok = true;
                    break;
                }
            }
        }
    }

    /// Every wall still open against the other faces (step 3).
    fn other_faces(&self, items: &mut [Item]) {
        for it in items.iter_mut().filter(|it| !it.ok) {
            if self.engine == Engine::Own
                && let Some(segs) = self.lowest_whole_cover(it)
            {
                it.segs.extend(segs);
                continue;
            }
            for j in 0..self.faces.len() {
                if it.own == Some(j) {
                    continue;
                }
                let list = self.collect(it.line, j);
                if list.len() != 2 && self.walk(&mut it.segs, j, &list) {
                    break;
                }
            }
        }
    }

    /// The stretches of the wall of `it` under the lowest other face that
    /// covers it whole, if any.
    fn lowest_whole_cover(&self, it: &Item) -> Option<Vec<(P3, P3)>> {
        let whole = (0..self.faces.len())
            .filter(|&j| it.own != Some(j))
            .filter_map(|j| {
                let (list, mut segs) = (self.collect(it.line, j), Vec::new());
                let covers = list.len() != 2 && self.walk(&mut segs, j, &list) && !segs.is_empty();
                let high = |s: &[(P3, P3)]| s.iter().map(|(p, q)| p[2] + q[2]).sum::<f64>();
                covers.then(|| (high(&segs) / segs.len() as f64, segs))
            });
        whole
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, segs)| segs)
    }
}

/// Drops the outlines that repeat another's (step 4).
fn drop_repeated(items: &mut [Item]) {
    /// The wall stage's tolerance for matching outlines, m.
    const T25: f64 = 0.025;
    for i in 0..items.len() {
        for j in 0..items.len() {
            if i == j || items[i].segs.len() != items[j].segs.len() {
                continue;
            }
            let same = |a: &(P3, P3), b: &(P3, P3)| {
                (eq3(a.0, b.0, T25) && eq3(a.1, b.1, T25))
                    || (eq3(a.1, b.0, T25) && eq3(a.0, b.1, T25))
            };
            if items[i]
                .segs
                .iter()
                .all(|a| items[j].segs.iter().any(|b| same(a, b)))
            {
                items[j].segs.clear();
            }
        }
    }
}

/// For tests: [`wall_area_under`] for the one building of `project`
/// (counter-clockwise) under the roof the calculation gives it.
#[doc(hidden)]
pub fn measured_wall_area(project: &Project) -> Option<f64> {
    let geos = generate_project(project);
    wall_area_under(project.parts.first()?, geos.first()?, Engine::Port)
}
