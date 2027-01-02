//! A gable past which the roof goes on (`PROD-013`): the building is a part
//! cut out of a bigger roof, and the roof's edge along that wall is the edge of
//! the drawing, not of the roof. The roof stays as it is calculated; what of its
//! verges and of the top edges of its sheds lies on that edge goes from the
//! counted lines to the uncounted, and with it what joins the edges of two such
//! walls that follow each other.
//!
//! The edge is looked for where the core made it, not where a wall's overhang
//! would put it: of walls nearly in one line the core may give all the edge of
//! one (`MODEL-002`), and an overhang may be left out (`MODEL-024`).

use std::cell::OnceCell;
use std::f64::consts::{FRAC_1_SQRT_2, PI};

use tectora_roof::PIECE_EPS;
use tectora_roof::V2;
use tectora_roof::predicates::{DRAWN_EPS, POINT_EPS, SURFACE_EPS};

use crate::geom::{Point2, signed_area};
use crate::model::{Project, RoofPart, taken_outline as outline};
use crate::planar::{Plane, inside, lerp3, plan};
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
/// walls lie where the lines were made. `roofs` calculates it again, asked only
/// where a side of a roof opening lies on such an edge.
pub(super) fn uncount(
    job: &Project,
    geos: &mut [RoofGeometry],
    roofs: impl Fn(&Project) -> Vec<RoofGeometry>,
) {
    let continues = |p: &RoofPart| p.edges.iter().any(|e| e.continues_roof());
    if !job.parts.iter().any(continues) {
        return;
    }
    // A building of two rooms got its roof room by room, each with corners of
    // its own where they meet.
    let rooms = parted(job);
    let walls_of: Vec<(usize, &RoofPart, Option<&[usize]>)> = match &rooms {
        Some(r) => (r.with_their_walls())
            .map(|(k, p, walls)| (k, p, Some(walls)))
            .collect(),
        None => (job.parts.iter().enumerate())
            .map(|(k, p)| (k, p, None))
            .collect(),
    };
    let holes: Vec<Vec<Point2>> = (job.roof_openings.iter())
        .map(|o| o.corners.clone())
        .collect();
    // What takes a stretch out of a line of the roof; the towers' shafts are
    // among the chimneys.
    let cuts: Vec<Vec<Point2>> = (holes.iter().cloned())
        .chain(job.chimneys.iter().map(|c| c.corners.clone()))
        .collect();
    let unopened = OnceCell::new();
    for (k, geo) in geos.iter_mut().enumerate() {
        if geo.error.is_some() {
            continue;
        }
        let mut along = Vec::new();
        // Which walls follow each other the outline of the building says: two of
        // one room may only share the corner where it touches itself.
        let places = job.parts.get(k).map(places).unwrap_or_default();
        for (_, part, walls) in (walls_of.iter()).filter(|(of, p, _)| *of == k && continues(p)) {
            let place = |i: usize| {
                let i = walls.map_or(Some(i), |w| w.get(i).copied())?;
                places.get(i).copied()
            };
            strips(part, place, &mut along);
        }
        if along.is_empty() {
            continue;
        }
        let whole = || {
            let geos = unopened.get_or_init(|| {
                crate::work::again(|| {
                    let mut p = job.clone();
                    p.roof_openings.clear();
                    roofs(&p)
                })
            });
            let geos: &Vec<RoofGeometry> = geos.as_ref()?;
            Some(geos.get(k).map_or_else(Vec::new, own_faces))
        };
        let roof = Own {
            faces: own_faces(geo),
            holes: &holes,
            whole: &whole,
        };
        let mut pieces = Vec::with_capacity(geo.lines.len());
        for line in &geo.lines {
            parts_of(line, &along, &roof, &mut pieces);
        }
        leave_out_joints(&mut pieces, &along, &roof, &cuts);
        let (out, counted): (Vec<Piece>, Vec<Piece>) = pieces.into_iter().partition(|p| p.left_out);
        geo.lines = counted.into_iter().map(|p| p.line).collect();
        geo.uncounted_lines = out.into_iter().map(|p| p.line).collect();
    }
}

/// A continuing wall: the run of such walls it is in, and its place there the
/// way round with the building to the left.
#[derive(Clone, Copy, PartialEq)]
struct Place {
    run: usize,
    at: usize,
}

