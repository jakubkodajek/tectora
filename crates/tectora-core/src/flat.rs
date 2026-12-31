//! DACAD's flat roof calculation (Berechnung › Flachdach). DACAD.HLP: the
//! flat roof lies at the highest eave, dormers are ignored, windows,
//! chimneys and roof openings are calculated. Measured in DACAD DE.exe
//! 2026-10-29 (cases FD1, FD2): the face is the outline moved out by each
//! wall's overhang, every edge of it is an eave (T), a chimney is a hole
//! with all four sides as front abutments (WV). That outline is the eave
//! outline of the pitched roof on the same walls (`MODEL-002`).
//!
//! Objects are cut as on a pitched roof (`MODEL-019`): what lies past the
//! outline takes nothing off, and what two of them share is taken off once.

use geo::{Area, MultiPolygon};

use crate::check::{boxes_apart, clip, plan_box};
use crate::geom::{Point2, signed_area};
use crate::model::{Chimney, EdgeDef, Project, RoofPart, RoofWindow};
use crate::own::{DRAWN_EPS, LEVEL_SLACK};
use crate::planar::{near_boundary, to_geo, window_outline};
use crate::result::{LineKind, Opening, OpeningKind, RoofFace, RoofGeometry, RoofLine, WindowCut};

/// The flat roof of every part (same order as `project.parts`).
pub fn generate_project(project: &Project) -> Vec<RoofGeometry> {
    let holes: Vec<Hole> = project
        .chimneys
        .iter()
        .map(|c| (c, OpeningKind::Chimney))
        .chain(project.roof_openings.iter().map(|c| (c, OpeningKind::Hole)))
        .filter_map(|(c, kind)| Hole::of(c, kind))
        .collect();
    // The walls on common lines, as those of a pitched roof (`MODEL-026`).
    let walls = crate::own::straighten(project).job;
    let outlines: Vec<Vec<Point2>> = walls.parts.iter().map(eave_outline).collect();
    let geos = (walls.parts.iter().zip(&outlines))
        .map(|(p, poly)| part(p, poly, &holes, &project.windows))
        .collect();
    let drawn = project.parts.iter().map(|p| p.edges.clone());
    OUTLINES.with(|o| *o.borrow_mut() = drawn.zip(outlines).collect());
    geos
}

