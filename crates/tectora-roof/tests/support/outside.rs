//! The roof outside the walls as `MODEL-017` defines it (the overhang
//! oracle). Nothing here calls the kernel: the surfaces over a plan point
//! follow from the drawn walls alone (wall segments, eave heights, profiles,
//! overhangs), read from the kernel's input type. `behind` is the one hook
//! for roofs that are not plates: `behind(i, x)` says whether wall i's plane
//! is the walls' roof at the plan point x, which lies 2 mm inside the walls
//! (inside a wall line where a Front is joined, inside a gable's wall line
//! where its Front is roofed). It follows the decisions of 2026-12-21
//! (overhang R1, R4, R5, R7, R8): a Wrap lies in front of the neighbour's
//! run in line, the lower of two Wraps over each other is the candidate,
//! rule 1 asks of the eave of the overhang a candidate lies, a joined Wrap
//! joins the Front it lies beside across their level line, nothing is joined
//! through a point, and "one plane" is one gradient. A band carried past its
//! wall's end lies over the walls' roof, inside the walls, where this oracle
//! does not look, and over that roof's pieces outside the walls: in a gable's
//! Front, and in front of an eave wall or a half-hip that stands in the band
//! (Fable decision 2026-12-22): `carried`, only in front of the stretches of
//! its wall line just inside which the walls' roof has its plane (review 67).
//! In front of an eave wall whose own plane is no roof (`above_roof`) lie the
//! planes that pass along it, each in front of its own stretch of its line
//! (`MODEL-017`, OPEN-008).
//!
//! Open: it is wrong on ties (math review own-core-96). It looks 2 mm inside the
//! wall line, so in front of a wall whose plane ends on that line, or less than
//! 2 mm behind it, it wants no roof at all. Three roofs whose figures are by hand
//! differ from it there: mixed roof 3/21/323 (150.930823 m2 in `MODEL-008`; 435 points
//! of its lattice), the `12 x 8` house with 25 and 40 degrees at one height on the
//! wall line (142.614633 m2, 295 points), and that house with 55 degrees caught up
//! 1.7 mm behind the line (296 points). A count of points off says nothing there.
#![allow(dead_code)]

use tectora_roof::{Roof, Wall};

pub const DRAWN_EPS: f64 = 5e-3;
const TZ: f64 = 1e-7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    Convex,
    Reflex,
    Line,
}

/// One drawn wall as the definition reads it.
pub struct W {
    pub a: (f64, f64),
    pub u: (f64, f64),
    /// outward normal
    pub n: (f64, f64),
    pub len: f64,
    pub v: f64,
    pub e: f64,
    /// the profile: (height of the knot above the eave, rise per run after it)
    pub knots: Vec<(f64, f64)>,
    pub gable: bool,
    /// a gable with a half-hip between two outside corners: its Front is
    /// roofed, as a gable's, by the faces on its wall line, its own plane
    /// among them (`MODEL-017`, Fable decision 2026-12-22, OPEN-008)
    pub half: bool,
    /// the turn at its start and at its end
    pub turn: [Turn; 2],
}

impl W {
    /// along the wall from its start
    pub fn s(&self, p: (f64, f64)) -> f64 {
        (p.0 - self.a.0) * self.u.0 + (p.1 - self.a.1) * self.u.1
    }
    /// inward of the wall line (negative in front of the wall)
    pub fn d(&self, p: (f64, f64)) -> f64 {
        -((p.0 - self.a.0) * self.n.0 + (p.1 - self.a.1) * self.n.1)
    }
    /// height of the wall's own plane over p: its profile over the
    /// distance from its eave line
    pub fn z(&self, p: (f64, f64)) -> f64 {
        let mut r = self.d(p) + self.v;
        let mut z = self.e;
        for (k, &(_, t)) in self.knots.iter().enumerate() {
            match self.knots.get(k + 1) {
                Some(&(h, _)) if r * t > self.e + h - z => {
                    r -= (self.e + h - z) / t;
                    z = self.e + h;
                }
                _ => return z + r * t,
            }
        }
        z
    }
    pub fn foot(&self, p: (f64, f64)) -> (f64, f64) {
        let d = self.d(p);
        (p.0 + self.n.0 * d, p.1 + self.n.1 * d)
    }
}

/// The definition's walls of the kernel's input (counter-clockwise).
pub fn walls(input: &[Wall]) -> Vec<W> {
    let n = input.len();
    let dir = |i: usize| {
        let w = &input[i % n];
        let l = (w.b.x - w.a.x).hypot(w.b.y - w.a.y);
        ((w.b.x - w.a.x) / l, (w.b.y - w.a.y) / l, l)
    };
    let turn = |i: usize, k: usize| {
        let (p, q) = (dir(i), dir(k));
        let c = p.0 * q.1 - p.1 * q.0;
        if c > 1e-9 {
            Turn::Convex
        } else if c < -1e-9 {
            Turn::Reflex
        } else {
            Turn::Line
        }
    };
    (0..n)
        .map(|i| {
            let w = &input[i];
            let (ux, uy, l) = dir(i);
            let ks = w.profile.knots();
            // a half-hip is an eave wall whose eave is its height (MODEL-007)
            let gable = ks.is_empty();
            let e = ks.first().map_or(0.0, |k| k.z);
            let turns = [turn((i + n - 1) % n, i), turn(i, (i + 1) % n)];
            W {
                a: (w.a.x, w.a.y),
                u: (ux, uy),
                n: (uy, -ux),
                len: l,
                v: w.overhang,
                e,
                knots: ks.iter().map(|k| (k.z - e, 1.0 / k.slope)).collect(),
                gable,
                half: !gable && !w.eave_wall && turns == [Turn::Convex; 2],
                turn: turns,
            }
        })
        .collect()
}

/// Whether walls a and b lie in one line and their planes are one plane in
/// space (`MODEL-008`'s last paragraph: the same height over the wall line,
/// inside and outside, whatever their overhangs and however they are drawn).
pub fn one(a: &W, b: &W) -> bool {
    if a.gable || b.gable || a.n.0 * b.n.0 + a.n.1 * b.n.1 < 0.999999 || b.d(a.a).abs() > 1e-9 {
        return false;
    }
    let pt = |d: f64| (a.a.0 - a.n.0 * d, a.a.1 - a.n.1 * d);
    [-a.v.min(b.v), 0.0, 1.0, 5.0]
        .iter()
        .all(|&d| (a.z(pt(d)) - b.z(pt(d))).abs() <= 1e-6)
}

/// Whether the planes of walls a and b, in one line or not, are one plane in
/// space where both lie.
fn one_plane(a: &W, b: &W) -> bool {
    if a.gable || b.gable || a.n.0 * b.n.0 + a.n.1 * b.n.1 < 0.999999 {
        return false;
    }
    // From the further inside of the two lines on.
    let from = (-b.d(a.a)).max(0.0);
    [0.0, 1.0, 5.0].iter().all(|&d| {
        let p = (a.a.0 - a.n.0 * (from + d), a.a.1 - a.n.1 * (from + d));
        (a.z(p) - b.z(p)).abs() <= TZ
    })
}

/// From wall i toward its `end` (0 start, 1 end) along the walls of its run
/// in line with it: the walls passed (i first) and the neighbour round the
/// outside corner there, if the run ends in one.
fn along(ws: &[W], i: usize, end: usize) -> (Vec<usize>, Option<usize>) {
    let n = ws.len();
    let step = |x: usize| {
        if end == 1 {
            (x + 1) % n
        } else {
            (x + n - 1) % n
        }
    };
    let mut line = vec![i];
    loop {
        let last = *line.last().unwrap();
        let next = step(last);
        match ws[last].turn[end] {
            Turn::Convex => return (line, (next != i).then_some(next)),
            Turn::Line if next != i && !line.contains(&next) && one(&ws[last], &ws[next]) => {
                line.push(next)
            }
            _ => return (line, None),
        }
    }
}

