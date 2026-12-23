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
    CM_REACH, CM_SHIFT, CM_SPREAD, DRAWN_EPS, EXACT_EPS, FINE_ALIGNED, FRAME_WALLS, GRID_EPS,
    MM_ALIGNED, ONE_LINE_STEPS, PARALLEL_EPS, POINT_EPS, SQUARE_ENOUGH, SURFACE_EPS, V2, meet,
};
use crate::work;

mod unclear;

/// The most times a frame is fitted to its walls: it settles in two.
const REFITS: usize = 8;

/// The outlines a drawing stands for, and what it does not say.
#[derive(Debug, Default)]
pub struct Straightened {
    /// The outlines with their corners on common lines; `None` where nothing
    /// moves (an outline drawn exactly, in whatever pose) or where it would
    /// take more than rounding.
    pub outlines: Option<Vec<Vec<V2>>>,
    /// Where it may be meant otherwise.
    pub doubts: Vec<Doubt>,
    /// Per outline the step its corners are rounded to, metres, the coarsest
    /// of its frames; 0 where it is drawn exactly.
    pub steps: Vec<f64>,
}

/// Two walls of one direction so near one line that the rounding of the
/// drawing hides whether they are meant on one or with a step between them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Doubt {
    /// The walls as (outline, wall), in the order of the drawing.
    pub walls: [(usize, usize); 2],
    /// How far apart they are drawn, metres.
    pub gap: f64,
    /// Whether they are taken for one line.
    pub joined: bool,
}

/// The outlines of [`straighten`] alone.
pub fn straightened(loops: &[Vec<V2>]) -> Option<Vec<Vec<V2>>> {
    straighten(loops).outlines
}

/// Puts the corners of the outlines `loops` on common lines.
pub fn straighten(loops: &[Vec<V2>]) -> Straightened {
    let Some(drawing) = Drawing::of(loops) else {
        return Straightened::default();
    };
    let frames: Vec<(Frame, Vec<Common>)> = (frames(&drawing).into_iter())
        .map(|f| {
            let lines = common_lines(&drawing, &f);
            (f, lines)
        })
        .collect();
    let doubts = (frames.iter())
        .flat_map(|(f, lines)| unclear::doubts(&drawing, f, lines))
        .collect();
    let mut steps = vec![0.0; loops.len()];
    for frame in frames.iter().map(|(f, _)| f) {
        for &w in &frame.walls {
            let step: &mut f64 = &mut steps[drawing.ring[w]];
            *step = step.max(frame.step);
        }
    }
    Straightened {
        outlines: on_lines(loops, &drawing, &frames),
        doubts,
        steps,
    }
}