/// A line of the roof or a part of one.
struct Piece {
    line: RoofLine,
    left_out: bool,
    /// The continuing walls whose edge it is at its start and at its end.
    of: Option<[Place; 2]>,
}

/// Adds `line` to `out` in the pieces the strips `along` part it in.
fn parts_of(line: &RoofLine, along: &[Strip], roof: &Own, out: &mut Vec<Piece>) {
    let whole = |line: &RoofLine| Piece {
        line: line.clone(),
        left_out: false,
        of: None,
    };
    // A line without a length lies along no wall.
    if !matches!(line.kind, LineKind::Verge | LineKind::Pult) || line.length() <= PIECE_EPS {
        out.push(whole(line));
        return;
    }
    crate::work::tick(along.len());
    let (mut edges, mut of) = (Vec::new(), Vec::new());
    for strip in along {
        let Some(span) = strip.span(line) else {
            continue;
        };
        let own = roof.ending(line, span, strip.outward);
        if own.is_empty() {
            continue;
        }
        // A hair past its corner makes a wall no edge.
        let drawn = |(s, t): &(f64, f64)| (t - s) * line.length() > ON_LINE;
        of.extend((own.iter().copied().filter(drawn)).map(|c| (c, strip.place)));
        let on = strip.runs_on(line, span, along, roof);
        edges.extend((own.into_iter().chain(on)).filter_map(|s| stretch_of(line, s)));
    }
    for (from, to, left_out) in stretches(line, &edges) {
        // An end of the line stays the very point it was.
        let at = |t: f64| match t {
            0.0 => line.a,
            1.0 => line.b,
            t => lerp3(line.a, line.b, t),
        };
        let mut piece = whole(line);
        (piece.line.a, piece.line.b) = (at(from), at(to));
        piece.left_out = left_out;
        let on = || of.iter().filter(|((s, t), _)| *t > from && *s < to);
        let first = on().min_by(|a, b| a.0.0.total_cmp(&b.0.0));
        let last = on().max_by(|a, b| a.0.1.total_cmp(&b.0.1));
        if let (true, Some(a), Some(b)) = (left_out, first, last) {
            piece.of = Some([a.1, b.1]);
        }
        out.push(piece);
    }
}

/// A piece of the roof's outer edge, the way round with the roof to its left.
struct Outer {
    ends: [V2; 2],
    heights: [f64; 2],
    of: Option<[Place; 2]>,
    piece: usize,
}

impl Outer {
    /// From its start to its end.
    fn way(&self) -> V2 {
        self.ends[1] - self.ends[0]
    }

    /// The piece of `outer`, but those `passed`, with which the building's outer
    /// boundary goes on where this one ends. Of several that start there it is the
    /// one farthest to the right, where no roof is: another runs back over a
    /// lower roof.
    fn next<'a>(&self, outer: &'a [Outer], passed: &[usize]) -> Option<&'a Outer> {
        let far = |o: &Outer| (o.ends[0] - self.ends[1]).len();
        let near =
            || (outer.iter()).filter(|o| far(o) <= 2.0 * ON_LINE && !passed.contains(&o.piece));
        let nearest = near().map(far).min_by(f64::total_cmp)?;
        let here = || near().filter(|o| far(o) <= nearest + POINT_EPS);
        let way = self.way();
        let to_the_left = |o: &Outer| {
            let on = o.way();
            // Straight back is the last to take, to whichever side a hair turns it.
            if way.dot(on) < 0.0 && one_line(way, on) {
                return PI;
            }
            way.cross(on).atan2(way.dot(on))
        };
        let outermost = here().min_by(|a, b| to_the_left(a).total_cmp(&to_the_left(b)))?;
        // Of edges over each other a continuing wall's, or else the one at the
        // height this one ends at.
        let over =
            |o: &&Outer| outermost.way().dot(o.way()) > 0.0 && one_line(outermost.way(), o.way());
        let step = |o: &Outer| (o.heights[0] - self.heights[1]).abs();
        (here().filter(over)).min_by(|a, b| {
            let own = |o: &Outer| o.of.is_none();
            (own(a).cmp(&own(b))).then(step(a).total_cmp(&step(b)))
        })
    }
}

/// Whether two pieces that go from one point the ways `a` and `b`, or against
/// each other, lie on one line as far as the shorter goes.
fn one_line(a: V2, b: V2) -> bool {
    a.cross(b).abs() <= ON_LINE * a.len().max(b.len())
}

