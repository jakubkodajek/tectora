//! A gable past which the roof goes on (`PROD-013`): the building is a part
//! cut out of a bigger roof, and the roof's edge along that wall is the edge of
//! the drawing, not of the roof. The roof stays as it is calculated; what of its
//! verges and of the top edges of its sheds lies on that edge goes from the
//! counted lines to the uncounted.
//!
//! The edge is looked for where the core made it, not where a wall's overhang
//! would put it: of walls nearly in one line the core may give all the edge of
//! one (`MODEL-002`), and an overhang may be left out (`MODEL-024`).

use tectora_roof::PIECE_EPS;
use tectora_roof::V2;
use tectora_roof::predicates::{DRAWN_EPS, POINT_EPS, SURFACE_EPS};

use crate::geom::{Point2, signed_area};
use crate::model::{Project, RoofPart, taken_outline as outline};
use crate::planar::{Plane, inside, lerp3, near_boundary, plan};
use crate::result::{LineKind, RoofGeometry, RoofLine};

use super::rooms::parted;

/// The cosine of the turn, 10 degrees, up to which two walls beside each other
/// are one line to the user, drawn askew: the edge of the one may run on along
/// the other, and the corner they share parts it.
const IN_LINE: f64 = 0.984_807_753_012_208;

/// How far outside a line the roof is looked for, m: less than anything that
/// is drawn.
const BESIDE: f64 = 1e-3;

/// How far off a line in the drawing a point lies on it still, m.
const ON_LINE: f64 = DRAWN_EPS + SURFACE_EPS;

/// Takes the edges along the walls of `job` past which the roof goes on out
/// of the counted lines of `geos`. `job` is the job the core was given: its
/// walls lie where the lines were made.
pub(super) fn uncount(job: &Project, geos: &mut [RoofGeometry]) {
    let continues = |p: &RoofPart| p.edges.iter().any(|e| e.continues_roof());
    if !job.parts.iter().any(continues) {
        return;
    }
    // A building of two rooms got its roof room by room, each with corners of
    // its own where they meet.
    let rooms = parted(job);
    let walls_of: Vec<(usize, &RoofPart)> = match &rooms {
        Some(r) => r.with_their_building().collect(),
        None => job.parts.iter().enumerate().collect(),
    };
    let holes: Vec<Vec<Point2>> = (job.roof_openings.iter())
        .map(|o| o.corners.clone())
        .collect();
    for (k, geo) in geos.iter_mut().enumerate() {
        if geo.error.is_some() {
            continue;
        }
        let (mut along, mut corners) = (Vec::new(), Vec::new());
        for (_, part) in walls_of.iter().filter(|(of, p)| *of == k && continues(p)) {
            strips(part, &mut along, &mut corners);
        }
        if along.is_empty() {
            continue;
        }
        let roof = Own::of(geo, &holes);
        let (mut counted, mut uncounted) = (Vec::with_capacity(geo.lines.len()), Vec::new());
        for line in &geo.lines {
            // A line without a length lies along no wall.
            if !matches!(line.kind, LineKind::Verge | LineKind::Pult) || line.length() <= PIECE_EPS
            {
                counted.push(line.clone());
                continue;
            }
            crate::work::tick(along.len() + corners.len());
            let edges: Vec<RoofEdge> = (along.iter())
                .filter_map(|s| s.edge(line, &roof))
                .chain(corners.iter().filter_map(|c| c.edge(line, &roof)))
                .collect();
            for (from, to, left_out) in stretches(line, &edges) {
                // An end of the line stays the very point it was.
                let at = |t: f64| match t {
                    0.0 => line.a,
                    1.0 => line.b,
                    t => lerp3(line.a, line.b, t),
                };
                let mut piece = line.clone();
                (piece.a, piece.b) = (at(from), at(to));
                if left_out {
                    uncounted.push(piece);
                } else {
                    counted.push(piece);
                }
            }
        }
        geo.lines = counted;
        geo.uncounted_lines = uncounted;
    }
}

