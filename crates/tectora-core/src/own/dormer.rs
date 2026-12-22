//! A dormer as a building of its own: its walls, how far it reaches into
//! the roof behind it, what of its roof is kept and the wall plane it
//! stands on.

use tectora_roof::{LineKind as K, Roof, V2};

use crate::geom::{Point2, signed_area};
use crate::model::{Dormer, EdgeDef, RoofPart};

use super::walls::profile;
use super::{ALONG_EPS, BORDER_EPS, CROSS_EPS, MARKER_EPS, NOISE_EPS, OwnError};

/// How slowly a dormer's line is taken to move at least, m per m of run:
/// it bounds only how far the run is followed (MODEL-020).
const RUN_FLOOR: f64 = 1e-3;

/// A dormer's open chain of walls closed behind it by gables along
/// `back` (MODEL-020): its last wall runs back to the first point of
/// `back`, its first wall starts at the last, and a gable runs from each
/// point to the next. A wall without length in the chain only gives a
/// cheek its direction.
pub(super) fn dormer_part(d: &Dormer, back: &[Point2]) -> Result<RoofPart, OwnError> {
    let n = d.edges.len();
    if n < 2 {
        return Err(OwnError::NotCovered("a dormer with fewer than two walls"));
    }
    let Some(&first_start) = back.last() else {
        return Err(OwnError::NotCovered("a dormer cheek without a direction"));
    };
    let end_of = |i: usize| d.edges.get(i + 1).map_or(d.end, |e| e.start);
    let mut edges: Vec<EdgeDef> = Vec::with_capacity(n + back.len());
    let mut first = d.edges[0].clone();
    first.start = first_start;
    edges.push(first);
    for i in 1..n - 1 {
        let (s, e) = (d.edges[i].start, end_of(i));
        if (s.x - e.x).hypot(s.y - e.y) > MARKER_EPS {
            edges.push(d.edges[i].clone());
        }
    }
    edges.push(d.edges[n - 1].clone());
    for &at in &back[..back.len() - 1] {
        let mut gable = d.edges[0].clone();
        gable.start = at;
        gable.pitch_deg = crate::model::GABLE_PITCH_DEG.ceil();
        gable.overhang = 0.0;
        gable.half_hip = None;
        gable.breaks = Vec::new();
        gable.priority = 0;
        gable.clad = false;
        edges.push(gable);
    }
    for e in &mut edges {
        e.direction_rad = None;
    }
    let part = RoofPart {
        height: None,
        name: "dormer".into(),
        edges,
    };
    if signed_area(&part.outline()) <= 0.0 {
        return Err(OwnError::NotCovered(
            "a dormer whose walls do not have its roof on their left",
        ));
    }
    Ok(part)
}

/// The lines a dormer's roof runs back along (MODEL-020). Line `s` starts
/// on the line through the feet of its cheeks, `f` (the first cheek, `s` =
/// 0) to `l` (the last, `s` = 1), and runs back in the direction between
/// the cheeks' own (each cheek's at its foot), so that the lines between
/// parallel cheeks are parallel and the lines between cheeks that are not
/// fan out between them. Beyond a cheek, over its overhang, the lines run
/// parallel to it, `-s` (or `s - 1`) m out from its foot. Line `s` passes
/// `at(s, t)` `t` along it.
struct Run {
    pub(super) f: V2,
    pub(super) l: V2,
    /// Back along the first and the last cheek, unit.
    pub(super) d0: V2,
    pub(super) d1: V2,
    /// Out from the first and from the last cheek, unit.
    pub(super) out0: V2,
    pub(super) out1: V2,
}

impl Run {
    fn dir(&self, s: f64) -> V2 {
        if s <= 0.0 {
            self.d0
        } else if s >= 1.0 {
            self.d1
        } else {
            self.d0 + (self.d1 - self.d0) * s
        }
    }

    fn foot(&self, s: f64) -> V2 {
        if s < 0.0 {
            self.f - self.out0 * s
        } else if s > 1.0 {
            self.l + self.out1 * (s - 1.0)
        } else {
            self.f + (self.l - self.f) * s
        }
    }

    fn at(&self, s: f64, t: f64) -> V2 {
        self.foot(s) + self.dir(s) * t
    }

    /// The lines through `p`, by their `s`, into `out`.
    fn through(&self, p: V2, out: &mut Vec<f64>) {
        let s = -(p - self.f).dot(self.out0);
        if s < 0.0 {
            out.push(s);
        }
        let s = 1.0 + (p - self.l).dot(self.out1);
        if s > 1.0 {
            out.push(s);
        }
        // Between the cheeks `p - f = s a + t (d0 + s e)`; crossed with the
        // line's direction: `(a x e) s² + (a x d0 - w x e) s - w x d0 = 0`.
        let (a, e, w) = (self.l - self.f, self.d1 - self.d0, p - self.f);
        let (qa, qb, qc) = (a.cross(e), a.cross(self.d0) - w.cross(e), -w.cross(self.d0));
        let roots = if qa.abs() <= CROSS_EPS * (qb.abs() + qc.abs()) {
            if qb == 0.0 {
                [f64::NAN, f64::NAN]
            } else {
                [-qc / qb, f64::NAN]
            }
        } else {
            let disc = qb * qb - 4.0 * qa * qc;
            if disc < 0.0 {
                [f64::NAN, f64::NAN]
            } else {
                let q = -0.5 * (qb + qb.signum() * disc.sqrt());
                [q / qa, if q == 0.0 { f64::NAN } else { qc / q }]
            }
        };
        out.extend(roots.into_iter().filter(|s| (0.0..=1.0).contains(s)));
    }
}