thread_local! {
    /// The walls of every building of the flat roofs calculated last on this
    /// thread, as drawn, with its outline: [`takes`] is asked for each object
    /// right after, and answers by the roof there is.
    static OUTLINES: std::cell::RefCell<Vec<(Vec<EdgeDef>, Vec<Point2>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Areas closer than this are one, m²: the clipper puts corners on a grid.
const SAME_AREA: f64 = 1e-5;

/// A chimney or an opening in plan.
struct Hole<'a> {
    kind: OpeningKind,
    corners: &'a [Point2],
    area: f64,
    at: [f64; 4],
}

impl<'a> Hole<'a> {
    /// `None` for one without an area, or whose outline crosses itself: it is
    /// no input for the roof (`MODEL-019`), as on a pitched one.
    fn of(c: &'a Chimney, kind: OpeningKind) -> Option<Self> {
        let finite = c.corners.iter().all(|q| q.x.is_finite() && q.y.is_finite());
        (finite && c.corners.len() >= 3 && c.has_area() && !c.crosses()).then(|| Self {
            kind,
            corners: &c.corners,
            area: signed_area(&c.corners).abs(),
            at: bounds(&c.corners),
        })
    }
}

fn bounds(corners: &[Point2]) -> [f64; 4] {
    plan_box(corners.iter().map(|q| (q.x, q.y)))
}

fn shape(corners: &[Point2]) -> MultiPolygon<f64> {
    clip::one(to_geo(corners))
}

/// The area of `m`, `whole` where it is that but for the clipper's rounding.
fn area_of(m: &MultiPolygon<f64>, whole: f64) -> f64 {
    let a = m.unsigned_area();
    if (a - whole).abs() <= SAME_AREA {
        whole
    } else {
        a
    }
}

/// The outline of the flat roof of `part`, a building as it is drawn, for `ask`.
fn with_outline<T>(part: &RoofPart, ask: impl Fn(&[Point2]) -> T) -> T {
    let known = OUTLINES.with(|o| {
        let all = o.borrow();
        crate::work::tick(all.len());
        (all.iter().find(|(walls, _)| *walls == part.edges)).map(|(_, poly)| ask(poly))
    });
    known.unwrap_or_else(|| {
        let mut alone = Project::new("");
        alone.parts.push(part.clone());
        let walls = crate::own::straighten(&alone).job;
        ask(&walls.parts.first().map_or_else(Vec::new, eave_outline))
    })
}

/// Two walls whose directions turn by no more than this run in one direction:
/// `PARALLEL_EPS` of `MODEL-013`, by which the kernel tells it.
const PARALLEL_EPS: f64 = 1e-9;

/// A wall that moves out to its overhang.
#[derive(Clone, Copy)]
struct Moving {
    /// A point of the wall, and the direction it runs in.
    at: Point2,
    u: Point2,
    overhang: f64,
    /// Where it begins at the wall before it: the corner of the two, or the
    /// place where the last wall between them went.
    joint: Point2,
}

impl Moving {
    /// The line of the wall after the part `t` of its way: `q` moved onto it.
    fn line(&self, q: Point2, t: f64) -> Point2 {
        let (n, by) = (Point2::new(self.u.y, -self.u.x), self.overhang * t);
        let off = (q.x - self.at.x) * n.x + (q.y - self.at.y) * n.y;
        Point2::new(q.x + n.x * (by - off), q.y + n.y * (by - off))
    }

    /// Where the wall ends and `next` begins after the part `t` of their way:
    /// where their lines meet; at a joint in line each square out from it.
    fn corner(&self, next: &Moving, t: f64) -> [Point2; 2] {
        let turn = cross(self.u, next.u);
        let (p, q) = (self.line(next.joint, t), next.line(next.joint, t));
        if turn.abs() <= PARALLEL_EPS {
            return [p, q];
        }
        let s = cross(Point2::new(q.x - p.x, q.y - p.y), next.u) / turn;
        [Point2::new(p.x + self.u.x * s, p.y + self.u.y * s); 2]
    }
}

fn cross(a: Point2, b: Point2) -> f64 {
    a.x * b.y - a.y * b.x
}

/// The outline moved out by the overhangs, counter-clockwise, by the rule of the
/// pitched roof (`MODEL-002`), `part` with its walls on common lines
/// (`MODEL-026`): all walls move out together, one that has shrunk to a point
/// between its neighbours is gone, and a joint in line is a step. Zero-length
/// walls (direction markers) are left out.
fn eave_outline(part: &RoofPart) -> Vec<Point2> {
    let mut p = part.clone();
    p.normalize_ccw();
    let ends = p.edges.iter().skip(1).chain(p.edges.first());
    let mut walls: Vec<Moving> = (p.edges.iter().zip(ends))
        .filter_map(|(e, next)| {
            let (a, b) = (e.start, next.start);
            let len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
            (len > 1e-9).then(|| Moving {
                at: a,
                u: Point2::new((b.x - a.x) / len, (b.y - a.y) / len),
                overhang: e.overhang,
                joint: a,
            })
        })
        .collect();
    let mut now = 0.0;
    while let Some((k, t, place)) = next_gone(&walls, now) {
        take_out(&mut walls, k, place);
        shut(&mut walls, k, t);
        now = t;
    }
    let mut out = Vec::with_capacity(walls.len());
    for (i, w) in walls.iter().enumerate() {
        let before = &walls[(i + walls.len() - 1) % walls.len()];
        let [end, start] = before.corner(w, 1.0);
        if end.distance(start) > LEVEL_SLACK {
            out.push(end);
        }
        out.push(start);
    }
    out
}

/// Takes out the wall `k`, which ended at `place`: its neighbours meet there.
fn take_out(walls: &mut Vec<Moving>, k: usize, place: Point2) {
    walls.remove(k);
    let after = k % walls.len();
    walls[after].joint = place;
}

/// Whether two walls run against each other, side by side.
fn against(a: &Moving, b: &Moving) -> bool {
    cross(a.u, b.u).abs() <= PARALLEL_EPS && a.u.x * b.u.x + a.u.y * b.u.y < 0.0
}

/// The back of a recess, the wall `k` until now, is gone after the part `t` of
/// the way. Where its sides ran against each other they lie on each other now
/// and close it (`MODEL-002`): the shorter is gone too, both where they are
/// equally long, and the outline goes on where it began.
fn shut(walls: &mut Vec<Moving>, k: usize, t: f64) {
    let mut k = k;
    while walls.len() > 4 {
        let n = walls.len();
        let (one, other) = ((k + n - 1) % n, k % n);
        if !against(&walls[one], &walls[other]) {
            return;
        }
        crate::work::tick(1);
        let place = walls[other].joint;
        let from = walls[(one + n - 1) % n].corner(&walls[one], t)[1];
        let to = walls[other].corner(&walls[(other + 1) % n], t)[0];
        let longer = to.distance(place) - from.distance(place);
        if longer.abs() <= DRAWN_EPS {
            take_out(walls, other, to);
            let one = if other < one { one - 1 } else { one };
            take_out(walls, one, to);
            k = one;
        } else if longer > 0.0 {
            take_out(walls, one, from);
            k = one;
        } else {
            take_out(walls, other, to);
            k = other;
        }
    }
}

/// The first of `walls` to shrink to a point after the part `now` of their way,
/// with the part it does at and the place.
fn next_gone(walls: &[Moving], now: f64) -> Option<(usize, f64, Point2)> {
    let n = walls.len();
    crate::work::tick(n);
    if n <= 3 {
        return None;
    }
    let gone = (0..n).filter_map(|i| {
        let (before, w, next) = (&walls[(i + n - 1) % n], &walls[i], &walls[(i + 1) % n]);
        let long = |t: f64| {
            let (a, b) = (before.corner(w, t)[1], w.corner(next, t)[0]);
            (b.x - a.x) * w.u.x + (b.y - a.y) * w.u.y
        };
        // Both its ends move evenly, so its length changes evenly.
        let (is, last) = (long(now).max(0.0), long(1.0));
        (last < -LEVEL_SLACK).then(|| {
            let t = now + (1.0 - now) * is / (is - last);
            (i, t, before.corner(w, t)[1])
        })
    });
    gone.min_by(|a, b| a.1.total_cmp(&b.1))
}

fn inside(poly: &[Point2], q: Point2) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (b.x - a.x) * (q.y - a.y) / (b.y - a.y) {
            c = !c;
        }
    }
    c
}

