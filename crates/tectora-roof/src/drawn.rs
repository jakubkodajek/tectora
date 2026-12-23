//! The outlines a rounded drawing stands for (`docs/spec/model.md`,
//! MODEL-026): walls meant on one line, on parallel lines or square to each
//! other lie a little apart once their corners are rounded, and the kernel
//! would build every such millimetre as a step. Before a roof is calculated
//! its corners go back onto common lines.
//!
//! The walls are sorted into frames (two directions square to each other);
//! each frame says how coarsely it is drawn ([`Rounding`]); its walls that
//! are on one line within that rounding share the line; and every corner
//! goes to where the lines of its two walls meet.

use crate::predicates::{
    CM_ONE_LINE, CM_REACH, CM_SHIFT, CM_SPREAD, DRAWN_EPS, FRAME_WALLS, MM_ALIGNED, PARALLEL_EPS,
    POINT_EPS, SQUARE_ENOUGH, SURFACE_EPS, V2, meet,
};
use crate::work;

/// The most times a frame is fitted to its walls: it settles in two.
const REFITS: usize = 8;

/// The outlines `loops` with their corners on common lines; `None` where
/// nothing moves (an outline drawn exactly, in whatever pose) or where it
/// would take more than rounding.
pub fn straightened(loops: &[Vec<V2>]) -> Option<Vec<Vec<V2>>> {
    let drawing = Drawing::of(loops)?;
    let mut lines = vec![None; drawing.points.len()];
    for frame in frames(&drawing) {
        for common in common_lines(&drawing, &frame) {
            let Some(at) = common.place(frame.rounding) else {
                continue;
            };
            let normal = normal(frame.u, common.axis);
            for &w in &common.walls {
                lines[w] = Some(Line { normal, at });
            }
        }
    }
    let moved = drawing.moved(&lines);
    let shift = |(to, from): (&V2, &V2)| (*to - *from).len();
    let most = moved
        .iter()
        .zip(&drawing.points)
        .map(shift)
        .fold(0.0, f64::max);
    if !(most > SURFACE_EPS && most <= CM_SHIFT) || !drawing.keeps_its_walls(&moved) {
        return None;
    }
    let mut corners = moved.into_iter().map(|p| p + drawing.middle);
    Some(
        loops
            .iter()
            .map(|ring| corners.by_ref().take(ring.len()).collect())
            .collect(),
    )
}

/// All corners of the outlines, seen from their middle (so that a turn of a
/// frame costs no digits far from the origin), and the walls between them.
struct Drawing {
    points: Vec<V2>,
    middle: V2,
    /// The outline each point is on, and the point after it there.
    ring: Vec<usize>,
    next: Vec<usize>,
    /// The wall that starts at each point; `None` where it has no length.
    sides: Vec<Option<Side>>,
    grid: Grid,
}

/// The coarsest grid all coordinates of a drawing are typed on.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Grid {
    Centimetre,
    Millimetre,
    Finer,
}

impl Grid {
    fn of(points: impl Iterator<Item = V2> + Clone) -> Grid {
        let on = |per_metre: f64| {
            points.clone().flat_map(|p| [p.x, p.y]).all(|v| {
                let steps = v * per_metre;
                (steps - steps.round()).abs() <= SURFACE_EPS * per_metre
            })
        };
        if on(100.0) {
            Grid::Centimetre
        } else if on(1000.0) {
            Grid::Millimetre
        } else {
            Grid::Finer
        }
    }
}

/// One wall with a length.
#[derive(Debug, Clone, Copy)]
struct Side {
    len: f64,
    dir: V2,
}

impl Side {
    /// How far across the wall its end lies off the nearer of the two
    /// directions `u` and square to `u`.
    fn off(&self, u: V2) -> f64 {
        self.len * self.dir.cross(u).abs().min(self.dir.dot(u).abs())
    }

