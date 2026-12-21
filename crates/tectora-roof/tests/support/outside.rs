//! The roof outside the walls as `MODEL-017` defines it (math review
//! own-core-49, the overhang oracle). Nothing here calls the kernel: the
//! surfaces over a plan point follow from the drawn walls alone (wall
//! segments, eave heights, profiles, overhangs), read from the kernel's
//! input type. `behind` is the one hook for roofs that are not plates:
//! whether a wall carries its own plane just inside its wall line.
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
    fn foot(&self, p: (f64, f64)) -> (f64, f64) {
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
            let gable = !w.eave_wall || ks.is_empty();
            let e = ks.first().map_or(0.0, |k| k.z);
            W {
                a: (w.a.x, w.a.y),
                u: (ux, uy),
                n: (uy, -ux),
                len: l,
                v: w.overhang,
                e,
                knots: ks.iter().map(|k| (k.z - e, 1.0 / k.slope)).collect(),
                gable,
                turn: [turn((i + n - 1) % n, i), turn(i, (i + 1) % n)],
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
            return Some(Zone::Front);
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
        for (end, k) in ends {
            if w.turn[end] != Turn::Convex {
                continue;
            }
            let o = &ws[k];
            if o.gable || o.v <= 0.0 {
                continue;
            }
            let (sk, dk) = (o.s(p), o.d(p));
            if sk >= 0.0 && sk <= o.len && dk <= 0.0 && dk >= -o.v && w.z(p) < o.z(p) - TZ {
                return Some(Zone::Wrap(k));
            }
        }
    }
    None
}

pub struct Def<'a> {
    pub ws: &'a [W],
    /// Whether wall i carries its own plane just inside its wall line at
    /// the point q of that line (always true on a plate).
    pub behind: &'a dyn Fn(usize, (f64, f64)) -> bool,
}