/// The walls in front of which wall i's plane wraps round the outside
/// corner at its `end`: the neighbour and the walls of its run in line
/// beyond it, each with the run's far neighbour round an outside corner
/// (whose plane wraps in from the other side).
fn wrapped(ws: &[W], i: usize, end: usize) -> Vec<(usize, Option<usize>)> {
    let Some(k) = (ws[i].turn[end] == Turn::Convex).then(|| {
        let n = ws.len();
        if end == 1 {
            (i + 1) % n
        } else {
            (i + n - 1) % n
        }
    }) else {
        return Vec::new();
    };
    let (line, far) = along(ws, k, end);
    let far = far.filter(|&j| j != i);
    line.into_iter().map(|t| (t, far)).collect()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zone {
    Front,
    Corner(usize),
    Wrap(usize),
}

/// Where the plane of wall i may lie over a point p outside the walls.
/// Front: in front of its own wall, between wall line and eave line.
/// Corner(k): round an outside corner it shares with wall k, in front of
/// neither wall and within both eave lines. Wrap(k): in front of the
/// neighbour k round an outside corner, where its plane is the lower of
/// the two (the hip does not pass through the wall corner when the two
/// planes are not level there).
pub fn zone(ws: &[W], i: usize, p: (f64, f64)) -> Option<Zone> {
    let n = ws.len();
    let w = &ws[i];
    if w.gable {
        return None;
    }
    let (s, d) = (w.s(p), w.d(p));
    let ends = [(0, (i + n - 1) % n), (1, (i + 1) % n)];
    if w.v > 0.0 && d <= 0.0 && d >= -w.v {
        if s >= 0.0 && s <= w.len {
            return (!w.half).then_some(Zone::Front);
        }
        for (end, k) in ends {
            if w.turn[end] != Turn::Convex {
                continue;
            }
            let o = &ws[k];
            let beyond = if end == 0 {
                s < 0.0 && o.s(p) > o.len
            } else {
                s > w.len && o.s(p) < 0.0
            };
            let dk = o.d(p);
            if beyond && dk <= 0.0 && dk >= -o.v {
                return Some(Zone::Corner(k));
            }
        }
    }
    if d > 0.0 {
        for end in [0, 1] {
            for (k, _) in wrapped(ws, i, end) {
                let o = &ws[k];
                if o.gable || o.half || o.v <= 0.0 {
                    continue;
                }
                let (sk, dk) = (o.s(p), o.d(p));
                if sk >= 0.0 && sk <= o.len && dk <= 0.0 && dk >= -o.v && w.z(p) < o.z(p) - TZ {
                    return Some(Zone::Wrap(k));
                }
            }
        }
    }
    None
}

/// The wall whose overhang the candidate of wall i over p lies in: its own,
/// or for a Wrap the neighbour's (rule 1 asks of that overhang's eave).
fn over_e(ws: &[W], i: usize, p: (f64, f64)) -> f64 {
    match zone(ws, i, p) {
        Some(Zone::Wrap(k)) => ws[k].e,
        _ => ws[i].e,
    }
}

/// Whether, round an outside corner, the plane of a neighbour of wall i is
/// lower than wall i's own over q behind that neighbour's wall line: then
/// the neighbour's plane, not i's, is the candidate in front of i there.
fn lower_neighbour(ws: &[W], i: usize, q: (f64, f64)) -> bool {
    let w = &ws[i];
    [0, 1].into_iter().any(|end| {
        along(ws, i, end)
            .1
            .is_some_and(|k| !ws[k].gable && ws[k].d(q) > 0.0 && ws[k].z(q) < w.z(q) - TZ)
    })
}

/// Whether the plane of wall i is a candidate over the outside point p:
/// its Front (where no neighbour round an outside corner is lower), a
/// Corner zone where it is the lower of the two, or its Wrap zone.
pub fn candidate(ws: &[W], i: usize, p: (f64, f64)) -> bool {
    match zone(ws, i, p) {
        Some(Zone::Front) => !lower_neighbour(ws, i, p),
        Some(Zone::Corner(k)) => ws[k].gable || ws[k].z(p) >= ws[i].z(p) - TZ,
        // Where the wraps of both ends of a run lie over each other in
        // front of it, only the lower is a candidate, whatever the eaves.
        Some(Zone::Wrap(k)) => !(0..ws.len()).any(|j| {
            j != i
                && !ws[j].gable
                && zone(ws, j, p) == Some(Zone::Wrap(k))
                && ws[j].z(p) < ws[i].z(p) - TZ
        }),
        None => false,
    }
}

/// The rise per run of wall i's plane over p (its profile's pitch there).
fn rise(w: &W, p: (f64, f64)) -> f64 {
    let h = 1e-4;
    let q = (p.0 - w.n.0 * h, p.1 - w.n.1 * h);
    (w.z(q) - w.z(p)) / h
}

/// Whether candidate plane i over p is free under the surface plane m:
/// rule 1 asks only of a surface above it whose eave (that of the overhang
/// it lies in) is not higher by more than `DRAWN_EPS`, and planes of one
/// gradient (pitch and direction) within `DRAWN_EPS` are one plane. `over`
/// is that overhang's eave.
fn under(ws: &[W], i: usize, m: usize, over: f64, p: (f64, f64)) -> bool {
    let (w, o) = (&ws[i], &ws[m]);
    if m == i || over > w.e + DRAWN_EPS {
        return false;
    }
    let dz = o.z(p) - w.z(p);
    // One plane as drawn: the same gradient (to the kernel's `SEAM_EPS`).
    let (ro, rw) = (rise(o, p), rise(w, p));
    let parallel = (o.n.0 * ro - w.n.0 * rw).hypot(o.n.1 * ro - w.n.1 * rw) <= 1e-4;
    dz > TZ && !(dz <= DRAWN_EPS + TZ && parallel)
}

/// The plane of the walls' roof (the lowest `behind` names) 2 mm inside the
/// line of wall i at `s` along it.
fn just_inside(
    ws: &[W],
    behind: &dyn Fn(usize, (f64, f64)) -> bool,
    i: usize,
    s: f64,
) -> Option<usize> {
    let w = &ws[i];
    let x = (
        w.a.0 + w.u.0 * s - w.n.0 * 2e-3,
        w.a.1 + w.u.1 * s - w.n.1 * 2e-3,
    );
    (0..ws.len())
        .filter(|&j| !ws[j].gable && behind(j, x))
        .min_by(|&a, &b| ws[a].z(x).total_cmp(&ws[b].z(x)))
}

/// Whether the plane of wall j does not rise from the line of wall i outward:
/// it passes along i (`MODEL-017`, an overhang whose own plane is no roof).
fn passes(ws: &[W], j: usize, i: usize, s: f64) -> bool {
    let w = &ws[i];
    let at = |d: f64| (w.a.0 + w.u.0 * s - w.n.0 * d, w.a.1 + w.u.1 * s - w.n.1 * d);
    ws[j].z(at(-0.01)) <= ws[j].z(at(0.0)) + TZ
}

/// Whether wall i is an eave wall with an overhang whose own plane is no
/// roof (`MODEL-017`): just inside the lines of the walls of its run `grp`
/// the walls' roof has another plane everywhere (every 1 cm), so that the
/// wall stands above it, and its plane is no face of that roof elsewhere
/// (every 10 cm), but for one of another wall of the same plane that carries it.
/// Where none of the planes behind it rises to the wall its own plane is also
/// nowhere lower over its strip than those, gone on with.
fn above_roof(
    ws: &[W],
    pts: &[(f64, f64)],
    behind: &dyn Fn(usize, (f64, f64)) -> bool,
    grp: &[usize],
    i: usize,
) -> bool {
    let w = &ws[i];
    if w.gable || w.half || w.v <= 1e-9 {
        return false;
    }
    let carries = |g: usize| {
        let o = &ws[g];
        let m = (o.len / 0.01).ceil() as usize;
        (0..m)
            .map(|k| (k as f64 + 0.5) * o.len / m as f64)
            .any(|s| {
                let foot = (o.a.0 + o.u.0 * s, o.a.1 + o.u.1 * s);
                behind(g, (foot.0 - o.n.0 * 2e-3, foot.1 - o.n.1 * 2e-3))
            })
    };
    if (0..ws.len()).any(|g| grp[g] == grp[i] && carries(g)) {
        return false;
    }
    let m = (w.len / 0.01).ceil() as usize;
    // A sample on a line of the roof has no plane of its own.
    let there: Vec<(f64, usize)> = (0..m)
        .map(|k| (k as f64 + 0.5) * w.len / m as f64)
        .filter_map(|s| just_inside(ws, behind, i, s).map(|j| (s, j)))
        .collect();
    // Where the plane found lies above the wall's own on its line the walls'
    // roof is no higher than the wall's own: what is found there is a band
    // (`MODEL-028`), and the wall's plane is roof under it or cut away by it.
    let banded = |&(s, j): &(f64, usize)| {
        let q = (w.a.0 + w.u.0 * s, w.a.1 + w.u.1 * s);
        ws[j].z(q) > w.z(q) + TZ
    };
    if there.iter().any(banded) {
        return false;
    }
    let lower = |&(s, j): &(f64, usize)| {
        (0..=20).any(|k| {
            let d = w.v * k as f64 / 20.0;
            let p = (w.a.0 + w.u.0 * s + w.n.0 * d, w.a.1 + w.u.1 * s + w.n.1 * d);
            w.z(p) < ws[j].z(p) - 1e-6
        })
    };
    if there.is_empty()
        || there.iter().all(|&(s, j)| passes(ws, j, i, s)) && there.iter().any(lower)
    {
        return false;
    }
    let of_another = (0..ws.len()).any(|g| grp[g] != grp[i] && one_plane(&ws[g], w) && carries(g));
    let (lo, hi) = pts
        .iter()
        .fold(((f64::MAX, f64::MAX), (f64::MIN, f64::MIN)), |m, p| {
            (
                (m.0.0.min(p.0), m.0.1.min(p.1)),
                (m.1.0.max(p.0), m.1.1.max(p.1)),
            )
        });
    let at = |k: usize, lo: f64| lo + 0.1 * (k as f64 + 0.43);
    let steps = |lo: f64, hi: f64| ((hi - lo) / 0.1) as usize;
    of_another
        || (0..steps(lo.0, hi.0)).all(|a| {
            (0..steps(lo.1, hi.1)).all(|b| {
                let p = (at(a, lo.0), at(b, lo.1));
                // A face, not a line on which another plane crosses.
                let near = [p, (p.0 + 3e-3, p.1), (p.0, p.1 + 3e-3)];
                !near.iter().all(|&q| inside(pts, q) && behind(i, q))
            })
        })
}

/// A plane caught up behind the line of the neighbour round an outside corner by
/// that of a wall in line with it (`MODEL-008`): in front of the wall `t` the plane
/// of the wall `i` is a Wrap only as far behind its own line as it is the walls'
/// roof just inside the line of `t`; from there on the planes that are roof there
/// go on in its place, `later` (`MODEL-017`, decided 2026-12-24).
struct CaughtUp {
    i: usize,
    t: usize,
    /// How far behind the line of `i` each begins, and its wall.
    later: Vec<(f64, usize)>,
}

/// Those of every wall, followed from the corner along the lines of the
/// neighbours: planes that look the way of `i`, each level with the one before it
/// where they meet and the lower beyond.
fn caught_up(ws: &[W], behind: &dyn Fn(usize, (f64, f64)) -> bool) -> Vec<CaughtUp> {
    let n = ws.len();
    let mut out = Vec::new();
    for (i, end) in (0..n).flat_map(|i| [(i, 0), (i, 1)]) {
        for (t, _) in wrapped(ws, i, end) {
            let (w, o) = (&ws[i], &ws[t]);
            if w.gable || o.gable || o.half || o.v <= 0.0 {
                continue;
            }
            // Along the line of `t` from the corner on.
            let along = |x: f64| if end == 1 { x } else { o.len - x };
            let at = |x: f64| (o.a.0 + o.u.0 * along(x), o.a.1 + o.u.1 * along(x));
            // The walls' roof just inside there. Where planes at several heights are
            // named (a caller that says of every wall that it carries its plane), it
            // is not known, and nothing is followed.
            let plane = |x: f64| {
                let q = (at(x).0 - o.n.0 * 2e-3, at(x).1 - o.n.1 * 2e-3);
                let (lo, hi) = (0..n)
                    .filter(|&j| !ws[j].gable && behind(j, q))
                    .map(|j| ws[j].z(q))
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), z| {
                        (lo.min(z), hi.max(z))
                    });
                (hi - lo < 1e-3).then(|| just_inside(ws, behind, t, along(x)))?
            };
            let same_way = |j: usize| ws[j].n.0 * w.n.0 + ws[j].n.1 * w.n.1 > 0.999999;
            if !(0..n).any(|j| !ws[j].gable && same_way(j) && !one_plane(w, &ws[j])) {
                continue;
            }
            let mut later: Vec<(f64, usize)> = Vec::new();
            let mut last: Option<(f64, usize)> = None;
            for k in 0..(o.len / 0.01).ceil() as usize {
                let x = 0.005 + 0.01 * k as f64;
                // A sample on a line of the roof has no plane of its own.
                let Some(j) = plane(x).filter(|_| x < o.len) else {
                    continue;
                };
                if !same_way(j) {
                    break;
                }
                let mut from = 0.0;
                if let Some((y, l)) = last {
                    if l == j || one_plane(&ws[l], &ws[j]) {
                        last = Some((x, l));
                        continue;
                    }
                    let (mut lo, mut hi) = (y, x);
                    for _ in 0..40 {
                        let mid = 0.5 * (lo + hi);
                        if plane(mid) == Some(j) {
                            hi = mid
                        } else {
                            lo = mid
                        }
                    }
                    from = hi;
                    let (p, q) = (at(from), at(x));
                    if (ws[l].z(p) - ws[j].z(p)).abs() > 1e-4 || ws[l].z(q) < ws[j].z(q) {
                        break;
                    }
                }
                last = Some((x, j));
                if later.is_empty() && (j == i || one_plane(w, &ws[j])) {
                    continue;
                }
                later.push((w.d(at(from)), j));
            }
            if !later.is_empty() {
                out.push(CaughtUp { i, t, later });
            }
        }
    }
    out
}