/// `p` in plan.
fn flat(p: [f64; 3]) -> V2 {
    V2::new(p[0], p[1])
}

/// A face of the building's own roof, with its plan and its plane.
struct OwnFace<'a> {
    polygon: &'a [[f64; 3]],
    plan: Vec<Point2>,
    plane: Plane,
}

/// The building's own roof, to tell its outer edge from other lines.
struct Own<'a> {
    /// A dormer's faces belong to no wall and are none of these.
    faces: Vec<OwnFace<'a>>,
    /// The outlines of the job's roof openings.
    holes: &'a [Vec<Point2>],
}

impl<'a> Own<'a> {
    fn of(geo: &'a RoofGeometry, holes: &'a [Vec<Point2>]) -> Self {
        Own {
            faces: (geo.faces.iter())
                .filter(|f| f.edge != usize::MAX && f.polygon.len() >= 3)
                .map(|f| OwnFace {
                    polygon: &f.polygon,
                    plan: plan(f),
                    plane: Plane::of(f),
                })
                .collect(),
            holes,
        }
    }

    /// Whether the stretch `from`-`to` of `line` is an edge of this roof and
    /// not a dormer's, and no roof goes on beside it on the side `outward`,
    /// nor an opening ends it.
    fn ends_at(&self, line: &RoofLine, (from, to): (f64, f64), outward: V2) -> bool {
        let m = lerp3(line.a, line.b, (from + to) / 2.0);
        let out = flat(m) + outward * BESIDE;
        let (at, out) = (Point2::new(m[0], m[1]), Point2::new(out.x, out.y));
        crate::work::tick(self.faces.iter().map(|f| f.plan.len()).sum());
        let has_side = |polygon: &[[f64; 3]]| {
            let n = polygon.len();
            (0..n).any(|i| off_side(m, polygon[i], polygon[(i + 1) % n]) <= ON_LINE)
        };
        let goes_on = |f: &OwnFace| inside(&f.plan, out) && (f.plane.z(at) - m[2]).abs() <= ON_LINE;
        self.faces.iter().any(|f| has_side(f.polygon))
            && !self.faces.iter().any(|f| goes_on(f))
            && !self.of_an_opening(line)
    }

    /// Whether `line` lies wholly on one side of an opening: that side made it.
    fn of_an_opening(&self, line: &RoofLine) -> bool {
        let ends = [line.a, line.b].map(|p| Point2::new(p[0], p[1]));
        self.holes.iter().any(|h| {
            crate::work::tick(h.len());
            (0..h.len()).any(|i| {
                let side = [h[i], h[(i + 1) % h.len()]];
                ends.iter().all(|&p| near_boundary(&side, p, ON_LINE))
            })
        })
    }
}

