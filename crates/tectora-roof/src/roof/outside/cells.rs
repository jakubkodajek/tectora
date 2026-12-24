//! The cells outside the walls: each wall's frame and band, the candidate
//! pieces cut from them, and the seeds of the fixpoint (MODEL-017).

use super::*;

/// Pieces one candidate may be cut into.
pub(super) const MAX_PIECES: usize = 256;

/// A wall's own frame: `s` along it from its start, `d` inward of its
/// wall line (negative in front of it).
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub(super) a: V2,
    pub(super) u: V2,
    /// Outward normal.
    pub(super) n: V2,
    pub(super) len: f64,
}

impl Frame {
    pub(super) fn of(g: &Group) -> Frame {
        Frame {
            a: g.a,
            u: g.u,
            n: V2::new(g.u.y, -g.u.x),
            len: (g.b - g.a).dot(g.u),
        }
    }
    pub(super) fn s(&self, p: V2) -> f64 {
        (p - self.a).dot(self.u)
    }
    pub(super) fn d(&self, p: V2) -> f64 {
        -(p - self.a).dot(self.n)
    }
    pub(super) fn at(&self, s: f64, d: f64) -> V2 {
        self.a + self.u * s - self.n * d
    }
    /// The rectangle `[s0, s1] x [d0, d1]`, counter-clockwise.
    pub(super) fn rect(&self, s0: f64, s1: f64, d0: f64, d1: f64) -> Poly {
        [(s0, d0), (s1, d0), (s1, d1), (s0, d1)]
            .iter()
            .map(|&(s, d)| (self.at(s, d), Tag::Inner))
            .collect()
    }
    pub(super) fn d_at_least(&self, p: &Poly, lo: f64) -> Poly {
        clip(p, self.n, self.n.dot(self.a) - lo, Tag::Inner)
    }
    pub(super) fn d_at_most(&self, p: &Poly, hi: f64) -> Poly {
        clip(p, -self.n, hi - self.n.dot(self.a), Tag::Inner)
    }
    pub(super) fn s_at_least(&self, p: &Poly, lo: f64) -> Poly {
        clip(p, -self.u, -(lo + self.u.dot(self.a)), Tag::Inner)
    }
    pub(super) fn s_at_most(&self, p: &Poly, hi: f64) -> Poly {
        clip(p, self.u, hi + self.u.dot(self.a), Tag::Inner)
    }
}

/// One segment of a wall's profile as a plane, over `lo <= d <= hi`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Band {
    pub(super) seg: usize,
    pub(super) slope: f64,
    pub(super) plane: Plane,
    pub(super) lo: f64,
    pub(super) hi: f64,
}

/// The planes of a wall's profile from its eave line, in its frame.
pub(super) fn bands(g: &Group, f: &Frame) -> Vec<Band> {
    let ks = g.profile.knots();
    let mut r = 0.0;
    let mut out = Vec::with_capacity(ks.len());
    for (j, k) in ks.iter().enumerate() {
        let hi = ks
            .get(j + 1)
            .map_or(f64::INFINITY, |n| r + k.slope * (n.z - k.z));
        // z = k.z + (r(p) - r) / slope with r(p) = d(p) + v = n·a - n·p + v
        let plane = Plane {
            g: f.n * (-1.0 / k.slope),
            c: k.z + (f.n.dot(f.a) + g.overhang - r) / k.slope,
        };
        out.push(Band {
            seg: j + 1,
            slope: k.slope,
            plane,
            lo: r - g.overhang,
            hi: hi - g.overhang,
        });
        r = hi;
    }
    out
}

pub(super) fn in_band(f: &Frame, b: &Band, p: &Poly) -> Poly {
    let mut x = match b.lo.is_finite() {
        true => f.d_at_least(p, b.lo),
        false => p.clone(),
    };
    if b.hi.is_finite() && !x.is_empty() {
        x = f.d_at_most(&x, b.hi);
    }
    x
}

/// The part of the convex `poly` where `upper` lies above `lower`: cut
/// at the line where the two are level; parallel planes are above only by
/// more than `SURFACE_EPS`.
pub(super) fn above(poly: &Poly, upper: &Plane, lower: &Plane) -> Poly {
    if (upper.g - lower.g).len() <= PARALLEL_EPS {
        return super::super::where_above(poly, upper, lower, SURFACE_EPS);
    }
    super::super::where_above(poly, upper, lower, 0.0)
}