/// In front of a wall whose neighbour's plane was caught up before p (`rounds`): the
/// wall and the planes that lie there, the lowest of those that come round its
/// corners below its own (each with whether it is one that goes on in a Wrap's
/// place), or its own if there is none.
fn round_caught_up(
    ws: &[W],
    rounds: &[CaughtUp],
    p: (f64, f64),
) -> Option<(usize, Vec<(usize, bool)>)> {
    let t = (rounds.iter())
        .find(|r| {
            let o = &ws[r.t];
            (0.0..=o.len).contains(&o.s(p))
                && (-o.v..=0.0).contains(&o.d(p))
                && ws[r.i].d(p) >= r.later[0].0
        })?
        .t;
    let mut there: Vec<(usize, bool)> = Vec::new();
    for m in 0..ws.len() {
        let caught = (rounds.iter())
            .filter(|r| (r.i, r.t) == (m, t))
            .flat_map(|r| r.later.iter().rev())
            .find(|x| ws[m].d(p) >= x.0);
        match caught {
            Some(&(_, j)) => there.push((j, true)),
            None if zone(ws, m, p) == Some(Zone::Wrap(t)) => there.push((m, false)),
            None => {}
        }
    }
    there.retain(|x| ws[x.0].z(p) < ws[t].z(p) - TZ);
    let low = (there.iter())
        .map(|x| ws[x.0].z(p))
        .fold(f64::INFINITY, f64::min);
    there.retain(|x| ws[x.0].z(p) <= low + TZ);
    Some((t, there))
}

/// Whether wall g stands in the band of wall i past the end `end` of i: part
/// of g lies more than `DRAWN_EPS` in front of i's wall line and more than
/// that behind i's eave line.
fn stands_in(ws: &[W], g: usize, i: usize, end: usize) -> bool {
    let (w, o) = (&ws[i], &ws[g]);
    let b = (o.a.0 + o.u.0 * o.len, o.a.1 + o.u.1 * o.len);
    let past = |p| if end == 0 { -w.s(p) } else { w.s(p) - w.len };
    let (d0, d1) = (w.d(o.a), w.d(b));
    past(o.a).max(past(b)) > -1e-9 && d0.min(d1) < -DRAWN_EPS && d0.max(d1) > -w.v + DRAWN_EPS
}