/// How far `p` lies from the straight piece `a`-`b` in space.
fn off_side(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let sub = |x: [f64; 3], y: [f64; 3]| [x[0] - y[0], x[1] - y[1], x[2] - y[2]];
    let dot = |x: [f64; 3], y: [f64; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    let (d, to) = (sub(b, a), sub(p, a));
    let t = dot(to, d) / dot(d, d);
    // A side without a length is its corner.
    let t = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let w = sub(p, lerp3(a, b, t));
    dot(w, w).sqrt()
}

/// A half of the plan: what lies at most `at` along `way`.
struct Half {
    way: V2,
    at: f64,
}

impl Half {
    /// What lies at most `by` from `p` along `way`.
    fn up_to(way: V2, p: V2, by: f64) -> Self {
        let at = way.dot(p) + by;
        Half { way, at }
    }

    /// The part of `a`-`b` in this half, within `span` of it.
    fn cut(&self, (a, b): (V2, V2), span: (f64, f64)) -> Option<(f64, f64)> {
        let (p, q) = (self.way.dot(a) - self.at, self.way.dot(b) - self.at);
        let (s, t) = match (p <= 0.0, q <= 0.0) {
            (true, true) => span,
            (false, false) => return None,
            (true, false) => (span.0, span.1.min(p / (p - q))),
            (false, true) => (span.0.max(p / (p - q)), span.1),
        };
        (t > s).then_some((s, t))
    }
}

/// An end of a wall's strip.
enum End {
    /// The corner shared with a wall in its line, which parts them.
    Shared(Half),
    /// Where the edge of a wall that turns away stands: at the wall's own
    /// overhang and, for an inside corner, the depth it goes out to and the
    /// half with that overhang left out.
    Turns(Half, Option<(f64, Half)>),
}

/// The strip outward of a continuing wall in which the roof's edge along it lies.
struct Strip {
    along: V2,
    outward: V2,
    /// From the wall's line to the widest overhang of the walls in its line.
    depth: [Half; 2],
    ends: [End; 2],
}

/// The corner between two continuing walls in one line, and the strip there.
struct Shared {
    along: V2,
    corner: V2,
    outward: V2,
    depth: [Half; 2],
}

/// The stretch of `line` that is edge of the drawing.
fn stretch_of(line: &RoofLine, (from, to): (f64, f64)) -> Option<RoofEdge> {
    let (a, b) = (flat(line.a), flat(line.b));
    let along = (b - a).unit()?;
    let length = (b - a).len();
    Some(RoofEdge {
        from: a + along * (length * from),
        along,
        length: length * (to - from),
    })
}

impl Strip {
    /// The stretch of `line` in this strip, where the building's roof ends.
    fn edge(&self, line: &RoofLine, roof: &Own) -> Option<RoofEdge> {
        let (a, b) = (flat(line.a), flat(line.b));
        if (b - a).unit()?.dot(self.along).abs() < IN_LINE {
            return None;
        }
        let mut span = (0.0, 1.0);
        for half in &self.depth {
            span = half.cut((a, b), span)?;
        }
        let middle = flat(lerp3(line.a, line.b, (span.0 + span.1) / 2.0));
        let out = self.outward.dot(middle) + self.depth[0].at - ON_LINE;
        for end in &self.ends {
            let half = match end {
                End::Turns(_, Some((depth, near))) if out + ON_LINE < *depth => near,
                End::Shared(half) | End::Turns(half, _) => half,
            };
            span = half.cut((a, b), span)?;
        }
        (roof.ends_at(line, span, self.outward)).then(|| stretch_of(line, span))?
    }
}

impl Shared {
    /// `line` where it is the step across the corner, from the edge of the one
    /// wall to that of the other.
    fn edge(&self, line: &RoofLine, roof: &Own) -> Option<RoofEdge> {
        let (a, b) = (flat(line.a), flat(line.b));
        let on = |p: V2| self.along.dot(p - self.corner).abs() <= ON_LINE;
        if !(on(a) && on(b)) || (b - a).unit()?.dot(self.outward).abs() < IN_LINE {
            return None;
        }
        for half in &self.depth {
            half.cut((a, b), (0.0, 1.0)).filter(|s| *s == (0.0, 1.0))?;
        }
        let ends = [1.0, -1.0].map(|way| roof.ends_at(line, (0.0, 1.0), self.along * way));
        (ends[0] || ends[1]).then(|| stretch_of(line, (0.0, 1.0)))?
    }
}

/// The strips along the walls of `part` past which the roof goes on, and the
/// corners between two of them in one line.
fn strips(part: &RoofPart, along: &mut Vec<Strip>, corners: &mut Vec<Shared>) {
    let points = outline(part);
    // The building lies to the left of its walls, or to the right of them in one
    // drawn clockwise.
    let turn = if signed_area(&points) < 0.0 {
        -1.0
    } else {
        1.0
    };
    let n = points.len();
    let at = |i: usize| points.get(i % n).map(|c| V2::new(c.x, c.y));
    // The walls as drawn: a direction change is none (`INP-007`), nor one shorter
    // than is drawn.
    let mut walls: Vec<Wall> = Vec::with_capacity(n);
    for (i, e) in part.edges.iter().enumerate() {
        let (Some(a), Some(b)) = (at(i), at(i + 1)) else {
            continue;
        };
        if let Some(way) = (b - a).unit().filter(|_| (b - a).len() > DRAWN_EPS) {
            walls.push(Wall {
                ends: [a, b],
                way,
                overhang: e.overhang,
                continues: e.continues_roof(),
            });
        }
    }
    let n = walls.len();
    if n < 3 {
        return;
    }
    let in_line = |i: usize, j: usize| walls[i].way.dot(walls[j].way) >= IN_LINE;
    for (i, w) in walls.iter().enumerate().filter(|(_, w)| w.continues) {
        let (before, after) = ((i + n - 1) % n, (i + 1) % n);
        // The widest overhang of the walls that make one line with this one.
        let mut widest = w.overhang;
        for step in [n - 1, 1] {
            let (mut j, mut k) = (i, (i + step) % n);
            let mut seen = 0;
            while k != i && in_line(j, k) && in_line(i, k) {
                widest = widest.max(walls[k].overhang);
                (j, k) = (k, (k + step) % n);
                seen += 1;
            }
            crate::work::tick(seen);
        }
        let outward = w.way.left() * -turn;
        let depth = || {
            [
                Half::up_to(outward * -1.0, w.ends[0], ON_LINE),
                Half::up_to(outward, w.ends[0], widest + ON_LINE),
            ]
        };
        // Beside the wall `j`, which goes on at `corner` the way `way`: 1 at this
        // wall's end, -1 at its start.
        let end = |j: usize, corner: V2, way: f64| {
            let next = &walls[j];
            if in_line(i, j) {
                let both = (w.way + next.way).unit().unwrap_or(w.way);
                return End::Shared(Half::up_to(both * way, corner, 0.0));
            }
            let out = next.way.left() * -turn;
            if out.dot(w.way * way) >= 0.0 {
                return End::Turns(Half::up_to(out, corner, next.overhang + ON_LINE), None);
            }
            // An inside corner: the edge runs up to the wall that goes out.
            let up_to = |by: f64| Half::up_to(out * -1.0, corner, ON_LINE - by);
            let deep = outward.dot(next.way * way) * (next.ends[1] - next.ends[0]).len();
            End::Turns(up_to(next.overhang), Some((deep, up_to(0.0))))
        };
        along.push(Strip {
            along: w.way,
            outward,
            depth: depth(),
            ends: [end(before, w.ends[0], -1.0), end(after, w.ends[1], 1.0)],
        });
        if walls[after].continues && in_line(i, after) {
            corners.push(Shared {
                along: (w.way + walls[after].way).unit().unwrap_or(w.way),
                corner: w.ends[1],
                outward,
                depth: depth(),
            });
        }
    }
}

/// A wall as drawn.
struct Wall {
    ends: [V2; 2],
    /// The way it runs, a unit.
    way: V2,
    overhang: f64,
    continues: bool,
}

/// A stretch of the edge a roof has along a continuing wall, in plan.
struct RoofEdge {
    from: V2,
    /// The way it runs, a unit.
    along: V2,
    length: f64,
}

impl RoofEdge {
    /// Where `p` lies along the edge, if it lies on its line.
    fn at(&self, p: V2) -> Option<f64> {
        let d = p - self.from;
        (self.along.cross(d).abs() <= PIECE_EPS).then(|| self.along.dot(d))
    }

    /// The stretch of the line `a`-`b` on this edge, as parts of the line.
    fn covers(&self, line: &RoofLine) -> Option<(f64, f64)> {
        let end = |p: [f64; 3]| self.at(V2::new(p[0], p[1]));
        let (a, b) = (end(line.a)?, end(line.b)?);
        // One that stands upright lies along no wall.
        if (b - a).abs() <= POINT_EPS {
            return None;
        }
        let of = |s: f64| ((s - a) / (b - a)).clamp(0.0, 1.0);
        let (s, t) = (of(0.0), of(self.length));
        let (s, t) = (s.min(t), s.max(t));
        (t > s).then_some((s, t))
    }
}

/// `line` in stretches from its start to its end, as parts of it, each
/// with whether it lies on one of `edges`. A stretch no longer than a line that
/// is drawn goes with the longer one beside it.
fn stretches(line: &RoofLine, edges: &[RoofEdge]) -> Vec<(f64, f64, bool)> {
    let mut on: Vec<(f64, f64)> = edges.iter().filter_map(|e| e.covers(line)).collect();
    on.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64, bool)> = Vec::new();
    let mut to = 0.0;
    for (s, t) in on {
        if s > to {
            out.push((to, s, false));
        }
        if t > to {
            out.push((s.max(to), t, true));
            to = t;
        }
    }
    if to < 1.0 {
        out.push((to, 1.0, false));
    }
    let joined = |out: &mut Vec<(f64, f64, bool)>| {
        out.dedup_by(|next, last| {
            let same = next.2 == last.2;
            if same {
                last.1 = next.1;
            }
            same
        });
    };
    joined(&mut out);
    let shortest = (DRAWN_EPS + SURFACE_EPS) / line.length();
    let size = |s: &(f64, f64, bool)| s.1 - s.0;
    while out.len() > 1 {
        let Some(k) = (0..out.len()).min_by(|&i, &j| size(&out[i]).total_cmp(&size(&out[j])))
        else {
            break;
        };
        if size(&out[k]) > shortest {
            break;
        }
        crate::work::tick(out.len());
        // The stretches beside it are of the other kind, and one with it now.
        out[k].2 = !out[k].2;
        joined(&mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verge(length: f64) -> RoofLine {
        RoofLine::new(LineKind::Verge, [0.0; 3], [length, 0.0, 0.0])
    }

    fn edge(from: f64, to: f64) -> RoofEdge {
        RoofEdge {
            from: V2::new(from, 0.0),
            along: V2::new(1.0, 0.0),
            length: to - from,
        }
    }

    /// Two continuing walls in one line leave out one stretch, also where a hair
    /// lies between them, and a sliver goes with what is beside it.
    #[test]
    fn walls_side_by_side_leave_out_one_stretch() {
        let parts = |edges: &[RoofEdge]| -> Vec<(i64, i64, bool)> {
            let mm = |t: f64| (t * 1e4).round() as i64;
            (stretches(&verge(10.0), edges).into_iter())
                .map(|(s, t, on)| (mm(s), mm(t), on))
                .collect()
        };
        let one = [(0, 6000, true), (6000, 10000, false)];
        assert_eq!(parts(&[edge(-1.0, 3.0), edge(3.0, 6.0)]), one);
        assert_eq!(parts(&[edge(3.001, 6.0), edge(-1.0, 3.0)]), one);
        assert_eq!(parts(&[edge(-1.0, 6.0), edge(2.0, 3.0)]), one);
        assert_eq!(parts(&[edge(0.004, 9.997)]), [(0, 10000, true)]);
        assert_eq!(parts(&[edge(9.996, 12.0)]), [(0, 10000, false)]);
        assert_eq!(parts(&[edge(11.0, 12.0)]), [(0, 10000, false)]);
        assert_eq!(parts(&[]), [(0, 10000, false)]);
    }

    /// The other way round a line is cut at the same places.
    #[test]
    fn a_line_that_runs_against_the_wall_is_cut_alike() {
        let mut l = verge(10.0);
        std::mem::swap(&mut l.a, &mut l.b);
        let got = stretches(&l, &[edge(-1.0, 4.0)]);
        assert_eq!(got.len(), 2, "{got:?}");
        assert!((got[0].1 - 0.6).abs() < 1e-12 && !got[0].2 && got[1].2);
    }

    fn job(walls: &[(f64, f64, f64, f64)]) -> Project {
        let mut p = Project::new("job");
        let wall = |&(x, y, pitch, overhang): &(f64, f64, f64, f64)| {
            crate::edit::plain_edge(crate::geom::Point2::new(x, y), pitch, 3.0, overhang)
        };
        p.parts
            .push(RoofPart::new("B", walls.iter().map(wall).collect()));
        p
    }

    /// The lengths of the uncounted lines of `p` with the walls `on` told to
    /// continue, after a check that no length is lost.
    fn left_out(p: &Project, on: &[usize]) -> f64 {
        let sum = |ls: &[RoofLine]| ls.iter().map(RoofLine::length).sum::<f64>();
        let plain = crate::calc::generate_project(p);
        let mut p = p.clone();
        on.iter()
            .for_each(|&i| p.parts[0].edges[i].roof_continues = true);
        let geos = crate::calc::generate_project(&p);
        assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
        let (l, u) = (sum(&geos[0].lines), sum(&geos[0].uncounted_lines));
        assert!((l + u - sum(&plain[0].lines)).abs() < 1e-9);
        assert_eq!(
            geos[0].quantities().ridge_height,
            plain[0].quantities().ridge_height
        );
        u
    }

    /// Two houses of 6 x 4 m in one outline, meeting at the corner (6, 4) alone.
    /// The west gable's verges run 2.5 m in plan each. The first house's east
    /// verge starts at its south eave, y = -0.5, and past the ridge it goes down
    /// to y = 4, where the second house's south plane, which has the same height
    /// there, takes over: 4.5 m in plan. Its room ends the edge at its own north
    /// eave; the wall that follows in the outline would end it at y = 3.5.
    #[test]
    fn a_room_ends_its_roof_edge_at_its_own_corner() {
        let g = 90.0;
        let p = job(&[
            (0.0, 0.0, 40.0, 0.5),
            (6.0, 0.0, g, 0.5),
            (6.0, 4.0, 40.0, 0.5),
            (12.0, 4.0, g, 0.5),
            (12.0, 8.0, 40.0, 0.5),
            (6.0, 8.0, g, 0.5),
            (6.0, 4.0, 40.0, 0.5),
            (0.0, 4.0, g, 0.5),
        ]);
        let v = 5.0 / 40f64.to_radians().cos();
        let far = left_out(&p, &[7]);
        assert!((far - v).abs() < 1e-6, "{far} {v}");
        let near = left_out(&p, &[1]);
        assert!((near - 0.9 * v).abs() < 1e-6, "{near} {v}");
    }

    /// A lean-to is as high as before with every gable continuing, and its top
    /// edge, 4 m along the north wall, is left out with the two sides of
    /// `3 / cos 10`; walls in one line with other overhangs share the corner
    /// between them.
    #[test]
    fn a_lean_to_and_a_stepped_overhang_keep_their_roof() {
        let shed = job(&[
            (0.0, 0.0, 10.0, 0.0),
            (4.0, 0.0, 90.0, 0.0),
            (4.0, 3.0, 90.0, 0.0),
            (0.0, 3.0, 90.0, 0.0),
        ]);
        let u = left_out(&shed, &[1, 2, 3]);
        let edges = 6.0 / 10f64.to_radians().cos() + 4.0;
        assert!((u - edges).abs() < 1e-6, "{u} {edges}");
        // The south half of the gable has 0.5 m of overhang, the north half none.
        let p = job(&[
            (0.0, 0.0, 40.0, 0.5),
            (10.0, 0.0, 90.0, 0.5),
            (10.0001, 4.0, 90.0, 0.0),
            (10.0, 8.0, 40.0, 0.5),
            (0.0, 8.0, 90.0, 0.5),
        ]);
        let half = 4.5 / 40f64.to_radians().cos();
        for wall in [1, 2] {
            let u = left_out(&p, &[wall]);
            assert!((u - half).abs() < 1e-3, "wall {wall}: {u} {half}");
        }
    }
}