impl Def<'_> {
    fn lower_neighbour(&self, i: usize, q: (f64, f64)) -> bool {
        let ws = self.ws;
        let n = ws.len();
        let w = &ws[i];
        [(0, (i + n - 1) % n), (1, (i + 1) % n)]
            .into_iter()
            .any(|(end, k)| {
                w.turn[end] == Turn::Convex
                    && !ws[k].gable
                    && ws[k].d(q) > 0.0
                    && ws[k].z(q) < w.z(q) - TZ
            })
    }

    /// Whether the plane of wall i is a roof surface over the outside point p.
    pub fn exists(&self, i: usize, p: (f64, f64), depth: usize) -> bool {
        let ws = self.ws;
        let w = &ws[i];
        let Some(zn) = zone(ws, i, p) else {
            return false;
        };
        let zi = w.z(p);
        match zn {
            Zone::Wrap(_) => return true,
            Zone::Front => {
                // round an outside corner the lower of the two planes is the roof
                if self.lower_neighbour(i, p) {
                    return false;
                }
                if !(self.behind)(i, w.foot(p)) {
                    return false;
                }
            }
            Zone::Corner(k) => {
                if !ws[k].gable && ws[k].z(p) < zi - TZ {
                    return false;
                }
            }
        }
        if depth > 5 {
            return true;
        }
        // Joined to its wall: straight up its fall line, or along the wall
        // to a fall line that is free (one piece with the part at the wall).
        let f = w.foot(p);
        if self.clear(i, f, p, zn, depth) {
            return true;
        }
        if zn == Zone::Front && depth <= 1 {
            let d = w.d(p);
            for j in 0..=16 {
                let sj = w.len * (j as f64 + 0.5) / 17.0;
                let q = (
                    w.a.0 + w.u.0 * sj - w.n.0 * d,
                    w.a.1 + w.u.1 * sj - w.n.1 * d,
                );
                if zone(ws, i, q) != Some(Zone::Front) || self.lower_neighbour(i, q) {
                    continue;
                }
                if self.clear(i, q, p, zn, depth) && self.clear(i, w.foot(q), q, zn, depth) {
                    return true;
                }
            }
        }
        // Walls in one line whose planes are one plane in space are one run:
        // the path may run along the run, at its depth, out of the Front of
        // wall i through the joint into the Front of the next wall of the
        // run, and up a fall line of that wall. Every other path in the
        // run's region is the grid's flood (`grid_layers`).
        if zn == Zone::Front && depth <= 1 {
            let n = ws.len();
            let d = w.d(p);
            for dir in [0usize, 1] {
                let mut k = i;
                let mut from = p;
                loop {
                    if ws[k].turn[dir] != Turn::Line {
                        break;
                    }
                    let m = if dir == 0 {
                        (k + n - 1) % n
                    } else {
                        (k + 1) % n
                    };
                    if m == i || !one(&ws[i], &ws[m]) || ws[m].v <= 0.0 || d < -ws[m].v - 1e-12 {
                        break;
                    }
                    let e = if dir == 0 {
                        ws[k].a
                    } else {
                        (
                            ws[k].a.0 + ws[k].u.0 * ws[k].len,
                            ws[k].a.1 + ws[k].u.1 * ws[k].len,
                        )
                    };
                    let jp = (e.0 - w.n.0 * d, e.1 - w.n.1 * d);
                    if !self.clear(k, from, jp, Zone::Front, depth) {
                        break;
                    }
                    let o = &ws[m];
                    for j in 0..=16 {
                        let sj = o.len * (j as f64 + 0.5) / 17.0;
                        let q = (
                            o.a.0 + o.u.0 * sj - o.n.0 * d,
                            o.a.1 + o.u.1 * sj - o.n.1 * d,
                        );
                        if zone(ws, m, q) != Some(Zone::Front)
                            || self.lower_neighbour(m, q)
                            || !(self.behind)(m, o.foot(q))
                        {
                            continue;
                        }
                        if self.clear(m, jp, q, Zone::Front, depth)
                            && self.clear(m, o.foot(q), q, Zone::Front, depth)
                        {
                            return true;
                        }
                    }
                    from = jp;
                    k = m;
                }
            }
        }
        false
    }

    /// Whether p is a point of the candidates of wall i (its Front or a
    /// Corner zone, where its plane is the candidate) at which rule 1 holds:
    /// the region a path of rule 2 may run in.
    pub fn free(&self, i: usize, p: (f64, f64)) -> bool {
        let ws = self.ws;
        let w = &ws[i];
        let zn = match zone(ws, i, p) {
            Some(Zone::Front) if !self.lower_neighbour(i, p) => Zone::Front,
            Some(Zone::Corner(k)) if ws[k].gable || ws[k].z(p) >= w.z(p) - TZ => Zone::Corner(k),
            _ => return false,
        };
        self.clear(i, p, p, zn, 0)
    }

    /// Whether the plane of wall i lies under no surface with an eave that
    /// is not higher, all along the segment from f to p.
    fn clear(&self, i: usize, f: (f64, f64), p: (f64, f64), zn: Zone, depth: usize) -> bool {
        let ws = self.ws;
        let n = ws.len();
        let w = &ws[i];
        let at = |t: f64| (f.0 + (p.0 - f.0) * t, f.1 + (p.1 - f.1) * t);
        let mut ts: Vec<f64> = (0..=8).map(|j| j as f64 / 8.0).collect();
        let mut cand: Vec<usize> = Vec::new();
        for (m, o) in ws.iter().enumerate() {
            if m == i || o.gable || o.e > w.e + DRAWN_EPS {
                continue;
            }
            let mut cut = |g: &dyn Fn((f64, f64)) -> f64, c: f64| {
                let (g0, g1) = (g(f) - c, g(p) - c);
                if (g1 - g0).abs() > 1e-12 {
                    let t = -g0 / (g1 - g0);
                    if t > 0.0 && t < 1.0 {
                        ts.push(t);
                    }
                }
            };
            let (pm, nm) = ((m + n - 1) % n, (m + 1) % n);
            for c in [0.0, -o.v] {
                cut(&|q| o.d(q), c);
            }
            for c in [0.0, o.len, -ws[pm].v, o.len + ws[nm].v] {
                cut(&|q| o.s(q), c);
            }
            cut(&|q| o.z(q) - w.z(q), 0.0);
            if [0.0, 0.25, 0.5, 0.75, 1.0]
                .iter()
                .any(|&t| o.z(at(t)) > w.z(at(t)) + TZ)
            {
                cand.push(m);
            }
        }
        if cand.is_empty() {
            return true;
        }
        ts.sort_by(f64::total_cmp);
        let mut qs: Vec<f64> = ts
            .windows(2)
            .filter(|x| x[1] - x[0] > 1e-9)
            .map(|x| (x[0] + x[1]) / 2.0)
            .collect();
        qs.push(1.0);
        for t in qs {
            let q = at(t);
            // in a corner only the part where i is the lower of the two counts
            if let Zone::Corner(k) = zn
                && !ws[k].gable
                && ws[k].z(q) < w.z(q) - TZ
            {
                continue;
            }
            let zq = w.z(q);
            for &m in &cand {
                let o = &ws[m];
                let dz = o.z(q) - zq;
                if dz <= TZ {
                    continue;
                }
                // parallel planes no further apart than DRAWN_EPS are one plane as drawn
                if dz <= DRAWN_EPS * 1.5 && (o.n.0 * w.n.0 + o.n.1 * w.n.1) > 0.999 {
                    continue;
                }
                if self.exists(m, q, depth + 1) {
                    return false;
                }
            }
        }
        true
    }

    /// The surfaces over an outside point p: (wall, height), lowest first.
    pub fn layers(&self, p: (f64, f64)) -> Vec<(usize, f64)> {
        let mut v: Vec<(usize, f64)> = (0..self.ws.len())
            .filter(|&i| self.exists(i, p, 0))
            .map(|i| (i, self.ws[i].z(p)))
            .collect();
        v.sort_by(|a, b| a.1.total_cmp(&b.1));
        v.dedup_by(|a, b| (a.1 - b.1).abs() < 1e-6);
        v
    }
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