/// Where a dormer's roof may lie, and the walls it is calculated in
/// (MODEL-020).
pub(super) struct Reach {
    /// The gable that closes the dormer's walls behind everything it may
    /// keep, from the last cheek to the first.
    pub(super) back: Vec<Point2>,
    /// The plan the dormer's roof is kept in, each counter-clockwise.
    pub(super) keep: Vec<Vec<V2>>,
    /// Where every line between the cheeks runs from the front over the
    /// building: the points where they leave it, from the last cheek to
    /// the first, which close the dormer's walls along the outline.
    pub(super) along: Option<Vec<Point2>>,
    /// How wide the dormer's run is where its lines pass beside the
    /// building and it has no roof, measured along its front, m.
    pub(super) beside: f64,
}

/// Where the roof of the dormer `d` may lie on the building whose eave
/// outline (and the courtyards its overhangs close) is `loops` (MODEL-020):
/// along every line of its [`Run`] up to the first point behind its front
/// where the line leaves the building's plan; a line whose foot lies
/// outside the plan from where it comes over the building, less the
/// overhang of the dormer's front. A line beside the building, never over
/// it, has no roof.
pub(super) fn dormer_reach(d: &Dormer, loops: &[&[V2]]) -> Result<Reach, OwnError> {
    let run = dormer_run(d)?;
    let n = d.edges.len();
    // The lines cover the plan once where `(a + t e) x (d0 + s e)`, linear
    // in `s` and `t`, is positive: from the front at least to where the
    // cheeks would meet.
    let (a, e) = (run.l - run.f, run.d1 - run.d0);
    let (ja, jb, jc) = (a.cross(run.d0), a.cross(e), e.cross(run.d0));
    let (mut t_lo, mut t_hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for g in [ja, ja + jb] {
        if g.is_nan() || g <= MARKER_EPS * a.len() {
            return Err(OwnError::NotCovered(
                "a dormer whose walls do not have its roof on their left",
            ));
        }
        if jc > 0.0 {
            t_lo = t_lo.max(-g / jc);
        } else if jc < 0.0 {
            t_hi = t_hi.min(-g / jc);
        }
    }
    let (t_lo, t_hi) = (t_lo * (1.0 - ALONG_EPS), t_hi * (1.0 - ALONG_EPS));
    let sides: Vec<(V2, V2)> = loops
        .iter()
        .flat_map(|o| (0..o.len()).map(move |i| (o[i], o[(i + 1) % o.len()])))
        .collect();
    let plan = Sides { sides };
    let breaks = run_breaks(&run, a, d, &plan.sides);
    let stretches = stretches_over(&run, &breaks, &plan, t_hi);
    if !stretches
        .iter()
        .any(|(s, over)| over.is_some() && s[0] < 1.0 && s[1] > 0.0)
    {
        return Err(OwnError::NotCovered(
            "a dormer whose cheeks do not run over the eave outline of its building",
        ));
    }
    // Ahead of the front the roof reaches no farther than the dormer's
    // walls and overhangs.
    let inward = a.left().unit().unwrap_or(run.d0);
    let ahead = d
        .edges
        .iter()
        .map(|e| e.start)
        .chain([d.end])
        .map(|p| -(V2::new(p.x, p.y) - run.f).dot(inward))
        .fold(0.0, f64::max);
    let overhangs: f64 = d.edges.iter().map(|e| e.overhang.max(0.0)).sum();
    let slowest = [run.d0, run.d1, (run.d0 + run.d1) * 0.5]
        .iter()
        .map(|v| v.len())
        .fold(1.0, f64::min);
    let far = ((1.0 + ahead + overhangs) / slowest.max(RUN_FLOOR)).min(-t_lo);
    // A line whose foot lies outside the plan starts where it comes over
    // the building, less the overhang of the dormer's front.
    let front_overhang = d.edges[1..n - 1]
        .iter()
        .map(|e| e.overhang.max(0.0))
        .fold(0.0, f64::max);
    let (keep, deepest) = kept_plan(&run, &stretches, far, front_overhang);
    // The walls run back to a metre behind the deepest line.
    let t_back = (deepest + 1.0).min(t_hi);
    if t_back.is_nan() || t_back <= 0.0 {
        return Err(OwnError::NotCovered(
            "a dormer whose cheeks do not run over the eave outline of its building",
        ));
    }
    let to_point = |p: V2| Point2::new(p.x, p.y);
    let along = along_outline(&run, &stretches);
    let beside = stretches
        .iter()
        .filter(|(_, over)| over.is_none())
        .map(|(s, _)| (s[1].min(1.0) - s[0].max(0.0)).max(0.0))
        .sum::<f64>()
        * (run.l - run.f).len();
    Ok(Reach {
        back: vec![to_point(run.at(1.0, t_back)), to_point(run.at(0.0, t_back))],
        keep,
        along,
        beside,
    })
}

/// The [`Run`] of the dormer `d`'s lines.
fn dormer_run(d: &Dormer) -> Result<Run, OwnError> {
    let n = d.edges.len();
    if n < 2 {
        return Err(OwnError::NotCovered("a dormer with fewer than two walls"));
    }
    let end_of = |i: usize| d.edges.get(i + 1).map_or(d.end, |e| e.start);
    let direction = |i: usize| -> Option<V2> {
        let (s, e) = (d.edges[i].start, end_of(i));
        let (dx, dy) = (e.x - s.x, e.y - s.y);
        let len = dx.hypot(dy);
        if len > MARKER_EPS {
            Some(V2::new(dx / len, dy / len))
        } else {
            let a = d.edges[i].direction_rad?;
            Some(V2::new(a.cos(), a.sin()))
        }
    };
    let (Some(first), Some(last)) = (direction(0), direction(n - 1)) else {
        return Err(OwnError::NotCovered("a dormer cheek without a direction"));
    };
    let (f, l) = (end_of(0), d.edges[n - 1].start);
    let run = Run {
        f: V2::new(f.x, f.y),
        l: V2::new(l.x, l.y),
        d0: -first,
        d1: last,
        out0: (-first).left(),
        out1: -last.left(),
    };
    Ok(run)
}

/// The sides of a building's eave outline and of the courtyards its
/// overhangs close, as a dormer's lines cross them.
struct Sides {
    sides: Vec<(V2, V2)>,
}

impl Sides {
    // Within the roof's plan: inside the outline and in no courtyard.
    fn within(&self, p: V2) -> bool {
        let sides = &self.sides;
        crate::work::tick(sides.len());
        sides.iter().fold(false, |inside, &(a, b)| {
            if (a.y > p.y) != (b.y > p.y) && a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) > p.x {
                !inside
            } else {
                inside
            }
        })
    }

    // How far along `dir` from `at` the line crosses the line of side
    // `i`, and where along that side.
    fn crossing(&self, at: V2, dir: V2, i: usize) -> Option<(f64, f64)> {
        let sides = &self.sides;
        let (p, q) = sides[i];
        let side = q - p;
        let den = dir.cross(side);
        if den.abs() <= CROSS_EPS * side.len() * dir.len() {
            return None;
        }
        Some(((p - at).cross(side) / den, (p - at).cross(dir) / den))
    }

    // Along a line from its foot: the side it enters the plan by, if its
    // foot lies outside, and the side it leaves by.
    fn walk(&self, at: V2, dir: V2) -> Option<(Option<usize>, usize)> {
        let sides = &self.sides;
        let crossing = |at: V2, dir: V2, i: usize| self.crossing(at, dir, i);
        let within = |p: V2| self.within(p);
        crate::work::tick(sides.len());
        let mut ts: Vec<(f64, usize)> = (0..sides.len())
            .filter_map(|i| {
                let (t, s) = crossing(at, dir, i)?;
                ((-NOISE_EPS..=1.0 + NOISE_EPS).contains(&s) && t > MARKER_EPS).then_some((t, i))
            })
            .collect();
        ts.sort_by(|a, b| a.0.total_cmp(&b.0));
        ts.dedup_by(|a, b| (a.0 - b.0).abs() <= MARKER_EPS);
        let first = ts.first().map_or(2.0, |c| c.0);
        let mut inside = within(at + dir * (first / 2.0));
        let from_front = inside;
        let mut entry = None;
        for (k, &(t, i)) in ts.iter().enumerate() {
            let next = ts.get(k + 1).map_or(t + 1.0, |c| c.0);
            let after = within(at + dir * ((t + next) / 2.0));
            if !inside && after && entry.is_none() {
                entry = Some(i);
            }
            if inside && !after {
                return Some(((!from_front).then_some(entry).flatten(), i));
            }
            inside = after;
        }
        None
    }
}