/// The outlines `loops` of the `drawing` with their corners on the lines of
/// its `frames`, unless nothing moves.
fn on_lines(
    loops: &[Vec<V2>],
    drawing: &Drawing,
    frames: &[(Frame, Vec<Common>)],
) -> Option<Vec<Vec<V2>>> {
    let mut lines = vec![None; drawing.points.len()];
    for (frame, commons) in frames {
        for common in commons {
            let Some(at) = common.place(frame.rounding) else {
                continue;
            };
            let normal = normal(frame.u, common.axis);
            for &w in &common.walls {
                lines[w] = Some(Line {
                    normal,
                    at,
                    walls: common.walls.len(),
                });
            }
        }
    }
    let moved = drawing.moved_keeping_walls(lines)?;
    let mut both = moved.iter().zip(&drawing.points);
    if !both.any(|(to, from)| (*to - *from).len() > EXACT_EPS) {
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

    /// The sine of the angle the wall is turned from the nearer of the two
    /// directions `u` and square to `u`, counter-clockwise.
    fn turned(&self, u: V2) -> f64 {
        let (along, across) = (u.dot(self.dir), u.cross(self.dir));
        if along.abs() >= across.abs() {
            across * along.signum()
        } else {
            -along * across.signum()
        }
    }

    /// Whether the wall runs whole numbers of `g` along `u` and across it,
    /// but for `noise`, as every wall does that is drawn on a grid along `u`.
    fn on_grid(&self, u: V2, g: f64, noise: f64) -> bool {
        let whole = |v: f64| (v - (v / g).round() * g).abs() <= noise;
        whole(self.len * self.dir.dot(u)) && whole(self.len * self.dir.cross(u))
    }

    /// How far the wall is from running whole numbers of `g` along the axes
    /// of the drawing.
    fn off_grid(&self, g: f64) -> f64 {
        let off = |v: f64| v - (v / g).round() * g;
        off(self.len * self.dir.x).hypot(off(self.len * self.dir.y))
    }

    /// The direction of `u`'s frame the wall runs in: 0 along `u`, 1
    /// square to it.
    fn axis(&self, u: V2) -> usize {
        usize::from(self.dir.dot(u).abs() < self.dir.cross(u).abs())
    }
}

/// The line `normal · p = at`, which `walls` walls share.
#[derive(Debug, Clone, Copy)]
struct Line {
    normal: V2,
    at: f64,
    walls: usize,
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

    /// The outline of the wall from point `i`, and its number there.
    fn wall(&self, i: usize) -> (usize, usize) {
        let first = self.ring.partition_point(|&r| r < self.ring[i]);
        (self.ring[i], i - first)
    }

    /// The wall after the wall after `wall` along its outline.
    fn second_after(&self, wall: usize) -> Option<usize> {
        self.wall_from(self.next[self.wall_from(self.next[wall])?])
    }

    /// The offsets of a wall's two ends along `normal`.
    fn ends(&self, wall: usize, normal: V2) -> [f64; 2] {
        [wall, self.next[wall]].map(|i| self.points[i].dot(normal))
    }

    /// The two ends of each of `walls`, across a line along the direction
    /// `axis` of the frame of `u`, and along it.
    fn corners(&self, walls: &[usize], u: V2, axis: usize) -> Vec<(f64, f64)> {
        let across = normal(u, axis);
        work::tick(2 * walls.len());
        (walls.iter())
            .flat_map(|&w| [w, self.next[w]])
            .map(|i| {
                (
                    self.points[i].dot(across),
                    self.points[i].dot(-across.left()),
                )
            })
            .collect()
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

    /// The corners on their `lines`. Where a wall would not run its way any
    /// more or lose half its length, or a corner would go farther than
    /// [`CM_SHIFT`], a line is not what is drawn there: of those of the walls
    /// there the one the fewest walls share is given up, and that wall stays
    /// as it is drawn. `None` where there is none to give up.
    fn moved_keeping_walls(&self, mut lines: Vec<Option<Line>>) -> Option<Vec<V2>> {
        let n = self.points.len();
        let before = |i: usize| {
            (0..n).find(|&w| self.sides[w].is_some() && self.wall_from(self.next[w]) == Some(i))
        };
        loop {
            work::tick(n);
            let moved = self.moved(&lines);
            let far = |i: usize| (moved[i] - self.points[i]).len() > CM_SHIFT;
            let wrong = |i: &usize| far(*i) || !self.keeps(*i, &moved);
            let Some(at) = (0..n).find(wrong) else {
                return Some(moved);
            };
            let wall = self.wall_from(at)?;
            let after = self.wall_from(self.next[wall]).filter(|_| !far(at));
            let there = [before(wall), Some(wall), after].into_iter().flatten();
            let line = |w: usize| lines[w].map(|l| (l.walls, w));
            let (_, given_up) = there.filter_map(line).min()?;
            lines[given_up] = None;
        }
    }

    /// Whether wall `i` still runs its way and at least half its length.
    fn keeps(&self, i: usize, moved: &[V2]) -> bool {
        self.sides[i].is_none_or(|s| (moved[self.next[i]] - moved[i]).dot(s.dir) >= s.len / 2.0)
    }
}

/// The direction at least half of the walls `near`, by their length, lie
/// along or square to within `noise`: walls drawn beside it (those of an
/// arc, a building turned a little against another) stay as they are drawn.
/// Rounding puts several walls of a turned building along one direction by
/// chance. So of a drawing on a `grid` every wall on it has to run whole
/// steps of it along the direction, too, and no other wall may lie beside the
/// direction as near as rounding brings it, unless that is one of the
/// drawing's own axes: nothing says that such a drawing was turned.
fn exact_direction(near: &[(usize, Side)], grid: Option<&Grid>, noise: f64) -> Option<V2> {
    let &(_, longest) = near.first()?;
    let mut turned: Vec<(f64, Side)> = (near.iter())
        .map(|&(_, s)| (s.turned(longest.dir), s))
        .collect();
    turned.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Two walls lie along one direction where neither is off by more than
    // the noise over its length.
    let one = |a: &(f64, Side), b: &(f64, Side)| (b.0 - a.0) * a.1.len.min(b.1.len) <= noise;
    let length = |walls: &[(f64, Side)]| walls.iter().map(|(_, s)| s.len).sum::<f64>();
    let most = (turned.chunk_by(one)).max_by(|a, b| length(a).total_cmp(&length(b)))?;
    // The longest of its walls says it best.
    let (_, best) = (most.iter()).max_by(|a, b| a.1.len.total_cmp(&b.1.len))?;
    let u = best.dir;
    let whole = |k: usize| {
        near[k]
            .1
            .on_grid(u, grid.map_or(0.0, |g| g.step), SURFACE_EPS)
    };
    let on = |k: &usize| grid.is_some_and(|g| g.walls.binary_search(k).is_ok());
    let on_axes = u.x.abs().min(u.y.abs()) <= PARALLEL_EPS;
    let along = (0..near.len()).all(|k| {
        let off = near[k].1.off(u);
        let rounded = off > noise && off <= MM_ALIGNED;
        if on(&k) {
            whole(k)
        } else {
            on_axes || !rounded
        }
    });
    (2.0 * length(most) + SURFACE_EPS >= length(&turned) && along).then_some(u)
}

/// The grid a drawing is rounded to.
struct Grid {
    /// Its step, metres, and what rounding to it is.
    step: f64,
    rounding: Rounding,
    /// Which of the walls it was read from lie on it.
    walls: Vec<usize>,
}

/// The coarsest grid that walls with at least half the length of all walls
/// `near` lie on: a few corners given finer, or moved, say nothing about the
/// others. One that all but [`few`] corners lie on comes first: half the
/// walls of a drawing to 5 mm lie on centimetres by chance now and then.
/// Whole steps between the corners along the drawing's own axes say it best;
/// only where there is no such grid it is looked for however it is turned: a
/// fine grid holds coarser ones turned against it, and a drawing on it is on
/// one of those by chance (`MODEL-026`).
fn grid_of(drawing: &Drawing, near: &[(usize, Side)]) -> Option<Grid> {
    let half = length(near) / 2.0;
    let enough = |g: &Grid| g.walls.iter().map(|&k| near[k].1.len).sum::<f64>() >= half;
    let mut found: Vec<Grid> = (GRIDS.iter())
        .map(|&grid| own_grid(near, grid))
        .filter(enough)
        .collect();
    if found.is_empty() {
        // The squares of the finer ones are near the noise of the products:
        // only all walls say so.
        let sure = |g: &Grid| match g.rounding {
            Rounding::Centimetre => enough(g),
            _ => g.walls.len() == near.len(),
        };
        // One corner off the grid spoils two walls.
        let leads = (2 * few(near.len()) + 1).min(LEADS);
        let turned = |&grid: &(f64, Rounding)| {
            let mut on = (near.iter().take(leads)).map(|(_, lead)| turned_grid(near, grid, lead));
            on.find(sure)
        };
        found = GRIDS.iter().filter_map(turned).collect();
    }
    let but_few = |g: &Grid| {
        let off: Vec<usize> = (0..near.len())
            .filter(|k| g.walls.binary_search(k).is_err())
            .map(|k| near[k].0)
            .collect();
        let after = |w: usize| drawing.wall_from(drawing.next[w]);
        let share = |w: usize, v: usize| after(w) == Some(v) || after(v) == Some(w);
        off.len() <= 2 * few(near.len()) && off.iter().all(|&w| off.iter().any(|&v| share(w, v)))
    };
    let best = found.iter().position(but_few).unwrap_or(0);
    found.into_iter().nth(best)
}

/// Which of the walls `near` lie on the grid along the drawing's own axes.
fn own_grid(near: &[(usize, Side)], (step, rounding): (f64, Rounding)) -> Grid {
    work::tick(near.len());
    let axis = V2::new(1.0, 0.0);
    let on = |k: &usize| near[*k].1.on_grid(axis, step, EXACT_EPS);
    Grid {
        step,
        rounding,
        walls: (0..near.len()).filter(on).collect(),
    }
}

/// Which of the walls `near` lie on one grid with the wall `lead`, however it
/// is turned: on one of `g` the dot and the cross product of any two walls
/// are whole numbers of `g²`, and so is the square of each.
fn turned_grid(near: &[(usize, Side)], (g, rounding): (f64, Rounding), lead: &Side) -> Grid {
    work::tick(near.len());
    let along = |s: &Side| s.dir * s.len;
    let whole = |v: f64, len: f64| {
        let steps = v / (g * g);
        (steps - steps.round()).abs() * g * g <= GRID_EPS * len
    };
    let on = |k: &usize| {
        let s = &near[*k].1;
        let (a, b, len) = (along(lead), along(s), lead.len + s.len);
        whole(a.dot(b), len) && whole(a.cross(b), len) && whole(b.dot(b), len)
    };
    Grid {
        step: g,
        rounding,
        walls: (0..near.len()).filter(on).collect(),
    }
}

/// So many of the longest walls are tried as the one that lies on a turned
/// grid.
const LEADS: usize = 9;

/// The grids drawings are rounded to, the coarsest first. What is
/// finer than a millimetre is told apart as a millimetre is.
const GRIDS: [(f64, Rounding); 5] = [
    (CENTIMETRE, Rounding::Centimetre),
    (5e-3, Rounding::Centimetre),
    (MILLIMETRE, Rounding::Millimetre),
    (5e-4, Rounding::Millimetre),
    (1e-4, Rounding::Millimetre),
];

/// The step of a drawing whose grid says nothing, by how far its walls lie
/// off their directions, metres.
const CENTIMETRE: f64 = 1e-2;
const MILLIMETRE: f64 = 1e-3;

/// So many of `n` walls of a frame say nothing about how the others are
/// drawn: one, and one of every eight. Of two walls none.
fn few(n: usize) -> usize {
    (n / 8).max(1).min(n.saturating_sub(1) / 2)
}

/// How coarsely the walls of a frame are drawn, read from how far they lie
/// off its two directions.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Rounding {
    /// The walls lie along the frame exactly but for a few, which are drawn
    /// as they are.
    Exact,
    /// No wall but a [`few`], which are drawn as they are, is farther off
    /// than rounding to millimetres puts it.
    Millimetre,
    /// Rounding to centimetres.
    Centimetre,
}

impl Rounding {
    /// The corners of one line are spread no wider than this across it.
    fn spread(self) -> f64 {
        match self {
            Rounding::Exact => DRAWN_EPS,
            Rounding::Millimetre => DRAWN_EPS + FINE_ALIGNED,
            Rounding::Centimetre => CM_SPREAD,
        }
    }

    /// The ends of a wall of the frame are no farther apart across it.
    fn aligned(self) -> f64 {
        match self {
            Rounding::Exact => DRAWN_EPS,
            Rounding::Millimetre => FINE_ALIGNED,
            Rounding::Centimetre => CM_SPREAD,
        }
    }
}

/// The walls along `u` or square to it.
struct Frame {
    u: V2,
    walls: Vec<usize>,
    rounding: Rounding,
    /// The step of the grid it is drawn on.
    step: f64,
    /// Those of its walls that do not lie on that grid, each with how far
    /// off it one of its ends is.
    stray: Vec<(usize, f64)>,
}

impl Frame {
    /// Two lines whose corners are nearer than this in the mean are one.
    fn one_line(&self) -> f64 {
        match self.rounding {
            Rounding::Centimetre => ONE_LINE_STEPS * self.step,
            _ => DRAWN_EPS - SURFACE_EPS,
        }
    }
}

/// The length of `walls` together.
fn length(walls: &[(usize, Side)]) -> f64 {
    walls.iter().map(|(_, s)| s.len).sum()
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
    let all = length(&left);
    let mut framed = vec![false; drawing.points.len()];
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
        work::tick(left.len() + near.len());
        let grid = grid_of(drawing, &near);
        let meant = near.len() >= FRAME_WALLS && 2.0 * length(&near) > all;
        // An outline of fewer walls is not fitted: what is askew by no more
        // than a surface is thick is exact there.
        let noise = if meant { EXACT_EPS } else { SURFACE_EPS };
        let (u, rounding, step) = if let Some(u) = exact_direction(&near, grid.as_ref(), noise) {
            (u, Rounding::Exact, 0.0)
        } else if meant {
            fitted_direction(drawing, &near, grid.as_ref())
        } else {
            left.remove(0);
            continue;
        };
        let mut walls: Vec<usize> = (near.iter())
            .filter(|(_, s)| s.off(u) <= rounding.aligned() && s.len > rounding.aligned())
            .map(|&(i, _)| i)
            .collect();
        if walls.is_empty() {
            left.remove(0);
            continue;
        }
        for &w in &walls {
            framed[w] = true;
        }
        left.retain(|&(i, _)| !framed[i]);
        walls.sort_unstable();
        let stray = grid.map_or(Vec::new(), |g| {
            let on = |k: &usize| g.walls.binary_search(k).is_ok();
            let off = (0..near.len()).filter(|k| !on(k));
            off.map(|k| (near[k].0, near[k].1.off_grid(g.step)))
                .collect()
        });
        out.push(Frame {
            u,
            walls,
            rounding,
            step,
            stray,
        });
    }
    out
}