/// Whether p, inside the walls `pts`, stands straight behind an eave wall whose
/// plane is lower there than `z`: the walls' roof is no higher than that plane,
/// so what lies at `z` is a band over it (`MODEL-028`).
fn above_a_wall(ws: &[W], pts: &[(f64, f64)], z: f64, p: (f64, f64)) -> bool {
    ws.iter().any(|w| {
        let f = w.foot(p);
        let way = |k: usize| {
            let t = k as f64 / 20.0;
            (p.0 + (f.0 - p.0) * t, p.1 + (f.1 - p.1) * t)
        };
        !w.gable
            && !w.half
            && w.d(p) > 0.0
            && (0.0..=w.len).contains(&w.s(p))
            && w.z(p) < z - TZ
            && (0..20).all(|k| inside(pts, way(k)))
    })
}

/// A stretch of the line of wall `i` past its end `end`, from `lo` to `hi`
/// past it, 2 mm inside which the walls' roof has planes that are a band's or
/// go on from a band's over hips there.
struct Behind {
    i: usize,
    end: usize,
    lo: f64,
    hi: f64,
    planes: Vec<usize>,
}

/// The stretches behind every band carried past an end that is an inside
/// corner, found in steps of 1 cm: runs of adjoining planes, each level with
/// the one before it where they meet and falling away beyond it (a hip), the
/// roof in front of the wall line below them, one plane of the run being the
/// wall's own or, past the end, that of its neighbour round its other end.
/// They are followed from the wall itself (negative there), and count where
/// they reach past its end. Behind a wall whose own plane is no roof (`high`)
/// a run is of the planes that pass along it and starts behind the wall.
fn stretches_behind(
    ws: &[W],
    pts: &[(f64, f64)],
    high: &[bool],
    behind: &dyn Fn(usize, (f64, f64)) -> bool,
) -> Vec<Behind> {
    let n = ws.len();
    let mut out = Vec::new();
    let lowest = |x: (f64, f64)| {
        (0..n)
            .filter(|&j| !ws[j].gable && behind(j, x))
            .map(|j| (ws[j].z(x), j))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    };
    for (i, w) in ws.iter().enumerate() {
        for end in [0, 1] {
            if w.gable || w.v <= 0.0 || w.turn[end] != Turn::Reflex {
                continue;
            }
            let q = [(i + n - 1) % n, (i + 1) % n][1 - end];
            let round = w.turn[1 - end] == Turn::Convex && !ws[q].gable;
            let at = |t: f64, d: f64| {
                let s = if end == 0 { -t } else { w.len + t };
                (w.a.0 + w.u.0 * s - w.n.0 * d, w.a.1 + w.u.1 * s - w.n.1 * d)
            };
            let mut run: Option<(Behind, bool)> = None;
            let mut last: Option<usize> = None;
            let mut close = |run: &mut Option<(Behind, bool)>| {
                if let Some((b, true)) = run.take().filter(|x| x.0.hi > 0.0) {
                    out.push(b);
                }
            };
            // Past the end as far as some of the band lies outside the walls.
            let far = (0..6000)
                .map(|k| 0.005 + 0.01 * k as f64)
                .take_while(|&t| inside(pts, at(t, 2e-3)))
                .filter(|&t| {
                    [0.01, 0.25, 0.5, 0.75, 0.99]
                        .iter()
                        .any(|f| !inside(pts, at(t, -w.v * f)))
                })
                .last()
                .unwrap_or(0.0);
            for k in -((w.len / 0.01) as i64).. {
                let t = 0.005 + 0.01 * k as f64;
                if t > far + 1.0 {
                    break;
                }
                let (x, front) = (at(t, 2e-3), at(t, -2e-3));
                if !inside(pts, x) {
                    break;
                }
                // A sample on a line of the roof has no answer of its own.
                let Some((z, j)) = lowest(x) else {
                    continue;
                };
                // Another plane that only crosses the roof here is not it.
                let (z, j) = last
                    .filter(|&l| behind(l, x) && (ws[l].z(x) - z).abs() <= 1e-4)
                    .map_or((z, j), |l| (ws[l].z(x), l));
                // Where one plane of the walls' roof lies on both sides of the
                // line nothing is carried out from it. A band there is none of
                // its planes, whosever it is (`MODEL-028`).
                let before = lowest(front)
                    .filter(|x| inside(pts, front) && !above_a_wall(ws, pts, x.0, front));
                if before.is_some_and(|x| x.1 == j) {
                    close(&mut run);
                    last = None;
                    continue;
                }
                let mine = [Some(i), (round && t > 0.0).then_some(q)]
                    .iter()
                    .flatten()
                    .any(|&m| behind(m, x) && ws[m].z(x) - z <= TZ);
                let along = passes(ws, j, i, if end == 0 { -t } else { w.len + t });
                let mine = if high[i] { t < 0.0 && along } else { mine };
                // Where the lower roof in front comes up to it nothing goes
                // on past the hip there.
                let met = inside(pts, front) && lowest(front).is_none()
                    || before.is_some_and(|(y, _)| y > z - 1e-2);
                let hip = last.is_some_and(|l| {
                    l == j || ((ws[l].z(x) - z).abs() <= 0.03 && ws[l].z(x) >= z - TZ && !met)
                });
                if !hip || (high[i] && !along) {
                    close(&mut run);
                }
                let (b, has) = run.get_or_insert_with(|| {
                    (
                        Behind {
                            i,
                            end,
                            lo: t,
                            hi: t,
                            planes: Vec::new(),
                        },
                        false,
                    )
                });
                b.hi = t;
                *has |= mine;
                if !b.planes.contains(&j) {
                    b.planes.push(j);
                }
                last = Some(j);
            }
            close(&mut run);
        }
    }
    out
}

/// The plane that goes on in front of wall i at p in the place of i's own:
/// where a stretch behind i's line that reaches past an end of it has a lower
/// one beside i's, the lowest over p (Fable decision 2026-12-22, OPEN-008):
/// (the plane's wall, i, the end).
fn beside_in_front(
    ws: &[W],
    stretches: &[Behind],
    behind: &dyn Fn(usize, (f64, f64)) -> bool,
    p: (f64, f64),
) -> Option<(usize, usize, usize)> {
    let n = ws.len();
    stretches.iter().find_map(|x| {
        let w = &ws[x.i];
        let (s, d) = (w.s(p), w.d(p));
        let gone = if x.end == 0 { -s } else { s - w.len };
        if s < 0.0 || s > w.len || d > 0.0 || d < -w.v || gone < x.lo - 0.011 {
            return None;
        }
        // One surface behind it, as past the end (`carried`).
        let f = w.foot(p);
        let step = (f.0 - w.n.0 * 2e-3, f.1 - w.n.1 * 2e-3);
        let there = || (0..n).filter(|&j| !ws[j].gable && behind(j, step));
        let low = there().map(|j| ws[j].z(step)).fold(f64::INFINITY, f64::min);
        if there().any(|j| ws[j].z(step) > low + TZ) {
            return None;
        }
        let q = [(x.i + n - 1) % n, (x.i + 1) % n][1 - x.end];
        let round = (w.turn[1 - x.end] == Turn::Convex && !ws[q].gable).then_some(q);
        let over = x.planes.iter().chain(&round).fold(x.i, |o, &j| {
            if ws[j].z(p) < ws[o].z(p) - TZ { j } else { o }
        });
        // Past its eave line a plane is no roof, nor is one that goes on beside it
        // where it would be the lower (`MODEL-017`, decided 2026-12-24).
        let reaches = ws[over].d(p) >= -ws[over].v - TZ;
        (over != x.i && Some(over) != round && reaches).then_some((over, x.i, x.end))
    })
}

/// A piece of the roof over a point outside the walls.
struct Piece {
    /// The plane's wall.
    j: usize,
    /// Whether it lies there in front of a gable.
    by_gable: bool,
    /// The wall whose own plane is no roof that it goes on in front of.
    over: Option<usize>,
}