// Where the line that runs over the building may change: the lines
// through the corners of the plan and through the points where the
// front's line crosses a side, the cheeks and the ends of the overhangs
// (with a metre to spare).
fn run_breaks(run: &Run, a: V2, d: &Dormer, sides: &[(V2, V2)]) -> Vec<f64> {
    let n = d.edges.len();
    let s_lo = -(1.0 + d.edges[0].overhang.max(0.0));
    let s_hi = 2.0 + d.edges[n - 1].overhang.max(0.0);
    let mut breaks = vec![s_lo, 0.0, 1.0, s_hi];
    let mut more = Vec::new();
    for &(p, q) in sides {
        crate::work::tick(4);
        run.through(p, &mut more);
        let side = q - p;
        for (o, w, s0, ds, up_to) in [
            (run.f, run.out0, 0.0, -1.0, f64::INFINITY),
            (run.f, a, 0.0, 1.0, 1.0),
            (run.l, run.out1, 1.0, 1.0, f64::INFINITY),
        ] {
            let den = w.cross(side);
            if den.abs() <= CROSS_EPS * w.len() * side.len() {
                continue;
            }
            let (u, v) = ((p - o).cross(side) / den, (p - o).cross(w) / den);
            if (0.0..=1.0).contains(&v) && (0.0..=up_to).contains(&u) {
                more.push(s0 + ds * u);
            }
        }
    }
    breaks.extend(
        more.into_iter()
            .filter(|s| s.is_finite() && *s > s_lo && *s < s_hi),
    );
    breaks.sort_by(f64::total_cmp);
    breaks.dedup_by(|a, b| (*a - *b).abs() <= NOISE_EPS);
    breaks
}

