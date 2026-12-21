//! The roof outside the walls built from its definition (`MODEL-017`,
//! overhang-build): inside the walls the walls' roof `W` (every wall
//! upright on its wall line up to its plane there), outside them the
//! candidate planes in front of each wall, round its outside corners and
//! in front of a neighbour where it is the lower plane, cut exactly by
//! rule 1 (eave order) and rule 2 (joined to its wall), as convex pieces.
//! The pieces are the unique fixpoint of the two rules or the roof is
//! refused by name.
//!
//! Every test is asked in a wall's own frame or between two planes, so no
//! start wall, wall order or hand enters: the order in which pieces are cut
//! changes how a region is cut into convex pieces, never its union.
//!
//! Only for the roofs of [`direct_scope`]; every other roof keeps the
//! construction of `roof_from`.

use super::{
    Face, Group, Line, LineKind, Part, Roof, RoofError, check, join_lines, joined_faces, less,
    lying_on, one_as_drawn, one_in_space, one_plane, share_a_side, side_by_side, swept,
    without_seams,
};
use crate::geom::boxes::{apart, boxed};
use crate::geom::lines::stretch;
use crate::geom::sets;
use crate::join::{
    Plane, Poly, Tag, Where, area, clip, common, locate, triangles, without as cut_out,
};
use crate::predicates::{
    AREA_EPS, BESIDE_EPS, DRAWN_EPS, PARALLEL_EPS, POINT_EPS, SEAM_EPS, SURFACE_EPS, V2, flat,
    same_direction, segment_distance, signed_area,
};

/// The refusal of a roof whose two rules outside the walls have more than
/// one fixpoint (`MODEL-017`, D7).
pub(crate) const UNDECIDED: &str = "the roof outside the walls is not decided";
/// The refusal of a roof whose pieces outside the walls would need more
/// rounds or pieces than the construction allows (`MODEL-017`, D7).
pub(crate) const TOO_MANY: &str = "the roof outside the walls needs too many pieces";
/// The refusal of a roof whose pieces and walls are not its eave outline.
pub(crate) const NOT_OUTLINE: &str = "the roof outside the walls is not one outline";

/// Pieces one candidate may be cut into.
const MAX_PIECES: usize = 256;

/// A wall's own frame: `s` along it from its start, `d` inward of its
/// wall line (negative in front of it).
#[derive(Clone, Copy, Debug)]
struct Frame {
    a: V2,
    u: V2,
    /// Outward normal.
    n: V2,
    len: f64,
}

impl Frame {
    fn of(g: &Group) -> Frame {
        Frame {
            a: g.a,
            u: g.u,
            n: V2::new(g.u.y, -g.u.x),
            len: (g.b - g.a).dot(g.u),
        }
    }
    fn s(&self, p: V2) -> f64 {
        (p - self.a).dot(self.u)
    }
    fn d(&self, p: V2) -> f64 {
        -(p - self.a).dot(self.n)
    }
    fn at(&self, s: f64, d: f64) -> V2 {
        self.a + self.u * s - self.n * d
    }
    /// The rectangle `[s0, s1] x [d0, d1]`, counter-clockwise.
    fn rect(&self, s0: f64, s1: f64, d0: f64, d1: f64) -> Poly {
        [(s0, d0), (s1, d0), (s1, d1), (s0, d1)]
            .iter()
            .map(|&(s, d)| (self.at(s, d), Tag::Inner))
            .collect()
    }
    fn d_at_least(&self, p: &Poly, lo: f64) -> Poly {
        clip(p, self.n, self.n.dot(self.a) - lo, Tag::Inner)
    }
    fn d_at_most(&self, p: &Poly, hi: f64) -> Poly {
        clip(p, -self.n, hi - self.n.dot(self.a), Tag::Inner)
    }
    fn s_at_least(&self, p: &Poly, lo: f64) -> Poly {
        clip(p, -self.u, -(lo + self.u.dot(self.a)), Tag::Inner)
    }
    fn s_at_most(&self, p: &Poly, hi: f64) -> Poly {
        clip(p, self.u, hi + self.u.dot(self.a), Tag::Inner)
    }
}

/// One segment of a wall's profile as a plane, over `lo <= d <= hi`.
#[derive(Clone, Copy, Debug)]
struct Band {
    seg: usize,
    slope: f64,
    plane: Plane,
    lo: f64,
    hi: f64,
}