/// Leaves out what joins the edges of two continuing walls of one run: the
/// pieces of the roof's outer edge between them, whatever their code. Another
/// wall's edge is never between them, for the walls of a run follow each other.
/// Where a chimney or an opening of `cuts` took a stretch out of the edge, the
/// edge goes on over it.
fn leave_out_joints(pieces: &mut [Piece], along: &[Strip], roof: &Own, cuts: &[Vec<Point2>]) {
    // The edge of the one or the other may be taken out whole: it is no piece.
    let on_a_piece = |of: &Strip| {
        let places = pieces.iter().filter_map(|p| p.of).flatten();
        !cuts.is_empty() || places.into_iter().any(|p| p == of.place)
    };
    let places = || along.iter().filter(|s| on_a_piece(s)).map(|s| s.place);
    if !places().any(|a| places().any(|b| a.run == b.run && a.at != b.at)) {
        return;
    }
    let mut outer: Vec<Outer> = Vec::new();
    for (i, p) in pieces.iter().enumerate() {
        use LineKind::{Abutment, AbutmentBack, AbutmentFront, AbutmentSide, Eave, Pult, Verge};
        let edge = matches!(
            p.line.kind,
            Verge | Pult | Eave | Abutment | AbutmentBack | AbutmentFront | AbutmentSide
        );
        if let Some(turned) = edge.then(|| roof.turned(&p.line)).flatten() {
            let (mut ends, mut of) = ([flat(p.line.a), flat(p.line.b)], p.of);
            if turned {
                ends.reverse();
                of.iter_mut().for_each(|of| of.reverse());
            }
            let mut heights = [p.line.a[2], p.line.b[2]];
            if turned {
                heights.reverse();
            }
            outer.push(Outer {
                ends,
                heights,
                of,
                piece: i,
            });
        }
    }
    let n = pieces.len();
    roof.bridge(cuts, along, &mut outer);
    for start in &outer {
        let Some(from) = start.of else { continue };
        let (mut last, mut between) = (start, Vec::new());
        // Forward along the edge to the next piece of a continuing wall.
        let to = loop {
            crate::work::tick(outer.len());
            match last.next(&outer, &between) {
                Some(o) if o.of.is_some() => break o.of,
                Some(o) => {
                    between.push(o.piece);
                    last = o;
                }
                None => break None,
            }
        };
        // A step beside one wall joins the edges of two where the pieces do: one
        // comes from the wall before it or the other goes on to the next.
        // The far end of an edge may lie on a wall of another run, whose place says
        // nothing here.
        let joins = |to: [Place; 2]| {
            let run = from[1].run;
            let first = if from[0].run == run { from[0] } else { from[1] };
            let last = if to[1].run == run { to[1] } else { to[0] };
            to[0].run == run && from[1].at <= to[0].at && first.at < last.at
        };
        if to.is_some_and(joins) {
            // A stretch that was taken out is no piece.
            for i in between.into_iter().filter(|i| *i < n) {
                use LineKind::{Eave, Pult, Verge};
                let line = &pieces[i].line;
                if matches!(line.kind, Verge | Pult | Eave) && roof.makes(line) {
                    pieces[i].left_out = true;
                }
            }
        }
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

/// The faces of `geo` that are the building's own: a dormer's belong to no wall.
fn own_faces(geo: &RoofGeometry) -> Vec<OwnFace<'_>> {
    (geo.faces.iter())
        .filter(|f| f.edge != usize::MAX && f.polygon.len() >= 3)
        .map(|f| OwnFace {
            polygon: &f.polygon,
            plan: plan(f),
            plane: Plane::of(f),
        })
        .collect()
}

/// Whether one of `faces` goes on from `m`, a point of a line, to the side
/// `out` of it.
fn goes_on(faces: &[OwnFace], m: [f64; 3], out: V2) -> bool {
    crate::work::tick(faces.iter().map(|f| f.plan.len()).sum());
    let to = flat(m) + out * BESIDE;
    let (at, to) = (Point2::new(m[0], m[1]), Point2::new(to.x, to.y));
    (faces.iter()).any(|f| inside(&f.plan, to) && (f.plane.z(at) - m[2]).abs() <= ON_LINE)
}

/// The building's own roof, to tell its outer edge from other lines.
struct Own<'a> {
    faces: Vec<OwnFace<'a>>,
    /// The outlines of the job's roof openings.
    holes: &'a [Vec<Point2>],
    /// Its own faces as they are without any opening; `None` where finding out
    /// takes too long.
    whole: &'a dyn Fn() -> Option<Vec<OwnFace<'a>>>,
}