// Between two breaks each line leaves the plan by one side (and enters
// it by one): how far along at each end of the stretch.
type Ends = [f64; 2];
// A stretch's ends, and over the building where its lines enter the
// outline (none from the front) and leave it.
type Stretch = (Ends, Option<(Option<Ends>, Ends)>);

/// The stretches of the run between its `breaks`, each with where its
/// lines enter and leave the plan, up to `t_hi`.
fn stretches_over(run: &Run, breaks: &[f64], plan: &Sides, t_hi: f64) -> Vec<Stretch> {
    let crossing = |at: V2, dir: V2, i: usize| plan.crossing(at, dir, i);
    let walk = |at: V2, dir: V2| plan.walk(at, dir);
    let mut stretches: Vec<Stretch> = Vec::new();
    for w in breaks.windows(2) {
        let m = (w[0] + w[1]) / 2.0;
        let along = |s: f64, i: usize| crossing(run.foot(s), run.dir(s), i).map(|c| c.0);
        let over = walk(run.foot(m), run.dir(m)).and_then(|(entry, exit)| {
            let t = [along(w[0], exit)?.min(t_hi), along(w[1], exit)?.min(t_hi)];
            let entry = match entry {
                Some(i) => Some([along(w[0], i)?, along(w[1], i)?]),
                None => None,
            };
            Some((entry, t))
        });
        stretches.push(([w[0], w[1]], over));
    }
    stretches
}

/// The plan the dormer's roof is kept in, each outline counter-clockwise,
/// from `far` ahead of the front (or the overhang of the front,
/// `front_overhang`, before where a line comes over the building), and
/// how deep the deepest line runs.
fn kept_plan(
    run: &Run,
    stretches: &[Stretch],
    far: f64,
    front_overhang: f64,
) -> (Vec<Vec<V2>>, f64) {
    let mut keep = Vec::new();
    let (mut front, mut back) = (Vec::new(), Vec::new());
    let mut deepest = f64::NEG_INFINITY;
    let mut flush = |front: &mut Vec<V2>, back: &mut Vec<V2>| {
        if !front.is_empty() {
            let mut ring: Vec<V2> = front.drain(..).chain(back.drain(..).rev()).collect();
            ring.dedup_by(|p, q| (*p - *q).len() <= NOISE_EPS);
            if ring.len() > 1 && (ring[0] - ring[ring.len() - 1]).len() <= NOISE_EPS {
                ring.pop();
            }
            if ring.len() >= 3 {
                keep.push(ring);
            }
        }
    };
    // The start and the end of the last line of the stretch before.
    let mut before: Option<(f64, f64)> = None;
    for (s, over) in stretches {
        match over {
            Some((entry, t)) => {
                deepest = deepest.max(t[0]).max(t[1]);
                let start = entry.map_or([-far, -far], |e| {
                    [e[0] - front_overhang, e[1] - front_overhang]
                });
                // Two stretches that share no stretch of the line between
                // them (where the line through a corner of the outline
                // leaves it at once on one side and runs on on the other)
                // are kept in two outlines.
                if before.is_some_and(|(s0, t0)| t0.min(t[0]) - s0.max(start[0]) <= KEEP_EPS) {
                    flush(&mut front, &mut back);
                }
                before = Some((start[1], t[1]));
                front.push(run.at(s[0], start[0]));
                front.push(run.at(s[1], start[1]));
                back.push(run.at(s[0], t[0]));
                back.push(run.at(s[1], t[1]));
            }
            None => {
                before = None;
                flush(&mut front, &mut back);
            }
        }
    }
    flush(&mut front, &mut back);
    (keep, deepest)
}

/// Where every line between the cheeks runs from the front over the
/// building (see [`Reach::along`]).
fn along_outline(run: &Run, stretches: &[Stretch]) -> Option<Vec<Point2>> {
    let to_point = |p: V2| Point2::new(p.x, p.y);
    let between: Vec<&Stretch> = stretches
        .iter()
        .filter(|(s, _)| s[0] >= 0.0 && s[1] <= 1.0)
        .collect();
    between
        .iter()
        .all(|(_, over)| over.is_some_and(|(entry, _)| entry.is_none()))
        .then(|| {
            let mut chain: Vec<Point2> = Vec::new();
            for (s, over) in between.iter().rev() {
                let t = over.map_or([0.0, 0.0], |o| o.1);
                for p in [run.at(s[1], t[1]), run.at(s[0], t[0])] {
                    let p = to_point(p);
                    if chain.last().is_none_or(|q| q.distance(p) > MARKER_EPS) {
                        chain.push(p);
                    }
                }
            }
            // Corners on a straight side are no corners.
            let mut k = 1;
            while k + 1 < chain.len() {
                let (a, b, c) = (chain[k - 1], chain[k], chain[k + 1]);
                let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
                if cross.abs() <= MARKER_EPS * a.distance(c) {
                    chain.remove(k);
                } else {
                    k += 1;
                }
            }
            chain
        })
        .filter(|chain| chain.len() >= 2)
}