/// The planes of the eave bands carried past their walls' ends over p
/// outside the walls: (wall of the plane, the band's wall, its end). A band is
/// carried past an end of its wall that is not an outside corner, between its
/// wall line and its eave line, over the pieces of the lower roof there,
/// `pieces`, while it lies above one: the walls' roof continued in front of a gable, and the
/// candidates in front of a wall that stands in the band. It is the lower end
/// of a face of the walls' roof: only where 2 mm inside p's foot on the
/// band's wall line `behind` names a plane of the band, up to the next wall
/// on that line. Beyond a hip there, where the lower roof does not come up to
/// it, the plane beside goes on in the same way (Fable decision 2026-12-22,
/// OPEN-008). Round the wall's other end, an outside corner, the lower of the
/// planes is the one over it.
fn carried(
    ws: &[W],
    high: &[bool],
    stretches: &[Behind],
    behind: &dyn Fn(usize, (f64, f64)) -> bool,
    pieces: &[Piece],
    p: (f64, f64),
) -> Vec<(usize, usize, usize)> {
    let n = ws.len();
    let mut out: Vec<(usize, usize, usize)> = Vec::new();
    for (i, w) in ws.iter().enumerate() {
        let (s, d) = (w.s(p), w.d(p));
        if w.gable || w.v <= 0.0 || d > 0.0 || d < -w.v {
            continue;
        }
        let beside = [(i + n - 1) % n, (i + 1) % n];
        for end in [0, 1] {
            let past = if end == 0 { s < 0.0 } else { s > w.len };
            // At a joint in line no lower roof stands beside the end.
            if !past || w.turn[end] != Turn::Reflex {
                continue;
            }
            let gone = |p| if end == 0 { -w.s(p) } else { w.s(p) - w.len };
            let next = ws.iter().any(|o| {
                let b = (o.a.0 + o.u.0 * o.len, o.a.1 + o.u.1 * o.len);
                let from = gone(o.a).min(gone(b));
                w.d(o.a).abs().max(w.d(b).abs()) <= 1e-7 && from > -1e-7 && from < gone(p)
            });
            if next {
                continue;
            }
            let q = beside[1 - end];
            let round = w.turn[1 - end] == Turn::Convex && !ws[q].gable;
            let f = w.foot(p);
            let step = (f.0 - w.n.0 * 2e-3, f.1 - w.n.1 * 2e-3);
            let there: Vec<usize> = (0..n)
                .filter(|&j| !ws[j].gable && behind(j, step))
                .collect();
            let (lo, hi) = there
                .iter()
                .map(|&j| ws[j].z(step))
                .fold((f64::INFINITY, f64::NEG_INFINITY), |m, z| {
                    (m.0.min(z), m.1.max(z))
                });
            let Some(stretch) = stretches.iter().find(|x| {
                (x.i, x.end) == (i, end)
                    && x.lo - 0.011 <= gone(p)
                    && gone(p) <= x.hi + 0.011
                    && there.iter().any(|j| x.planes.contains(j))
            }) else {
                continue;
            };
            if hi - lo > TZ {
                continue;
            }
            // Of the planes over it the lowest.
            let over = stretch
                .planes
                .iter()
                .chain((round && !high[i]).then_some(&q))
                .copied()
                .filter(|&j| j != q || ws[q].d(p) >= -ws[q].v)
                .fold(if high[i] { stretch.planes[0] } else { i }, |o, j| {
                    if ws[j].z(p) < ws[o].z(p) - TZ { j } else { o }
                });
            // Past its eave line a plane is no roof, nor is one that goes on
            // beside it where it would be the lower (`MODEL-017`).
            if ws[over].d(p) < -ws[over].v - TZ {
                continue;
            }
            let lies = pieces.iter().any(
                |&Piece {
                     j,
                     by_gable,
                     over: high,
                 }| {
                    let below = by_gable
                        || high.is_some_and(|h| stands_in(ws, h, i, end))
                        || match zone(ws, j, p) {
                            Some(Zone::Front) => stands_in(ws, j, i, end),
                            Some(Zone::Corner(k)) => {
                                stands_in(ws, j, i, end) || stands_in(ws, k, i, end)
                            }
                            Some(Zone::Wrap(k)) => stands_in(ws, k, i, end),
                            None => false,
                        };
                    below && ws[over].z(p) > ws[j].z(p) + TZ
                },
            );
            if lies && !out.iter().any(|x| x.0 == over) {
                out.push((over, i, end));
            }
        }
    }
    out
}

/// Whether the band of wall i, there the plane of `over`, comes square from
/// i's wall line to p: at every point of the way inside the walls `pts`
/// (every 2 cm) it lies above the walls' roof, the lowest plane `behind`
/// names or that of a wall it stands behind (else the valley comes first).
fn from_its_step(
    ws: &[W],
    pts: &[(f64, f64)],
    behind: &dyn Fn(usize, (f64, f64)) -> bool,
    (over, i): (usize, usize),
    p: (f64, f64),
) -> bool {
    let (f, m) = (ws[i].foot(p), ws.len());
    let n = (ws[i].d(p).abs() / 0.02).ceil() as usize;
    (0..n).all(|k| {
        let t = (k as f64 + 0.5) / n as f64;
        let q = (f.0 + (p.0 - f.0) * t, f.1 + (p.1 - f.1) * t);
        !inside(pts, q)
            || above_a_wall(ws, pts, ws[over].z(q), q)
            || (0..m)
                .filter(|&j| !ws[j].gable && behind(j, q))
                .map(|j| ws[j].z(q))
                .reduce(f64::min)
                .is_some_and(|z| ws[over].z(q) > z + TZ)
    })
}

/// Whether p lies inside the polygon q (plan).
pub fn inside(q: &[(f64, f64)], p: (f64, f64)) -> bool {
    let n = q.len();
    let mut c = false;
    for i in 0..n {
        let (a, b) = (q[i], q[(i + 1) % n]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0) {
            c = !c;
        }
    }
    c
}

fn plane_z(q: &[[f64; 3]], x: f64, y: f64) -> Option<f64> {
    let n = q.len();
    let (mut nn, mut c) = ([0.0; 3], [0.0; 3]);
    for i in 0..n {
        let (a, b) = (q[i], q[(i + 1) % n]);
        nn[0] += (a[1] - b[1]) * (a[2] + b[2]);
        nn[1] += (a[2] - b[2]) * (a[0] + b[0]);
        nn[2] += (a[0] - b[0]) * (a[1] + b[1]);
        for k in 0..3 {
            c[k] += a[k] / n as f64;
        }
    }
    (nn[2].abs() > 1e-12).then(|| c[2] - nn[0] / nn[2] * (x - c[0]) - nn[1] / nn[2] * (y - c[1]))
}

/// The heights of the built roof's faces over p, lowest first.
pub fn built_layers(r: &Roof, p: (f64, f64)) -> Vec<f64> {
    let mut v: Vec<f64> = r
        .faces
        .iter()
        .filter(|f| {
            let q: Vec<(f64, f64)> = f.polygon.iter().map(|c| (c[0], c[1])).collect();
            inside(&q, p)
        })
        .filter_map(|f| plane_z(&f.polygon, p.0, p.1))
        .collect();
    v.sort_by(f64::total_cmp);
    v
}

/// The sample grid of `step` over the walls' box plus the largest overhang
/// plus 0.3, offset to keep off the drawn lines: (xs, ys).
fn grid(input: &[Wall], step: f64) -> (Vec<f64>, Vec<f64>) {
    let pts: Vec<(f64, f64)> = input.iter().map(|w| (w.a.x, w.a.y)).collect();
    let vmax = input.iter().map(|w| w.overhang).fold(0.0, f64::max) + 0.3;
    let (x0, x1) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p.0), m.1.max(p.0)));
    let (y0, y1) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p.1), m.1.max(p.1)));
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    let mut x = x0 - vmax + 0.0137;
    while x < x1 + vmax {
        xs.push(x);
        x += step * 1.0731;
    }
    let mut y = y0 - vmax + 0.0211;
    while y < y1 + vmax {
        ys.push(y);
        y += step;
    }
    (xs, ys)
}

/// A grid point and the definition's surfaces over it: (wall, height),
/// lowest first.
pub type GridPoint = ((f64, f64), Vec<(usize, f64)>);