impl Own<'_> {
    /// Whether `m`, a point of a line, lies on a side of this roof and not of a
    /// dormer.
    fn has(&self, m: [f64; 3]) -> bool {
        crate::work::tick(self.faces.iter().map(|f| f.plan.len()).sum());
        self.faces.iter().any(|f| {
            let n = f.polygon.len();
            (0..n).any(|i| off_side(m, f.polygon[i], f.polygon[(i + 1) % n]) <= ON_LINE)
        })
    }

    /// Whether `line`, an outer edge of this roof, runs with the roof to its
    /// right; none where the roof lies on both sides of it or on none.
    fn turned(&self, line: &RoofLine) -> Option<bool> {
        let left = (flat(line.b) - flat(line.a)).unit()?.left();
        let m = lerp3(line.a, line.b, 0.5);
        let sides = [left, left * -1.0].map(|out| goes_on(&self.faces, m, out));
        (sides[0] != sides[1]).then_some(sides[1])
    }

    /// Adds to `outer` the stretches of this roof's outer edge that one of
    /// `cuts` took out of the lines, numbered after every piece there is. One
    /// along a strip of `along` is its wall's edge like a line there.
    fn bridge(&self, cuts: &[Vec<Point2>], along: &[Strip], outer: &mut Vec<Outer>) {
        if cuts.is_empty() {
            return;
        }
        let corners: usize = cuts.iter().map(Vec::len).sum();
        let lines = outer.len();
        for f in &self.faces {
            for i in 0..f.polygon.len() {
                let (a, b) = (f.polygon[i], f.polygon[(i + 1) % f.polygon.len()]);
                let long = (flat(b) - flat(a)).len();
                crate::work::tick(corners + lines);
                if long <= ON_LINE || !(cuts.iter()).any(|c| meets(c, flat(a), flat(b))) {
                    continue;
                }
                let side = |a: [f64; 3], b: [f64; 3]| RoofLine::new(LineKind::Verge, a, b);
                let whole = side(a, b);
                // What of the side no line has.
                let mut free = vec![(0.0, 1.0)];
                for o in &outer[..lines] {
                    let ends = o.ends.map(|p| Point2::new(p.x, p.y));
                    if let Some((s, t)) = beside(&whole, ends) {
                        free = (free.into_iter())
                            .flat_map(|(u, v): (f64, f64)| [(u, v.min(s)), (u.max(t), v)])
                            .filter(|(u, v)| (v - u) * long > ON_LINE)
                            .collect();
                    }
                }
                if free.is_empty() {
                    continue;
                }
                // At another face's corner a ridge may run on as an outer edge.
                let mut parts = vec![0.0, 1.0];
                for c in self.faces.iter().flat_map(|f| f.polygon) {
                    if off_side(*c, a, b) <= ON_LINE {
                        let way = flat(b) - flat(a);
                        let t = (flat(*c) - flat(a)).dot(way) / (long * long);
                        parts.push(t.clamp(0.0, 1.0));
                    }
                }
                crate::work::tick(self.faces.iter().map(|f| f.polygon.len()).sum());
                parts.sort_by(f64::total_cmp);
                for (s, t) in free {
                    for w in parts.windows(2) {
                        let (s, t) = (s.max(w[0]), t.min(w[1]));
                        if (t - s) * long <= ON_LINE {
                            continue;
                        }
                        let (p, q) = (lerp3(a, b, s), lerp3(a, b, t));
                        let m = lerp3(p, q, 0.5);
                        if !(cuts.iter()).any(|c| on_or_in(c, Point2::new(m[0], m[1]))) {
                            continue;
                        }
                        let Some(turned) = self.turned(&side(p, q)) else {
                            continue;
                        };
                        let (p, q) = if turned { (q, p) } else { (p, q) };
                        // Level with the roof rising from it: an eave, no wall's
                        // edge here, as no line of one is.
                        let inward = flat(m) + (flat(q) - flat(p)).left();
                        let rise = f.plane.z(Point2::new(inward.x, inward.y)) - m[2];
                        let mut line = side(p, q);
                        if (q[2] - p[2]).abs() <= ON_LINE && rise > ON_LINE * (t - s) * long {
                            line.kind = LineKind::Eave;
                        }
                        let mut stretch = Vec::new();
                        parts_of(&line, along, self, &mut stretch);
                        for piece in stretch {
                            let (p, q) = (piece.line.a, piece.line.b);
                            outer.push(Outer {
                                ends: [flat(p), flat(q)],
                                heights: [p[2], q[2]],
                                of: piece.of,
                                piece: usize::MAX - (outer.len() - lines),
                            });
                        }
                    }
                }
            }
        }
    }

    /// Whether `line`, an outer edge, is this building's own and no opening's.
    fn makes(&self, line: &RoofLine) -> bool {
        let Some(turned) = self.turned(line) else {
            return false;
        };
        let left = (flat(line.b) - flat(line.a)).left();
        let out = if turned { left } else { left * -1.0 };
        (out.unit()).is_some_and(|out| !self.ending(line, (0.0, 1.0), out).is_empty())
    }

    /// What of the stretch `span` of `line` is an edge of this roof past which
    /// no roof goes on to the side `outward`, without what an opening made.
    fn ending(&self, line: &RoofLine, span: (f64, f64), outward: V2) -> Vec<(f64, f64)> {
        let middle = |(s, t): (f64, f64)| lerp3(line.a, line.b, (s + t) / 2.0);
        let m = middle(span);
        if !self.has(m) || goes_on(&self.faces, m, outward) {
            return Vec::new();
        }
        let mut left = vec![span];
        for hole in self.holes {
            crate::work::tick(hole.len());
            for i in 0..hole.len() {
                let side = [hole[i], hole[(i + 1) % hole.len()]];
                let Some(on) = beside(line, side) else {
                    continue;
                };
                let on = (on.0.max(span.0), on.1.min(span.1));
                // An opening beside this roof, or in another one, cuts nothing of
                // it. Where that is not known the edge stays the opening's.
                let cuts = || (self.whole)().is_none_or(|f| goes_on(&f, middle(on), outward));
                if on.1 > on.0 && cuts() {
                    left = (left.into_iter())
                        .flat_map(|(s, t)| [(s, t.min(on.0)), (s.max(on.1), t)])
                        .filter(|(s, t)| t > s)
                        .collect();
                }
            }
        }
        left
    }
}