/// Whether `p` lies in one of the polygons `keep` or on its border.
fn in_keep(keep: &[Vec<V2>], p: V2) -> bool {
    keep.iter().any(|ring| {
        let n = ring.len();
        crate::work::tick(n);
        let mut inside = false;
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            if tectora_roof::predicates::segment_distance(p, a, b) <= KEEP_EPS {
                return true;
            }
            if (a.y > p.y) != (b.y > p.y) && a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) > p.x {
                inside = !inside;
            }
        }
        inside
    })
}

/// A hair beside a point or a line of a dormer, where the face under it
/// is looked for: before and behind the point its host is looked for,
/// either side of its end lines for its own face and the roof under them,
/// m (MODEL-020, MODEL-013).
pub(super) const SIDE_PROBE: f64 = 1e-4;

/// How near the border of the plan a dormer is kept in a point lies on
/// it, and how near a corner of what is cut lies to where it is computed
/// from, m.
pub(super) const KEEP_EPS: f64 = 1e-9;

/// The stretches of the segment from `p` to `q` that lie in `keep`, as
/// parts of it from 0 to 1.
fn kept_stretches(keep: &[Vec<V2>], p: V2, q: V2) -> Vec<(f64, f64)> {
    let d = q - p;
    let mut cuts = vec![0.0, 1.0];
    for ring in keep {
        let n = ring.len();
        crate::work::tick(n);
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            // A corner of the ring on the segment is a cut whatever the
            // sides beside it give: through a corner the crossing lies a
            // rounding past the end of both sides, and the cut is lost
            // (MATH-001 of own-core-39: a cheek's line through the corner
            // where the cheek leaves the outline).
            if tectora_roof::predicates::segment_distance(a, p, q) <= KEEP_EPS {
                cuts.push((a - p).dot(d) / d.dot(d));
            }
            let e = b - a;
            let den = d.cross(e);
            if den.abs() <= CROSS_EPS * d.len() * e.len() {
                if tectora_roof::predicates::segment_distance(a, p, q) <= KEEP_EPS
                    || tectora_roof::predicates::segment_distance(b, p, q) <= KEEP_EPS
                {
                    let dd = d.dot(d);
                    cuts.extend([(a - p).dot(d) / dd, (b - p).dot(d) / dd]);
                }
                continue;
            }
            let (u, v) = ((a - p).cross(e) / den, (a - p).cross(d) / den);
            if (0.0..=1.0).contains(&v) {
                cuts.push(u);
            }
        }
    }
    cuts.retain(|u| (0.0..=1.0).contains(u));
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() * d.len() <= KEEP_EPS);
    let mut out: Vec<(f64, f64)> = Vec::new();
    for w in cuts.windows(2) {
        if in_keep(keep, p + d * ((w[0] + w[1]) / 2.0)) {
            match out.last_mut() {
                Some(last) if last.1 == w[0] => last.1 = w[1],
                _ => out.push((w[0], w[1])),
            }
        }
    }
    out
}

/// How far a corner of what geo cuts may lie from the corner it is put
/// back on, m; a piece of a face no wider than this is no piece.
pub(super) const SNAP_EPS: f64 = 1e-6;

/// `ring` without corners nearer than `POINT_EPS` to the one before, nor
/// corners on a straight side or where it turns straight back,
/// counter-clockwise.
fn tidy_ring(ring: &mut Vec<V2>) {
    use tectora_roof::predicates::POINT_EPS;
    loop {
        crate::work::tick(ring.len());
        ring.dedup_by(|p, q| (*p - *q).len() <= POINT_EPS);
        while ring.len() > 1 && (ring[0] - ring[ring.len() - 1]).len() <= POINT_EPS {
            ring.pop();
        }
        let n = ring.len();
        if n < 3 {
            ring.clear();
            return;
        }
        let Some(i) = (0..n).find(|&i| {
            let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            let (u, v) = (b - a, c - b);
            u.cross(v).abs() <= POINT_EPS * (u.len() + v.len())
        }) else {
            break;
        };
        ring.remove(i);
    }
    if tectora_roof::predicates::signed_area(ring) < 0.0 {
        ring.reverse();
    }
}

/// Where the segments `a`-`b` and `c`-`d` cross, computed the same way
/// whichever way round either is given.
fn meet(a: V2, b: V2, c: V2, d: V2) -> Option<V2> {
    let order = |p: V2, q: V2| {
        if (p.x, p.y) <= (q.x, q.y) {
            (p, q)
        } else {
            (q, p)
        }
    };
    let ((a, b), (c, d)) = (order(a, b), order(c, d));
    let ((a, b), (c, d)) = if (a.x, a.y, b.x, b.y) <= (c.x, c.y, d.x, d.y) {
        ((a, b), (c, d))
    } else {
        ((c, d), (a, b))
    };
    let (u, v) = (b - a, d - c);
    let den = u.cross(v);
    if den.abs() <= CROSS_EPS * u.len() * v.len() {
        return None;
    }
    let s = (c - a).cross(v) / den;
    let t = (c - a).cross(u) / den;
    ((-ALONG_EPS..=1.0 + ALONG_EPS).contains(&s) && (-ALONG_EPS..=1.0 + ALONG_EPS).contains(&t))
        .then(|| a + u * s)
}