    /// The direction of `u`'s frame the wall runs in: 0 along `u`, 1
    /// square to it.
    fn axis(&self, u: V2) -> usize {
        usize::from(self.dir.dot(u).abs() < self.dir.cross(u).abs())
    }
}

/// The line `normal · p = at`.
#[derive(Debug, Clone, Copy)]
struct Line {
    normal: V2,
    at: f64,
}

impl Line {
    fn nearest(self, p: V2) -> V2 {
        p + self.normal * (self.at - p.dot(self.normal))
    }
}

impl Drawing {
    fn of(loops: &[Vec<V2>]) -> Option<Drawing> {
        let all = || loops.iter().flatten().copied();
        let n = all().count();
        if n == 0 || all().any(|p| !p.is_finite()) {
            return None;
        }
        let middle = all().fold(V2::new(0.0, 0.0), |s, p| s + p) * (1.0 / n as f64);
        let points: Vec<V2> = all().map(|p| p - middle).collect();
        let (mut ring, mut next) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for (r, l) in loops.iter().enumerate() {
            let first = next.len();
            next.extend((0..l.len()).map(|k| first + (k + 1) % l.len()));
            ring.extend(std::iter::repeat_n(r, l.len()));
        }
        let side = |i: usize| {
            let along = points[next[i]] - points[i];
            along.unit().map(|dir| Side {
                len: along.len(),
                dir,
            })
        };
        let sides = (0..n).map(side).collect();
        Some(Drawing {
            points,
            middle,
            ring,
            next,
            sides,
            grid: Grid::of(all()),
        })
    }

    /// The first wall with a length from point `i` on along its outline.
    fn wall_from(&self, mut i: usize) -> Option<usize> {
        for _ in 0..self.points.len() {
            if self.sides[i].is_some() {
                return Some(i);
            }
            i = self.next[i];
        }
        None
    }

    /// The offsets of a wall's two ends along `normal`.
    fn ends(&self, wall: usize, normal: V2) -> [f64; 2] {
        [wall, self.next[wall]].map(|i| self.points[i].dot(normal))
    }

    /// Every corner where the lines of the walls before and after it meet;
    /// on the line of the longer one where they are one line or all but
    /// parallel, on the only line where one wall stays as drawn.
    fn moved(&self, lines: &[Option<Line>]) -> Vec<V2> {
        let mut out = self.points.clone();
        for a in 0..self.points.len() {
            let Some(b) = self.sides[a].and_then(|_| self.wall_from(self.next[a])) else {
                continue;
            };
            let drawn = self.points[b];
            let length = |w: usize| self.sides[w].map_or(0.0, |s| s.len);
            let at = match (lines[a], lines[b]) {
                (Some(p), Some(q)) => (p.normal.cross(q.normal).abs() >= SQUARE_ENOUGH)
                    .then(|| meet(p.normal, p.at, q.normal, q.at))
                    .flatten()
                    .unwrap_or_else(|| (if length(a) < length(b) { q } else { p }).nearest(drawn)),
                (Some(on), None) | (None, Some(on)) => on.nearest(drawn),
                (None, None) => continue,
            };
            // The points between the two walls are walls without length.
            let mut i = self.next[a];
            loop {
                out[i] = at;
                if i == b {
                    break;
                }
                i = self.next[i];
            }
        }
        out
    }

    /// The direction the walls `near` lie along or square to exactly, but
    /// for some that are drawn beside it: up to half of them. On a grid
    /// several walls of a turned building take one direction by chance, so
    /// there it is one of the drawing's own axes, and beside it are no more
    /// than the two walls at one corner or a quarter of all.
    fn exact_direction(&self, near: &[(usize, Side)]) -> Option<V2> {
        let n = near.len();
        let odd = match self.grid {
            Grid::Finer => n / 2,
            _ => (n / 4).max(2).min((n - 1) / 2),
        };
        let shown = |u: V2| self.grid == Grid::Finer || u.x.abs().min(u.y.abs()) <= PARALLEL_EPS;
        let exact = |u: V2| near.iter().filter(|(_, s)| s.off(u) <= SURFACE_EPS).count();
        (near.iter().map(|(_, r)| r.dir)).find(|&u| shown(u) && exact(u) + odd >= n)
    }