/// Whether the flat roof of `part` takes something off for an object with
/// these corners: some of its plan lies within the outline (a window is given
/// by its one corner, which has to).
pub(crate) fn takes(part: &RoofPart, corners: &[Point2]) -> bool {
    with_outline(part, |poly| match corners {
        _ if poly.len() < 3 => false,
        [] => false,
        [q] => inside(poly, *q),
        _ => {
            !boxes_apart(&bounds(corners), &bounds(poly))
                && clip::intersection(&shape(corners), &shape(poly)).unsigned_area() > SAME_AREA
        }
    })
}

/// What a hole takes off one roof.
struct Cut<'a> {
    hole: &'a Hole<'a>,
    /// Its plan on the roof.
    lying: MultiPolygon<f64>,
}

/// What holes took together: plans that do not meet, each with its box.
#[derive(Default)]
struct Taken(Vec<(MultiPolygon<f64>, [f64; 4])>);

impl Taken {
    /// What of `lying`, within `at`, is not taken yet.
    fn beside(&self, lying: &MultiPolygon<f64>, at: &[f64; 4]) -> MultiPolygon<f64> {
        crate::work::tick(self.0.len());
        (self.0.iter())
            .filter(|(_, b)| !boxes_apart(b, at))
            .fold(lying.clone(), |rest, (m, _)| clip::difference(&rest, m))
    }

    /// Adds `lying`, within `at`: one plan with those it may meet.
    fn add(&mut self, mut lying: MultiPolygon<f64>, mut at: [f64; 4]) {
        crate::work::tick(self.0.len());
        let mut apart = Vec::with_capacity(self.0.len() + 1);
        for (m, b) in self.0.drain(..) {
            if boxes_apart(&b, &at) {
                apart.push((m, b));
            } else {
                lying = clip::union(&m, &lying);
                at = [
                    at[0].min(b[0]),
                    at[1].min(b[1]),
                    at[2].max(b[2]),
                    at[3].max(b[3]),
                ];
            }
        }
        apart.push((lying, at));
        self.0 = apart;
    }
}