/// The name of a line where a face of plane gradient `g` ends on the
/// border from `a` to `b` of the plan it is kept in, the face on the
/// line's left: as a side of an opening is named (MODEL-019), level an
/// eave where it is the lowest edge of the face (the plane rises from it)
/// and a shed top where it is the highest (the plane falls away from it),
/// else a verge.
pub(super) fn edge_kind(g: V2, a: [f64; 3], b: [f64; 3]) -> K {
    let u = V2::new(b[0] - a[0], b[1] - a[1]);
    let into = u.left();
    let level = tectora_roof::predicates::flat(b[2] - a[2], u.len());
    let up = g.unit();
    let u = u.unit().unwrap_or(V2::new(1.0, 0.0));
    if level && g.dot(into) > 0.0 {
        K::Eave
    } else if level {
        K::ShedTop
    } else if up.is_some_and(|up| u.cross(up).abs() > tectora_roof::predicates::PARALLEL_EPS) {
        K::VergeOblique
    } else if up.is_some_and(|up| into.dot(up.left()) < 0.0) {
        K::VergeLeft
    } else {
        K::VergeRight
    }
}

/// The roof of a dormer's closed walls `roof` as far as it lies in the
/// plan `keep` (MODEL-020): its faces, lines and upright faces there, and
/// where a face ends on the border of `keep` a line named by
/// [`edge_kind`] and, along each side of the border it ends on, an upright
/// face from its foot at `foot` (the gable `gable` of its walls) up to the
/// roof.
pub(super) fn kept_in(
    roof: &Roof,
    keep: &[Vec<V2>],
    gable: usize,
    foot: f64,
) -> Result<Roof, OwnError> {
    let to_geo = |ring: &[V2]| {
        geo::Polygon::new(
            geo::LineString::from(ring.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>()),
            vec![],
        )
    };
    let region = geo::MultiPolygon::new(keep.iter().map(|r| to_geo(r)).collect());
    let k_sides: Vec<(V2, V2)> = keep
        .iter()
        .flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()])))
        .collect();
    let mut out = Roof {
        faces: Vec::new(),
        uprights: Vec::new(),
        lines: Vec::new(),
        ..roof.clone()
    };
    // Per side of the border: the stretch of it faces end on, and how
    // high the roof is at its ends.
    let mut ends: Vec<Option<(f64, f64, f64)>> = vec![None; k_sides.len()];
    for face in &roof.faces {
        let plan: Vec<V2> = face.polygon.iter().map(|q| V2::new(q[0], q[1])).collect();
        let Some(plane) = piece_plane(&face.polygon) else {
            continue;
        };
        let m = plan.len();
        crate::work::tick(m * k_sides.len());
        let face_sides: Vec<(V2, V2)> = (0..m).map(|i| (plan[i], plan[(i + 1) % m])).collect();
        // Whole where it lies in `keep` and no side of the border crosses it.
        let crossed = face_sides
            .iter()
            .any(|&(p, q)| k_sides.iter().any(|&(a, b)| meet(p, q, a, b).is_some()));
        let rings: Vec<Vec<V2>> = if !crossed && plan.iter().all(|&p| in_keep(keep, p)) {
            vec![plan.clone()]
        } else {
            // Every corner of what is cut is a corner of the face or of the
            // border, or where their sides cross: put back on it exactly.
            let mut corners: Vec<V2> = plan.clone();
            corners.extend(keep.iter().flatten().copied());
            let mut crossings: Vec<V2> = Vec::new();
            for &(p, q) in &face_sides {
                for &(a, b) in &k_sides {
                    crossings.extend(meet(p, q, a, b));
                }
            }
            let nearest = |list: &[V2], p: V2| {
                list.iter()
                    .copied()
                    .min_by(|a, b| (*a - p).len().total_cmp(&(*b - p).len()))
                    .filter(|q| (*q - p).len() <= SNAP_EPS)
            };
            let cut = geo::BooleanOps::intersection(&to_geo(&plan), &region);
            let mut rings = Vec::new();
            for poly in &cut.0 {
                if !poly.interiors().is_empty() {
                    return Err(OwnError::NotCovered(
                        "a dormer roof with a hole in the plan it is kept in",
                    ));
                }
                let mut ring: Vec<V2> = poly
                    .exterior()
                    .coords()
                    .map(|c| {
                        let p = V2::new(c.x, c.y);
                        nearest(&corners, p)
                            .or_else(|| nearest(&crossings, p))
                            .unwrap_or(p)
                    })
                    .collect();
                tidy_ring(&mut ring);
                if ring.len() >= 3
                    && tectora_roof::predicates::signed_area(&ring) > SNAP_EPS * SNAP_EPS
                {
                    rings.push(ring);
                }
            }
            rings
        };
        let z = |p: V2| plane[0] * p.x + plane[1] * p.y + plane[2];
        let rise = (1.0 + plane[0] * plane[0] + plane[1] * plane[1]).sqrt();
        for ring in rings {
            let r = ring.len();
            for i in 0..r {
                let (p, q) = (ring[i], ring[(i + 1) % r]);
                let mid = (p + q) * 0.5;
                if (q - p).len() <= tectora_roof::predicates::POINT_EPS
                    || face_sides.iter().any(|&(a, b)| {
                        tectora_roof::predicates::segment_distance(mid, a, b)
                            <= tectora_roof::predicates::POINT_EPS
                    })
                {
                    continue;
                }
                let (a3, b3) = ([p.x, p.y, z(p)], [q.x, q.y, z(q)]);
                out.lines.push(tectora_roof::Line {
                    kind: edge_kind(V2::new(plane[0], plane[1]), a3, b3),
                    a: a3,
                    b: b3,
                    walls: [Some(face.wall), None],
                });
                // The side of the border it lies on: an upright face there.
                if let Some(k) = k_sides.iter().position(|&(a, b)| {
                    tectora_roof::predicates::segment_distance(mid, a, b) <= BORDER_EPS
                }) {
                    let (a, b) = k_sides[k];
                    let len = (b - a).len().max(f64::MIN_POSITIVE);
                    let along = |v: V2| (v - a).dot(b - a) / len;
                    let (s0, s1) = (along(p).min(along(q)), along(p).max(along(q)));
                    ends[k] = Some(match ends[k] {
                        None => (s0, s1, z(p).max(z(q))),
                        Some((lo, hi, top)) => (lo.min(s0), hi.max(s1), top.max(z(p)).max(z(q))),
                    });
                }
            }
            let area = tectora_roof::predicates::signed_area(&ring) * rise;
            out.faces.push(tectora_roof::Face {
                wall: face.wall,
                segment: face.segment,
                slope: face.slope,
                polygon: ring.iter().map(|&p| [p.x, p.y, z(p)]).collect(),
                area,
            });
        }
    }
    for l in &roof.lines {
        let (p, q) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
        let at = |u: f64| {
            [
                l.a[0] + (l.b[0] - l.a[0]) * u,
                l.a[1] + (l.b[1] - l.a[1]) * u,
                l.a[2] + (l.b[2] - l.a[2]) * u,
            ]
        };
        if (q - p).len() <= tectora_roof::predicates::POINT_EPS {
            // A line straight up: where its foot is.
            if in_keep(keep, p) {
                out.lines.push(l.clone());
            }
            continue;
        }
        for (u0, u1) in kept_stretches(keep, p, q) {
            out.lines.push(tectora_roof::Line {
                a: at(u0),
                b: at(u1),
                ..l.clone()
            });
        }
    }
    for u in &roof.uprights {
        // Its line: its two corners furthest apart in plan.
        let plan = |q: &[f64; 3]| V2::new(q[0], q[1]);
        let mut ends2 = None;
        let mut far = 0.0;
        for a in &u.polygon {
            for b in &u.polygon {
                let d = (plan(b) - plan(a)).len();
                if d > far {
                    far = d;
                    ends2 = Some((plan(a), plan(b)));
                }
            }
        }
        let Some((p, q)) = ends2 else { continue };
        let kept = kept_stretches(keep, p, q);
        if kept == [(0.0, 1.0)] {
            out.uprights.push(u.clone());
            continue;
        }
        let dq = q - p;
        let along = |v: &[f64; 3]| (plan(v) - p).dot(dq) / dq.dot(dq);
        for (u0, u1) in kept {
            // The polygon between the two upright lines at `u0` and `u1`.
            let mut poly: Vec<[f64; 3]> = u.polygon.clone();
            for (bound, keep_above) in [(u0, true), (u1, false)] {
                let inside = |v: &[f64; 3]| {
                    if keep_above {
                        along(v) >= bound
                    } else {
                        along(v) <= bound
                    }
                };
                let mut next = Vec::with_capacity(poly.len() + 2);
                for i in 0..poly.len() {
                    let (v, w) = (poly[i], poly[(i + 1) % poly.len()]);
                    if inside(&v) {
                        next.push(v);
                    }
                    if inside(&v) != inside(&w) {
                        let k = (bound - along(&v)) / (along(&w) - along(&v));
                        next.push([
                            v[0] + (w[0] - v[0]) * k,
                            v[1] + (w[1] - v[1]) * k,
                            v[2] + (w[2] - v[2]) * k,
                        ]);
                    }
                }
                poly = next;
            }
            if poly.len() >= 3 {
                out.uprights.push(tectora_roof::Upright {
                    wall: u.wall,
                    area: u.area * (u1 - u0),
                    polygon: poly,
                });
            }
        }
    }
    for (k, end) in ends.iter().enumerate() {
        let Some((s0, s1, top)) = *end else {
            continue;
        };
        if top <= foot || s1 - s0 <= tectora_roof::predicates::POINT_EPS {
            continue;
        }
        let (a, b) = k_sides[k];
        let u = (b - a) * (1.0 / (b - a).len());
        let (p, q) = (a + u * s0, a + u * s1);
        out.uprights.push(tectora_roof::Upright {
            wall: Some(gable),
            polygon: vec![
                [p.x, p.y, foot],
                [q.x, q.y, foot],
                [q.x, q.y, top],
                [p.x, p.y, top],
            ],
            area: (s1 - s0) * (top - foot),
        });
    }
    Ok(out)
}