    /// Whether every wall still runs its way and at least half its length.
    fn keeps_its_walls(&self, moved: &[V2]) -> bool {
        self.sides.iter().enumerate().all(|(i, s)| {
            s.is_none_or(|s| (moved[self.next[i]] - moved[i]).dot(s.dir) >= s.len / 2.0)
        })
    }
}

/// How coarsely the walls of a frame are drawn, read from how far they lie
/// off its two directions.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Rounding {
    /// The walls lie along the frame exactly but for a few, which are drawn
    /// as they are.
    Exact,
    /// No wall is farther off than rounding to millimetres puts it.
    Millimetre,
    /// Rounding to centimetres.
    Centimetre,
}

impl Rounding {
    /// Two lines closer than this are one line.
    fn one_line(self) -> f64 {
        match self {
            Rounding::Centimetre => CM_ONE_LINE,
            _ => DRAWN_EPS,
        }
    }

    /// The corners of one line, and the ends of one wall, are spread no
    /// wider than this across it.
    fn spread(self) -> f64 {
        match self {
            Rounding::Centimetre => CM_SPREAD,
            _ => DRAWN_EPS,
        }
    }
}

/// The walls along `u` or square to it.
struct Frame {
    u: V2,
    walls: Vec<usize>,
    rounding: Rounding,
}

/// The walls of `drawing` in frames, each begun by the longest wall left.
/// A wall is in none where nothing says that it is meant along others: it
/// stays as it is drawn.
fn frames(drawing: &Drawing) -> Vec<Frame> {
    let mut left: Vec<(usize, Side)> = drawing
        .sides
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.map(|s| (i, s)))
        .collect();
    left.sort_by(|a, b| b.1.len.total_cmp(&a.1.len));
    let length = |walls: &[(usize, Side)]| walls.iter().map(|(_, s)| s.len).sum::<f64>();
    let all = length(&left);
    let mut out = Vec::new();
    while let Some(&(_, longest)) = left.first() {
        // The longest wall may itself be off by the rounding over its
        // length, which another wall adds to its own.
        let limit = |s: &Side| 2.0 * CM_REACH * (1.0 + s.len / longest.len);
        let near: Vec<(usize, Side)> = left
            .iter()
            .copied()
            .filter(|(_, s)| s.off(longest.dir) <= limit(s))
            .collect();
        work::tick(near.len() * near.len());
        let (u, rounding) = if let Some(u) = drawing.exact_direction(&near) {
            (u, Rounding::Exact)
        } else if near.len() >= FRAME_WALLS && 2.0 * length(&near) > all {
            fitted_direction(drawing, &near, longest.dir)
        } else {
            left.remove(0);
            continue;
        };
        let along = |s: &Side| s.off(u) <= rounding.spread();
        left.retain(|(i, s)| !(along(s) && near.iter().any(|(n, _)| n == i)));
        let mut walls: Vec<usize> = (near.iter().filter(|(_, s)| along(s)).map(|w| w.0)).collect();
        walls.sort_unstable();
        out.push(Frame { u, walls, rounding });
    }
    out
}