/// The direction the walls `near` are drawn along, the longest first, with
/// their rounding and its step: those of their `grid` where the walls lie as
/// near the direction as that puts them, else what explains how far they are
/// off it.
fn fitted_direction(
    drawing: &Drawing,
    near: &[(usize, Side)],
    grid: Option<&Grid>,
) -> (V2, Rounding, f64) {
    let half = length(near) / 2.0;
    let most = |with: &[(usize, Side)]| with.len() + few(near.len()) >= near.len();
    let to_millimetres = match grid {
        Some(g) if g.rounding == Rounding::Centimetre => None,
        // On a grid it is known how the walls are drawn, so half of them, by
        // length, may lie askew; without one all but a few speak for it.
        Some(g) => {
            aligned_direction(drawing, near, |with| length(with) >= half).map(|u| (u, g.step))
        }
        None => aligned_direction(drawing, near, most).map(|u| (u, MILLIMETRE)),
    };
    if let Some((u, step)) = to_millimetres {
        return (u, Rounding::Millimetre, step);
    }
    let start = near.first().map_or(V2::new(1.0, 0.0), |(_, s)| s.dir);
    let step = match grid {
        Some(g) if g.rounding == Rounding::Centimetre => g.step,
        _ => CENTIMETRE,
    };
    (fitted(drawing, near, start), Rounding::Centimetre, step)
}