/// The plane a dormer stands on and, on a host wall with more than one
/// plane, the stretch of plan that plane has: `lo <= n . p + c <= hi`.
pub(super) struct Host {
    pub(super) part: usize,
    pub(super) plane: [f64; 3],
    pub(super) stretch: Option<([f64; 3], f64, f64)>,
}

/// How far behind the middle of a dormer's front its host is looked for,
/// m (MODEL-020, MODEL-013).
pub(super) const HOST_PROBE: f64 = 1e-3;

/// How far a wall's plane may leave its stretch of the profile, m.
pub(super) const STRETCH_EPS: f64 = 1e-6;

/// What the dormer `d` stands on over the wall of `part` from `a` to `b`:
/// the plane of the stretch of that wall's profile all of the dormer's
/// walls stand over (MODEL-020). `None` where `part` has no such wall.
pub(super) fn wall_plane(
    k: usize,
    part: &RoofPart,
    a: Point2,
    b: Point2,
    d: &Dormer,
) -> Option<Result<Host, OwnError>> {
    let n = part.edges.len();
    let near = |p: Point2, q: Point2| (p.x - q.x).hypot(p.y - q.y) <= BORDER_EPS;
    let i = (0..n).find(|&i| {
        let (s, e) = (part.edges[i].start, part.edges[(i + 1) % n].start);
        (near(s, a) && near(e, b)) || (near(s, b) && near(e, a))
    })?;
    let def = &part.edges[i];
    let (s, e) = (def.start, part.edges[(i + 1) % n].start);
    let len = (e.x - s.x).hypot(e.y - s.y);
    if len <= MARKER_EPS {
        return None;
    }
    let none = || {
        Some(Err(OwnError::NotCovered(
            "a dormer without one roof plane under it",
        )))
    };
    let Ok(profile) = profile(def) else {
        return none();
    };
    // Into the building: left of the wall on a counter-clockwise outline.
    let turn = signed_area(&part.outline()).signum();
    let (nx, ny) = (-(e.y - s.y) / len * turn, (e.x - s.x) / len * turn);
    // How far in from the wall's eave line a point lies: every plane of
    // the wall starts there, its overhang out from the wall (MODEL-002).
    let c = def.overhang - (nx * s.x + ny * s.y);
    let knots = profile.knots();
    // Each stretch: where it starts (in from the eave line and up) and
    // where it ends, and its run per rise.
    let mut stretches = Vec::with_capacity(knots.len());
    let mut at = 0.0;
    for (j, knot) in knots.iter().enumerate() {
        let end = knots
            .get(j + 1)
            .map_or(f64::INFINITY, |next| at + (next.z - knot.z) * knot.slope);
        if knot.slope > 0.0 {
            stretches.push((at, end, knot.z, knot.slope));
        }
        if end.is_finite() {
            at = end;
        }
    }
    let plane = |&(lo, _, z, slope): &(f64, f64, f64, f64)| {
        let t = 1.0 / slope;
        [nx * t, ny * t, z + t * (c - lo)]
    };
    let host = match stretches.as_slice() {
        [] => return none(),
        // One plane: it counts beyond its face.
        [only] => Host {
            part: k,
            plane: plane(only),
            stretch: None,
        },
        many => {
            let ins: Vec<f64> = d
                .edges
                .iter()
                .map(|e| e.start)
                .chain([d.end])
                .map(|p| nx * p.x + ny * p.y + c)
                .collect();
            let Some(on) = many.iter().find(|&&(lo, hi, ..)| {
                ins.iter()
                    .all(|&v| v >= lo - STRETCH_EPS && v <= hi + STRETCH_EPS)
            }) else {
                return Some(Err(OwnError::NotCovered(
                    "a dormer over a pitch break of its host wall",
                )));
            };
            Host {
                part: k,
                plane: plane(on),
                stretch: Some(([nx, ny, c], on.0, on.1)),
            }
        }
    };
    Some(Ok(host))
}

/// The plane through a piece of roof, as `[gx, gy, c]`.
pub(super) fn piece_plane(polygon: &[[f64; 3]]) -> Option<[f64; 3]> {
    let n = polygon.len();
    let (mut nx, mut ny, mut nz) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        nx += (a[1] - b[1]) * (a[2] + b[2]);
        ny += (a[2] - b[2]) * (a[0] + b[0]);
        nz += (a[0] - b[0]) * (a[1] + b[1]);
    }
    if nz.abs() <= NOISE_EPS {
        return None;
    }
    let (gx, gy) = (-nx / nz, -ny / nz);
    let c = polygon
        .iter()
        .map(|p| p[2] - gx * p[0] - gy * p[1])
        .sum::<f64>()
        / n as f64;
    (gx.is_finite() && gy.is_finite() && c.is_finite()).then_some([gx, gy, c])
}

pub(super) fn inside_plan(polygon: &[[f64; 3]], p: Point2) -> bool {
    let n = polygon.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        if (a[1] > p.y) != (b[1] > p.y) && a[0] + (p.y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) > p.x
        {
            inside = !inside;
        }
    }
    inside
}