/// The planes of a wall's profile from its eave line, in its frame.
fn bands(g: &Group, f: &Frame) -> Vec<Band> {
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

fn in_band(f: &Frame, b: &Band, p: &Poly) -> Poly {
    let mut x = f.d_at_least(p, b.lo);
    if b.hi.is_finite() && !x.is_empty() {
        x = f.d_at_most(&x, b.hi);
    }
    x
}

/// The part of the convex `poly` where `upper` lies above `lower`: cut
/// at the line where the two are level; parallel planes are above only by
/// more than `SURFACE_EPS`.
fn above(poly: &Poly, upper: &Plane, lower: &Plane) -> Poly {
    if (upper.g - lower.g).len() <= PARALLEL_EPS {
        return super::where_above(poly, upper, lower, SURFACE_EPS);
    }
    super::where_above(poly, upper, lower, 0.0)
}

/// `pieces` without the part where `upper` lies more than `SURFACE_EPS`
/// above `lower` within `within` (convex).
fn less_where_above(pieces: Vec<Poly>, within: &Poly, upper: &Plane, lower: &Plane) -> Vec<Poly> {
    let mut out = Vec::with_capacity(pieces.len());
    for x in pieces {
        crate::work::tick(x.len());
        let both = common(&x, within);
        let y = if both.is_empty() {
            both
        } else {
            above(&both, upper, lower)
        };
        if area(&y) <= POINT_EPS * POINT_EPS {
            out.push(x);
        } else {
            out.extend(cut_out(&x, &y));
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Front,
    Corner,
    /// In front of the neighbour round an outside corner; whether it is
    /// joined to its wall across the wall line beyond the corner (a wall
    /// without overhang, whose Corner zone has no width).
    Wrap(bool),
    /// The eave band carried past the wall's end over the walls' roof.
    Carry,
    /// In front of a gable: a face of the walls' roof on the gable's wall
    /// line continued as the same plane.
    Gable,
}

/// A candidate: one plane of one wall over convex pieces of plan.
#[derive(Clone, Debug)]
struct Cell {
    g: usize,
    seg: usize,
    slope: f64,
    plane: Plane,
    /// The wall's eave (rule 1).
    e: f64,
    /// The eave of the overhang the piece lies in: its wall's, but for a
    /// Wrap, which lies in its neighbour's overhang (rule 1: what lies
    /// under it lies under the overhang of that eave).
    over_e: f64,
    kind: Kind,
    pieces: Vec<Poly>,
    run: usize,
    bbox: [f64; 4],
    /// A carried band's sides of the faces of the walls' roof of its plane
    /// on its wall's line past its end, across which it is joined to its
    /// wall.
    joined_to: Vec<Poly>,
    /// A Wrap's neighbour, in front of which it lies.
    into: Option<usize>,
}

fn poly_bounds(p: &[Poly]) -> [f64; 4] {
    let pts: Vec<V2> = p.iter().flatten().map(|(q, _)| *q).collect();
    boxed(&pts)
}

/// Whether the turn from group `a` into group `b` is an outside corner.
fn convex(a: &Group, b: &Group) -> bool {
    a.u.cross(b.u) > PARALLEL_EPS
}

/// The candidates of every wall (MODEL-017: Front, Corner, Wrap).
fn cells(groups: &[Group], runs: &[usize]) -> Vec<Cell> {
    let m = groups.len();
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let bs: Vec<Vec<Band>> = groups
        .iter()
        .zip(&frames)
        .map(|(g, f)| bands(g, f))
        .collect();
    let eave = |g: &Group| g.profile.first_knot().unwrap_or(f64::NAN);
    let mut out = Vec::new();
    let mut push =
        |g: usize, b: &Band, kind: Kind, pieces: Vec<Poly>, over_e: f64, into: Option<usize>| {
            let pieces: Vec<Poly> = pieces
                .into_iter()
                .filter(|x| area(x) > POINT_EPS * POINT_EPS)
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
    for i in 0..m {
        crate::work::tick(m);
        let (g, f) = (&groups[i], &frames[i]);
        let (h, k) = ((i + m - 1) % m, (i + 1) % m);
        // The neighbours round an outside corner: (neighbour, at my end).
        let ends: Vec<(usize, bool)> = [(h, false), (k, true)]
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
            for b in &bs[i] {
                let base = in_band(f, b, &front);
                if base.is_empty() {
                    continue;
                }
                // Where a neighbour round an outside corner is lower behind
                // its own wall line, its plane is the candidate.
                let mut pieces = vec![base];
                for &(o, _) in &beyond {
                    let behind = frames[o].d_at_least(&front, 0.0);
                    for bo in &bs[o] {
                        let within = in_band(&frames[o], bo, &behind);
                        if !within.is_empty() {
                            pieces = less_where_above(pieces, &within, &b.plane, &bo.plane);
                        }
                    }
                }
                push(i, b, Kind::Front, pieces, eave(g), None);
            }
            for &(o, at_end) in &ends {
                let (go, fo) = (&groups[o], &frames[o]);
                if go.overhang <= POINT_EPS {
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
                    for bo in &bs[o] {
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
        for &(o, at_end) in &ends {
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
                && if at_end {
                    convex(&groups[last], &groups[j])
                } else {
                    convex(&groups[j], &groups[last])
                };
            for &t in &line {
                let (gt, ft) = (&groups[t], &frames[t]);
                if gt.overhang <= POINT_EPS {
                    continue;
                }
                let front_t = ft.rect(0.0, ft.len, -gt.overhang, 0.0);
                let zone = f.d_at_least(&front_t, 0.0);
                if zone.is_empty() {
                    continue;
                }
                let other = j_convex
                    .then(|| frames[j].d_at_least(&front_t, 0.0))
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
fn runs_of(groups: &[Group]) -> Vec<usize> {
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
fn carried(groups: &[Group], w: &Roof) -> Vec<Vec<(f64, f64)>> {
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
                    if f.d(p).abs() <= 16.0 * POINT_EPS && f.d(q).abs() <= 16.0 * POINT_EPS {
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
fn seeds(c: &Cell, f: &Frame, carries: &[(f64, f64)], x: &Poly) -> bool {
    let n = x.len();
    (0..n).any(|k| {
        let (p, q) = (x[k].0, x[(k + 1) % n].0);
        if f.d(p).abs() > 16.0 * POINT_EPS || f.d(q).abs() > 16.0 * POINT_EPS {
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
    }) || (matches!(c.kind, Kind::Carry | Kind::Gable)
        && c.joined_to.iter().any(|t| share_a_side(x, t)))
}

/// The pieces of each cell that rules 1 and 2 keep when the surfaces are
/// those of `e` (one round, `T(E)`).
fn round(
    cells: &[Cell],
    frames: &[Frame],
    carries: &[Vec<(f64, f64)>],
    e: &[Vec<Poly>],
) -> Result<Vec<Vec<Poly>>, RoofError> {
    let free = rule_1(cells, e)?;
    rule_2(cells, frames, carries, free)
}

/// The pieces of each cell that rule 1 keeps when the surfaces are those
/// of `e`: free where no surface of an eave not higher lies above.
fn rule_1(cells: &[Cell], e: &[Vec<Poly>]) -> Result<Vec<Vec<Poly>>, RoofError> {
    let mut free: Vec<Vec<Poly>> = Vec::with_capacity(cells.len());
    for c in cells {
        let mut pieces = c.pieces.clone();
        for (m, o) in cells.iter().enumerate() {
            if o.g == c.g
                || o.over_e > c.e + DRAWN_EPS
                || e[m].is_empty()
                || apart(&o.bbox, &c.bbox, POINT_EPS)
                || one_as_drawn(&o.plane, &c.plane)
            {
                continue;
            }
            for b in &e[m] {
                crate::work::tick(pieces.len());
                pieces = less_where_above(pieces, b, &o.plane, &c.plane);
            }
            if pieces.len() > MAX_PIECES {
                return Err(RoofError::NotCovered(TOO_MANY));
            }
        }
        free.push(pieces);
    }
    Ok(free)
}

/// The pieces of `free` (what rule 1 keeps) that rule 2 joins to their
/// wall.
fn rule_2(
    cells: &[Cell],
    frames: &[Frame],
    carries: &[Vec<(f64, f64)>],
    free: Vec<Vec<Poly>>,
) -> Result<Vec<Vec<Poly>>, RoofError> {
    // Rule 2: what a chain of pieces of one run sharing sides joins to a
    // wall line that carries the plane; and a wall's own plane that is the
    // lower beside a joined Wrap in front of it, across their level line
    // (the hip continued, `MODEL-002`).
    let mut out: Vec<Vec<Poly>> = vec![Vec::new(); cells.len()];
    let list: Vec<(usize, usize)> = (0..cells.len())
        .flat_map(|ci| (0..free[ci].len()).map(move |k| (ci, k)))
        .collect();
    let boxes: Vec<[f64; 4]> = list
        .iter()
        .map(|&(ci, k)| boxed(&free[ci][k].iter().map(|(q, _)| *q).collect::<Vec<_>>()))
        .collect();
    let mut reached: Vec<bool> = list
        .iter()
        .map(|&(ci, k)| {
            let c = &cells[ci];
            seeds(c, &frames[c.g], &carries[c.g], &free[ci][k])
        })
        .collect();
    let mut stack: Vec<usize> = (0..list.len()).filter(|&k| reached[k]).collect();
    while let Some(a) = stack.pop() {
        crate::work::tick(list.len());
        let ca = &cells[list[a].0];
        let pa = &free[list[a].0][list[a].1];
        for b in 0..list.len() {
            if reached[b] || apart(&boxes[a], &boxes[b], POINT_EPS) {
                continue;
            }
            let cb = &cells[list[b].0];
            let hip = cb.kind == Kind::Front && ca.into == Some(cb.g);
            if !(ca.run == cb.run || hip) {
                continue;
            }
            if share_a_side(pa, &free[list[b].0][list[b].1]) {
                reached[b] = true;
                stack.push(b);
            }
        }
    }
    for (k, &(ci, pk)) in list.iter().enumerate() {
        if reached[k] {
            out[ci].push(free[ci][pk].clone());
        }
    }
    Ok(out)
}

/// Whether two rounds keep the same regions: per cell the same area, and
/// as much in common as each has (a cell's pieces do not overlap), so two
/// regions of equal area in different places are not taken for one.
fn same(a: &[Vec<Poly>], b: &[Vec<Poly>]) -> bool {
    a.iter().zip(b).all(|(x, y)| {
        let (p, q): (f64, f64) = (x.iter().map(area).sum(), y.iter().map(area).sum());
        let tol = AREA_EPS * p.abs().max(1.0);
        if (p - q).abs() > tol {
            return false;
        }
        crate::work::tick(x.len() * y.len());
        let both: f64 = x
            .iter()
            .flat_map(|u| y.iter().map(move |v| (u, v)))
            .filter(|(u, v)| {
                !apart(
                    &poly_bounds(std::slice::from_ref(*u)),
                    &poly_bounds(std::slice::from_ref(*v)),
                    POINT_EPS,
                )
            })
            .map(|(u, v)| area(&common(u, v)))
            .sum();
        (p - both).abs() <= tol
    })
}

/// The fixpoint of rules 1 and 2: from no surfaces, round after round,
/// until a round gives what the one before gave (the roof) or what the
/// one before that gave (two fixpoints: refused).
fn fixpoint(
    cells: &[Cell],
    frames: &[Frame],
    carries: &[Vec<(f64, f64)>],
) -> Result<Vec<Vec<Poly>>, RoofError> {
    let mut seq: Vec<Vec<Vec<Poly>>> = vec![vec![Vec::new(); cells.len()]];
    for _ in 0..2 * cells.len() + 4 {
        let next = round(cells, frames, carries, seq.last().unwrap_or(&Vec::new()))?;
        seq.push(next);
        let k = seq.len() - 1;
        if same(&seq[k], &seq[k - 1]) {
            return Ok(seq.swap_remove(k));
        }
        if k >= 2 && same(&seq[k], &seq[k - 2]) {
            return Err(RoofError::NotCovered(UNDECIDED));
        }
    }
    Err(RoofError::NotCovered(TOO_MANY))
}

/// Whether the roof is built from the definition (`MODEL-017`, scope of
/// the first switch): every wall an eave wall with length whose profile
/// rises, no priority, more than one eave height, no overhang near a wall
/// or a facing strip, and at every inside corner and joint in line one
/// pitch, with eaves apart by more than `DRAWN_EPS` or planes level over
/// the corner.
pub(super) fn direct_scope(groups: &[Group]) -> bool {
    out_of_scope(groups).is_none()
}

/// Whether the eave band of an eave wall crosses the wall line of a gable
/// whose eave line reaches the band's eave line (`MODEL-017`, in front of a
/// gable: the band ends on the gable's wall line): at an inside corner the
/// wall beside it has a lower eave and runs out in front of the wall to a
/// gable with an overhang, in line with the wall and within its overhang
/// (a gable-fronted bay under a higher eave). Where the gable's eave line
/// lies inside the band the sweeps refuse such a roof; where it reaches the
/// band's eave line they carry the band on through the gable's Front, so
/// `roof()` answers these from the definition too (math review
/// own-core-57, MATH-001).
pub(super) fn band_across_a_gable(groups: &[Group]) -> bool {
    let m = groups.len();
    let eave = |o: &Group| o.profile.first_knot().unwrap_or(f64::NAN);
    (0..m).any(|i| {
        let g = &groups[i];
        let v = g.overhang;
        if !g.eave_wall || v <= POINT_EPS {
            return false;
        }
        let f = Frame::of(g);
        // The side beside each end that runs out in front of the wall, and
        // the wall after it.
        let ends = [
            (
                (i + 1) % m,
                (i + 2) % m,
                f.n.dot(groups[(i + 1) % m].u) > PARALLEL_EPS,
            ),
            (
                (i + m - 1) % m,
                (i + m - 2) % m,
                f.n.dot(groups[(i + m - 1) % m].u) < -PARALLEL_EPS,
            ),
        ];
        ends.iter().any(|&(side, x, out)| {
            let (sg, x) = (&groups[side], &groups[x]);
            if !out || !sg.eave_wall || eave(sg) >= eave(g) - DRAWN_EPS {
                return false;
            }
            if planed(x) || x.overhang <= POINT_EPS || !same_direction(x.u, g.u) {
                return false;
            }
            let d = f.d(x.a);
            d < -POINT_EPS && d > -v + POINT_EPS && d - x.overhang <= -v + DRAWN_EPS
        })
    })
}

/// Whether a wall carries a plane outside the walls: an eave wall, or a
/// gable with a half-hip, whose eave is the half-hip's height on its eave
/// line (`MODEL-007`, `MODEL-017`).
fn planed(g: &Group) -> bool {
    g.eave_wall || !g.profile.knots().is_empty()
}

/// Why a roof is out of [`direct_scope`]: the first condition it fails,
/// `None` for a roof in scope.
pub(super) fn out_of_scope(groups: &[Group]) -> Option<&'static str> {
    let m = groups.len();
    for g in groups {
        if g.point {
            return Some("wall without length");
        }
        if g.yields {
            return Some("wall yields");
        }
        if !planed(g) {
            // A gable carries no plane: what roofs its Front are the
            // planes the walls' roof carries on its wall line. A half-hip
            // is an eave wall whose eave is the half-hip's height.
            continue;
        }
        if g.profile.knots().is_empty()
            || g.profile
                .knots()
                .iter()
                .any(|k| k.slope.is_nan() || k.slope <= 0.0)
        {
            return Some("profile does not rise");
        }
        if g.profile.delayed(g.overhang).is_none() {
            return Some("overhang not on the profile");
        }
    }
    let eave = |g: &Group| g.profile.first_knot().unwrap_or(f64::NAN);
    let mut es: Vec<f64> = groups.iter().filter(|g| planed(g)).map(eave).collect();
    es.sort_by(f64::total_cmp);
    if !es.windows(2).any(|w| w[1] - w[0] > DRAWN_EPS) {
        return Some("one eave height");
    }
    let top = |g: &Group| g.profile.delayed(g.overhang).map_or(f64::NAN, |d| d.1);
    for i in 0..m {
        let k = (i + 1) % m;
        let (a, b) = (&groups[i], &groups[k]);
        if !planed(a) || !planed(b) {
            // A gable between two eave walls round outside corners only.
            if !planed(a) && !planed(b) {
                return Some("two gables at a corner");
            }
            if !convex(a, b) {
                return Some("gable at an inside corner or in line");
            }
            if a.u.dot(b.u) < -1e-9 {
                return Some("outside corner sharper than a right angle");
            }
            continue;
        }
        if !convex(a, b)
            && (eave(a) - eave(b)).abs() <= DRAWN_EPS
            && (top(a) - top(b)).abs() > SURFACE_EPS
        {
            return Some("inside corner or joint with eaves level, planes apart");
        }
        // An outside corner sharper than a right angle: its Corner zone
        // meets the Fronts only in the wall corner, and the plan past the
        // first wall's end behind the second's wall line is no candidate's;
        // what roofs the eave outline's corner there is not decided yet.
        if convex(a, b) && a.u.dot(b.u) < -1e-9 {
            return Some("outside corner sharper than a right angle");
        }
        // An inside corner that is no right angle, with an overhang: each
        // strip, ending at its wall's end, reaches past the other's eave
        // line, where the roof of the eave outline ends; which of the two
        // holds is not decided yet.
        if !convex(a, b)
            && !same_direction(a.u, b.u)
            && a.u.dot(b.u).abs() > 1e-9
            && a.overhang.max(b.overhang) > POINT_EPS
        {
            return Some("inside corner that is no right angle");
        }
        // An inside corner or a joint in line whose pitches differ: whether
        // `MODEL-008` asks its question on the wall lines or on the eave
        // lines is not decided yet.
        if !convex(a, b) && !one_pitch(a, b) {
            return Some("inside corner or joint with pitches apart");
        }
    }
    closes_or_touches(groups).then_some("overhang closes or touches")
}

/// Whether two walls' profiles have the same pitches at the same heights
/// above their eaves.
fn one_pitch(a: &Group, b: &Group) -> bool {
    let (ka, kb) = (a.profile.knots(), b.profile.knots());
    let (ea, eb) = (ka[0].z, kb[0].z);
    ka.len() == kb.len()
        && ka.iter().zip(kb).all(|(p, q)| {
            (p.slope - q.slope).abs() <= 1e-9 * p.slope.abs().max(1.0)
                && ((p.z - ea) - (q.z - eb)).abs() <= SURFACE_EPS
        })
}

/// Whether an overhang comes within `DRAWN_EPS` of a wall other than its
/// own, or of the strip of a wall facing it (`MODEL-002`'s closure and
/// every touch), asked of Fronts and Corner zones.
fn closes_or_touches(groups: &[Group]) -> bool {
    let m = groups.len();
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let e = DRAWN_EPS;
    // A Front shrunk at its ends and its wall line, grown beyond its eave.
    let near = |i: usize| -> Option<Poly> {
        let (g, f) = (&groups[i], &frames[i]);
        (g.overhang > POINT_EPS && f.len > 2.0 * e)
            .then(|| f.rect(e, f.len - e, -g.overhang - e, -e))
    };
    let crosses = |x: &Poly, a: V2, b: V2| -> bool {
        let pts: Vec<V2> = x.iter().map(|(q, _)| *q).collect();
        if !matches!(locate(&pts, a), Where::Outside) || !matches!(locate(&pts, b), Where::Outside)
        {
            return true;
        }
        let n = pts.len();
        (0..n).any(|k| {
            let (p, q) = (pts[k], pts[(k + 1) % n]);
            segments_cross(p, q, a, b)
        })
    };
    for i in 0..m {
        crate::work::tick(m);
        let Some(x) = near(i) else { continue };
        for (j, g) in groups.iter().enumerate() {
            if j != i && crosses(&x, g.a, g.b) {
                return true;
            }
        }
        for j in 0..m {
            if j == i || frames[i].n.dot(frames[j].n) > -0.5 {
                continue;
            }
            let Some(y) = near(j) else { continue };
            if !common(&x, &y).is_empty() {
                return true;
            }
        }
    }
    // Corner zones near a wall that is neither of their two.
    for i in 0..m {
        let k = (i + 1) % m;
        let (g, o) = (&groups[i], &groups[k]);
        if !convex(g, o) || g.overhang <= POINT_EPS || o.overhang <= POINT_EPS {
            continue;
        }
        let (f, fo) = (&frames[i], &frames[k]);
        let big = 2.0 * (g.overhang + o.overhang) + 1.0;
        let q = fo.s_at_most(&f.rect(f.len, f.len + big, -g.overhang - e, 0.0), 0.0);
        let q = fo.d_at_least(&q, -o.overhang - e);
        if q.is_empty() {
            continue;
        }
        for (j, w) in groups.iter().enumerate() {
            if j != i && j != k && crosses(&q, w.a, w.b) {
                return true;
            }
        }
    }
    false
}

fn segments_cross(p: V2, q: V2, a: V2, b: V2) -> bool {
    let o = |x: V2, y: V2, z: V2| (y - x).cross(z - x);
    let (d1, d2, d3, d4) = (o(a, b, p), o(a, b, q), o(p, q, a), o(p, q, b));
    ((d1 > POINT_EPS && d2 < -POINT_EPS) || (d1 < -POINT_EPS && d2 > POINT_EPS))
        && ((d3 > POINT_EPS && d4 < -POINT_EPS) || (d3 < -POINT_EPS && d4 > POINT_EPS))
}

/// The walls' roof: every wall upright on its wall line until its plane
/// is over it.
fn walls_roof(groups: &[Group], lead: &[usize]) -> Result<Roof, RoofError> {
    swept(groups, lead, &vec![true; groups.len()])
}

/// One convex piece outside the walls: group, segment, slope, plane, plan.
pub(super) type Piece = (usize, usize, f64, Plane, Poly);

/// The refusal of a roof on which rule 2 leaves a piece of a declared
/// overhang without roof that rule 1 keeps (`MODEL-017`, undecided:
/// refused).
pub(crate) const LEFT_BARE: &str =
    "the roof outside the walls leaves a piece of an overhang without roof";
/// The refusal of a roof on which a plane is roofed outside the walls that
/// its walls carry nowhere, or a plane in front of a neighbour ends square
/// at the end of that neighbour's run with an upright step in the overhang
/// (`MODEL-017`, undecided: refused).
pub(crate) const NOT_CARRIED: &str =
    "the roof outside the walls has a plane its walls do not carry";

/// Plan below which a piece left without roof is not looked at: a sliver
/// thinner than `BESIDE_EPS` along a side of one metre.
const BARE_EPS: f64 = BESIDE_EPS * BESIDE_EPS;

/// Whether the fixpoint `e` is one the definition leaves undecided and the
/// direct construction refuses (`MODEL-017`, undecided: refused): (a) rule
/// 2 drops a piece of a wall's declared overhang (its Front or Corner zone)
/// that rule 1 keeps; (b) a plane is roofed outside the walls whose run
/// carries it on no wall line, or a Wrap ends square on the end of the
/// run it lies in front of with another surface beyond that is not level
/// with it.
fn undecided_here(
    groups: &[Group],
    cs: &[Cell],
    frames: &[Frame],
    carries: &[Vec<(f64, f64)>],
    runs: &[usize],
    e: &[Vec<Poly>],
) -> Result<Option<&'static str>, RoofError> {
    let free = rule_1(cs, e)?;
    for ((c, f), k) in cs.iter().zip(&free).zip(e) {
        if !matches!(c.kind, Kind::Front | Kind::Corner | Kind::Gable) {
            continue;
        }
        let dropped = f.iter().map(area).sum::<f64>() - k.iter().map(area).sum::<f64>();
        if dropped > BARE_EPS {
            return Ok(Some(LEFT_BARE));
        }
    }
    let m = groups.len();
    let run_carries = |r: usize| {
        (0..m).any(|g| runs[g] == r && carries[g].iter().any(|&(a, b)| b - a > DRAWN_EPS))
    };
    for (c, k) in cs.iter().zip(e) {
        if c.kind != Kind::Carry && k.iter().any(|x| area(x) > BARE_EPS) && !run_carries(c.run) {
            return Ok(Some(NOT_CARRIED));
        }
    }
    for (c, k) in cs.iter().zip(e) {
        let (Kind::Wrap(_), Some(t)) = (c.kind, c.into) else {
            continue;
        };
        let ft = &frames[t];
        for (end, beyond) in [(0.0, (t + m - 1) % m), (ft.len, (t + 1) % m)] {
            // Not the end towards the wall whose plane it is, nor a joint
            // within the run.
            if beyond == c.g
                || (runs[beyond] == runs[t] && same_direction(groups[beyond].u, groups[t].u))
            {
                continue;
            }
            let out_dir = if end == 0.0 { -1.0 } else { 1.0 };
            for x in k {
                let n = x.len();
                crate::work::tick(n * cs.len());
                for j in 0..n {
                    let (p, q) = (x[j].0, x[(j + 1) % n].0);
                    if (ft.s(p) - end).abs() > 16.0 * POINT_EPS
                        || (ft.s(q) - end).abs() > 16.0 * POINT_EPS
                        || (q - p).len() <= BESIDE_EPS
                    {
                        continue;
                    }
                    let mid = (p + q) * 0.5;
                    let past = mid + ft.u * (out_dir * 4.0 * BESIDE_EPS);
                    let z = c.plane.at(mid);
                    let mut level = false;
                    let mut other = false;
                    for (o, ko) in cs.iter().zip(e) {
                        if !ko
                            .iter()
                            .any(|y| matches!(locate_poly(y, past), Where::Inside))
                        {
                            continue;
                        }
                        if (o.plane.at(mid) - z).abs() <= SURFACE_EPS {
                            level = true;
                        } else {
                            other = true;
                        }
                    }
                    if other && !level {
                        return Ok(Some(NOT_CARRIED));
                    }
                }
            }
        }
    }
    Ok(None)
}

fn locate_poly(x: &Poly, p: V2) -> Where {
    locate(&x.iter().map(|(q, _)| *q).collect::<Vec<_>>(), p)
}

/// The pieces outside the walls of an in-scope roof: (group lead wall,
/// segment, plan) for each convex piece.
pub(super) fn pieces_of(groups: &[Group], lead: &[usize]) -> Result<(Roof, Vec<Piece>), RoofError> {
    let (w, pieces, _, _) = built(groups, lead)?;
    Ok((w, pieces))
}

type Built = (Roof, Vec<Piece>, Vec<(Piece, f64)>, Option<&'static str>);

/// The walls' roof, the pieces outside the walls and the bands carried
/// over the walls' roof with the eave of the wall whose band each is.
fn built(groups: &[Group], lead: &[usize]) -> Result<Built, RoofError> {
    let w = walls_roof(groups, lead)?;
    let runs = runs_of(groups);
    let mut cs = cells(groups, &runs);
    cs.extend(carry_cells(groups, &w, &runs)?);
    cs.extend(gable_cells(groups, &w, &runs)?);
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let carries = carried(groups, &w);
    let mut e = fixpoint(&cs, &frames, &carries)?;
    let held = undecided_here(groups, &cs, &frames, &carries, &runs, &e)?;
    // The carried bands, each part once where bands of one plane as drawn
    // are carried over it from both sides.
    let mut carried_out: Vec<(Piece, f64)> = Vec::new();
    for (c, ps) in cs.iter().zip(e.iter_mut()) {
        if c.kind != Kind::Carry {
            continue;
        }
        for p in std::mem::take(ps) {
            let mut rest = vec![p];
            for ((_, _, _, plane, q), _) in &carried_out {
                if one_as_drawn(plane, &c.plane) {
                    crate::work::tick(rest.len());
                    rest = rest.iter().flat_map(|r| cut_out(r, q)).collect();
                }
            }
            for r in rest {
                if area(&r) > POINT_EPS * POINT_EPS {
                    carried_out.push(((c.g, c.seg, c.slope, c.plane, r), c.over_e));
                }
            }
        }
    }
    Ok((w, once_per_plane(&cs, e), carried_out, held))
}

/// The kept pieces, where pieces of planes that are one as drawn lie over
/// each other, as one surface (`MODEL-017` rule 1, `MODEL-013`): a piece
/// keeps only what no piece before it of that plane has, Fronts before
/// Corner zones before Wraps.
fn once_per_plane(cs: &[Cell], e: Vec<Vec<Poly>>) -> Vec<Piece> {
    let rank = |k: Kind| match k {
        Kind::Front => 0,
        Kind::Corner => 1,
        Kind::Gable => 2,
        Kind::Wrap(_) => 3,
        Kind::Carry => 4,
    };
    let mut order: Vec<usize> = (0..cs.len()).collect();
    order.sort_by_key(|&i| (rank(cs[i].kind), cs[i].g, i));
    let mut e: Vec<Option<Vec<Poly>>> = e.into_iter().map(Some).collect();
    let mut out: Vec<Piece> = Vec::new();
    for i in order {
        let c = &cs[i];
        for p in e[i].take().unwrap_or_default() {
            let mut rest = vec![p];
            for (g, _, _, plane, q) in &out {
                if *g == c.g || !one_as_drawn(plane, &c.plane) {
                    continue;
                }
                crate::work::tick(rest.len());
                rest = rest.iter().flat_map(|r| cut_out(r, q)).collect();
                if rest.is_empty() {
                    break;
                }
            }
            for r in rest {
                if area(&r) > POINT_EPS * POINT_EPS {
                    out.push((c.g, c.seg, c.slope, c.plane, r));
                }
            }
        }
    }
    out
}

/// The faces of the walls' roof as convex pieces: plane, plan and the eave
/// of their wall.
fn below_faces(groups: &[Group], w: &Roof) -> Result<Vec<(Plane, Poly, f64, usize)>, RoofError> {
    let eave_of = |label: usize| {
        groups
            .iter()
            .find(|g| w.lead.get(g.lead).copied().unwrap_or(g.lead) == label)
            .and_then(|g| g.profile.first_knot())
            .unwrap_or(f64::NAN)
    };
    let mut below: Vec<(Plane, Poly, f64, usize)> = Vec::new();
    for f in &w.faces {
        let Some(pl) = Plane::of(&f.polygon) else {
            continue;
        };
        let e = eave_of(f.wall);
        let plan: Vec<V2> = f.polygon.iter().map(|p| V2::new(p[0], p[1])).collect();
        crate::work::tick(plan.len());
        for t in triangles(&plan, |_| Tag::Inner)? {
            below.push((pl, t, e, f.wall));
        }
    }
    Ok(below)
}

/// The eave band of a wall carried past its end where that end is not an
/// outside corner (`MODEL-017`): between its wall line and its eave line,
/// along both past the wall's end, over the walls' roof `w` where it lies
/// above it: candidates of the wall's run, joined like its Front (rule 2),
/// also across the sides of the walls' roof's faces of its plane. Over the band are the planes over it in
/// front of its wall, its own and those of its neighbours round an outside
/// corner, each where it is the lowest of them, as in front of the wall;
/// the band ends where it meets the roof below it (the valley), and that
/// roof stays under it.
fn carry_cells(groups: &[Group], w: &Roof, runs: &[usize]) -> Result<Vec<Cell>, RoofError> {
    let m = groups.len();
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let bs: Vec<Vec<Band>> = groups
        .iter()
        .zip(&frames)
        .map(|(g, f)| bands(g, f))
        .collect();
    let below = below_faces(groups, w)?;
    let pts: Vec<V2> = groups.iter().map(|g| g.a).collect();
    let b = boxed(&pts);
    let big = (b[2] - b[0]) + (b[3] - b[1]) + 1.0;
    let mut out: Vec<Cell> = Vec::new();
    for i in 0..m {
        let g = &groups[i];
        let v = g.overhang;
        if v <= POINT_EPS {
            continue;
        }
        let f = &frames[i];
        let (h, k) = ((i + m - 1) % m, (i + 1) % m);
        // The planes over the band: its own and those that wrap into it.
        let mut over: Vec<(usize, Band)> = bs[i].iter().map(|b| (i, *b)).collect();
        if convex(&groups[h], g) {
            over.extend(bs[h].iter().map(|b| (h, *b)));
        }
        if convex(g, &groups[k]) && k != h {
            over.extend(bs[k].iter().map(|b| (k, *b)));
        }
        for at_end in [false, true] {
            if (at_end && convex(g, &groups[k])) || (!at_end && convex(&groups[h], g)) {
                continue;
            }
            let past = if at_end {
                f.rect(f.len, f.len + big, -v, 0.0)
            } else {
                f.rect(-big, 0.0, -v, 0.0)
            };
            // The band lies only over faces of the walls' roof of the wall
            // beside that end (every other face is cut out of it below), so
            // only past the end as far as those faces reach.
            let beside = w.lead.get(groups[if at_end { k } else { h }].lead).copied();
            let reach = {
                let mut r = [
                    f64::INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::NEG_INFINITY,
                ];
                crate::work::tick(below.len());
                for (_, t, _, wl) in &below {
                    if Some(*wl) == beside {
                        let b = poly_bounds(std::slice::from_ref(t));
                        r = [
                            r[0].min(b[0]),
                            r[1].min(b[1]),
                            r[2].max(b[2]),
                            r[3].max(b[3]),
                        ];
                    }
                }
                r
            };
            if !(reach[0] <= reach[2] && reach[1] <= reach[3]) {
                continue;
            }
            let reach: Poly = [
                (reach[0], reach[1]),
                (reach[2], reach[1]),
                (reach[2], reach[3]),
                (reach[0], reach[3]),
            ]
            .iter()
            .map(|&(x, y)| (V2::new(x, y), Tag::Inner))
            .collect();
            let past = common(&past, &reach);
            if area(&past) <= POINT_EPS * POINT_EPS {
                continue;
            }
            for &(o, band) in &over {
                let mut base = vec![in_band(&frames[o], &band, &past)];
                if base[0].is_empty() {
                    continue;
                }
                // The lowest of the planes over the band.
                for &(q, other) in &over {
                    if q == o {
                        continue;
                    }
                    let within = in_band(&frames[q], &other, &past);
                    if !within.is_empty() {
                        base = less_where_above(base, &within, &band.plane, &other.plane);
                    }
                }
                // Above every face of the walls' roof under it, and over
                // one of them (inside the walls), each part once.
                // Over the roof beside the end, the faces of the walls' roof
                // of the wall there; where the band is that roof's own plane
                // it is no band carried over it.
                if base.is_empty() {
                    continue;
                }
                let bb = poly_bounds(&base);
                let near: Vec<&(Plane, Poly, f64, usize)> = below
                    .iter()
                    .filter(|(_, t, _, _)| {
                        !apart(&bb, &poly_bounds(std::slice::from_ref(t)), POINT_EPS)
                    })
                    .collect();
                crate::work::tick(below.len());
                for &(pl, t, _, wl) in &near {
                    if one_as_drawn(pl, &band.plane) || Some(*wl) != beside {
                        base = base.iter().flat_map(|x| cut_out(x, t)).collect();
                    } else {
                        base = less_where_above(base, t, pl, &band.plane);
                    }
                }
                let mut cand: Vec<Poly> = Vec::new();
                let mut rest = base;
                for &(_, t, _, _) in &near {
                    crate::work::tick(rest.len());
                    let mut next = Vec::with_capacity(rest.len());
                    for x in rest {
                        let y = common(&x, t);
                        if area(&y) <= POINT_EPS * POINT_EPS {
                            next.push(x);
                            continue;
                        }
                        cand.push(y);
                        next.extend(cut_out(&x, t));
                    }
                    rest = next;
                    if rest.is_empty() || cand.len() > MAX_PIECES {
                        break;
                    }
                }
                cand.retain(|x| area(x) > POINT_EPS * POINT_EPS);
                if cand.len() > MAX_PIECES {
                    return Err(RoofError::NotCovered(TOO_MANY));
                }
                if cand.is_empty() {
                    continue;
                }
                // The sides on the band's wall line, past its end, of the
                // faces of the walls' roof of its plane.
                let mut joined_to: Vec<Poly> = Vec::new();
                for (_, t, _, _) in below
                    .iter()
                    .filter(|(pl, _, _, _)| one_as_drawn(pl, &band.plane))
                {
                    let n = t.len();
                    for j in 0..n {
                        let (p, q) = (t[j].0, t[(j + 1) % n].0);
                        if f.d(p).abs() <= 16.0 * POINT_EPS && f.d(q).abs() <= 16.0 * POINT_EPS {
                            joined_to.push(vec![(p, Tag::Inner), (q, Tag::Inner)]);
                        }
                    }
                }
                out.push(Cell {
                    g: o,
                    seg: band.seg,
                    slope: band.slope,
                    plane: band.plane,
                    e: groups[o].profile.first_knot().unwrap_or(f64::NAN),
                    over_e: g.profile.first_knot().unwrap_or(f64::NAN),
                    kind: Kind::Carry,
                    bbox: poly_bounds(&cand),
                    pieces: cand,
                    run: runs[o],
                    joined_to,
                    into: None,
                });
            }
        }
    }
    Ok(out)
}

/// The refusal of a roof on which the faces continued in front of a gable
/// cross inside its Front or leave it through an end (`MODEL-017`, in
/// front of a gable: not decided).
pub(crate) const GABLE_UNDECIDED: &str = "the roof in front of a gable is not decided";

/// The candidates in front of each gable with an overhang (`MODEL-017`, in
/// front of a gable): every face of the walls' roof `w` with a side on the
/// gable's wall line longer than `DRAWN_EPS` goes on over the gable's Front
/// as the same plane, between the straight continuations of the two sides
/// of the face that bound that side, joined to it across the side. A face
/// whose side there is no longer than `DRAWN_EPS` does not go on: its
/// neighbour on the wall line takes its width, to the gable's end where it
/// lies at an end, and to the line where the two neighbours are level (or
/// square at its middle) between two (as the oracle's `Strip`; math review
/// own-core-57, MATH-004). Rule 1 asks them with the eave of the wall whose
/// plane they are.
fn gable_cells(groups: &[Group], w: &Roof, runs: &[usize]) -> Result<Vec<Cell>, RoofError> {
    /// A face's side on the gable's wall line, from `s` `lo` to `hi`, and
    /// the lines bounding its piece in front: each a point on the wall
    /// line and one on the eave line.
    struct Chain {
        o: usize,
        band: Band,
        side: (V2, V2),
        lo: f64,
        hi: f64,
        lo_line: Option<(V2, V2)>,
        hi_line: Option<(V2, V2)>,
    }
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let label = |g: &Group| w.lead.get(g.lead).copied().unwrap_or(g.lead);
    let on = |f: &Frame, p: V2| f.d(p).abs() <= 16.0 * POINT_EPS;
    let mut out: Vec<Cell> = Vec::new();
    for (i, g) in groups.iter().enumerate() {
        let v = g.overhang;
        if planed(g) || v <= POINT_EPS {
            continue;
        }
        let f = &frames[i];
        let mut chains: Vec<Chain> = Vec::new();
        for face in &w.faces {
            let plan: Vec<V2> = face.polygon.iter().map(|p| V2::new(p[0], p[1])).collect();
            let n = plan.len();
            crate::work::tick(n);
            if n < 3 || plan.iter().all(|&p| !on(f, p)) {
                continue;
            }
            let Some(fp) = Plane::of(&face.polygon) else {
                continue;
            };
            // The wall and profile segment whose plane the face is.
            let Some((o, band)) = groups.iter().enumerate().find_map(|(o, go)| {
                (planed(go) && label(go) == face.wall)
                    .then(|| bands(go, &frames[o]))
                    .and_then(|bs| bs.into_iter().find(|b| one_as_drawn(&b.plane, &fp)))
                    .map(|b| (o, b))
            }) else {
                return Err(RoofError::NotCovered(GABLE_UNDECIDED));
            };
            // Maximal chains of the face's sides on the wall line.
            let side_on = |k: usize| on(f, plan[k]) && on(f, plan[(k + 1) % n]);
            let Some(off) = (0..n).find(|&k| !side_on(k)) else {
                continue;
            };
            let mut k = 0;
            while k < n {
                let first = (off + 1 + k) % n;
                if !side_on(first) {
                    k += 1;
                    continue;
                }
                let mut len = 0;
                while len < n && side_on((first + len) % n) {
                    len += 1;
                }
                k += len;
                let (p, q) = (plan[first], plan[(first + len) % n]);
                let (sp, sq) = (f.s(p), f.s(q));
                let (lo, hi) = (sp.min(sq).max(0.0), sp.max(sq).min(f.len));
                if hi - lo <= POINT_EPS {
                    continue;
                }
                // The face's sides that bound it, continued past the wall
                // line to the eave line `d = -v`; a face too narrow to go
                // on needs none.
                let prev = plan[(first + n - 1) % n];
                let next = plan[(first + len + 1) % n];
                let reach = |from: V2, at: V2| -> Option<V2> {
                    let dir = at - from;
                    let dd = f.d(at + dir) - f.d(at);
                    (dd < -PARALLEL_EPS * dir.len().max(1.0))
                        .then(|| at + dir * ((-v - f.d(at)) / dd))
                };
                let lines = match (reach(prev, p), reach(next, q)) {
                    (Some(p2), Some(q2)) => Some(((p, p2), (q, q2))),
                    _ if hi - lo <= DRAWN_EPS => None,
                    _ => return Err(RoofError::NotCovered(GABLE_UNDECIDED)),
                };
                let (lo_line, hi_line) = match lines {
                    Some((pl, ql)) if sp <= sq => (Some(pl), Some(ql)),
                    Some((pl, ql)) => (Some(ql), Some(pl)),
                    None => (None, None),
                };
                chains.push(Chain {
                    o,
                    band,
                    side: (p, q),
                    lo,
                    hi,
                    lo_line,
                    hi_line,
                });
            }
        }
        chains.sort_by(|a, b| a.lo.total_cmp(&b.lo));
        // The faces too narrow to go on, narrowest first: their neighbours
        // take their width. One at an end of the gable of the plane of the
        // eave wall round that corner goes on into that wall's Corner
        // piece, its neighbour across the end.
        let square = |s: f64| Some((f.at(s, 0.0), f.at(s, -v)));
        let touch = |a: f64, b: f64| (a - b).abs() <= 16.0 * POINT_EPS;
        let m = groups.len();
        let into_corner = |c: &Chain| {
            c.lo_line.is_some()
                && ((touch(c.hi, f.len) && c.o == (i + 1) % m)
                    || (touch(c.lo, 0.0) && c.o == (i + m - 1) % m))
        };
        let mut kept: Vec<Chain> = Vec::new();
        while let Some(k) = (0..chains.len())
            .filter(|&k| chains[k].hi - chains[k].lo <= DRAWN_EPS)
            .min_by(|&a, &b| {
                (chains[a].hi - chains[a].lo).total_cmp(&(chains[b].hi - chains[b].lo))
            })
        {
            crate::work::tick(chains.len());
            let c = chains.remove(k);
            if into_corner(&c) {
                kept.push(c);
                continue;
            }
            let before = k.checked_sub(1).filter(|&x| touch(chains[x].hi, c.lo));
            let after = (k < chains.len() && touch(chains[k].lo, c.hi)).then_some(k);
            match (before, after) {
                (None, None) => {}
                (Some(a), None) => {
                    chains[a].hi = c.hi;
                    chains[a].hi_line = square(c.hi);
                }
                (None, Some(b)) => {
                    chains[b].lo = c.lo;
                    chains[b].lo_line = square(c.lo);
                }
                (Some(a), Some(b)) => {
                    let mid = 0.5 * (c.lo + c.hi);
                    let (pa, pb) = (chains[a].band.plane, chains[b].band.plane);
                    // Where the two planes are level on the wall line and
                    // on the eave line, if near the face that went.
                    let level = |d: f64| {
                        let (x0, x1) = (f.at(0.0, d), f.at(1.0, d));
                        let (y0, y1) = (pa.at(x0) - pb.at(x0), pa.at(x1) - pb.at(x1));
                        let t = y0 / (y0 - y1);
                        t.is_finite().then_some(t)
                    };
                    let line = match (level(0.0), level(-v)) {
                        (Some(s0), Some(s1))
                            if !one_as_drawn(&pa, &pb)
                                && s0 >= c.lo - DRAWN_EPS
                                && s0 <= c.hi + DRAWN_EPS =>
                        {
                            (f.at(s0, 0.0), f.at(s1, -v))
                        }
                        _ => (f.at(mid, 0.0), f.at(mid, -v)),
                    };
                    let s0 = f.s(line.0);
                    chains[a].hi = s0;
                    chains[a].hi_line = Some(line);
                    chains[b].lo = s0;
                    chains[b].lo_line = Some(line);
                }
            }
        }
        for c in chains.into_iter().chain(kept) {
            let (Some((p, p2)), Some((q, q2))) = (c.lo_line, c.hi_line) else {
                return Err(RoofError::NotCovered(GABLE_UNDECIDED));
            };
            let inside = |x: V2| f.s(x) >= -16.0 * POINT_EPS && f.s(x) <= f.len + 16.0 * POINT_EPS;
            if f.s(p2) >= f.s(q2) || !inside(p2) || !inside(q2) {
                return Err(RoofError::NotCovered(GABLE_UNDECIDED));
            }
            let mut quad: Poly = [p, q, q2, p2].iter().map(|&x| (x, Tag::Inner)).collect();
            if signed_area(&quad.iter().map(|x| x.0).collect::<Vec<_>>()) < 0.0 {
                quad.reverse();
            }
            let quad = f.s_at_most(&f.s_at_least(&quad, 0.0), f.len);
            if area(&quad) <= POINT_EPS * POINT_EPS {
                continue;
            }
            let (o, band) = (c.o, c.band);
            out.push(Cell {
                g: o,
                seg: band.seg,
                slope: band.slope,
                plane: band.plane,
                e: groups[o].profile.first_knot().unwrap_or(f64::NAN),
                over_e: groups[o].profile.first_knot().unwrap_or(f64::NAN),
                kind: Kind::Gable,
                bbox: poly_bounds(std::slice::from_ref(&quad)),
                pieces: vec![quad],
                run: runs[o],
                joined_to: vec![vec![(c.side.0, Tag::Inner), (c.side.1, Tag::Inner)]],
                into: None,
            });
        }
    }
    Ok(out)
}

/// Convex pieces that may lie over each other, as pieces that do not.
fn disjoint(pieces: &[&Poly]) -> Vec<Poly> {
    let mut out: Vec<Poly> = Vec::new();
    for x in pieces {
        let mut rest = vec![(*x).clone()];
        for d in &out {
            crate::work::tick(rest.len());
            rest = rest.iter().flat_map(|r| cut_out(r, d)).collect();
            if rest.is_empty() {
                break;
            }
        }
        out.extend(rest.into_iter().filter(|r| area(r) > POINT_EPS * POINT_EPS));
    }
    out
}

/// The roof of an in-scope building from the definition; where `guarded`,
/// refused by name where the definition leaves it undecided
/// ([`undecided_here`]).
pub(super) fn roof_direct(
    groups: &[Group],
    lead: &[usize],
    guarded: bool,
) -> Result<Roof, RoofError> {
    let (w, pieces, carried, held) = built(groups, lead)?;
    if let Some(why) = held.filter(|_| guarded) {
        return Err(RoofError::NotCovered(why));
    }
    let label = |g: usize| {
        w.lead
            .get(groups[g].lead)
            .copied()
            .unwrap_or(groups[g].lead)
    };
    // The eave outline is what the walls' roof and the pieces cover.
    let apart_pieces = disjoint(&pieces.iter().map(|p| &p.4).collect::<Vec<_>>());
    let mut plans: Vec<Vec<V2>> = w
        .faces
        .iter()
        .map(|f| f.polygon.iter().map(|p| V2::new(p[0], p[1])).collect())
        .collect();
    plans.extend(
        apart_pieces
            .iter()
            .map(|x| x.iter().map(|(q, _)| *q).collect::<Vec<V2>>()),
    );
    let outline = match crate::faces::union(&plans) {
        Some(mut rings) if rings.len() == 1 => rings.swap_remove(0),
        _ => return Err(RoofError::NotCovered(NOT_OUTLINE)),
    };
    // Under a carried band the walls' roof stays where the band's eave is
    // higher than its wall's (rule 1), and is cut away elsewhere.
    let below = below_faces(groups, &w)?;
    let mut yields: Vec<Poly> = Vec::new();
    for ((_, _, _, _, x), oe) in &carried {
        for (_, t, e, _) in &below {
            crate::work::tick(t.len());
            if *oe > e + DRAWN_EPS {
                continue;
            }
            let y = common(x, t);
            if area(&y) > POINT_EPS * POINT_EPS {
                yields.push(y);
            }
        }
    }
    let carried: Vec<Piece> = carried.into_iter().map(|(p, _)| p).collect();
    let twice = pieces.iter().map(|p| area(&p.4)).sum::<f64>()
        - apart_pieces.iter().map(area).sum::<f64>()
        + carried.iter().map(|p| area(&p.4)).sum::<f64>()
        - yields.iter().map(area).sum::<f64>();
    let n_carried = carried.len();
    let pieces: Vec<Piece> = pieces.into_iter().chain(carried).collect();
    let mut parts: Vec<Part> = Vec::new();
    for f in &w.faces {
        let Some(p) = Part::of(f, 0)? else { continue };
        let bb = boxed(&p.plan);
        if !yields
            .iter()
            .any(|y| !apart(&poly_bounds(std::slice::from_ref(y)), &bb, POINT_EPS))
        {
            parts.push(p);
            continue;
        }
        // The face less what yields to a band carried over it.
        let mut rest = triangles(&p.plan, |_| Tag::Inner)?;
        for y in &yields {
            crate::work::tick(rest.len());
            rest = rest.iter().flat_map(|r| cut_out(r, y)).collect();
        }
        for r in rest {
            if area(&r) > POINT_EPS * POINT_EPS {
                parts.push(Part {
                    wall: p.wall,
                    segment: p.segment,
                    slope: p.slope,
                    plane: p.plane,
                    plan: r.iter().map(|(q, _)| *q).collect(),
                    whole: None,
                    layer: p.layer,
                });
            }
        }
    }
    let first_outside = parts.len();
    for (g, seg, slope, plane, x) in &pieces {
        parts.push(Part {
            wall: label(*g),
            segment: *seg,
            slope: *slope,
            plane: *plane,
            plan: x.iter().map(|(q, _)| *q).collect(),
            whole: None,
            layer: 1,
        });
    }
    let mut roof = Roof {
        outline,
        lead: w.lead.clone(),
        uprights: w.uprights.clone(),
        events: w.events,
        under_overhangs: twice,
        without_overhang: without_overhang(groups, &w),
        ..Roof::default()
    };
    // The pieces of one plane that lie side by side are one face.
    let mut cover = 0.0;
    let mut done = vec![false; parts.len()];
    for i in 0..parts.len() {
        crate::work::tick(parts.len());
        if done[i] {
            continue;
        }
        let same: Vec<usize> = (i..parts.len())
            .filter(|&j| {
                !done[j]
                    && parts[j].wall == parts[i].wall
                    && parts[j].segment == parts[i].segment
                    && one_plane(&parts[i].plane, &parts[j].plane, &parts[j].plan)
            })
            .collect();
        for &j in &same {
            done[j] = true;
            cover += signed_area(&parts[j].plan);
        }
        let same: Vec<usize> = same
            .into_iter()
            .filter(|&j| {
                parts[j].whole.is_some()
                    || signed_area(&parts[j].plan).abs() > BESIDE_EPS * BESIDE_EPS
            })
            .collect();
        for set in side_by_side(&parts, &same) {
            joined_faces(&parts, &set, &mut roof.faces);
        }
    }
    let carried_plans: Vec<(Vec<V2>, Plane)> = parts[parts.len() - n_carried..]
        .iter()
        .map(|p| (p.plan.clone(), p.plane))
        .collect();
    roof.lines = lines(
        groups,
        &w,
        &yields,
        &parts[first_outside..],
        &carried_plans,
        &roof.faces,
    );
    roof.lines = once_each(continued(join_lines(std::mem::take(&mut roof.lines))));
    without_seams(&mut roof);
    check(roof, cover)
}

/// The lines with every stretch of a seam (`Hip`, `Valley`, `Ridge`,
/// `Break`) that lies on a seam of the same kind before it left out: two
/// faces name the seam between them once, whichever of them comes first.
fn once_each(lines: Vec<Line>) -> Vec<Line> {
    let seam = |k: LineKind| {
        matches!(
            k,
            LineKind::Hip | LineKind::Valley | LineKind::Ridge | LineKind::Break
        )
    };
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    for l in lines {
        if !seam(l.kind) {
            out.push(l);
            continue;
        }
        let kind = l.kind;
        let mut rest = vec![l];
        crate::work::tick(out.len());
        for o in out.iter().filter(|o| o.kind == kind) {
            rest = rest
                .into_iter()
                .flat_map(|r| match lying_on(&r, o) {
                    Some(c) => less(&r, c),
                    None => vec![r],
                })
                .collect();
            if rest.is_empty() {
                break;
            }
        }
        out.extend(rest);
    }
    out
}

/// The stretch (0 to 1 along it) of the line `l` that lies in plan in the
/// closed convex `y`, if any.
fn within_convex(l: &Line, y: &Poly) -> Option<(f64, f64)> {
    let (a, b) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
    let n = y.len();
    let turn = signed_area(&y.iter().map(|(q, _)| *q).collect::<Vec<_>>()).signum();
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    for k in 0..n {
        let (p, q) = (y[k].0, y[(k + 1) % n].0);
        let Some(t) = (q - p).unit() else { continue };
        // Inside: turn·t × (x - p) >= -eps.
        let fa = turn * t.cross(a - p) + 16.0 * POINT_EPS;
        let fb = turn * t.cross(b - p) + 16.0 * POINT_EPS;
        if fa < 0.0 && fb < 0.0 {
            return None;
        }
        if fa < 0.0 {
            lo = lo.max(fa / (fa - fb));
        } else if fb < 0.0 {
            hi = hi.min(fa / (fa - fb));
        }
    }
    ((hi - lo) * l.length() > POINT_EPS).then_some((lo, hi))
}

/// Hips, valleys, ridges and breaks between the same surfaces that go on from each other
/// in one direction, as one line, whichever way each was found: a hip
/// continued outside the walls is one line with its part inside
/// (`MODEL-010`).
fn continued(lines: Vec<Line>) -> Vec<Line> {
    // Only lines of one kind between the same two walls go on from each
    // other: merge within each such group, the groups where they first
    // appear.
    let key = |l: &Line| {
        let (a, b) = (l.walls[0], l.walls[1]);
        (std::mem::discriminant(&l.kind), a.min(b), a.max(b))
    };
    let mut groups: Vec<Vec<Line>> = Vec::new();
    let mut index = std::collections::HashMap::new();
    for l in lines {
        crate::work::tick(1);
        let g = *index.entry(key(&l)).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[g].push(l);
    }
    groups.into_iter().flat_map(continued_in).collect()
}

/// `continued` within one group of lines of one kind between two walls.
fn continued_in(mut lines: Vec<Line>) -> Vec<Line> {
    let near = |a: [f64; 3], b: [f64; 3]| {
        (a[0] - b[0]).hypot(a[1] - b[1]) <= 4.0 * POINT_EPS && (a[2] - b[2]).abs() <= SEAM_EPS
    };
    let between = |x: &Line, y: &Line| {
        matches!(
            x.kind,
            LineKind::Hip | LineKind::Valley | LineKind::Ridge | LineKind::Break
        ) && (x.walls == y.walls || x.walls == [y.walls[1], y.walls[0]])
    };
    let dir = |l: &Line| {
        let d = [l.b[0] - l.a[0], l.b[1] - l.a[1], l.b[2] - l.a[2]];
        let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        [d[0] / n, d[1] / n, d[2] / n]
    };
    let mut k = 0;
    while k < lines.len() {
        let mut merged = false;
        for j in 0..lines.len() {
            crate::work::tick(1);
            if j == k || lines[j].kind != lines[k].kind || !between(&lines[j], &lines[k]) {
                continue;
            }
            let (x, y) = (&lines[k], &lines[j]);
            let (dx, dy) = (dir(x), dir(y));
            let dot = dx[0] * dy[0] + dx[1] * dy[1] + dx[2] * dy[2];
            if dot.abs() < 1.0 - 1e-9 {
                continue;
            }
            // The two far ends, where the near ends meet.
            let ends = if near(x.b, y.a) {
                Some((x.a, y.b))
            } else if near(x.b, y.b) {
                Some((x.a, y.a))
            } else if near(x.a, y.b) {
                Some((y.a, x.b))
            } else if near(x.a, y.a) {
                Some((y.b, x.b))
            } else {
                None
            };
            let Some((a, b)) = ends else { continue };
            // On one line and going on, not folding back.
            let (la, lb) = (x.length() + y.length(), {
                let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
            });
            if (la - lb).abs() > 1e-9 * la.max(1.0) {
                continue;
            }
            let mut l = lines[k].clone();
            l.a = a;
            l.b = b;
            lines[k] = l;
            lines.swap_remove(j);
            merged = true;
            break;
        }
        if !merged {
            k += 1;
        } else if k >= lines.len() {
            break;
        } else {
            k = 0;
        }
    }
    lines
}

/// The eave walls with an overhang whose plane the walls' roof does not
/// carry anywhere on their wall line: no piece outside, named
/// (`MODEL-024`). A half-hip whose plane the walls' roof does not reach is
/// roofed in front as a gable is, by the faces on its wall line, and is not
/// named (math review own-core-57, MATH-002).
fn without_overhang(groups: &[Group], w: &Roof) -> Vec<usize> {
    let carries = carried(groups, w);
    let mut out: Vec<usize> = groups
        .iter()
        .zip(&carries)
        .filter(|(g, c)| g.eave_wall && g.overhang > POINT_EPS && c.is_empty())
        .map(|(g, _)| w.lead.get(g.lead).copied().unwrap_or(g.lead))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The roof's lines: those of the walls' roof, but for its lines on a wall
/// line where a piece outside goes on from them, and the lines of the faces' sides
/// outside the walls, named by what is across them (`MODEL-010`).
fn lines(
    groups: &[Group],
    w: &Roof,
    yields: &[Poly],
    outside: &[Part],
    carried: &[(Vec<V2>, Plane)],
    faces: &[Face],
) -> Vec<Line> {
    let on_side = |x: &Vec<V2>, p: V2| {
        let n = x.len();
        (0..n).any(|k| segment_distance(p, x[k], x[(k + 1) % n]) <= 16.0 * POINT_EPS)
    };
    let walls: Vec<V2> = groups.iter().map(|g| g.a).collect();
    // On the line of a wall, also past its ends: a line of the walls'
    // roof along a cheek top may run on past the wall it stands on.
    let on_wall_line = |p: V2, q: V2| {
        groups.iter().any(|g| {
            let off = |x: V2| g.u.cross(x - g.a).abs();
            off(p) <= 16.0 * POINT_EPS && off(q) <= 16.0 * POINT_EPS
        })
    };
    let mut out: Vec<Line> = Vec::new();
    // The sides of the pieces outside that lie on a wall line.
    let mut attached: Vec<(Line, Plane)> = Vec::new();
    // The faces of the walls' roof, to see what stands across a wall line.
    let inner: Vec<(Vec<V2>, Plane, usize)> = w
        .faces
        .iter()
        .filter_map(|f| {
            let plan: Vec<V2> = f.polygon.iter().map(|p| V2::new(p[0], p[1])).collect();
            Plane::of(&f.polygon).map(|pl| (plan, pl, f.wall))
        })
        .collect();
    let mut steps: Vec<Line> = Vec::new();
    // The sides of pieces on a wall line over a lower face of the walls'
    // roof across it, with the wall of that face.
    let mut tops: Vec<(Line, usize)> = Vec::new();
    for p in outside {
        let n = p.plan.len();
        // Each side, cut where a wall ends on it.
        let mut sides: Vec<(V2, V2)> = Vec::new();
        for k in 0..n {
            let (a, b) = (p.plan[k], p.plan[(k + 1) % n]);
            let Some(t) = (b - a).unit() else { continue };
            let len = (b - a).len();
            let mut cuts = vec![0.0, len];
            crate::work::tick(groups.len());
            for g in groups {
                for c in [g.a, g.b] {
                    let s = t.dot(c - a);
                    if t.cross(c - a).abs() <= 16.0 * POINT_EPS
                        && s > POINT_EPS
                        && s < len - POINT_EPS
                    {
                        cuts.push(s);
                    }
                }
            }
            cuts.sort_by(f64::total_cmp);
            for c in cuts.windows(2) {
                if c[1] - c[0] > POINT_EPS {
                    sides.push((a + t * c[0], a + t * c[1]));
                }
            }
        }
        for (a, b) in sides {
            if on_wall_line(a, b) {
                let side = Line {
                    kind: LineKind::Eave,
                    a: [a.x, a.y, p.plane.at(a)],
                    b: [b.x, b.y, p.plane.at(b)],
                    walls: [Some(p.wall), None],
                };
                // A face of the walls' roof across the wall line that rises
                // above the piece: the piece runs into its upright face.
                // Decided along the whole side: cut where the piece and a
                // face across are level, or a carried band begins or ends.
                if let Some(t) = (b - a).unit() {
                    let len = (b - a).len();
                    let off = t.left() * (4.0 * BESIDE_EPS);
                    let mut cuts = vec![0.0, len];
                    crate::work::tick(inner.len());
                    for (_, pl, _) in &inner {
                        let (fa, fb) = (pl.at(a) - p.plane.at(a), pl.at(b) - p.plane.at(b));
                        if (fa > 0.0) != (fb > 0.0) && (fa - fb).abs() > 0.0 {
                            cuts.push(len * fa / (fa - fb));
                        }
                    }
                    for c in carried.iter().flat_map(|x| &x.0) {
                        if t.cross(*c - a).abs() <= 16.0 * POINT_EPS {
                            cuts.push(t.dot(*c - a));
                        }
                    }
                    cuts.retain(|c| *c >= 0.0 && *c <= len);
                    cuts.sort_by(f64::total_cmp);
                    for c in cuts.windows(2) {
                        if c[1] - c[0] <= POINT_EPS {
                            continue;
                        }
                        let (u, v) = (a + t * c[0], a + t * c[1]);
                        let mid = (u + v) * 0.5;
                        // Just across the side, inside the walls.
                        let q = if matches!(locate(&walls, mid + off), Where::Inside) {
                            mid + off
                        } else {
                            mid - off
                        };
                        // A band carried on across it, or a face that yields
                        // to one there: no step.
                        if carried.iter().any(|(x, pl)| {
                            one_plane(pl, &p.plane, &[u, v])
                                && matches!(locate(x, q), Where::Inside)
                        }) || yields.iter().any(|y| {
                            matches!(
                                locate(&y.iter().map(|(z, _)| *z).collect::<Vec<_>>(), q),
                                Where::Inside
                            )
                        }) {
                            continue;
                        }
                        let up = inner.iter().find(|(plan, pl, _)| {
                            matches!(locate(plan, q), Where::Inside)
                                && pl.at(mid) > p.plane.at(mid) + SEAM_EPS
                        });
                        if let Some((_, _, wall)) = up {
                            steps.push(Line {
                                kind: LineKind::WallValley,
                                a: [u.x, u.y, p.plane.at(u)],
                                b: [v.x, v.y, p.plane.at(v)],
                                walls: [Some(p.wall), Some(*wall)],
                            });
                            continue;
                        }
                        // A face of the walls' roof across that lies below
                        // the piece: the piece's side is the top of an
                        // upright cheek on the wall line, that face's edge
                        // its foot.
                        let down = inner.iter().find(|(plan, pl, _)| {
                            matches!(locate(plan, q), Where::Inside)
                                && pl.at(mid) < p.plane.at(mid) - SEAM_EPS
                        });
                        if let Some((_, _, wall)) = down {
                            let into = mid - q;
                            let (zu, zv) = (p.plane.at(u), p.plane.at(v));
                            let kind = if flat(zv - zu, c[1] - c[0]) {
                                if p.plane.g.dot(into) <= 0.0 {
                                    LineKind::ShedTop
                                } else {
                                    LineKind::Eave
                                }
                            } else {
                                match groups
                                    .iter()
                                    .find(|g| w.lead.get(g.lead) == Some(&p.wall))
                                    .map(|g| g.u)
                                {
                                    Some(gu) if t.dot(gu).abs() <= PARALLEL_EPS.sqrt() => {
                                        if into.dot(gu) > 0.0 {
                                            LineKind::VergeLeft
                                        } else {
                                            LineKind::VergeRight
                                        }
                                    }
                                    _ => LineKind::VergeOblique,
                                }
                            };
                            tops.push((
                                Line {
                                    kind,
                                    a: [u.x, u.y, zu],
                                    b: [v.x, v.y, zv],
                                    walls: [Some(p.wall), None],
                                },
                                *wall,
                            ));
                        }
                    }
                }
                attached.push((side, p.plane));
            }
        }
    }
    // The walls' roof's lines, but where its faces yield to a carried band.
    let mut w_lines: Vec<Line> = w.lines.clone();
    for y in yields {
        w_lines = w_lines
            .into_iter()
            .flat_map(|l| match within_convex(&l, y) {
                Some(c) => less(&l, c),
                None => vec![l],
            })
            .collect();
    }
    // A band carried on from a face of the walls' roof of its own plane
    // over the face beside it: the line of the walls' roof between the two
    // faces lies under the band's side, and the surface goes on across it
    // in one plane, so it is no line there (`MODEL-010`), as the band's
    // side is none.
    for (x, pl) in carried {
        let n = x.len();
        crate::work::tick(n * inner.len());
        for k in 0..n {
            let (p, q) = (x[k], x[(k + 1) % n]);
            let Some(t) = (q - p).unit() else { continue };
            let mid = (p + q) * 0.5;
            let off = t.left() * (4.0 * BESIDE_EPS);
            let (under, z) = if matches!(locate(x, mid + off), Where::Inside) {
                (mid + off, mid - off)
            } else {
                (mid - off, mid + off)
            };
            // Across the side a face of the band's plane, under the band a
            // face of another plane below it.
            let across = inner.iter().any(|(plan, ipl, _)| {
                matches!(locate(plan, z), Where::Inside) && one_plane(ipl, pl, &[p, q])
            });
            let below = inner.iter().any(|(plan, ipl, _)| {
                matches!(locate(plan, under), Where::Inside)
                    && ipl.at(under) < pl.at(under) - SEAM_EPS
            });
            // Not a side between two pieces of the bands.
            let banded = carried
                .iter()
                .any(|(y, _)| !matches!(locate(y, z), Where::Outside));
            if banded || !across || !below {
                continue;
            }
            let seam = Line {
                kind: LineKind::Hip,
                a: [p.x, p.y, pl.at(p)],
                b: [q.x, q.y, pl.at(q)],
                walls: [None, None],
            };
            w_lines = w_lines
                .into_iter()
                .flat_map(|l| {
                    match lying_on(&l, &seam).filter(|_| {
                        matches!(l.kind, LineKind::Hip | LineKind::Valley | LineKind::Ridge)
                    }) {
                        Some(c) => less(&l, c),
                        None => vec![l],
                    }
                })
                .collect();
        }
    }
    // The walls' roof's edges on wall lines, named once the cheeks over
    // them are known.
    let mut w_edges: Vec<Line> = Vec::new();
    for l in &w_lines {
        let (a, b) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
        let edge = matches!(
            l.kind,
            LineKind::Eave | LineKind::VergeLeft | LineKind::VergeRight | LineKind::VergeOblique
        );
        if !edge || !on_wall_line(a, b) {
            out.push(l.clone());
            continue;
        }
        let mut rest = vec![l.clone()];
        for (s, plane) in &attached {
            crate::work::tick(rest.len());
            let mut next = Vec::with_capacity(rest.len());
            for r in rest {
                let Some(c) = lying_on(&r, s) else {
                    next.push(r);
                    continue;
                };
                // The piece goes on from the face of the walls' roof; where
                // the two are planes of one wall's profile, its pitch break.
                let piece = stretch(&r, c.0, c.1);
                let (u, v) = (
                    V2::new(piece.a[0], piece.a[1]),
                    V2::new(piece.b[0], piece.b[1]),
                );
                let face = inner.iter().find(|(plan, _, wall)| {
                    Some(*wall) == r.walls[0]
                        && on_side(plan, (u + v) * 0.5)
                        && on_side(plan, u)
                        && on_side(plan, v)
                });
                if r.walls[0] == s.walls[0]
                    && face.is_some_and(|(_, pl, _)| (pl.g - plane.g).len() > SEAM_EPS)
                {
                    let mut b = piece;
                    b.kind = LineKind::Break;
                    out.push(b);
                }
                next.extend(less(&r, c));
            }
            rest = next;
        }
        w_edges.extend(rest);
    }
    let mut feet: Vec<(Line, usize)> = Vec::new();
    for (l, wall) in tops {
        feet.push((l.clone(), wall));
        out.push(l);
    }
    for st in steps {
        // Not where the walls' roof already names that line.
        if !out
            .iter()
            .chain(&w_edges)
            .any(|l| lying_on(l, &st).is_some() && lying_on(&st, l).is_some())
        {
            out.push(st);
        }
    }
    // The faces' sides outside the walls.
    struct F {
        plan: Vec<V2>,
        plane: Option<Plane>,
        wall: usize,
        seg: usize,
    }
    let fs: Vec<F> = faces
        .iter()
        .map(|f| F {
            plan: f.polygon.iter().map(|p| V2::new(p[0], p[1])).collect(),
            plane: Plane::of(&f.polygon),
            wall: f.wall,
            seg: f.segment,
        })
        .collect();
    let dir_of = |label: usize| {
        groups
            .iter()
            .find(|g| w.lead.get(g.lead) == Some(&label))
            .map(|g| g.u)
    };
    let boxes: Vec<[f64; 4]> = fs.iter().map(|f| boxed(&f.plan)).collect();
    let wall_boxes: Vec<[f64; 4]> = groups.iter().map(|g| boxed(&[g.a, g.b])).collect();
    for (fi, f) in fs.iter().enumerate() {
        let Some(pf) = f.plane else { continue };
        // The faces and walls near this face: the only ones its sides can
        // meet.
        let fb = boxes[fi];
        let wide = [fb[0] - 0.01, fb[1] - 0.01, fb[2] + 0.01, fb[3] + 0.01];
        crate::work::tick(fs.len() + groups.len());
        let fs_near: Vec<(usize, &F)> = fs
            .iter()
            .enumerate()
            .filter(|(oi, _)| !apart(&wide, &boxes[*oi], POINT_EPS))
            .collect();
        let groups_near: Vec<&Group> = groups
            .iter()
            .zip(&wall_boxes)
            .filter(|(_, b)| !apart(&wide, b, POINT_EPS))
            .map(|(g, _)| g)
            .collect();
        let n = f.plan.len();
        for k in 0..n {
            let (p, q) = (f.plan[k], f.plan[(k + 1) % n]);
            let Some(t) = (q - p).unit() else { continue };
            let len = (q - p).len();
            // Cut where the side crosses a wall or passes a corner of a face.
            let mut cuts = vec![0.0, len];
            for g in groups_near.iter().copied() {
                let (a, b) = (g.a, g.b);
                let da = t.cross(a - p);
                let db = t.cross(b - p);
                if (da > 0.0) != (db > 0.0) && (da - db).abs() > POINT_EPS {
                    let x = a + (b - a) * (da / (da - db));
                    cuts.push(t.dot(x - p));
                }
                for c in [a, b] {
                    if t.cross(c - p).abs() <= 16.0 * POINT_EPS {
                        cuts.push(t.dot(c - p));
                    }
                }
            }
            for c in fs_near
                .iter()
                .flat_map(|(_, o)| &o.plan)
                .chain(carried.iter().flat_map(|x| &x.0))
            {
                if t.cross(*c - p).abs() <= 16.0 * POINT_EPS {
                    cuts.push(t.dot(*c - p));
                }
            }
            // And where a face beside it is level with it along the side:
            // a piece's edge is lower on one side of that point and higher
            // on the other (`MODEL-017`, cut where the two are level).
            for (oi, o) in &fs_near {
                if *oi == fi {
                    continue;
                }
                let Some(po) = o.plane else { continue };
                let (fa, fb) = (po.at(p) - pf.at(p), po.at(q) - pf.at(q));
                if (fa > SEAM_EPS && fb < -SEAM_EPS) || (fa < -SEAM_EPS && fb > SEAM_EPS) {
                    cuts.push(len * fa / (fa - fb));
                }
            }
            cuts.retain(|s| *s >= 0.0 && *s <= len);
            cuts.sort_by(f64::total_cmp);
            crate::work::tick(cuts.len() * fs_near.len());
            for c in cuts.windows(2) {
                let (s0, s1) = (c[0], c[1]);
                if s1 - s0 <= POINT_EPS {
                    continue;
                }
                let (a, b) = (p + t * s0, p + t * s1);
                let mid = (a + b) * 0.5;
                // Into this face from the side, whichever way round its
                // polygon runs.
                let inward = if matches!(
                    locate(&f.plan, mid + t.left() * (4.0 * BESIDE_EPS)),
                    Where::Inside
                ) {
                    t.left()
                } else {
                    -t.left()
                };
                // Outside the walls, or on a side of a band carried over the
                // walls' roof, of the band's plane (not only level with it
                // along the side).
                let outside_walls = matches!(locate(&walls, mid), Where::Outside);
                if !outside_walls
                    && !carried.iter().any(|(x, pl)| {
                        on_side(x, mid)
                            && one_plane(pl, &pf, &[a, b])
                            && (pl.g - pf.g).len() <= SEAM_EPS
                    })
                {
                    continue;
                }
                // A face across with this side: the seam between the two.
                // Or the face below it that it meets on their level line
                // and that goes on beyond: a carried band, or an upper
                // plane that ends on its level line with a lower one.
                let across_side = mid - inward * (4.0 * BESIDE_EPS);
                let partners: Vec<(usize, &F)> = fs_near
                    .iter()
                    .copied()
                    .filter(|(oi, o)| {
                        *oi != fi
                            && o.plane.is_some_and(|po| {
                                [a, mid, b]
                                    .iter()
                                    .all(|q| (po.at(*q) - pf.at(*q)).abs() <= 1e2 * SURFACE_EPS)
                            })
                            && ({
                                let m = o.plan.len();
                                (0..m).any(|j| {
                                    let (c, d) = (o.plan[j], o.plan[(j + 1) % m]);
                                    segment_distance(mid, c, d) <= 16.0 * POINT_EPS
                                        && t.cross(d - c).abs()
                                            <= 16.0 * POINT_EPS * (d - c).len().max(1.0)
                                })
                            } || matches!(locate(&o.plan, across_side), Where::Inside))
                    })
                    .collect();
                // A band's side across which a face of its own plane lies,
                // where a face of another plane meets it on their level line
                // too (the band carried on from a face of its plane over a
                // lower one): the surface goes on across the side in one
                // plane, no line, whatever order the faces come in
                // (`MODEL-010`, `MODEL-017`).
                let q1 = mid + inward * 0.01;
                let partner = partners
                    .iter()
                    .copied()
                    .find(|(_, o)| {
                        !outside_walls
                            && o.plane.is_some_and(|po| {
                                (po.at(q1) - pf.at(q1)).abs() <= 1e2 * SURFACE_EPS
                            })
                    })
                    .or(partners.first().copied());
                let (za, zb) = (pf.at(a), pf.at(b));
                let line = |kind: LineKind, other: Option<usize>| Line {
                    kind,
                    a: [a.x, a.y, za],
                    b: [b.x, b.y, zb],
                    walls: [Some(f.wall), other],
                };
                if let Some((oi, o)) = partner {
                    // Each face names the seam with its partner; a seam
                    // both name is kept once (`once_each`).
                    let _ = oi;
                    let po = o.plane.unwrap_or(pf);
                    // Faces of one plane in space (walls of one run) have
                    // no line between them.
                    if (po.at(q1) - pf.at(q1)).abs() <= 1e2 * SURFACE_EPS {
                        continue;
                    }
                    let kind = if o.wall == f.wall && o.seg != f.seg {
                        LineKind::Break
                    } else {
                        let convex_up = po.at(q1) > pf.at(q1);
                        if convex_up {
                            if flat(zb - za, s1 - s0) {
                                LineKind::Ridge
                            } else {
                                LineKind::Hip
                            }
                        } else {
                            LineKind::Valley
                        }
                    };
                    out.push(line(kind, Some(o.wall)));
                    continue;
                }
                // Against a higher surface that ends above it: the piece runs
                // into its upright face there. Under a surface that goes on
                // over it the side is named by its own plane, as where
                // nothing lies over it: a covered eave is an eave, a covered
                // sloping side a verge (`MODEL-017`, decided 2026-12-21,
                // overhang direct4 D2).
                let across = mid - inward * (4.0 * BESIDE_EPS);
                let here = mid + inward * (4.0 * BESIDE_EPS);
                let higher = fs_near.iter().copied().find(|(oi, o)| {
                    *oi != fi
                        && matches!(locate(&o.plan, across), Where::Inside)
                        && o.plane
                            .is_some_and(|po| po.at(mid) > pf.at(mid) + SURFACE_EPS)
                });
                // A level bottom edge outside the walls is an eave also
                // there: no upright face stands outside the walls
                // (`MODEL-017`, decided 2026-12-21, math review own-core-57,
                // GAP-1).
                let level_foot = outside_walls && flat(zb - za, s1 - s0) && pf.g.dot(inward) > 0.0;
                if let Some((_, o)) = higher
                    && !matches!(locate(&o.plan, here), Where::Inside)
                    && !level_foot
                {
                    out.push(line(LineKind::WallValley, Some(o.wall)));
                    continue;
                }
                // A band's side over a lower face across a wall line: the
                // top of a cheek, whose foot is that face's edge.
                if on_wall_line(a, b)
                    && let Some((_, o)) = fs_near.iter().copied().find(|(oi, o)| {
                        *oi != fi
                            && matches!(locate(&o.plan, across), Where::Inside)
                            && o.plane.is_some_and(|po| po.at(mid) < pf.at(mid) - SEAM_EPS)
                    })
                {
                    feet.push((line(LineKind::Eave, None), o.wall));
                }
                let kind = if flat(zb - za, s1 - s0) {
                    // The level upper end of a plane that nothing goes on
                    // from: its top.
                    if pf.g.dot(inward) <= 0.0 {
                        LineKind::ShedTop
                    } else {
                        LineKind::Eave
                    }
                } else {
                    match dir_of(f.wall) {
                        Some(u) if t.dot(u).abs() <= PARALLEL_EPS.sqrt() => {
                            if inward.dot(u) > 0.0 {
                                LineKind::VergeLeft
                            } else {
                                LineKind::VergeRight
                            }
                        }
                        _ => LineKind::VergeOblique,
                    }
                };
                out.push(line(kind, None));
            }
        }
    }
    // Under a piece that stands over it across a wall line: the foot of
    // that cheek, a `WallValley`.
    for (top, wall) in &feet {
        let plan = |l: &Line| Line {
            a: [l.a[0], l.a[1], 0.0],
            b: [l.b[0], l.b[1], 0.0],
            ..l.clone()
        };
        let mut next = Vec::with_capacity(w_edges.len());
        for r in w_edges {
            crate::work::tick(1);
            match lying_on(&plan(&r), &plan(top)) {
                Some(c) if r.walls[0] == Some(*wall) && r.kind != LineKind::WallValley => {
                    let mut foot = stretch(&r, c.0, c.1);
                    foot.kind = LineKind::WallValley;
                    foot.walls = [r.walls[0], top.walls[0]];
                    next.push(foot);
                    next.extend(less(&r, c));
                }
                _ => next.push(r),
            }
        }
        w_edges = next;
    }
    out.extend(w_edges);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `roof()` builds from the definition only after the sweeps refused a
    /// roof for its geometry outside the walls (`MODEL-017`, first switch):
    /// a refusal for the work bound, for the self-check or for the input,
    /// and any other refusal by name, is the answer as it is.
    #[test]
    fn only_a_refusal_for_the_geometry_outside_the_walls_goes_to_the_definition() {
        use super::super::{ABOVE, BARE, ENDS, geometric};
        for s in [ABOVE, ENDS, BARE] {
            assert!(geometric(&RoofError::NotCovered(s)), "{s}");
        }
        for e in [
            RoofError::Budget,
            RoofError::Open,
            RoofError::NoPlanes,
            RoofError::NotFinite,
            RoofError::Courtyard,
            RoofError::Unsound {
                cover: 1.0,
                outline: 2.0,
            },
            RoofError::Input("not counter-clockwise"),
            RoofError::Internal("x"),
            RoofError::NotCovered(UNDECIDED),
            RoofError::NotCovered("a wall stands back beside a courtyard"),
        ] {
            assert!(!geometric(&e), "{e:?}");
        }
    }

    fn sq(x0: f64, y0: f64, x1: f64, y1: f64) -> Poly {
        [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
            .iter()
            .map(|&(x, y)| (V2::new(x, y), Tag::Inner))
            .collect()
    }

    #[test]
    fn a_square_less_a_square_inside_it_is_its_frame_in_convex_pieces() {
        let flat = Plane {
            g: V2::new(0.0, 0.0),
            c: 0.0,
        };
        let up = Plane {
            g: V2::new(0.0, 0.0),
            c: 1.0,
        };
        let rest = less_where_above(
            vec![sq(0.0, 0.0, 3.0, 3.0)],
            &sq(1.0, 1.0, 2.0, 2.0),
            &up,
            &flat,
        );
        let a: f64 = rest.iter().map(area).sum();
        assert!((a - 8.0).abs() < 1e-9, "{a}");
        // Not above: nothing goes.
        let rest = less_where_above(
            vec![sq(0.0, 0.0, 3.0, 3.0)],
            &sq(1.0, 1.0, 2.0, 2.0),
            &flat,
            &up,
        );
        assert_eq!(rest.len(), 1);
    }

    #[test]
    fn a_frame_measures_along_and_inward_of_its_wall() {
        let g = Frame {
            a: V2::new(0.0, 0.0),
            u: V2::new(1.0, 0.0),
            n: V2::new(0.0, -1.0),
            len: 4.0,
        };
        let p = V2::new(1.0, -0.5);
        assert!((g.s(p) - 1.0).abs() < 1e-12 && (g.d(p) + 0.5).abs() < 1e-12);
        let r = g.rect(0.0, 4.0, -0.5, 0.0);
        assert!((area(&r) - 2.0).abs() < 1e-12, "{}", area(&r));
        assert!((area(&g.d_at_least(&r, -0.25)) - 1.0).abs() < 1e-12);
        assert!((area(&g.s_at_most(&r, 1.0)) - 0.5).abs() < 1e-12);
    }
}