/// Whether the box round the outline `c` reaches that round `a`-`b`.
fn meets(c: &[Point2], a: V2, b: V2) -> bool {
    let apart = |of: fn(&Point2) -> f64, a: f64, b: f64| {
        c.iter().all(|p| of(p) < a.min(b) - ON_LINE) || c.iter().all(|p| of(p) > a.max(b) + ON_LINE)
    };
    !apart(|p| p.x, a.x, b.x) && !apart(|p| p.y, a.y, b.y)
}

/// Whether `m` lies in the outline `c` or on a side of it.
fn on_or_in(c: &[Point2], m: Point2) -> bool {
    let at = |p: Point2| [p.x, p.y, 0.0];
    inside(c, m)
        || (0..c.len()).any(|i| off_side(at(m), at(c[i]), at(c[(i + 1) % c.len()])) <= ON_LINE)
}

/// The part of `line` that lies along `side` in plan, longer than is drawn.
fn beside(line: &RoofLine, side: [Point2; 2]) -> Option<(f64, f64)> {
    let (a, b) = (flat(line.a), flat(line.b));
    let (d, long) = ((b - a).unit()?, (b - a).len());
    let ends = side.map(|p| V2::new(p.x, p.y) - a);
    let at = ends.map(|p| d.dot(p));
    let (s, t) = (at[0].min(at[1]).max(0.0), at[0].max(at[1]).min(long));
    if t - s <= ON_LINE {
        return None;
    }
    // How far off the line the side lies at both ends of what they share.
    let off = ends.map(|p| d.cross(p));
    let near = |x: f64| {
        let part = (x - at[0]) / (at[1] - at[0]);
        (off[0] + (off[1] - off[0]) * part).abs() <= ON_LINE
    };
    (near(s) && near(t)).then_some((s / long, t / long))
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
    /// The corner to a wall that turns away.
    Turns(Turn),
}

/// The corner of a continuing wall to a wall that turns away.
struct Turn {
    corner: V2,
    /// The way the continuing wall runs up to the corner, a unit.
    on: V2,
    /// How much of the other wall's way, from the corner, goes on the same way
    /// and how much outward.
    ahead: f64,
    out: f64,
    length: f64,
    overhang: f64,
}