/// The definition's surfaces at every grid point outside the walls:
/// (point, (wall, height) lowest first). Rule 2's path in plan is a flood
/// over a lattice three times finer than the grid, per run of walls in one
/// line with one plane in space: from the points joined by a fall line (or
/// along the run, `Def::exists`) through the points of the run's region at
/// which rule 1 holds. A lattice node passes the flood only if none of its
/// eight neighbours is a blocked point of the region, so two pieces that
/// touch in a point are not joined.
pub fn grid_layers(
    input: &[Wall],
    behind: &dyn Fn(usize, (f64, f64)) -> bool,
    step: f64,
) -> Vec<GridPoint> {
    let ws = walls(input);
    let n = ws.len();
    let pts: Vec<(f64, f64)> = input.iter().map(|w| (w.a.x, w.a.y)).collect();
    let def = Def { ws: &ws, behind };
    let (xs, ys) = grid(input, step);
    let (nx, ny) = (xs.len(), ys.len());
    let region = |i: usize, p: (f64, f64)| {
        !inside(&pts, p) && matches!(zone(&ws, i, p), Some(Zone::Front) | Some(Zone::Corner(_)))
    };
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
    let open = |i: usize| !ws[i].gable && ws[i].v > 0.0;
    // Only a run with a sample that is free and not joined already can gain.
    let mut need = vec![false; n];
    for i in (0..n).filter(|&i| open(i)) {
        if need[grp[i]] {
            continue;
        }
        'a: for &x in &xs {
            for &y in &ys {
                if region(i, (x, y)) && def.free(i, (x, y)) && !def.exists(i, (x, y), 0) {
                    need[grp[i]] = true;
                    break 'a;
                }
            }
        }
    }
    const R: usize = 3;
    let (fx, fy) = (nx * R, ny * R);
    let (dx, dy) = (step * 1.0731 / R as f64, step / R as f64);
    let pt = |c: usize| (xs[0] + (c / fy) as f64 * dx, ys[0] + (c % fy) as f64 * dy);
    let mut flood = vec![vec![false; nx * ny]; n];
    for (g, &needed) in need.iter().enumerate() {
        let mem: Vec<usize> = (0..n).filter(|&i| grp[i] == g && open(i)).collect();
        if mem.is_empty() || !needed {
            continue;
        }
        // 0 outside the region, 1 in it where rule 1 fails, 2 free
        let mut st = vec![vec![0u8; fx * fy]; mem.len()];
        let mut jn = vec![false; fx * fy];
        for (a, &i) in mem.iter().enumerate() {
            for c in 0..fx * fy {
                let p = pt(c);
                if !region(i, p) {
                    continue;
                }
                st[a][c] = if def.free(i, p) { 2 } else { 1 };
                if st[a][c] == 2 && (c / fy) % R == 0 && (c % fy) % R == 0 && def.exists(i, p, 0) {
                    jn[c] = true;
                }
            }
        }
        let gs: Vec<u8> = (0..fx * fy)
            .map(|c| st.iter().map(|s| s[c]).max().unwrap_or(0))
            .collect();
        let nb = |c: usize| {
            let (ix, iy) = ((c / fy) as i64, (c % fy) as i64);
            let mut v = Vec::with_capacity(8);
            for ax in -1..=1i64 {
                for ay in -1..=1i64 {
                    let (jx, jy) = (ix + ax, iy + ay);
                    if (ax, ay) != (0, 0)
                        && jx >= 0
                        && jy >= 0
                        && (jx as usize) < fx
                        && (jy as usize) < fy
                    {
                        v.push(jx as usize * fy + jy as usize);
                    }
                }
            }
            v
        };
        let core: Vec<bool> = (0..fx * fy)
            .map(|c| gs[c] == 2 && nb(c).iter().all(|&q| gs[q] != 1))
            .collect();
        let mut stack: Vec<usize> = (0..fx * fy).filter(|&c| jn[c]).collect();
        while let Some(c) = stack.pop() {
            let (ix, iy) = (c / fy, c % fy);
            let mut next = Vec::with_capacity(4);
            if ix > 0 {
                next.push(c - fy);
            }
            if ix + 1 < fx {
                next.push(c + fy);
            }
            if iy > 0 {
                next.push(c - 1);
            }
            if iy + 1 < fy {
                next.push(c + 1);
            }
            for c2 in next {
                if core[c2] && !jn[c2] {
                    jn[c2] = true;
                    stack.push(c2);
                }
            }
        }
        for ix in 0..nx {
            for iy in 0..ny {
                let c = ix * R * fy + iy * R;
                let j = jn[c] || (gs[c] == 2 && nb(c).iter().any(|&q| jn[q] && core[q]));
                if j {
                    for (a, &i) in mem.iter().enumerate() {
                        if st[a][c] == 2 {
                            flood[i][ix * ny + iy] = true;
                        }
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    for ix in 0..nx {
        for iy in 0..ny {
            let p = (xs[ix], ys[iy]);
            if inside(&pts, p) {
                continue;
            }
            let mut v = def.layers(p);
            for (i, f) in flood.iter().enumerate() {
                let z = ws[i].z(p);
                if f[ix * ny + iy] && !v.iter().any(|l| (l.1 - z).abs() < 1e-6) {
                    v.push((i, z));
                }
            }
            v.sort_by(|a, b| a.1.total_cmp(&b.1));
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
    grid_layers(input, behind, step)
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
