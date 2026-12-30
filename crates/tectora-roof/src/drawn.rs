//! The outlines a rounded drawing stands for (`docs/spec/model.md`,
//! MODEL-026): walls meant on one line, on parallel lines or square to each
//! other lie a little apart once their corners are rounded, and the kernel
//! would build every such millimetre as a step. Before a roof is calculated
//! its corners go back onto common lines.
//!
//! The walls are sorted into frames (two directions square to each other);
//! each frame says how coarsely it is drawn ([`Rounding`]); its walls that
//! are on one line within that rounding share the line; lines that lie on
//! whole centimetres from each other but for the rounding go to those; and
//! every corner goes to where the lines of its two walls meet.

use std::f64::consts::SQRT_2;

use crate::predicates::{
    CM_REACH, CM_SHIFT, CM_SPREAD, DRAWN_EPS, EXACT_EPS, FINE_ALIGNED, FRAME_WALLS, GRID_EPS,
    GRID_PART, MM_ALIGNED, MOST_STEPS, MOVED_LEFT, ONE_LINE_STEPS, PARALLEL_EPS, POINT_EPS,
    SQUARE_ENOUGH, SURFACE_EPS, TRIED_SQUARES, V2, meet,
};
use crate::work;

mod unclear;
mod whole;

use unclear::Sides;
use whole::Whole;

/// So many of the longest walls are tried as the one a frame is begun at.
const MOST_BEGUN: usize = 64;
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
    /// The directions said by walls without length that are those of the frame
    /// beside them, each with its (outline, wall): only those that change
    /// ([`straighten_said`]).
    pub directions: Vec<((usize, usize), V2)>,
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
    straighten_said(loops, &[])
}

/// [`straighten`] with the directions the walls of each outline say
/// (`said[outline][wall]`): that of a wall without length goes back to its
/// frame with the walls, where it is no farther off it than rounding turns a
/// frame.
pub fn straighten_said(loops: &[Vec<V2>], said: &[Vec<Option<V2>>]) -> Straightened {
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
        directions: along_frames(&drawing, &frames, said),
        doubts,
        steps,
    }
}

/// Those of the directions `said` by walls without length that lie within the
/// error of a rounded frame from one of its four, with that one. The frame is
/// that of the wall with a length before, or after it where that one is in none.
/// Its error is that of the mean of the walls' own directions, weighted by the
/// squares of their lengths, each off by `2r` over its length at the most
/// (MODEL-012).
fn along_frames(
    drawing: &Drawing,
    frames: &[(Frame, Vec<Common>)],
    said: &[Vec<Option<V2>>],
) -> Vec<((usize, usize), V2)> {
    let mut out = Vec::new();
    if said.iter().flatten().all(Option::is_none) {
        return out;
    }
    let n = drawing.points.len();
    work::tick(3 * n);
    // Each wall's frame: one of its directions and how far that may be off.
    let mut framed: Vec<Option<(V2, f64)>> = vec![None; n];
    for (frame, _) in frames {
        let lengths = || (frame.walls.iter()).filter_map(|&w| drawing.sides[w].map(|s| s.len));
        let (sum, squares) = lengths().fold((0.0, 0.0), |(s, q), l| (s + l, q + l * l));
        let error = SQRT_2 * frame.step * sum / squares;
        for &w in &frame.walls {
            framed[w] = Some((frame.u, error));
        }
    }
    let mut first = 0;
    while first < n {
        let ring = drawing.ring[first];
        let count = drawing.ring[first..].partition_point(|&r| r == ring);
        let walls = first..first + count;
        // The walls with a length on either side of each, round the outline.
        let sided = |w: &usize| drawing.sides[*w].is_some();
        let mut after = vec![None; count];
        let mut next = walls.clone().find(sided);
        for w in walls.clone().rev() {
            after[w - first] = next;
            next = Some(w).filter(sided).or(next);
        }
        let mut before = walls.clone().rev().find(sided);
        for w in walls {
            if sided(&w) {
                before = Some(w);
                continue;
            }
            let says = said.get(ring).and_then(|s| *s.get(w - first)?);
            let of = |wall: Option<usize>| wall.and_then(|v| framed[v]);
            let beside = of(before).or_else(|| of(after[w - first]));
            let (Some(says), Some((u, error))) = (says.and_then(V2::unit), beside) else {
                continue;
            };
            let four = [u, u.left(), -u, -u.left()];
            let along = (four.into_iter()).max_by(|a, b| a.dot(says).total_cmp(&b.dot(says)));
            if let Some(d) = along.filter(|d| *d != says && d.cross(says).abs() <= error) {
                out.push(((ring, w - first), d));
            }
        }
        first += count;
    }
    out
}