/// The direction `enough` of the walls `near`, more than half of them by
/// length or by number, lie along to [`MM_ALIGNED`], if any: fitted to those
/// that do.
fn aligned_direction(
    drawing: &Drawing,
    near: &[(usize, Side)],
    enough: impl Fn(&[(usize, Side)]) -> bool,
) -> Option<V2> {
    let along = |off: &dyn Fn(&Side) -> bool| -> Vec<(usize, Side)> {
        near.iter().copied().filter(|(_, s)| off(s)).collect()
    };
    // Among the longest walls with half the length, or more walls than say
    // nothing, is one of them. It leads to the others: it is off by the
    // rounding over its length.
    let half = length(near) / 2.0;
    let mut before = 0.0;
    let leads = near.iter().enumerate().take_while(|(k, (_, s))| {
        before += s.len;
        before - s.len <= half || *k <= few(near.len())
    });
    leads.into_iter().find_map(|(_, &(_, lead))| {
        work::tick(near.len());
        let with = along(&|s| s.off(lead.dir) <= MM_ALIGNED * (1.0 + s.len / lead.len));
        let u = enough(&with).then(|| fitted(drawing, &with, lead.dir))?;
        enough(&along(&|s| s.off(u) <= MM_ALIGNED)).then_some(u)
    })
}