/// The sides of the chimneys among `cuts` the roof `poly` ends on: all of one
/// that stands by itself, and the outline of those that meet or reach the
/// edge of the roof.
fn chimney_sides(cuts: &[Cut], poly: &[Point2]) -> Vec<(Point2, Point2)> {
    let chimneys: Vec<&Cut> = (cuts.iter())
        .filter(|c| c.hole.kind == OpeningKind::Chimney)
        .collect();
    let mut sides = Vec::new();
    let mut meeting = Vec::new();
    crate::work::tick(chimneys.len() * chimneys.len());
    for (i, c) in chimneys.iter().enumerate() {
        let corners = c.hole.corners;
        let [x0, y0, x1, y1] = c.hole.at;
        let near = [
            x0 - DRAWN_EPS,
            y0 - DRAWN_EPS,
            x1 + DRAWN_EPS,
            y1 + DRAWN_EPS,
        ];
        let alone = (chimneys.iter().enumerate())
            .all(|(k, o)| k == i || boxes_apart(&near, &o.hole.at))
            && c.hole.area == area_of(&c.lying, c.hole.area)
            && !corners.iter().any(|&q| near_boundary(poly, q, DRAWN_EPS))
            // The end of a notch may lie on a side between its corners.
            && !poly.iter().any(|&q| near_boundary(corners, q, DRAWN_EPS));
        if alone {
            let ends = corners.iter().skip(1).chain(corners.first());
            sides.extend(corners.iter().copied().zip(ends.copied()));
        } else {
            meeting.push(c.lying.clone());
        }
    }
    if !meeting.is_empty() {
        sides.extend(sides_on_roof(&clip::union_all(meeting), poly));
    }
    sides
}

/// The sides of `blocks` with roof beside them: `DRAWN_EPS` off a side, the
/// roof `poly` is there and no block. So a side on the edge of the roof or
/// against the next chimney is none, drawn exactly or to the millimetre.
fn sides_on_roof(blocks: &MultiPolygon<f64>, poly: &[Point2]) -> Vec<(Point2, Point2)> {
    let rings: Vec<Vec<Point2>> = (blocks.iter())
        .flat_map(|p| std::iter::once(p.exterior()).chain(p.interiors()))
        .map(|r| {
            let mut ring: Vec<Point2> = r.0.iter().map(|c| Point2::new(c.x, c.y)).collect();
            ring.pop();
            ring
        })
        .collect();
    let corners: Vec<Point2> = rings.iter().flatten().chain(poly).copied().collect();
    let on_roof = |q: Point2| {
        crate::work::tick(corners.len());
        inside(poly, q) && rings.iter().filter(|r| inside(r, q)).count() % 2 == 0
    };
    let mut out = Vec::new();
    for ring in &rings {
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            let len = a.distance(b);
            if len <= 0.0 {
                continue;
            }
            let u = Point2::new((b.x - a.x) / len, (b.y - a.y) / len);
            let at = |t: f64| Point2::new(a.x + u.x * t, a.y + u.y * t);
            // What is beside the side changes only at a corner close to it.
            crate::work::tick(corners.len());
            let mut stops: Vec<f64> = (corners.iter())
                .map(|q| (q.x - a.x, q.y - a.y))
                .filter(|(x, y)| (u.x * y - u.y * x).abs() <= 2.0 * DRAWN_EPS)
                .map(|(x, y)| u.x * x + u.y * y)
                .filter(|t| *t > 0.0 && *t < len)
                .collect();
            stops.push(len);
            stops.sort_unstable_by(f64::total_cmp);
            let (mut from, mut open) = (0.0, None);
            for to in stops {
                let mid = at((from + to) / 2.0);
                let roof_at = |by: f64| on_roof(Point2::new(mid.x + u.y * by, mid.y - u.x * by));
                if roof_at(DRAWN_EPS) || roof_at(-DRAWN_EPS) {
                    open.get_or_insert(from);
                } else if let Some(start) = open.take() {
                    out.push((at(start), at(from)));
                }
                from = to;
            }
            if let Some(start) = open {
                out.push((at(start), b));
            }
        }
    }
    out
}