/// The refusal of a roof whose rules 1 and 2 have more than one fixpoint.
pub const UNDECIDED: &str = "the roof outside the walls is not decided";

/// The definition's surfaces at every grid point outside the walls:
/// (point, (wall, height) lowest first). The roof is the fixpoint of rules
/// 1 and 2 (`MODEL-017`), found on a lattice three times finer than the
/// grid (as fine as the grid where that is finer). One round `T(E)` takes the surfaces `E` of the round before: at
/// each node, a candidate is free where no plane of `E` there lies above it
/// with an eave not higher by more than `DRAWN_EPS` (rule 1); then per run
/// of walls in one line with one plane in space a flood through the free
/// candidates of its walls from the nodes next to a wall line of the run
/// that carries its plane there (`behind`) gives the joined ones (rule 2).
/// The Front of a gable with overhang: along its wall line the faces of the
/// walls' roof (the lowest surface just inside, so not a band carried over
/// it), each with the line that bounds it toward the next. A line where two
/// planes are level goes on as their level line; any other goes on square
/// to the gable.
pub struct Strip {
    g: usize,
    /// (s on the wall line, the two planes level there if it is such a line)
    cuts: Vec<(f64, Option<(usize, usize)>)>,
    /// the plane of the face between cuts k and k+1, if any
    planes: Vec<Option<usize>>,
}