/// The direction that brings the walls `near` closest to it or square to it
/// (least squares over the ends of the walls, from `start`).
fn fitted(drawing: &Drawing, near: &[(usize, Side)], start: V2) -> V2 {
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
        if turn.abs() <= PARALLEL_EPS {
            break;
        }
    }
    u
}

/// Walls of one frame on one line: along the frame's first direction
/// (`axis` 0) or its second.
#[derive(Debug)]
struct Common {
    axis: usize,
    walls: Vec<usize>,
    /// How far across the line the ends of the walls lie, ascending.
    across: Vec<f64>,
    /// Where it runs ([`Common::settle`]).
    at: f64,
    /// Its runs, each as it lies alone.
    runs: Vec<Run>,
}

/// One run of walls across its line.
#[derive(Debug, Clone)]
struct Run {
    /// Its walls, the longest first.
    walls: Vec<usize>,
    /// The mean of its corners.
    at: f64,
}

impl Common {
    /// Where the line runs: the mean of its corners, in an exact drawing
    /// the middle one, which leaves what is exact where it is.
    fn settle(&mut self, rounding: Rounding) {
        let n = self.across.len();
        self.at = if rounding == Rounding::Exact {
            (self.across[n / 2] + self.across[n - 1 - n / 2]) / 2.0
        } else {
            self.across.iter().sum::<f64>() / n as f64
        };
    }