/// The direction that brings the walls `near` closest to it or square to it
/// (least squares over the ends of the walls, from `start`), and the
/// rounding that explains how far they are still off.
fn fitted_direction(drawing: &Drawing, near: &[(usize, Side)], start: V2) -> (V2, Rounding) {
    let mut u = start;
    for _ in 0..REFITS {
        let (mut num, mut den) = (0.0, 0.0);
        for run in runs(drawing, near.iter().map(|&(i, _)| i).collect(), u) {
            // On a line along `d` the offsets across it are constant once
            // `d` is turned by the slope of the offsets over the line.
            let d = if run.axis == 0 { u } else { u.left() };
            let ends = run.walls.iter().flat_map(|&w| [w, drawing.next[w]]);
            let at: Vec<V2> = ends.map(|i| drawing.points[i]).collect();
            let mean = at.iter().fold(V2::new(0.0, 0.0), |s, &p| s + p) * (1.0 / at.len() as f64);
            for p in at {
                let (along, across) = ((p - mean).dot(d), (p - mean).dot(d.left()));
                num += along * across;
                den += along * along;
            }
        }
        let turn = if den > POINT_EPS { num / den } else { 0.0 };
        u = (u + u.left() * turn).unit().unwrap_or(u);
        if turn.abs() <= POINT_EPS {
            break;
        }
    }
    let worst = near.iter().map(|(_, s)| s.off(u)).fold(0.0, f64::max);
    let rounding = if worst <= MM_ALIGNED && drawing.grid != Grid::Centimetre {
        Rounding::Millimetre
    } else {
        Rounding::Centimetre
    };
    (u, rounding)
}

/// Walls of one frame on one line: along the frame's first direction
/// (`axis` 0) or its second.
#[derive(Debug)]
struct Common {
    axis: usize,
    walls: Vec<usize>,
    /// How far across the line the ends of the walls lie, ascending.
    across: Vec<f64>,
}

impl Common {
    fn mean(&self) -> f64 {
        self.across.iter().sum::<f64>() / self.across.len() as f64
    }

    fn least(&self) -> f64 {
        self.across.first().copied().unwrap_or(0.0)
    }

    fn most(&self) -> f64 {
        self.across.last().copied().unwrap_or(0.0)
    }

    /// Where the line runs: the mean of its corners, kept within the
    /// rounding's reach of every one of them. In an exact drawing a wall
    /// alone on its line is as it is drawn, and of several the middle corner
    /// decides, which leaves what is exact where it is; `None` where nothing
    /// is to be put on a line.
    fn place(&self, rounding: Rounding) -> Option<f64> {
        let (least, most) = (self.least(), self.most());
        let reach = match rounding {
            Rounding::Exact => {
                let half = self.across.len() / 2;
                let middle = (self.across[half] + self.across[self.across.len() - 1 - half]) / 2.0;
                let alone = self.walls.len() == 1 && most - least > SURFACE_EPS;
                return (!alone && most - least <= DRAWN_EPS).then_some(middle);
            }
            Rounding::Millimetre => DRAWN_EPS,
            Rounding::Centimetre => CM_REACH,
        };
        Some(if most - least <= 2.0 * reach {
            self.mean().clamp(most - reach, least + reach)
        } else {
            (least + most) / 2.0
        })
    }

    fn join(&mut self, other: Common) {
        self.walls.extend(other.walls);
        self.across.extend(other.across);
        self.across.sort_by(f64::total_cmp);
    }
}

/// The normal of the lines along the direction `axis` of the frame of `u`.
fn normal(u: V2, axis: usize) -> V2 {
    if axis == 0 { u.left() } else { -u }
}