impl Strip {
    pub fn new(ws: &[W], g: usize, behind: &dyn Fn(usize, (f64, f64)) -> bool) -> Strip {
        let w = &ws[g];
        let q = |s: f64| {
            (
                w.a.0 + w.u.0 * s - w.n.0 * 2e-3,
                w.a.1 + w.u.1 * s - w.n.1 * 2e-3,
            )
        };
        let lowest = |s: f64| {
            let p = q(s);
            (0..ws.len())
                .filter(|&i| !ws[i].gable && behind(i, p))
                .min_by(|&a, &b| ws[a].z(p).total_cmp(&ws[b].z(p)))
        };
        let step = 0.01;
        let m = (w.len / step).ceil().max(1.0) as usize;
        let at = |k: usize| (k as f64 * w.len / m as f64).clamp(1e-6, w.len - 1e-6);
        let (mut cuts, mut planes) = (vec![(0.0, None)], vec![lowest(at(0))]);
        for k in 1..=m {
            let now = lowest(at(k));
            let last = *planes.last().unwrap();
            if now == last {
                continue;
            }
            let (mut lo, mut hi) = (at(k - 1), at(k));
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                if lowest(mid) == last {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let c = 0.5 * (lo + hi);
            let level = match (last, now) {
                // the cut is found to the 2 mm `behind` probes inside
                (Some(i), Some(j)) if (ws[i].z(q(c)) - ws[j].z(q(c))).abs() < 0.03 => Some((i, j)),
                _ => None,
            };
            cuts.push((c, level));
            planes.push(now);
        }
        cuts.push((w.len, None));
        // Faces whose side on the wall line is no longer than `DRAWN_EPS`
        // do not go on (and the probes see slivers where faces meet), but
        // for one at an end of the gable of the plane of the eave wall round
        // that corner, which goes on into that wall's Corner piece.
        let n = ws.len();
        let into_corner = |k: usize, planes: &[Option<usize>]| {
            (k + 1 == planes.len() && planes[k] == Some((g + 1) % n))
                || (k == 0 && planes[k] == Some((g + n - 1) % n))
        };
        while let Some(k) = (0..planes.len())
            .filter(|&k| {
                cuts[k + 1].0 - cuts[k].0 <= DRAWN_EPS
                    && planes.len() > 1
                    && !into_corner(k, &planes)
            })
            .min_by(|&a, &b| (cuts[a + 1].0 - cuts[a].0).total_cmp(&(cuts[b + 1].0 - cuts[b].0)))
        {
            let c = 0.5 * (cuts[k].0 + cuts[k + 1].0);
            let (before, after) = (
                k.checked_sub(1).map(|x| planes[x]),
                planes.get(k + 1).copied(),
            );
            planes.remove(k);
            match (before, after) {
                (Some(a), Some(b)) if a == b => {
                    planes.remove(k);
                    cuts.drain(k..k + 2);
                }
                (Some(a), Some(b)) => {
                    let level = match (a, b) {
                        (Some(i), Some(j)) if (ws[i].z(q(c)) - ws[j].z(q(c))).abs() < 0.03 => {
                            Some((i, j))
                        }
                        _ => None,
                    };
                    cuts.remove(k + 1);
                    cuts[k] = (c, level);
                }
                (None, _) => {
                    cuts.remove(k + 1);
                }
                (_, None) => {
                    cuts.remove(k);
                }
            }
        }
        Strip { g, cuts, planes }
    }

    /// The plane over p in front of the gable, if p lies there; panics with
    /// `UNDECIDED` where two continued lines cross in front of it or one
    /// leaves it through an end.
    pub fn plane_at(&self, ws: &[W], p: (f64, f64)) -> Option<usize> {
        let w = &ws[self.g];
        let (s, t) = (w.s(p), -w.d(p));
        if !(0.0..=w.v).contains(&t) || s < 0.0 || s > w.len {
            return None;
        }
        let pos = |s: f64| (w.a.0 + w.u.0 * s + w.n.0 * t, w.a.1 + w.u.1 * s + w.n.1 * t);
        let on: Vec<f64> = self
            .cuts
            .iter()
            .map(|&(c, level)| match level {
                None => c,
                Some((i, j)) => {
                    let f = |s: f64| ws[i].z(pos(s)) - ws[j].z(pos(s));
                    let mut found = None;
                    for k in 0..4000 {
                        let r = k as f64 * 2.5e-3;
                        for (a, b) in [(c + r, c + r + 2.5e-3), (c - r - 2.5e-3, c - r)] {
                            if found.is_none() && f(a) * f(b) <= 0.0 {
                                let (mut lo, mut hi) = (a, b);
                                for _ in 0..60 {
                                    let mid = 0.5 * (lo + hi);
                                    if f(lo) * f(mid) <= 0.0 {
                                        hi = mid;
                                    } else {
                                        lo = mid;
                                    }
                                }
                                found = Some(0.5 * (lo + hi));
                            }
                        }
                        if found.is_some() {
                            break;
                        }
                    }
                    let x = found.expect(UNDECIDED);
                    assert!(
                        x > 0.0 && x < w.len,
                        "{UNDECIDED}: a line leaves through an end"
                    );
                    x
                }
            })
            .collect();
        assert!(
            on.windows(2).all(|x| x[0] <= x[1] + 1e-9),
            "{UNDECIDED}: lines cross"
        );
        (0..self.planes.len())
            .find(|&k| on[k] <= s && s <= on[k + 1])
            .and_then(|k| self.planes[k])
    }
}

/// A node passes the flood only if none of its eight neighbours is a
/// blocked candidate of the run, so pieces that touch in a point are not
/// joined (the lattice's stand-in for a shared side at least `BESIDE_EPS`
/// long; diagonally only where one of the two nodes between is free). A
/// free Front beside a joined Wrap in front of its wall seeds its run's
/// flood too, and the floods repeat until nothing more is joined. `T` is
/// antitone: from `E0 = {}` the even rounds rise and the odd
/// ones fall; where they meet the roof is decided, otherwise the oracle
/// panics with `UNDECIDED`.
pub fn grid_layers(
    input: &[Wall],
    behind: &dyn Fn(usize, (f64, f64)) -> bool,
    step: f64,
) -> Vec<GridPoint> {
    grid_layers_on(input, behind, step, 0.034)
}

/// `grid_layers` with a lattice about `lattice` fine (at most the grid's
/// step): for strips narrower than the default lattice.
pub fn grid_layers_on(
    input: &[Wall],
    behind: &dyn Fn(usize, (f64, f64)) -> bool,
    step: f64,
    lattice: f64,
) -> Vec<GridPoint> {
    let ws = walls(input);
    let n = ws.len();
    let pts: Vec<(f64, f64)> = input.iter().map(|w| (w.a.x, w.a.y)).collect();
    let (xs, ys) = grid(input, step);
    let (nx, ny) = (xs.len(), ys.len());
    let mut grp: Vec<usize> = (0..n).collect();
    for i in 0..n {
        let k = (i + 1) % n;
        if ws[i].turn[1] == Turn::Line && one(&ws[i], &ws[k]) {
            let (a, b) = (grp[i], grp[k]);
            for g in grp.iter_mut() {
                if *g == b {
                    *g = a;
                }
            }
        }
    }
    // A lattice of about `lattice` (0.034 m: three nodes per grid step of
    // 0.1 m), and fine enough for two nodes across the narrowest overhang,
    // so a Corner zone of 1 cm is seen.
    let vmin = ws
        .iter()
        .filter(|w| !w.gable && w.v > 1e-9)
        .map(|w| w.v)
        .fold(f64::INFINITY, f64::min);
    let lattice = lattice.min(vmin / 2.0);
    let r = ((step / lattice).ceil() as usize).max(1);
    let (fx, fy) = (nx * r, ny * r);
    let nodes = fx * fy;
    let (dx, dy) = (step * 1.0731 / r as f64, step / r as f64);
    let pt = |c: usize| (xs[0] + (c / fy) as f64 * dx, ys[0] + (c % fy) as f64 * dy);
    let strips: Vec<Strip> = (0..n)
        .filter(|&g| (ws[g].gable || ws[g].half) && ws[g].v > 1e-9)
        .map(|g| Strip::new(&ws, g, behind))
        .collect();
    let high: Vec<bool> = (0..n)
        .map(|i| above_roof(&ws, &pts, behind, &grp, i))
        .collect();
    let stretches = stretches_behind(&ws, &pts, &high, behind);
    let rounds = caught_up(&ws, behind);
    // The plane that goes on over the strip of the wall i at `s` along it.
    let passing =
        |i: usize, s: f64| just_inside(&ws, behind, i, s).filter(|&j| passes(&ws, j, i, s));
    // Whether one does at the corner of the walls i and k, where either is
    // high.
    let cornered = |i: usize, k: usize| {
        [(i, k), (k, i)].iter().all(|&(g, o)| {
            let s = if (g + 1) % n == o {
                ws[g].len - 5e-3
            } else {
                5e-3
            };
            !high[g] || passing(g, s).is_some()
        })
    };
    // The candidates at each node, flat: node c has those of off[c]..off[c+1]
    // (wall, whether it seeds the flood), and for each the candidates at
    // the same node that would lie above it under rule 1 if they are roof.
    let (mut off, mut wall, mut seed, mut boff, mut blockers) = (
        vec![0usize],
        Vec::new(),
        Vec::new(),
        vec![0usize],
        Vec::new(),
    );
    let (mut wrap_of, mut front): (Vec<Option<usize>>, Vec<bool>) = (Vec::new(), Vec::new());
    for c in 0..nodes {
        let p = pt(c);
        if !inside(&pts, p) {
            let mut here: Vec<usize> = (0..n)
                .filter(|&i| !ws[i].gable && candidate(&ws, i, p))
                .filter(|&i| match zone(&ws, i, p) {
                    Some(Zone::Front) => !high[i],
                    Some(Zone::Wrap(k)) => !high[k],
                    Some(Zone::Corner(k)) => cornered(i, k),
                    None => true,
                })
                .collect();
            let mut over_high: Vec<(usize, usize)> = (0..n)
                .filter(|&i| high[i] && (-ws[i].v..=0.0).contains(&ws[i].d(p)))
                .filter(|&i| (0.0..=ws[i].len).contains(&ws[i].s(p)))
                .filter_map(|i| Some((passing(i, ws[i].s(p))?, i)))
                .filter(|x| !here.contains(&x.0))
                .collect();
            here.extend(over_high.iter().map(|x| x.0));
            // Where a plane that comes round a corner was caught up the one that
            // caught it up, joined to its face across the wall line there.
            if let Some((t, there)) = round_caught_up(&ws, &rounds, p).filter(|x| !high[x.0]) {
                here.retain(|&j| j != t && zone(&ws, j, p) != Some(Zone::Wrap(t)));
                if there.is_empty() {
                    here.push(t);
                }
                for (j, goes_on) in there {
                    if !here.contains(&j) {
                        here.push(j);
                        over_high.extend(goes_on.then_some((j, t)));
                    }
                }
            }
            // In front of a gable: the face of the walls' roof on its wall
            // line, continued between the continued lines bounding it.
            // A half-hip that is on its wall line nowhere lies there where
            // it is the lowest (its triangle wholly in its overhang).
            let mut by_gable: Vec<usize> = Vec::new();
            let mut tip: Option<usize> = None;
            for st in &strips {
                if let Some(mut i) = st.plane_at(&ws, p) {
                    let g = st.g;
                    if ws[g].half && !st.planes.contains(&Some(g)) && ws[g].z(p) < ws[i].z(p) - TZ {
                        i = g;
                        tip = Some(g);
                    }
                    if !here.contains(&i) {
                        here.push(i);
                    }
                    by_gable.push(i);
                }
            }
            // Over that roof the bands carried past their walls' ends.
            let mut bands: Vec<(usize, usize, usize)> = Vec::new();
            let pieces: Vec<Piece> = here
                .iter()
                .map(|&j| Piece {
                    j,
                    by_gable: by_gable.contains(&j),
                    over: over_high.iter().find(|x| x.0 == j).map(|x| x.1),
                })
                .collect();
            for b in carried(&ws, &high, &stretches, behind, &pieces, p) {
                if !here.contains(&b.0) {
                    here.push(b.0);
                    bands.push(b);
                }
            }
            // In front of a wall the lower plane beside its own.
            if let Some(b) = beside_in_front(&ws, &stretches, behind, p).filter(|b| !high[b.1]) {
                here.retain(|&j| {
                    !(j == b.1 || matches!(zone(&ws, j, p), Some(Zone::Wrap(k)) if k == b.1))
                        || ws[j].z(p) <= ws[b.0].z(p) + TZ
                });
                if !here.contains(&b.0) {
                    here.push(b.0);
                    bands.push(b);
                }
            }
            let near_gable = ws.iter().any(|wg| {
                (wg.gable || wg.half)
                    && wg.v > 1e-9
                    && wg.d(p) <= 0.0
                    && wg.d(p).abs() <= dx.max(dy) * 1.01
            });
            let first = wall.len();
            for &i in &here {
                let w = &ws[i];
                wall.push(i);
                // Next to its wall line in its Front; a wall without
                // overhang, whose Corner zone has no width, next to its
                // wall line beyond the corner in its Wrap.
                let near = w.d(p).abs() <= dx.max(dy) * 1.01;
                let past = over_high.iter().find(|x| x.0 == i).map(|x| x.1);
                let z = zone(&ws, i, p).filter(|_| past.is_none());
                wrap_of.push(match z {
                    Some(Zone::Wrap(k)) => Some(k),
                    _ => None,
                });
                front.push(z == Some(Zone::Front));
                seed.push(match z {
                    // Next to the line of the wall it goes on over.
                    _ if past.is_some() => {
                        past.is_some_and(|k| ws[k].d(p).abs() <= dx.max(dy) * 1.01)
                    }
                    _ if by_gable.contains(&i) => near_gable || tip == Some(i),
                    Some(Zone::Front) => {
                        let f = w.foot(p);
                        near && behind(i, (f.0 - w.n.0 * 2e-3, f.1 - w.n.1 * 2e-3))
                    }
                    Some(Zone::Wrap(_)) => near && w.v <= 1e-9,
                    _ => bands
                        .iter()
                        .any(|&b| b.0 == i && from_its_step(&ws, &pts, behind, (i, b.1), p)),
                });
                for (k, &m) in here.iter().enumerate() {
                    let over = bands
                        .iter()
                        .find(|b| b.0 == m)
                        .map(|b| b.1)
                        .or(over_high.iter().find(|x| x.0 == m).map(|x| x.1))
                        .map_or_else(|| over_e(&ws, m, p), |k| ws[k].e);
                    if under(&ws, i, m, over, p) {
                        blockers.push(first + k);
                    }
                }
                boff.push(blockers.len());
            }
        }
        off.push(wall.len());
    }
    let total = wall.len();
    let node_of: Vec<usize> = (0..nodes)
        .flat_map(|c| std::iter::repeat_n(c, off[c + 1] - off[c]))
        .collect();
    let mut runs: Vec<usize> = grp.clone();
    runs.sort_unstable();
    runs.dedup();
    // The nodes of each run: those with a candidate of a wall of the run.
    let run_nodes: Vec<Vec<usize>> = runs
        .iter()
        .map(|&g| {
            let mut v: Vec<usize> = (0..total)
                .filter(|&k| grp[wall[k]] == g)
                .map(|k| node_of[k])
                .collect();
            v.dedup();
            v
        })
        .collect();
    let around = |c: usize, f: &mut dyn FnMut(usize) -> bool| -> bool {
        let (ix, iy) = ((c / fy) as i64, (c % fy) as i64);
        for ax in -1..=1i64 {
            for ay in -1..=1i64 {
                let (jx, jy) = (ix + ax, iy + ay);
                if (ax, ay) != (0, 0)
                    && jx >= 0
                    && jy >= 0
                    && (jx as usize) < fx
                    && (jy as usize) < fy
                    && f(jx as usize * fy + jy as usize)
                {
                    return true;
                }
            }
        }
        false
    };
    let next4 = |c: usize| {
        let (ix, iy) = (c / fy, c % fy);
        [
            (ix > 0).then(|| c - fy),
            (ix + 1 < fx).then(|| c + fy),
            (iy > 0).then(|| c - 1),
            (iy + 1 < fy).then(|| c + 1),
        ]
    };
    // One round: the surfaces `e` (per candidate) to those of the next.
    let mut gs = vec![0u8; nodes];
    let mut core = vec![false; nodes];
    let mut jn = vec![false; nodes];
    let mut round = |e: &[bool]| -> Vec<bool> {
        let free: Vec<bool> = (0..total)
            .map(|k| !blockers[boff[k]..boff[k + 1]].iter().any(|&m| e[m]))
            .collect();
        let mut out = vec![false; total];
        // The runs' floods, again while a joined Wrap joins the Front of the
        // wall it lies in front of across their level line (the hip
        // continued).
        loop {
            let before = out.iter().filter(|&&x| x).count();
            for (ri, &g) in runs.iter().enumerate() {
                let list = &run_nodes[ri];
                // 0 no candidate of the run, 1 blocked, 2 free
                for &c in list {
                    gs[c] = (off[c]..off[c + 1])
                        .filter(|&k| grp[wall[k]] == g)
                        .map(|k| if free[k] { 2 } else { 1 })
                        .max()
                        .unwrap_or(0);
                }
                let hip = |c: usize, k: usize, out: &[bool]| {
                    front[k]
                        && std::iter::once(Some(c)).chain(next4(c)).flatten().any(|q| {
                            (off[q]..off[q + 1]).any(|m| out[m] && wrap_of[m] == Some(wall[k]))
                        })
                };
                for &c in list {
                    core[c] = gs[c] == 2 && !around(c, &mut |q| gs[q] == 1);
                    jn[c] = (off[c]..off[c + 1])
                        .any(|k| grp[wall[k]] == g && free[k] && (seed[k] || hip(c, k, &out)));
                }
                let mut stack: Vec<usize> = list.iter().copied().filter(|&c| jn[c]).collect();
                while let Some(c) = stack.pop() {
                    for c2 in next4(c).into_iter().flatten() {
                        if core[c2] && !jn[c2] {
                            jn[c2] = true;
                            stack.push(c2);
                        }
                    }
                }
                // A free node beside a joined one is joined too: across a
                // side, or diagonally where one of the two nodes between is
                // free, never through a point alone.
                let beside = |c: usize| {
                    let (ix, iy) = ((c / fy) as i64, (c % fy) as i64);
                    let at = |x: i64, y: i64| {
                        (x >= 0 && y >= 0 && (x as usize) < fx && (y as usize) < fy)
                            .then(|| x as usize * fy + y as usize)
                    };
                    let joined = |q: Option<usize>| q.is_some_and(|q| jn[q] && core[q]);
                    let open = |q: Option<usize>| q.is_some_and(|q| gs[q] == 2);
                    [(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .any(|&(ax, ay)| joined(at(ix + ax, iy + ay)))
                        || [(1, 1), (1, -1), (-1, 1), (-1, -1)]
                            .iter()
                            .any(|&(ax, ay)| {
                                joined(at(ix + ax, iy + ay))
                                    && (open(at(ix + ax, iy)) || open(at(ix, iy + ay)))
                            })
                };
                for &c in list {
                    let j = jn[c] || (gs[c] == 2 && beside(c));
                    if j {
                        for k in off[c]..off[c + 1] {
                            if grp[wall[k]] == g && free[k] {
                                out[k] = true;
                            }
                        }
                    }
                }
                for &c in list {
                    gs[c] = 0;
                    core[c] = false;
                    jn[c] = false;
                }
            }
            if out.iter().filter(|&&x| x).count() == before {
                break;
            }
        }
        out
    };
    let mut seq: Vec<Vec<bool>> = vec![vec![false; total]];
    let e = loop {
        let next = round(seq.last().unwrap());
        seq.push(next);
        let k = seq.len() - 1;
        if seq[k] == seq[k - 1] {
            break seq.pop().unwrap();
        }
        // T(seq[k-1]) = seq[k] = seq[k-2] gives T(seq[k]) = seq[k-1]: two
        // limits, the least and the greatest fixpoint, and they differ.
        if k >= 2 && seq[k] == seq[k - 2] {
            panic!("{UNDECIDED}");
        }
        assert!(k < 400, "{UNDECIDED}: no fixpoint in {k} rounds");
    };
    let mut out = Vec::new();
    for (ix, &x) in xs.iter().enumerate() {
        for (iy, &y) in ys.iter().enumerate() {
            let p = (x, y);
            if inside(&pts, p) {
                continue;
            }
            let c = ix * r * fy + iy * r;
            let mut v: Vec<(usize, f64)> = (off[c]..off[c + 1])
                .filter(|&k| e[k])
                .map(|k| (wall[k], ws[wall[k]].z(p)))
                .collect();
            v.sort_by(|a, b| a.1.total_cmp(&b.1));
            v.dedup_by(|a, b| (a.1 - b.1).abs() < 1e-6);
            out.push((p, v));
        }
    }
    out
}

/// A grid point where the two differ: the point, the definition's heights,
/// the built roof's.
pub type Difference = ((f64, f64), Vec<f64>, Vec<f64>);

/// The points of the grid of `step` at which the built roof outside the
/// walls differs from the definition (to `tol` in height), with what each
/// has there.
pub fn differences(
    input: &[Wall],
    r: &Roof,
    behind: &dyn Fn(usize, (f64, f64)) -> bool,
    step: f64,
    tol: f64,
) -> Vec<Difference> {
    differences_on(input, r, behind, step, tol, 0.034)
}

/// `differences` on a lattice about `lattice` fine.
pub fn differences_on(
    input: &[Wall],
    r: &Roof,
    behind: &dyn Fn(usize, (f64, f64)) -> bool,
    step: f64,
    tol: f64,
    lattice: f64,
) -> Vec<Difference> {
    grid_layers_on(input, behind, step, lattice)
        .into_iter()
        .filter_map(|(p, l)| {
            let want: Vec<f64> = l.into_iter().map(|l| l.1).collect();
            let got = built_layers(r, p);
            let same =
                want.len() == got.len() && want.iter().zip(&got).all(|(a, b)| (a - b).abs() <= tol);
            (!same).then_some((p, want, got))
        })
        .collect()
}

/// The definition's plan outside the walls on the same grid: (roofed at
/// least once, roofed twice or more), each grid point standing for its cell.
pub fn plan(input: &[Wall], behind: &dyn Fn(usize, (f64, f64)) -> bool, step: f64) -> (f64, f64) {
    let cell = step * step * 1.0731;
    grid_layers(input, behind, step)
        .iter()
        .fold((0.0, 0.0), |(once, twice), (_, l)| {
            let n = l.len();
            (
                once + if n > 0 { cell } else { 0.0 },
                twice + cell * n.saturating_sub(1) as f64,
            )
        })
}