fn part(part: &RoofPart, poly: &[Point2], holes: &[Hole], windows: &[RoofWindow]) -> RoofGeometry {
    let z = part
        .edges
        .iter()
        .map(|e| e.eave_height)
        .fold(f64::NEG_INFINITY, f64::max);
    let mut geo = RoofGeometry::default();
    if poly.len() < 3 || !z.is_finite() {
        return geo;
    }
    let p3 = |p: Point2| [p.x, p.y, z];
    let n = poly.len();
    for i in 0..n {
        geo.lines.push(RoofLine {
            kind: LineKind::Eave,
            a: p3(poly[i]),
            b: p3(poly[(i + 1) % n]),
            side: None,
        });
    }
    let (roof, roof_at) = (shape(poly), bounds(poly));
    // What the roof still has: no object takes more (`GEO-005`).
    let gross = signed_area(poly).abs();
    let mut deducted = 0.0;
    let left = |deducted: f64| (gross - deducted).max(0.0);
    let mut cuts: Vec<Cut> = Vec::new();
    let mut taken_by_holes = Taken::default();
    crate::work::tick(holes.len());
    for hole in holes.iter().filter(|h| !boxes_apart(&h.at, &roof_at)) {
        let lying = clip::intersection(&shape(hole.corners), &roof);
        let own = taken_by_holes.beside(&lying, &hole.at);
        let area = area_of(&own, hole.area).min(left(deducted));
        if area > SAME_AREA {
            deducted += area;
            // A flat roof: the plan area is the area.
            geo.openings.push(Opening {
                kind: hole.kind,
                area,
                plan_area: area,
            });
        }
        taken_by_holes.add(lying.clone(), hole.at);
        cuts.push(Cut { hole, lying });
    }
    for (a, b) in chimney_sides(&cuts, poly) {
        geo.lines.push(RoofLine {
            kind: LineKind::AbutmentFront,
            a: p3(a),
            b: p3(b),
            side: None,
        });
    }
    crate::work::tick(windows.len());
    for (window, w) in windows.iter().enumerate() {
        let sized = w.width > 0.0 && w.height > 0.0;
        if !sized || !inside(poly, Point2::new(w.x, w.y)) {
            continue;
        }
        let whole = w.width * w.height;
        let outline = window_outline(&[], w);
        let lying = clip::intersection(&shape(&outline), &roof);
        let on_roof = area_of(&taken_by_holes.beside(&lying, &bounds(&outline)), whole);
        let taken = on_roof.min(left(deducted));
        deducted += taken;
        geo.openings.push(Opening {
            kind: OpeningKind::Window,
            area: taken,
            plan_area: taken,
        });
        // The part's one face: the list and the plan sheet show the window
        // with it at its whole size, as on a pitched roof (`GEO-009`).
        geo.window_cuts.push(WindowCut {
            window,
            face: 0,
            width: w.width,
            height: w.height,
            taken,
            lost: taken,
            short: if on_roof > taken {
                vec![(0, on_roof - taken)]
            } else {
                Vec::new()
            },
        });
    }
    geo.faces.push(RoofFace {
        edge: 0,
        pitch_deg: 0.0,
        polygon: poly.iter().map(|&p| p3(p)).collect(),
        area: left(deducted),
        deducted,
        material: part
            .edges
            .first()
            .map_or(crate::model::DEFAULT_MATERIAL, |e| e.material),
    });
    geo
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::EdgeDef;

    fn wall(x: f64, y: f64, eave: f64, ov: f64) -> EdgeDef {
        EdgeDef {
            start: Point2::new(x, y),
            pitch_deg: 40.0,
            eave_height: eave,
            overhang: ov,
            half_hip: None,
            breaks: Vec::new(),
            priority: 0,
            direction_rad: None,
            clad: false,
            roof_continues: false,
            source: None,
            material: crate::model::DEFAULT_MATERIAL,
        }
    }

    // DACAD case FD2: L-shaped outline, a lower and a higher eave, one wall
    // with overhang 0.3, a 0.6 m chimney: face 82.2 m² less 0.36, eaves
    // 40 m at height 3.5, chimney sides 2.4 m WV.
    #[test]
    fn flat_roof_matches_dacad_fd2() {
        let mut p = Project::new("FD2");
        p.flat_roof = true;
        p.parts.push(RoofPart {
            height: None,
            drawn_to: 0.0,
            name: "L".into(),
            edges: vec![
                wall(0.0, 0.0, 3.0, 0.5),
                wall(10.0, 0.0, 3.0, 0.5),
                wall(10.0, 4.0, 3.5, 0.5),
                wall(6.0, 4.0, 3.5, 0.3),
                wall(6.0, 8.0, 3.0, 0.5),
                wall(0.0, 8.0, 3.0, 0.5),
            ],
        });
        p.chimneys.push(Chimney {
            corners: vec![
                Point2::new(1.0, 1.0),
                Point2::new(1.6, 1.0),
                Point2::new(1.6, 1.6),
                Point2::new(1.0, 1.6),
            ],
            height: 4.0,
        });
        let g = &generate_project(&p)[0];
        assert!((g.faces[0].area - (82.2 - 0.36)).abs() < 1e-6);
        let eave: f64 = g
            .lines
            .iter()
            .filter(|l| l.kind == LineKind::Eave)
            .map(|l| l.length())
            .sum();
        let wv: f64 = g
            .lines
            .iter()
            .filter(|l| l.kind == LineKind::AbutmentFront)
            .map(|l| l.length())
            .sum();
        assert!((eave - 40.0).abs() < 1e-9);
        assert!((wv - 2.4).abs() < 1e-9);
        assert!(g.lines.iter().all(|l| l.a[2] == 3.5));
    }
}