impl Turn {
    /// Where the edge that lies `off` outside the continuing wall ends, m past the
    /// corner: where it meets the other wall's edge (`MODEL-002`). The other wall
    /// ends it nowhere but beside itself: a short one whose edge would meet it
    /// only farther on made no edge there (`PROD-013`).
    fn past(&self, off: f64) -> f64 {
        let turned = self.out.abs();
        let meets = |overhang: f64| {
            let by = overhang - self.ahead * off;
            let s = if self.out > 0.0 { -by } else { by } / turned;
            // How far along the other wall that is.
            let along = self.ahead * s + self.out * off;
            if along > self.length {
                s.min((self.ahead * self.length).max(0.0))
            } else {
                s
            }
        };
        let s = if self.out <= 0.0 {
            meets(self.overhang).max(0.0)
        } else if off + ON_LINE < self.out * self.length {
            // An inside corner: the edge may run up to the wall that goes out,
            // where that is taken without its overhang (`MODEL-024`).
            meets(0.0)
        } else {
            meets(self.overhang).max(-self.overhang)
        };
        if s.is_finite() { s } else { 0.0 }
    }
}

/// The strip outward of a continuing wall in which the roof's edge along it lies.
struct Strip {
    place: Place,
    /// The way round with the building to the left, a unit.
    along: V2,
    outward: V2,
    /// From the wall's line to the widest overhang of the walls in its line.
    depth: [Half; 2],
    /// Where the wall starts and where it ends, going `along`.
    ends: [End; 2],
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
    /// What of `line` runs on past the part `span` in this strip, along the next
    /// walls of the run: their edge is this line where the core gave it all to
    /// this wall.
    fn runs_on(
        &self,
        line: &RoofLine,
        span: (f64, f64),
        along: &[Strip],
        roof: &Own,
    ) -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        let Some(way) = (flat(line.b) - flat(line.a)).unit() else {
            return out;
        };
        for forward in [true, false] {
            let (mut last, mut span) = (self, span);
            while let Some(next) = along.iter().find(|s| s.follows(last, forward)) {
                crate::work::tick(along.len());
                // The line runs along the next wall rather than across it.
                let same = way.dot(next.along);
                if same.abs() < FRAC_1_SQRT_2 {
                    break;
                }
                let rest = if (same > 0.0) == forward {
                    (span.1, 1.0)
                } else {
                    (0.0, span.0)
                };
                let on = next.cut(usize::from(forward), line, way, rest);
                let Some(on) = on.filter(|on| on.1 > on.0) else {
                    break;
                };
                let edge = roof.ending(line, on, next.outward);
                if edge.is_empty() {
                    break;
                }
                out.extend(edge);
                (last, span) = (next, on);
            }
        }
        out
    }

    /// Whether this wall is the one after `other` in its run, or the one before.
    fn follows(&self, other: &Strip, forward: bool) -> bool {
        let (a, b) = if forward {
            (other.place, self.place)
        } else {
            (self.place, other.place)
        };
        a.run == b.run && a.at + 1 == b.at
    }

    /// What of `span` of `line`, which runs `way`, the end `end` leaves.
    fn cut(&self, end: usize, line: &RoofLine, way: V2, span: (f64, f64)) -> Option<(f64, f64)> {
        let (a, b) = (flat(line.a), flat(line.b));
        match self.ends.get(end)? {
            End::Shared(half) => half.cut((a, b), span),
            End::Turns(turn) => {
                // How far outside the wall the line passes the corner.
                let to = turn.on.dot(turn.corner - a) / turn.on.dot(way);
                let off = self.outward.dot(a + way * to - turn.corner);
                let half = Half::up_to(turn.on, turn.corner, turn.past(off));
                half.cut((a, b), span)
            }
        }
    }

    /// The part of `line` in this strip, if it runs along the wall.
    fn span(&self, line: &RoofLine) -> Option<(f64, f64)> {
        let (a, b) = (flat(line.a), flat(line.b));
        let way = (b - a).unit()?;
        if way.dot(self.along).abs() < IN_LINE {
            return None;
        }
        let mut span = (0.0, 1.0);
        for half in &self.depth {
            span = half.cut((a, b), span)?;
        }
        for end in 0..self.ends.len() {
            span = self.cut(end, line, way, span)?;
        }
        Some(span)
    }
}