/// The outlines `loops` of the `drawing` with their corners on the lines of
/// its `frames`, unless nothing moves.
fn on_lines(
    loops: &[Vec<V2>],
    drawing: &Drawing,
    frames: &[(Frame, Vec<Common>)],
) -> Option<Vec<Vec<V2>>> {
    let mut lines = vec![None; drawing.points.len()];
    let mut whole = vec![None; drawing.points.len()];
    for (frame, commons) in frames {
        let mut at: Vec<Option<f64>> = (commons.iter()).map(|c| c.place(frame.rounding)).collect();
        let found = Whole::of(drawing, frame, commons, &at);
        if let Some(found) = found.filter(|f| f.every || frame.walls.len() >= FRAME_WALLS) {
            at = found.at.into_iter().map(Some).collect();
            for (corner, to) in found.corners {
                whole[corner] = Some(to);
            }
        }
        for (common, at) in commons.iter().zip(at) {
            let Some(at) = at else {
                continue;
            };
            for &w in &common.walls {
                lines[w] = Some(Line {
                    normal: normal(frame.u, common.axis),
                    at,
                    walls: common.walls.len(),
                });
            }
        }
    }
    let moved = drawing.moved_keeping_walls(lines, whole)?;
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

    /// How far the wall is from running whole steps of `g` along `u` and
    /// across it.
    fn off_grid(&self, u: V2, g: f64) -> f64 {
        let off = |v: f64| v - (v / g).round() * g;
        off(self.len * self.dir.dot(u)).hypot(off(self.len * self.dir.cross(u)))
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

    /// Every corner on its `whole` centimetre, where it has one; else where the
    /// lines of the walls before and after it meet, on the line of the longer
    /// one where they are one line or all but parallel, on the only line where
    /// one wall stays as drawn.
    fn moved(&self, lines: &[Option<Line>], whole: &[Option<V2>]) -> Vec<V2> {
        let mut out = self.points.clone();
        for a in 0..self.points.len() {
            let Some(b) = self.sides[a].and_then(|_| self.wall_from(self.next[a])) else {
                continue;
            };
            let drawn = self.points[b];
            let length = |w: usize| self.sides[w].map_or(0.0, |s| s.len);
            let at = match (lines[a], lines[b]) {
                _ if whole[b].is_some() => whole[b].unwrap_or(drawn),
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
        self.keep_shared(lines, &mut out);
        out
    }

    /// Corners drawn at one point stay at one, of one building too (an
    /// outline that touches itself does so in every pose): where two share a
    /// corner and it goes along the lines of one of them only, the other's
    /// would come off it by a part of a millimetre, a gap or an overlap that
    /// nobody drew. All go where the one with the most lines to it goes, of
    /// several such to the middle between them.
    fn keep_shared(&self, lines: &[Option<Line>], out: &mut [V2]) {
        let n = self.points.len();
        work::tick(n);
        let at = |i: usize| self.points[i];
        let mut order: Vec<usize> = (0..n).collect();
        let by_place = |&i: &usize, &j: &usize| {
            (at(i).x.total_cmp(&at(j).x)).then(at(i).y.total_cmp(&at(j).y))
        };
        order.sort_by(by_place);
        let mut lined = vec![0u8; n];
        for a in (0..n).filter(|&a| lines[a].is_some()) {
            lined[a] += 1;
            lined[self.next[a]] += 1;
        }
        for shared in order.chunk_by(|&i, &j| at(i) == at(j)) {
            let most = shared.iter().map(|&i| lined[i]).max();
            let best: Vec<V2> = (shared.iter())
                .filter(|&&i| Some(lined[i]) == most)
                .map(|&i| out[i])
                .collect();
            let sum = best.iter().fold(V2::new(0.0, 0.0), |s, p| s + *p);
            let to = match best.iter().all(|p| *p == best[0]) {
                true => best[0],
                false => sum * (1.0 / best.len() as f64),
            };
            for &i in shared {
                out[i] = to;
            }
        }
    }

    /// The corners on their `lines`. Where a wall would not run its way any
    /// more or lose half its length, or a corner would go farther than
    /// [`CM_SHIFT`], a line is not what is drawn there: of those of the walls
    /// there the one the fewest walls share is given up, and that wall stays
    /// as it is drawn. `None` where there is none to give up.
    fn moved_keeping_walls(
        &self,
        mut lines: Vec<Option<Line>>,
        mut whole: Vec<Option<V2>>,
    ) -> Option<Vec<V2>> {
        let n = self.points.len();
        let before = |i: usize| {
            (0..n).find(|&w| self.sides[w].is_some() && self.wall_from(self.next[w]) == Some(i))
        };
        loop {
            work::tick(n);
            let moved = self.moved(&lines, &whole);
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
            // Nor do its corners go to where the line would have put them.
            whole[given_up] = None;
            if let Some(end) = self.wall_from(self.next[given_up]) {
                whole[end] = None;
            }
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
/// direction as near as rounding brings it, unless that is one of the two of
/// the grid (one of the drawing's axes where there is none): nothing says that such a drawing
/// was turned before it was rounded.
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
    let axis = grid.map_or(V2::new(1.0, 0.0), |g| g.u);
    let on_axes = u.dot(axis).abs().min(u.cross(axis).abs()) <= PARALLEL_EPS;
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
    /// One of its two directions.
    u: V2,
    /// Which of the walls it was read from lie on it.
    walls: Vec<usize>,
}

/// The coarsest grid that walls with at least half the length of all walls
/// `near` lie on: a few corners given finer, or moved, say nothing about the
/// others. One that all but [`few`] corners lie on comes first: half the
/// walls of a drawing to 5 mm lie on centimetres by chance now and then.
/// Whole steps between the corners along the drawing's own axes say it best;
/// only where there is no such grid it is looked for however it is turned: a
/// fine grid holds coarser ones turned against it, and half the walls of a
/// drawing on it are on one of those by chance (`MODEL-026`), so there only
/// all but a few corners say it.
/// The walls `askew` are too far askew to be near: one is what a moved
/// corner left of the wall after it, or before it.
fn grid_of(drawing: &Drawing, near: &[(usize, Side)], askew: &[(usize, Side)]) -> Option<Grid> {
    let half = length(near) / 2.0;
    let enough = |g: &Grid| g.walls.iter().map(|&k| near[k].1.len).sum::<f64>() >= half;
    let but_few = |g: &Grid| {
        if near.len() - g.walls.len() > 2 * few(near.len()) {
            return false;
        }
        // Walls not on the grid, and the walls after them.
        let n = drawing.sides.len();
        work::tick(n);
        let (mut off, mut after_one) = (vec![false; n], vec![false; n]);
        for &(w, _) in near.iter().chain(askew) {
            off[w] = true;
        }
        for &k in &g.walls {
            off[near[k].0] = false;
        }
        let after = |w: usize| drawing.wall_from(drawing.next[w]);
        for w in (0..n).filter(|&w| off[w] && drawing.sides[w].is_some()) {
            after(w).into_iter().for_each(|v| after_one[v] = true);
        }
        let share = |w: usize| after_one[w] || after(w).is_some_and(|v| off[v]);
        (near.iter()).all(|&(w, _)| !off[w] || share(w))
    };
    let own: Vec<Grid> = (GRIDS.iter())
        .map(|&grid| own_grid(near, grid))
        .filter(enough)
        .collect();
    if !own.is_empty() {
        let best = own.iter().position(but_few).unwrap_or(0);
        return own.into_iter().nth(best);
    }
    // One corner off the grid spoils two walls.
    let leads = (2 * few(near.len()) + 1).min(LEADS);
    GRIDS.iter().find_map(|&grid| {
        let mut on = (near.iter().take(leads))
            .filter_map(|(_, lead)| Some((turned_grid(near, grid, lead)?, lead)));
        let (mut found, lead) = on.find(|(g, _)| but_few(g))?;
        found.u = directions(near, &found, lead)[0].0;
        Some(found)
    })
}

/// Which of the walls `near` lie on the grid along the drawing's own axes.
fn own_grid(near: &[(usize, Side)], (step, rounding): (f64, Rounding)) -> Grid {
    work::tick(near.len());
    let u = V2::new(1.0, 0.0);
    let on = |k: &usize| near[*k].1.on_grid(u, step, EXACT_EPS);
    Grid {
        step,
        rounding,
        u,
        walls: (0..near.len()).filter(on).collect(),
    }
}

/// Which of the walls `near` lie on one grid with the wall `lead`, however it
/// is turned: on one of `g` the dot and the cross product of any two walls
/// are whole numbers of `g²`, and so is the square of each. None does whose
/// products a float does not tell from the next whole number. How it is
/// turned is left to [`directions`]. `None` where more walls are not on it
/// than a [`few`] corners spoil.
fn turned_grid(
    near: &[(usize, Side)],
    (g, rounding): (f64, Rounding),
    lead: &Side,
) -> Option<Grid> {
    let along = |s: &Side| s.dir * s.len;
    let whole = |v: f64, len: f64| {
        let steps = v / (g * g);
        (steps - steps.round()).abs() <= (GRID_EPS * len / (g * g)).min(GRID_PART)
    };
    let told = near.first().is_some_and(|(_, s)| s.len <= g * MOST_STEPS);
    let on = |k: &usize| {
        let s = &near[*k].1;
        let (a, b, len) = (along(lead), along(s), lead.len + s.len);
        told && whole(a.dot(b), len) && whole(a.cross(b), len) && whole(b.dot(b), len)
    };
    let mut walls = Vec::with_capacity(near.len());
    for k in 0..near.len() {
        work::tick(1);
        if on(&k) {
            walls.push(k);
        } else if k + 1 - walls.len() > 2 * few(near.len()) {
            return None;
        }
    }
    Some(Grid {
        step: g,
        rounding,
        u: lead.dir,
        walls,
    })
}

/// The directions a grid may have that the walls on `grid` lie on, `lead`
/// among them, one of the two of each: the one nearest to theirs first. Each with
/// the step of the coarsest grid along it that they lie on.
///
/// Seen as whole complex numbers of its steps, the walls on it are multiples
/// of their greatest common divisor `d`. The products of `lead` with them are
/// whole numbers however the grid is turned, and theirs is `d` times the
/// conjugate of `lead`: so `d` is known by its direction in the drawing and
/// by the square `n` of its length. Along the grid it is `a + bi` with
/// `a² + b² = n`; mostly it is a single step, and then that says it all. So the
/// walls run whole numbers of `a` and of `b` steps along it and lie on a grid of
/// the greatest common divisor of the two: a drawing stored to a millimetre and
/// turned on by the angle of 3-4-5 lies on one of 0.1 mm along the axes and still
/// on that of 1 mm along its own. Of a wall too long to be looked for on a
/// turned grid only the grid's own direction is known.
fn directions(near: &[(usize, Side)], grid: &Grid, lead: &Side) -> Vec<(V2, f64)> {
    type Whole = (i128, i128);
    if lead.len > grid.step * MOST_STEPS {
        return vec![(grid.u, grid.step)];
    }
    let steps = |v: f64| (v / (grid.step * grid.step)).round() as i128;
    let square = |(x, y): Whole| x * x + y * y;
    // The remainder is at most `1 / √2` of the divisor.
    let common = |mut a: Whole, mut b: Whole| {
        while b != (0, 0) {
            work::tick(1);
            let n = square(b);
            let nearest = |v: i128| (2 * v + n).div_euclid(2 * n);
            let q = (
                nearest(a.0 * b.0 + a.1 * b.1),
                nearest(a.1 * b.0 - a.0 * b.1),
            );
            let left = (a.0 - q.0 * b.0 + q.1 * b.1, a.1 - q.0 * b.1 - q.1 * b.0);
            (a, b) = (b, left);
        }
        a
    };
    let of_lead = (steps(lead.len * lead.len), 0);
    let product = |k: &usize| {
        let s = &near[*k].1;
        let len = lead.len * s.len;
        (
            steps(len * lead.dir.dot(s.dir)),
            steps(len * lead.dir.cross(s.dir)),
        )
    };
    let d = grid.walls.iter().map(product).fold(of_lead, common);
    let n = square(d) / of_lead.0.max(1);
    let along = (0..=TRIED_SQUARES)
        .take_while(|a| 2 * a * a <= n)
        .filter_map(|a| {
            work::tick(1);
            let b = (n - a * a).isqrt();
            (a * a + b * b == n).then_some((b, a))
        });
    let either = along.flat_map(|(b, a)| {
        let mirrored = (0 < a && a < b).then_some((a, b));
        std::iter::once((b, a)).chain(mirrored)
    });
    let turned = |v: V2, by: V2| V2::new(v.x * by.x - v.y * by.y, v.x * by.y + v.y * by.x);
    let in_drawing = turned(lead.dir, V2::new(d.0 as f64, d.1 as f64));
    let divisor = |(mut b, mut a): Whole| {
        while a != 0 {
            work::tick(1);
            (b, a) = (a, b % a);
        }
        b as f64
    };
    let on_grid = |w: Whole| {
        let u = turned(in_drawing, V2::new(w.0 as f64, -w.1 as f64)).unit()?;
        Some((u, grid.step * divisor(w)))
    };
    let mut out: Vec<(V2, f64)> = either.filter_map(on_grid).collect();
    if out.is_empty() {
        out.push((lead.dir, grid.step));
    }
    out
}

/// So many of the longest walls are tried as the one that lies on a turned
/// grid.
const LEADS: usize = 9;

/// The grids drawings are rounded to, the coarsest first. What is
/// finer than a millimetre is told apart as a millimetre is.
const GRIDS: [(f64, Rounding); 7] = [
    (CENTIMETRE, Rounding::Centimetre),
    (5e-3, Rounding::Centimetre),
    (2.5e-3, Rounding::Millimetre),
    (2e-3, Rounding::Millimetre),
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
    /// One direction of each grid its walls may lie on ([`turns`]).
    grids: Vec<(V2, f64)>,
    /// Of an exact frame the grid it may be rounded to all the same, and its
    /// step: a wall on that grid is askew by no more than rounding makes it.
    /// Turned by a few hundredths of a degree most walls of a house stay on
    /// the axes and one or two go a step aside.
    perhaps: Option<(Rounding, f64)>,
    /// Those of its walls that do not lie on that grid, each with how far
    /// off it one of its ends is: at the most, where the others lie on it
    /// turned one way as well as another.
    stray: Vec<(usize, f64)>,
}

/// How storing a drawing moves its corners: by `half` a step at the most along
/// `u` and square to it, the directions of the grid it is stored to.
#[derive(Debug, Clone, Copy)]
struct Stored {
    u: V2,
    half: f64,
}

impl Stored {
    /// How far the square of all places a corner may be moved to reaches along
    /// the unit direction `n`, for a `half` of one.
    fn width(&self, n: V2) -> f64 {
        self.u.dot(n).abs() + self.u.cross(n).abs()
    }
}

impl Frame {
    /// How the drawing was stored: to a millimetre at the most, since a coarser
    /// grid that all corners lie on may be one of several. Its walls may lie on a
    /// grid turned in several ways, each of which it may have been. Where it lies
    /// on none, half a diagonal along the frame holds every way.
    fn stored(&self) -> Vec<Stored> {
        let on = |&(u, step): &(V2, f64)| Stored {
            u,
            half: step.min(MILLIMETRE) / 2.0 + EXACT_EPS,
        };
        if self.grids.is_empty() {
            let step = self.step.min(MILLIMETRE);
            let half = step * SQRT_2 / 2.0 + EXACT_EPS;
            return vec![Stored { u: self.u, half }];
        }
        self.grids.iter().map(on).collect()
    }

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
        let off = |s: &Side| s.off(longest.dir) / (1.0 + s.len / longest.len);
        let (near, others): (Vec<(usize, Side)>, Vec<_>) =
            (left.iter().copied()).partition(|(_, s)| off(s) <= 2.0 * CM_REACH);
        // Rounding makes no wall farther askew, a corner moved on may.
        let askew: Vec<(usize, Side)> = (others.into_iter())
            .filter(|(_, s)| off(s) <= CM_SPREAD)
            .collect();
        work::tick(left.len() + near.len());
        let grid = grid_of(drawing, &near, &askew);
        let meant = near.len() >= FRAME_WALLS && 2.0 * length(&near) > all;
        // An outline of fewer walls is not fitted: what is askew by no more
        // than a surface is thick is exact there.
        let noise = if meant { EXACT_EPS } else { SURFACE_EPS };
        let strayed =
            (grid.as_ref()).map_or(Vec::new(), |g| beside_strays(drawing, &near, g, &askew));
        let along = |u: V2, rounding: Rounding| -> Vec<(usize, Side)> {
            (near.iter().chain(&strayed).copied())
                .filter(|(_, s)| s.off(u) <= rounding.aligned() && s.len > rounding.aligned())
                .collect()
        };
        let (u, rounding, step) = if let Some(u) = exact_direction(&near, grid.as_ref(), noise) {
            // Turned by a hair and stored, most walls lie along the axes and
            // some a step aside.
            let turned =
                (grid.as_ref()).and_then(|g| turned_by_a_hair(drawing, u, (&near, g), along));
            turned.map_or((u, Rounding::Exact, 0.0), |(u, step)| {
                (u, Rounding::Millimetre, step)
            })
        } else if meant {
            fitted_direction(drawing, &near, grid.as_ref())
        } else if let Some((u, step)) = few_on_whole_centimetres(drawing, &near, grid.as_ref()) {
            (u, Rounding::Millimetre, step)
        } else {
            left.remove(0);
            continue;
        };
        let mut walls: Vec<usize> = along(u, rounding).iter().map(|&(i, _)| i).collect();
        if walls.is_empty() {
            left.remove(0);
            continue;
        }
        for &w in &walls {
            framed[w] = true;
        }
        left.retain(|&(i, _)| !framed[i]);
        walls.sort_unstable();
        let perhaps = grid.as_ref().filter(|g| {
            let askew = |k: &usize| {
                let off = near[*k].1.off(u);
                off > SURFACE_EPS && off <= SQRT_2 * g.step + SURFACE_EPS
            };
            rounding == Rounding::Exact && g.walls.iter().any(askew)
        });
        let perhaps = perhaps.map(|g| (g.rounding, g.step));
        let stray = grid
            .as_ref()
            .map_or(Vec::new(), |g| strays(drawing, &near, g, &walls));
        out.push(Frame {
            u,
            walls,
            rounding,
            step,
            grids: grid.as_ref().map_or(Vec::new(), |g| turns(&near, g)),
            perhaps,
            stray,
        });
    }
    out
}

/// The direction of the walls `near`, too few to be fitted to all that is
/// drawn along them, and the step of the drawing, where every corner of their
/// outlines lies on whole centimetres along it. Two of them are square to each
/// other: the direction of one wall alone is nobody's.
fn few_on_whole_centimetres(
    drawing: &Drawing,
    near: &[(usize, Side)],
    grid: Option<&Grid>,
) -> Option<(V2, f64)> {
    let &(_, longest) = near.first()?;
    let u = fitted(drawing, near, longest.dir);
    let step = grid.map_or(MILLIMETRE, |g| g.step.min(MILLIMETRE));
    let grids = grid.map_or(Vec::new(), |g| turns(near, g));
    let whole = on_whole_centimetres(drawing, u, near, (step, grids))?;
    whole.every.then_some((u, step))
}

/// The same for a drawing on a `grid` whose walls lie exactly along `u` but for
/// some that are a step aside: the direction of those `along` it, and the step they
/// are drawn to. `None` where the drawing is as it was drawn.
fn turned_by_a_hair(
    drawing: &Drawing,
    u: V2,
    (near, grid): (&[(usize, Side)], &Grid),
    along: impl Fn(V2, Rounding) -> Vec<(usize, Side)>,
) -> Option<(V2, f64)> {
    let walls = along(u, Rounding::Millimetre);
    work::tick(walls.len());
    // Where every wall lies exactly along `u` one outline is as it was drawn.
    // Two may still lie a part of a step off each other, but only where `u` is no
    // direction of the grid: along it every distance is whole steps.
    let aside = walls.iter().any(|(_, s)| s.off(u) > SURFACE_EPS);
    let along_grid = u.dot(grid.u).abs().min(u.cross(grid.u).abs()) <= PARALLEL_EPS;
    let of = |&(w, _): &(usize, Side)| drawing.ring[w];
    let several = walls.iter().any(|w| of(w) != of(&walls[0]));
    if !aside && (along_grid || !several) {
        return None;
    }
    let u = fitted(drawing, &walls, u);
    let walls = along(u, Rounding::Millimetre);
    let step = grid.step.min(MILLIMETRE);
    let whole = on_whole_centimetres(drawing, u, &walls, (step, turns(near, grid)))?;
    (whole.every || walls.len() >= FRAME_WALLS).then_some((u, step))
}

/// The whole centimetres the `walls` along `u` or square to it were drawn on,
/// were they turned and stored to `step` on one of the `grids`; some run each way.
fn on_whole_centimetres(
    drawing: &Drawing,
    u: V2,
    walls: &[(usize, Side)],
    (step, grids): (f64, Vec<(V2, f64)>),
) -> Option<Whole> {
    let mut walls: Vec<usize> = walls.iter().map(|&(w, _)| w).collect();
    walls.sort_unstable();
    let frame = Frame {
        u,
        walls,
        rounding: Rounding::Millimetre,
        step,
        grids,
        perhaps: None,
        stray: Vec::new(),
    };
    let commons = common_lines(drawing, &frame);
    if commons.iter().all(|c| c.axis == commons[0].axis) {
        return None;
    }
    let at: Vec<Option<f64>> = (commons.iter()).map(|c| c.place(frame.rounding)).collect();
    Whole::of(drawing, &frame, &commons, &at)
}

/// Those of the walls `askew` that end at a corner of one of the walls `near`
/// that is not on their `grid`.
fn beside_strays(
    drawing: &Drawing,
    near: &[(usize, Side)],
    grid: &Grid,
    askew: &[(usize, Side)],
) -> Vec<(usize, Side)> {
    if grid.walls.len() == near.len() {
        return Vec::new();
    }
    let n = drawing.sides.len();
    work::tick(n);
    let mut off = vec![false; n];
    for (k, &(w, _)) in near.iter().enumerate() {
        off[w] = grid.walls.binary_search(&k).is_err();
    }
    let after = |w: usize| drawing.wall_from(drawing.next[w]);
    let mut beside = vec![false; n];
    for w in (0..n).filter(|&w| drawing.sides[w].is_some()) {
        if let Some(v) = after(w) {
            beside[w] |= off[v];
            beside[v] |= off[w];
        }
    }
    (askew.iter().copied())
        .filter(|&(w, _)| beside[w])
        .collect()
}

/// The ways the walls `near` may lie on their `grid`, one of the two directions of
/// each, with the step of the coarsest grid that way ([`directions`]).
fn turns(near: &[(usize, Side)], grid: &Grid) -> Vec<(V2, f64)> {
    let lead = grid.walls.first();
    let mut along = lead.map_or(Vec::new(), |&k| directions(near, grid, &near[k].1));
    let is_own =
        |(u, _): &(V2, f64)| u.dot(grid.u).abs().min(u.cross(grid.u).abs()) <= PARALLEL_EPS;
    if !along.iter().any(is_own) {
        along.push((grid.u, grid.step));
    }
    along
}

/// Those of `walls` that do not lie on the `grid` read from the walls `near`,
/// each with how far off it one of its ends is, on whichever of the ways the
/// others may lie on it that is the farthest.
fn strays(
    drawing: &Drawing,
    near: &[(usize, Side)],
    grid: &Grid,
    walls: &[usize],
) -> Vec<(usize, f64)> {
    let mut on: Vec<usize> = grid.walls.iter().map(|&k| near[k].0).collect();
    on.sort_unstable();
    let off: Vec<(usize, Side)> = (walls.iter())
        .filter(|w| on.binary_search(w).is_err())
        .filter_map(|&w| Some((w, drawing.sides[w]?)))
        .collect();
    if off.is_empty() {
        return Vec::new();
    }
    let along = turns(near, grid);
    work::tick(off.len() * along.len());
    let farthest = |s: &Side| {
        let by = along.iter().map(|&(u, _)| s.off_grid(u, grid.step));
        by.fold(0.0, f64::max)
    };
    off.iter().map(|(w, s)| (*w, farthest(s))).collect()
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
            let step = g.step.max(MILLIMETRE);
            aligned_direction(drawing, near, step, |with| length(with) >= half).map(|u| (u, g.step))
        }
        None => aligned_direction(drawing, near, MILLIMETRE, most).map(|u| (u, MILLIMETRE)),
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
/// length or by number, lie along as near as rounding to `step` puts them, if
/// any: fitted to those that do. Where no direction holds all of them so near,
/// a corner was moved by hand, and it is begun at the direction that explains
/// them best: what each wall is askew to it leaves so many ways for rounding
/// to have put it there, by their product. A wall with such a corner says no
/// more than any other, however long it is, and does not turn the frame with
/// it.
fn aligned_direction(
    drawing: &Drawing,
    near: &[(usize, Side)],
    step: f64,
    enough: impl Fn(&[(usize, Side)]) -> bool,
) -> Option<V2> {
    let reach = SQRT_2 * step;
    let aligned = if step > MILLIMETRE {
        FINE_ALIGNED
    } else {
        MM_ALIGNED
    };
    let along = |u: V2| -> Vec<(usize, Side)> {
        (near.iter().copied())
            .filter(|(_, s)| s.off(u) <= aligned)
            .collect()
    };
    let explains = |u: V2| -> f64 {
        let left = |s: &Side| (1.0 - s.off(u) / reach).max(MOVED_LEFT);
        near.iter().map(|(_, s)| left(s).ln()).sum()
    };
    let &(_, longest) = near.first()?;
    let mut u = fitted(drawing, near, longest.dir);
    if !one_holds_all(near, longest.dir, reach) {
        // Among the longest walls with half the length, or more walls than
        // say nothing, is one of those meant along the direction.
        let half = length(near) / 2.0;
        let mut before = 0.0;
        let leads = near.iter().enumerate().take_while(|(k, (_, s))| {
            before += s.len;
            *k < MOST_BEGUN && (before - s.len <= half || *k <= few(near.len()))
        });
        let mut best = explains(u);
        for (_, &(_, lead)) in leads {
            work::tick(near.len());
            let by = explains(lead.dir);
            if by > best {
                (best, u) = (by, lead.dir);
            }
        }
    }
    for _ in 0..REFITS {
        let with = along(u);
        let to = fitted(drawing, &with, u);
        let settled = along(to).len() == with.len();
        u = to;
        if settled {
            break;
        }
    }
    enough(&along(u)).then_some(u)
}

/// Whether some direction near `u` brings the ends of each of the walls `near`
/// no farther apart across it than `reach`.
fn one_holds_all(near: &[(usize, Side)], u: V2, reach: f64) -> bool {
    let within = |s: &Side| (s.turned(u) - reach / s.len, s.turned(u) + reach / s.len);
    let all = (f64::NEG_INFINITY, f64::INFINITY);
    let (from, to) = (near.iter()).fold(all, |(from, to), (_, s)| {
        let (a, b) = within(s);
        (from.max(a), to.min(b))
    });
    from <= to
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
    /// The first of its walls.
    first: usize,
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
            // Spread by just that, the two ends may pass each other in the last
            // digit, where `clamp` would panic.
            self.at.max(most - reach).min(least + reach)
        } else {
            (least + most) / 2.0
        })
    }

    fn join(&mut self, other: Common, rounding: Rounding) {
        self.walls.extend(other.walls);
        self.first = self.first.min(other.first);
        self.across.extend(other.across);
        self.across.sort_by(f64::total_cmp);
        self.runs.extend(other.runs);
        self.settle(rounding);
    }

    /// Its runs on the two sides of the widest gap between them, where a step
    /// is if there is one; of gaps as wide as each other either may be it.
    fn either_side(&self) -> Vec<Sides<'_>> {
        let mut runs: Vec<&Run> = self.runs.iter().collect();
        runs.sort_by(|a, b| a.at.total_cmp(&b.at));
        let gap = |k: usize| runs[k].at - runs[k - 1].at;
        let widest = (1..runs.len()).map(gap).fold(0.0, f64::max);
        // Without a gap it does not matter where.
        let sides = if widest > 2.0 * POINT_EPS {
            runs.len()
        } else {
            2
        };
        work::tick(sides * runs.len());
        (1..sides)
            .filter(|&k| gap(k) >= widest - POINT_EPS)
            .map(|k| (runs[..k].to_vec(), runs[k..].to_vec()))
            .collect()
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
            first: run.iter().fold(usize::MAX, |first, &w| first.min(w)),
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
/// one line; of pairs as near as each other the one with the first wall.
fn nearest(drawing: &Drawing, frame: &Frame, lines: &[Common]) -> Option<(usize, usize)> {
    // The first wall of each line and of those after it that lie on it, each to
    // the one before.
    let mut first: Vec<usize> = lines.iter().map(|l| l.first).collect();
    for x in (1..lines.len()).rev() {
        if lines[x].at - lines[x - 1].at < 2.0 * POINT_EPS {
            first[x - 1] = first[x - 1].min(first[x]);
        }
    }
    let mut best: Option<(f64, usize, usize, usize)> = None;
    for (x, a) in lines.iter().enumerate() {
        // Once two that lie on each other are found only others that do and have
        // a wall before theirs come first, and many equal walls lie on one line.
        if best.is_some_and(|(least, w, ..)| least <= POINT_EPS && first[x] >= w) {
            continue;
        }
        for (y, b) in lines.iter().enumerate().skip(x + 1) {
            work::tick(1);
            let gap = b.at - a.at;
            let farther = |by: f64| best.is_some_and(|(least, ..)| gap >= least + by);
            if gap >= frame.one_line() || farther(POINT_EPS) {
                break;
            }
            let wall = a.first.min(b.first);
            let later = farther(-POINT_EPS) && best.is_some_and(|(_, w, ..)| wall >= w);
            if !later && one_line(drawing, frame, a, b, gap) {
                best = Some((gap, wall, x, y));
            }
        }
    }
    best.map(|(.., x, y)| (x, y))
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