/// `pieces` without the part where `upper` lies more than `SURFACE_EPS`
/// above `lower` within `within` (convex).
pub(super) fn less_where_above(
    pieces: Vec<Poly>,
    within: &Poly,
    upper: &Plane,
    lower: &Plane,
) -> Vec<Poly> {
    let mut out = Vec::with_capacity(pieces.len());
    for x in pieces {
        crate::work::tick(x.len());
        let both = common(&x, within);
        let y = if both.is_empty() {
            both
        } else {
            above(&both, upper, lower)
        };
        if area(&y) <= POINT_EPS_SQ {
            out.push(x);
        } else {
            out.extend(cut_out(&x, &y));
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Front,
    Corner,
    /// In front of the neighbour round an outside corner; whether it is
    /// joined to its wall across the wall line beyond the corner (a wall
    /// without overhang, whose Corner zone has no width).
    Wrap(bool),
    /// The eave band carried past the wall's end over the walls' roof and
    /// its continuation in front of a gable.
    Carry,
    /// In front of a gable: a face of the walls' roof on the gable's wall
    /// line continued as the same plane.
    Gable,
    /// In front of an eave wall whose own plane is no roof: a plane that
    /// passes along the wall behind it, going on over its overhang. What of
    /// it is not joined to its wall leaves that overhang without roof, and
    /// the wall is named (`without_overhang`).
    Pass,
}

/// A candidate: one plane of one wall over convex pieces of plan.
#[derive(Clone, Debug)]
pub(super) struct Cell {
    pub(super) g: usize,
    pub(super) seg: usize,
    pub(super) slope: f64,
    pub(super) plane: Plane,
    /// The wall's eave (rule 1).
    pub(super) e: f64,
    /// The eave of the overhang the piece lies in: its wall's, but for a
    /// Wrap or a Pass, which lies in the overhang of the wall behind it (rule 1: what lies
    /// under it lies under the overhang of that eave).
    pub(super) over_e: f64,
    pub(super) kind: Kind,
    pub(super) pieces: Vec<Poly>,
    pub(super) run: usize,
    pub(super) bbox: [f64; 4],
    /// A carried band's sides of the faces of the walls' roof of its plane
    /// on its wall's line past its end, across which it is joined to its
    /// wall.
    pub(super) joined_to: Vec<Poly>,
    /// The wall in front of which a Wrap or a Pass lies.
    pub(super) into: Option<usize>,
}

pub(super) fn poly_bounds(p: &[Poly]) -> [f64; 4] {
    let pts: Vec<V2> = p.iter().flatten().map(|(q, _)| *q).collect();
    boxed(&pts)
}

/// Whether the turn from group `a` into group `b` is an outside corner.
pub(super) fn convex(a: &Group, b: &Group) -> bool {
    a.u.cross(b.u) > PARALLEL_EPS
}

/// The candidates of every wall (MODEL-017: Front, Corner, Wrap), but in
/// front of the walls that `by_faces` names: their Fronts are roofed by the
/// faces of the walls' roof on their wall lines (`gable_cells`). The plane of
/// a wall that `passed` names is no roof: it is no candidate and takes no
/// place from another, and round the corners named there is none. In front of a
/// neighbour a plane goes no farther behind its wall than `ends` says of the
/// two, where another caught it up (`caught_up`).
pub(super) fn cells(
    groups: &[Group],
    runs: &[usize],
    by_faces: &[bool],
    passed: &Passed,
    ends: &dyn Fn(usize, usize) -> Option<f64>,
) -> Vec<Cell> {
    let m = groups.len();
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let bs: Vec<Vec<Band>> = groups
        .iter()
        .zip(&frames)
        .map(|(g, f)| bands(g, f))
        .collect();
    let eave = |g: &Group| g.profile.first_knot().unwrap_or(f64::NAN);
    // What of the strip `x` in front of the wall `t` lies behind the wall `o`,
    // as far as its plane goes there.
    let behind = |o: usize, t: usize, x: &Poly| {
        let y = frames[o].d_at_least(x, 0.0);
        ends(o, t).map_or(y.clone(), |to| frames[o].d_at_most(&y, to))
    };
    let mut out = Vec::new();
    let mut push =
        |g: usize, b: &Band, kind: Kind, pieces: Vec<Poly>, over_e: f64, into: Option<usize>| {
            let pieces: Vec<Poly> = pieces
                .into_iter()
                .filter(|x| area(x) > POINT_EPS_SQ)
                .collect();
            if !pieces.is_empty() {
                out.push(Cell {
                    g,
                    seg: b.seg,
                    slope: b.slope,
                    plane: b.plane,
                    e: eave(&groups[g]),
                    over_e,
                    kind,
                    bbox: poly_bounds(&pieces),
                    pieces,
                    run: runs[g],
                    joined_to: Vec::new(),
                    into,
                });
            }
        };
    for i in (0..m).filter(|&i| !passed.walls[i]) {
        crate::work::tick(m);
        let (g, f) = (&groups[i], &frames[i]);
        let (h, k) = ((i + m - 1) % m, (i + 1) % m);
        // The neighbours round an outside corner: (neighbour, at my end).
        let corners: Vec<(usize, bool)> = [(h, false), (k, true)]
            .into_iter()
            .filter(|&(o, at_end)| {
                if at_end {
                    convex(g, &groups[o])
                } else {
                    convex(&groups[o], g)
                }
            })
            .collect();
        // The neighbours round an outside corner of the walls of my run in
        // line with me, whose planes wrap in front of me too.
        let beyond: Vec<(usize, bool)> = [false, true]
            .into_iter()
            .filter_map(|at_end| {
                let step = |x: usize| if at_end { (x + 1) % m } else { (x + m - 1) % m };
                let mut last = i;
                let mut seen = 0;
                loop {
                    let next = step(last);
                    if next == i || seen > m {
                        return None;
                    }
                    let (a, b) = if at_end { (last, next) } else { (next, last) };
                    if convex(&groups[a], &groups[b]) {
                        return Some((next, at_end));
                    }
                    if runs[next] != runs[i] || !same_direction(groups[last].u, groups[next].u) {
                        return None;
                    }
                    last = next;
                    seen += 1;
                }
            })
            .collect();
        let v = g.overhang;
        if v > POINT_EPS {
            let front = f.rect(0.0, f.len, -v, 0.0);
            for b in bs[i].iter().filter(|_| !by_faces[i]) {
                let base = in_band(f, b, &front);
                if base.is_empty() {
                    continue;
                }
                // Where a neighbour round an outside corner is lower behind
                // its own wall line, its plane is the candidate.
                let mut pieces = vec![base];
                for &(o, _) in beyond.iter().filter(|x| !passed.walls[x.0]) {
                    let there = behind(o, i, &front);
                    for bo in &bs[o] {
                        let within = in_band(&frames[o], bo, &there);
                        if !within.is_empty() {
                            pieces = less_where_above(pieces, &within, &b.plane, &bo.plane);
                        }
                    }
                }
                push(i, b, Kind::Front, pieces, eave(g), None);
            }
            for &(o, at_end) in &corners {
                let (go, fo) = (&groups[o], &frames[o]);
                if go.overhang <= POINT_EPS || passed.no_corner[i][usize::from(at_end)] {
                    continue;
                }
                let big = 2.0 * (v + go.overhang) + 1.0;
                let q = if at_end {
                    fo.s_at_most(&f.rect(f.len, f.len + big, -v, 0.0), 0.0)
                } else {
                    fo.s_at_least(&f.rect(-big, 0.0, -v, 0.0), fo.len)
                };
                let q = fo.d_at_most(&fo.d_at_least(&q, -go.overhang), 0.0);
                if q.is_empty() {
                    continue;
                }
                for b in &bs[i] {
                    let base = in_band(f, b, &q);
                    if base.is_empty() {
                        continue;
                    }
                    // The lower of the two planes is the candidate.
                    let mut pieces = vec![base];
                    for bo in bs[o].iter().filter(|_| !passed.walls[o]) {
                        let within = in_band(fo, bo, &q);
                        if !within.is_empty() {
                            pieces = less_where_above(pieces, &within, &b.plane, &bo.plane);
                        }
                    }
                    push(i, b, Kind::Corner, pieces, eave(g), None);
                }
            }
        }
        // In front of a neighbour round an outside corner, behind my wall
        // line, where my plane is the lower one.
        for &(o, at_end) in &corners {
            // The neighbour and the walls of its run in line beyond it: the
            // wrap lies in front of the run, not only of the wall at the
            // corner.
            let step = |x: usize| if at_end { (x + 1) % m } else { (x + m - 1) % m };
            let mut line = vec![o];
            loop {
                let (last, next) = (*line.last().unwrap(), step(*line.last().unwrap()));
                if next == i
                    || line.contains(&next)
                    || runs[next] != runs[o]
                    || !same_direction(groups[last].u, groups[next].u)
                {
                    break;
                }
                line.push(next);
            }
            let last = *line.last().unwrap();
            // The run's other neighbour round an outside corner, whose plane
            // also wraps into its strip: where the two wraps lie over each
            // other the lower is the candidate, whatever the eaves, as round
            // a corner.
            let j = step(last);
            let j_convex = j != i
                && !passed.walls[j]
                && if at_end {
                    convex(&groups[last], &groups[j])
                } else {
                    convex(&groups[j], &groups[last])
                };
            for &t in &line {
                let (gt, ft) = (&groups[t], &frames[t]);
                if gt.overhang <= POINT_EPS || by_faces[t] {
                    continue;
                }
                let front_t = ft.rect(0.0, ft.len, -gt.overhang, 0.0);
                let zone = behind(i, t, &front_t);
                if zone.is_empty() {
                    continue;
                }
                let other = j_convex
                    .then(|| behind(j, t, &front_t))
                    .filter(|z| !z.is_empty());
                for b in &bs[i] {
                    let mine = in_band(f, b, &zone);
                    if mine.is_empty() {
                        continue;
                    }
                    let mut pieces = Vec::new();
                    for bt in &bs[t] {
                        let both = in_band(ft, bt, &mine);
                        if both.is_empty() {
                            continue;
                        }
                        let lower = above(&both, &bt.plane, &b.plane);
                        if !lower.is_empty() {
                            pieces.push(lower);
                        }
                    }
                    if let Some(zj) = &other {
                        for bj in &bs[j] {
                            let within = in_band(&frames[j], bj, zj);
                            if !within.is_empty() {
                                pieces = less_where_above(pieces, &within, &b.plane, &bj.plane);
                            }
                        }
                    }
                    push(i, b, Kind::Wrap(v <= POINT_EPS), pieces, eave(gt), Some(t));
                }
            }
        }
    }
    out
}

/// The runs: walls in one line whose planes are one plane in space
/// (`MODEL-008`), by the index of the first of them.
pub(super) fn runs_of(groups: &[Group]) -> Vec<usize> {
    let m = groups.len();
    let mut run: Vec<usize> = (0..m).collect();
    for i in 0..m {
        let k = (i + 1) % m;
        if same_direction(groups[i].u, groups[k].u) && one_in_space(&groups[i], &groups[k]) {
            let (a, b) = (sets::root(&mut run, i), sets::root(&mut run, k));
            run[a.max(b)] = a.min(b);
        }
    }
    (0..m).map(|i| sets::root(&mut run, i)).collect()
}

/// The stretches `(s0, s1)` of each wall's line just inside which the
/// walls' roof has a face of that wall (rule 2's "carries the plane").
pub(super) fn carried(groups: &[Group], w: &Roof) -> Vec<Vec<(f64, f64)>> {
    groups
        .iter()
        .map(|g| {
            let f = Frame::of(g);
            let label = w.lead.get(g.lead).copied();
            let mut out = Vec::new();
            for face in w.faces.iter().filter(|x| Some(x.wall) == label) {
                let n = face.polygon.len();
                crate::work::tick(n);
                for k in 0..n {
                    let (p, q) = (face.polygon[k], face.polygon[(k + 1) % n]);
                    let (p, q) = (V2::new(p[0], p[1]), V2::new(q[0], q[1]));
                    if f.d(p).abs() <= POINT_EPS_X16 && f.d(q).abs() <= POINT_EPS_X16 {
                        let (s, t) = (f.s(p), f.s(q));
                        let (lo, hi) = (s.min(t).max(0.0), s.max(t).min(f.len));
                        if hi - lo > POINT_EPS {
                            out.push((lo, hi));
                        }
                    }
                }
            }
            out
        })
        .collect()
}

/// Whether the convex piece of cell `c` has a side on its wall's line
/// along which it is joined to its wall: in its Front where the walls'
/// roof carries the plane, in a Wrap of a wall without overhang beyond
/// the corner. At least `BESIDE_EPS` of it.
pub(super) fn seeds(c: &Cell, f: &Frame, carries: &[(f64, f64)], x: &Poly) -> bool {
    let n = x.len();
    (0..n).any(|k| {
        let (p, q) = (x[k].0, x[(k + 1) % n].0);
        if f.d(p).abs() > POINT_EPS_X16 || f.d(q).abs() > POINT_EPS_X16 {
            return false;
        }
        let (lo, hi) = (f.s(p).min(f.s(q)), f.s(p).max(f.s(q)));
        match c.kind {
            Kind::Front => carries
                .iter()
                .any(|&(a, b)| hi.min(b) - lo.max(a) > DRAWN_EPS),
            Kind::Wrap(true) => {
                (hi.min(0.0) - lo > BESIDE_EPS) || (hi - lo.max(f.len) > BESIDE_EPS)
            }
            _ => false,
        }
    }) || (matches!(c.kind, Kind::Carry | Kind::Gable | Kind::Pass)
        && c.joined_to.iter().any(|t| share_a_side(x, t)))
}