    fn least(&self) -> f64 {
        self.across.first().copied().unwrap_or(0.0)
    }

    fn most(&self) -> f64 {
        self.across.last().copied().unwrap_or(0.0)
    }

    /// Where the line is put: where it runs, kept within the rounding's reach
    /// of every corner. In an exact drawing a wall alone on its line is as it
    /// is drawn; `None` where nothing is to be put on a line.
    fn place(&self, rounding: Rounding) -> Option<f64> {
        let (least, most) = (self.least(), self.most());
        let reach = match rounding {
            Rounding::Exact => {
                let alone = self.walls.len() == 1 && most - least > SURFACE_EPS;
                return (!alone && most - least <= DRAWN_EPS).then_some(self.at);
            }
            Rounding::Millimetre => DRAWN_EPS,
            Rounding::Centimetre => CM_REACH,
        };
        Some(if most - least <= 2.0 * reach {
            self.at.clamp(most - reach, least + reach)
        } else {
            (least + most) / 2.0
        })
    }

    fn join(&mut self, other: Common, rounding: Rounding) {
        self.walls.extend(other.walls);
        self.across.extend(other.across);
        self.across.sort_by(f64::total_cmp);
        self.runs.extend(other.runs);
        self.settle(rounding);
    }

    /// The runs that lie farthest to either side of the line.
    fn outermost(&self) -> Option<[&Run; 2]> {
        let by = |a: &&Run, b: &&Run| a.at.total_cmp(&b.at);
        Some([self.runs.iter().min_by(by)?, self.runs.iter().max_by(by)?])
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
            at: 0.0,
            runs: Vec::new(),
        });
    }
    out
}