/// The place of each wall of the building `part` in its run of continuing
/// walls, from a wall that does not continue on. A direction change and a wall
/// shorter than is drawn are none, so they part no run.
fn places(part: &RoofPart) -> Vec<Place> {
    let points = outline(part);
    let n = points.len();
    let mut out = vec![Place { run: 0, at: 0 }; n];
    let mut walls: Vec<(usize, bool)> = (part.edges.iter().enumerate().take(n))
        .filter(|(i, _)| {
            let (a, b) = (points[*i], points[(i + 1) % n]);
            a.distance(b) > DRAWN_EPS
        })
        .map(|(i, e)| (i, e.continues_roof()))
        .collect();
    if signed_area(&points) < 0.0 {
        walls.reverse();
    }
    let first = walls.iter().position(|w| !w.1).unwrap_or(0);
    walls.rotate_left(first);
    let mut run = 0;
    for (at, (i, continues)) in walls.into_iter().enumerate() {
        run += usize::from(!continues);
        out[i] = Place { run, at };
    }
    out
}

/// Adds the strips along the walls of `part` past which the roof goes on, each
/// wall with its `place` in the building.
fn strips(part: &RoofPart, place: impl Fn(usize) -> Option<Place>, along: &mut Vec<Strip>) {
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
        let (Some(a), Some(b), Some(place)) = (at(i), at(i + 1), place(i)) else {
            continue;
        };
        if let Some(way) = (b - a).unit().filter(|_| (b - a).len() > DRAWN_EPS) {
            walls.push(Wall {
                place,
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
        // Beside the wall `j`, which goes on at `corner` the way `way`: 1 at this
        // wall's end, -1 at its start.
        let end = |j: usize, corner: V2, way: f64| {
            let next = &walls[j];
            if in_line(i, j) {
                let both = (w.way + next.way).unit().unwrap_or(w.way);
                return End::Shared(Half::up_to(both * way, corner, 0.0));
            }
            let away = next.way * way;
            End::Turns(Turn {
                corner,
                on: w.way * way,
                ahead: w.way.dot(next.way),
                out: outward.dot(away),
                length: (next.ends[1] - next.ends[0]).len(),
                overhang: next.overhang,
            })
        };
        let mut ends = [end(before, w.ends[0], -1.0), end(after, w.ends[1], 1.0)];
        if turn < 0.0 {
            ends.reverse();
        }
        along.push(Strip {
            place: w.place,
            along: w.way * turn,
            outward,
            depth: [
                Half::up_to(outward * -1.0, w.ends[0], ON_LINE),
                Half::up_to(outward, w.ends[0], widest + ON_LINE),
            ],
            ends,
        });
    }
}

/// A wall as drawn.
struct Wall {
    place: Place,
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

    /// Telling an opening's edge takes a second calculation; the job calculates
    /// on the steps it takes without a continuing wall, give or take the walls
    /// looked at here.
    #[test]
    fn a_second_calculation_costs_the_job_nothing() {
        let (g, e) = (90.0, 40.0);
        let mut p = job(&[
            (0., 0., e, 0.5),
            (10., 0., g, 0.),
            (10., 8., e, 0.5),
            (0., 8., g, 0.),
        ]);
        let beside = [
            (10., 0., e, 0.5),
            (20., 0., g, 0.),
            (20., 8., e, 0.5),
            (10., 8., g, 0.),
        ];
        p.parts.extend(job(&beside).parts);
        let corners = [(10., -0.5), (12., -0.5), (12., 4.), (10., 4.)];
        p.roof_openings.push(crate::model::Chimney {
            height: 9.0,
            corners: corners.map(|(x, y)| Point2::new(x, y)).to_vec(),
        });
        let mut on = p.clone();
        on.parts[0].edges[1].roof_continues = true;
        let steps = |p: &Project| {
            let calc = || crate::calc::generate_project(p);
            let (geos, used) = crate::work::bounded_by(u64::MAX, calc);
            (geos.expect("within the bound"), used)
        };
        let ((_, plain), (geos, used)) = (steps(&p), steps(&on));
        assert!(!geos[0].uncounted_lines.is_empty());
        assert!(used < plain + plain / 5, "{used} steps, {plain} without");
        let (r, _) = crate::work::bounded_by(used, || crate::calc::generate_project(&on));
        assert_eq!(r.expect("on its own steps")[0].lines, geos[0].lines);
    }
}
