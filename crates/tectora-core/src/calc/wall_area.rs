//! The wall area of a job (DACAD's `Stena` group).

use super::alone::{only_part, without_objects};
use super::cleaned;
use crate::geom::Point2;
use crate::model::{Project, RoofPart};
use crate::planar::{Plane, inside, plan};
use crate::result::RoofGeometry;

/// The wall area of the project (DACAD's `Stena` group): every building's
/// walls measured under the roof it gets standing alone
/// ([`wall_area_under`], as DACAD's wall stage measures each building before
/// the roofs are joined). `None` for a flat roof and where a building of the
/// job has no roof (`DEP-006`).
pub fn wall_area(project: &Project) -> Option<f64> {
    if project.flat_roof {
        return None;
    }
    wall_area_of(project, &super::generate_project(project))
}

/// [`wall_area`] of a job whose roofs are calculated already (`geos`, from
/// [`super::generate_project`]): only the buildings' roofs standing alone are
/// still made for it, and in [`measured_once`] only the first time
/// (`INP-004`).
pub fn wall_area_of(project: &Project, geos: &[RoofGeometry]) -> Option<f64> {
    if project.flat_roof {
        return None;
    }
    let job = key(project, geos);
    let known = ONCE.with(|o| o.get().filter(|(of, _)| *of == job));
    if let Some((_, Some(area))) = known {
        return area;
    }
    let area = measured(project, geos);
    if known.is_some() {
        ONCE.with(|o| o.set(Some((job, Some(area)))));
    }
    area
}

/// The job and its roofs, by where they lie in memory.
type Key = (*const Project, *const RoofGeometry);

fn key(project: &Project, geos: &[RoofGeometry]) -> Key {
    (std::ptr::from_ref(project), geos.as_ptr())
}

/// The job of a running [`measured_once`] and, once it is measured, its area.
type Once = Option<(Key, Option<Option<f64>>)>;

thread_local! {
    static ONCE: std::cell::Cell<Once> = const { std::cell::Cell::new(None) };
}

/// Runs `f`, in which [`wall_area_of`] this job and these roofs is worked out
/// once, however many of an export's tables name it. Both are borrowed until
/// `f` is done, so no other job can lie where they do meanwhile.
pub(crate) fn measured_once<T>(
    project: &Project,
    geos: &[RoofGeometry],
    f: impl FnOnce() -> T,
) -> T {
    /// Puts back what was there, also when `f` stops at the work bound.
    struct Back(Once);
    impl Drop for Back {
        fn drop(&mut self) {
            ONCE.with(|o| o.set(self.0));
        }
    }
    let _back = Back(ONCE.with(|o| o.replace(Some((key(project, geos), None)))));
    f()
}

fn measured(project: &Project, geos: &[RoofGeometry]) -> Option<f64> {
    // Measured are the walls the roof was calculated for (MODEL-026).
    let walls = crate::own::straighten(project).job;
    let (clean, slots, ids) = cleaned(&walls);
    // A building left out as no outline is not measured and hides no other's.
    let failed = |&k: &usize| geos.get(k).is_none_or(|g| g.error.is_some());
    if clean.parts.is_empty() || ids.parts.iter().any(failed) {
        return None;
    }
    if let (true, [part], [k]) = (bare(&clean), &clean.parts[..], &ids.parts[..]) {
        let mut roof = geos.get(*k)?.clone();
        if let Some((_, Some(n))) = slots.get(*k).copied().flatten() {
            // The walls as they were calculated, counter-clockwise.
            for f in roof.faces.iter_mut().filter(|f| f.edge < n) {
                f.edge = n - 1 - f.edge;
            }
        }
        return wall_area_under(part, &roof);
    }
    let mut total = 0.0;
    for k in 0..clean.parts.len() {
        let one = without_objects(&only_part(&clean, k));
        let geos = crate::own::generate_or_say_why(&one);
        let roof = geos.first().filter(|g| g.error.is_none())?;
        total += wall_area_under(&one.parts[0], roof)?;
    }
    total.is_finite().then_some(total)
}

/// Whether the only building of `clean` was calculated as it is measured: with
/// nothing on its roof, and of one material, so that no plane is parted by the
/// walls' materials (`material_split`). Its roof is then the one standing
/// alone.
fn bare(clean: &Project) -> bool {
    let nothing_on_it = clean.dormers.is_empty()
        && clean.chimneys.is_empty()
        && clean.roof_openings.is_empty()
        && clean.windows.is_empty()
        && clean.towers.is_empty();
    let [part] = &clean.parts[..] else {
        return false;
    };
    nothing_on_it
        && part
            .edges
            .windows(2)
            .all(|e| e[0].material == e[1].material)
}

/// The wall stage's point tolerance, m.
const T: f64 = 0.01;

/// A corner of a face this near to a wall's line lies on it, m.
const ON_LINE: f64 = 1e-6;

/// Whether two points are one to the wall stage.
fn eq2(p: Point2, q: Point2) -> bool {
    (p.x - q.x).abs() < T && (p.y - q.y).abs() < T
}

/// The wall line from `a` to `b` against the outline `poly` of a face: the
/// line's ends (flags 1 and 2) and where the lines of the outline's sides
/// cross it (flag 0), in the order along the wall, which no turn of the
/// building changes (`MODEL-012`). An end stays before a crossing at one
/// place with it.
fn crossings((a, b): (Point2, Point2), poly: &[Point2]) -> Vec<(Point2, u8)> {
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
    let len = a.distance(b).max(f64::MIN_POSITIVE);
    let (ux, uy) = ((b.x - a.x) / len, (b.y - a.y) / len);
    let mut swapped = true;
    while swapped {
        swapped = false;
        for i in 0..out.len() - 1 {
            let (p, q) = (out[i].0, out[i + 1].0);
            if (q.x - p.x) * ux + (q.y - p.y) * uy < -T {
                out.swap(i, i + 1);
                swapped = true;
            }
        }
    }
    out
}

/// The area of the walls of `part` (counter-clockwise) from the ground up
/// to its roof `geo`, built the way DACAD's wall stage builds the wall
/// polygons from its core's result:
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
/// Proved against figures by hand (`tests/roof_cases.rs`,
/// `walls_under_level_eaves_have_the_area_by_hand` and
/// `walls_beside_a_wing_have_the_area_by_hand`).
///
/// Nothing depends on the pose of the building nor on
/// the order of the faces (`MODEL-012`): the stretches follow each other along
/// the wall ([`crossings`]), and in step 3 a face that covers the wall whole
/// goes before those that cover a part of it, the lowest first (a house's
/// overhang reaches over half a metre of a wing's side wall, which stands
/// under the wing's own roof).
pub(crate) fn wall_area_under(part: &RoofPart, geo: &RoofGeometry) -> Option<f64> {
    let under = Under::of(part, geo);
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
}

impl<'a> Under<'a> {
    fn of(part: &'a RoofPart, geo: &RoofGeometry) -> Self {
        let pts = part.outline();
        let n = pts.len();
        let faces = geo
            .faces
            .iter()
            .filter(|f| f.edge < n && f.pitch_deg < 89.9 && f.polygon.len() >= 3)
            .map(|f| (f.edge, plan(f), Plane::of(f)))
            .collect();
        Under { part, pts, faces }
    }

    /// Where the line of a wall crosses the outline of face `j`.
    fn collect(&self, line: (Point2, Point2), j: usize) -> Vec<(Point2, u8)> {
        crossings(line, &self.faces[j].1)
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
                if c.0 > T && c.1.abs() < ON_LINE {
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
            if let Some(segs) = self.lowest_whole_cover(it) {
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