/// The lines the walls of `frame` share: runs of walls joined, the nearest
/// first, while two are one line within the frame's rounding.
fn common_lines(drawing: &Drawing, frame: &Frame) -> Vec<Common> {
    let mut out = Vec::new();
    let mut lines = runs(drawing, frame.walls.clone(), frame.u);
    let length = |w: &usize| drawing.sides[*w].map_or(0.0, |s| s.len);
    for line in &mut lines {
        line.settle(frame.rounding);
        let mut walls = line.walls.clone();
        walls.sort_by(|a, b| length(b).total_cmp(&length(a)));
        line.runs = vec![Run { walls, at: line.at }];
    }
    for axis in [0, 1] {
        let (mut here, other): (Vec<Common>, Vec<Common>) =
            lines.into_iter().partition(|c| c.axis == axis);
        lines = other;
        here.sort_by(|a, b| a.at.total_cmp(&b.at));
        while let Some((x, y)) = nearest(drawing, frame, &here) {
            work::tick(here.len());
            let joined = here.remove(y);
            here[x].join(joined, frame.rounding);
            here.sort_by(|a, b| a.at.total_cmp(&b.at));
        }
        out.append(&mut here);
    }
    out
}

/// The two nearest of the `lines` (by where they run, ascending) that are
/// one line.
fn nearest(drawing: &Drawing, frame: &Frame, lines: &[Common]) -> Option<(usize, usize)> {
    let mut best: Option<(f64, usize, usize)> = None;
    for (x, a) in lines.iter().enumerate() {
        for (y, b) in lines.iter().enumerate().skip(x + 1) {
            let gap = b.at - a.at;
            if gap >= frame.one_line() || best.is_some_and(|(least, ..)| gap >= least) {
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
/// on one line exactly.
fn one_line(drawing: &Drawing, frame: &Frame, a: &Common, b: &Common, gap: f64) -> bool {
    let spread = a.most().max(b.most()) - a.least().min(b.least());
    let on_one = gap <= SURFACE_EPS || frame.rounding != Rounding::Exact;
    spread <= frame.rounding.spread()
        && (on_one || pairs(drawing, a, b).next().is_some())
        && !two_as_drawn(drawing, frame, a, b)
}

/// The walls of `a` with those of `b` on the same outline.
fn pairs<'a>(
    drawing: &'a Drawing,
    a: &'a Common,
    b: &'a Common,
) -> impl Iterator<Item = (usize, usize)> + 'a {
    work::tick(a.walls.len() * b.walls.len());
    a.walls
        .iter()
        .flat_map(|&v| b.walls.iter().map(move |&w| (v, w)))
        .filter(|&(v, w)| drawing.ring[v] == drawing.ring[w])
}

/// Whether the drawing says that `a` and `b` are two lines however near
/// they are: two of their walls face each other across a slot or a thin
/// piece of one building, or a wall runs from one to the other.
fn two_as_drawn(drawing: &Drawing, frame: &Frame, a: &Common, b: &Common) -> bool {
    let d = normal(frame.u, a.axis).left();
    let facing = |v: usize, w: usize| {
        let ([v0, v1], [w0, w1]) = (drawing.ends(v, d), drawing.ends(w, d));
        (v1 > v0) != (w1 > w0)
            && v0.max(v1).min(w0.max(w1)) - v0.min(v1).max(w0.min(w1)) > POINT_EPS
    };
    let step = |v: usize, w: usize| {
        drawing.second_after(v) == Some(w) || drawing.second_after(w) == Some(v)
    };
    pairs(drawing, a, b).any(|(v, w)| facing(v, w) || step(v, w))
}