/// The `walls` of the frame of `u` in runs: walls that follow each other
/// along an outline in one direction are on one line.
fn runs(drawing: &Drawing, walls: Vec<usize>, u: V2) -> Vec<Common> {
    let axis = |w: usize| drawing.sides[w].map(|s| s.axis(u));
    let mut member = vec![false; drawing.points.len()];
    for &w in &walls {
        member[w] = true;
    }
    let after = |w: usize| {
        let b = drawing.wall_from(drawing.next[w])?;
        (b != w && member[b] && axis(b) == axis(w)).then_some(b)
    };
    let mut first = member.clone();
    for &w in &walls {
        if let Some(b) = after(w) {
            first[b] = false;
        }
    }
    let mut out = Vec::new();
    let mut taken = vec![false; drawing.points.len()];
    // Walls no run begins at are on a closed run: each of those is begun
    // at the first of its walls.
    for w in walls
        .iter()
        .copied()
        .filter(|&w| first[w])
        .chain(walls.iter().copied())
    {
        let Some(axis) = axis(w).filter(|_| !taken[w]) else {
            continue;
        };
        let mut run = vec![w];
        taken[w] = true;
        while let Some(b) = after(run[run.len() - 1]).filter(|&b| !taken[b]) {
            taken[b] = true;
            run.push(b);
        }
        let n = normal(u, axis);
        // Each corner once, the last wall's end with them.
        let last = run[run.len() - 1];
        let starts = run.iter().map(|&w| drawing.ends(w, n)[0]);
        let mut across: Vec<f64> = starts.chain([drawing.ends(last, n)[1]]).collect();
        across.sort_by(f64::total_cmp);
        out.push(Common {
            axis,
            walls: run,
            across,
        });
    }
    out
}

/// The lines the walls of `frame` share: runs of walls joined, the nearest
/// first, while two are one line within the frame's rounding.
fn common_lines(drawing: &Drawing, frame: &Frame) -> Vec<Common> {
    let mut out = Vec::new();
    let mut lines = runs(drawing, frame.walls.clone(), frame.u);
    for axis in [0, 1] {
        let (mut here, other): (Vec<Common>, Vec<Common>) =
            lines.into_iter().partition(|c| c.axis == axis);
        lines = other;
        here.sort_by(|a, b| a.mean().total_cmp(&b.mean()));
        while let Some((x, y)) = nearest(drawing, frame, &here) {
            work::tick(here.len());
            let joined = here.remove(y);
            here[x].join(joined);
            here.sort_by(|a, b| a.mean().total_cmp(&b.mean()));
        }
        out.append(&mut here);
    }
    out
}

/// The two nearest of the `lines` (by their means, which ascend) that are
/// one line.
fn nearest(drawing: &Drawing, frame: &Frame, lines: &[Common]) -> Option<(usize, usize)> {
    let mut best: Option<(f64, usize, usize)> = None;
    for (x, a) in lines.iter().enumerate() {
        for (y, b) in lines.iter().enumerate().skip(x + 1) {
            let gap = b.mean() - a.mean();
            if gap >= frame.rounding.one_line() || best.is_some_and(|(least, ..)| gap >= least) {
                break;
            }
            if one_line(drawing, frame, a, b, gap) {
                best = Some((gap, x, y));
            }
        }
    }
    best.map(|(_, x, y)| (x, y))
}

/// Whether `a` and `b`, `gap` apart, are one line as drawn. In an exact
/// drawing walls of two outlines are where they are drawn, unless they lie
/// on one line exactly. Two walls that face each other across a slot or a
/// thin piece of one building are two lines however near they are.
fn one_line(drawing: &Drawing, frame: &Frame, a: &Common, b: &Common, gap: f64) -> bool {
    if gap <= SURFACE_EPS {
        return true;
    }
    let spread = a.most().max(b.most()) - a.least().min(b.least());
    if spread > frame.rounding.spread() {
        return false;
    }
    let d = normal(frame.u, a.axis).left();
    work::tick(a.walls.len() * b.walls.len());
    let pairs = || {
        a.walls
            .iter()
            .flat_map(|&v| b.walls.iter().map(move |&w| (v, w)))
    };
    let same = |(v, w): &(usize, usize)| drawing.ring[*v] == drawing.ring[*w];
    let facing = |(v, w): (usize, usize)| {
        let ([v0, v1], [w0, w1]) = (drawing.ends(v, d), drawing.ends(w, d));
        (v1 > v0) != (w1 > w0)
            && v0.max(v1).min(w0.max(w1)) - v0.min(v1).max(w0.min(w1)) > POINT_EPS
    };
    (frame.rounding != Rounding::Exact || pairs().any(|p| same(&p)))
        && !pairs().any(|p| same(&p) && facing(p))
}
