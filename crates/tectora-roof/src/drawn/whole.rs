//! The whole centimetres a turned drawing was drawn on (`docs/spec/model.md`,
//! MODEL-026).
//!
//! Turning a drawing and storing it to a grid moves each corner by half a
//! diagonal of the grid at the most, and nothing else moves one. So the
//! corners go back to whole centimetres where some turn and move of an
//! outline on them has every corner that near its own ([`Placed`]).

use super::{Common, Drawing, Frame, Rounding, normal};
use crate::predicates::{MEANT_STEP, MM_ALIGNED, V2};
use crate::work;

/// Where a frame drawn on whole centimetres goes.
pub(super) struct Whole {
    /// Where each of its lines runs.
    pub at: Vec<f64>,
    /// The corners that go to a whole centimetre, each by its point.
    pub corners: Vec<(usize, V2)>,
    /// Whether every corner of its outlines does.
    pub every: bool,
}

/// A corner of an outline of the frame.
struct Corner {
    point: usize,
    drawn: V2,
    /// Its whole centimetre, beside the lines as they run.
    to: V2,
    /// Whether two lines of the frame meet in it.
    crossed: bool,
    /// Whether a wall of the frame ends in it.
    framed: bool,
    /// How far off `to` it lies along the lines that do not say where it is.
    off: f64,
}

impl Whole {
    /// The whole centimetres of a rounded `frame`, whose lines `commons` run
    /// `at` those places; `None` where it was not drawn on any.
    pub fn of(
        drawing: &Drawing,
        frame: &Frame,
        commons: &[Common],
        at: &[Option<f64>],
    ) -> Option<Whole> {
        if frame.rounding == Rounding::Exact {
            return None;
        }
        let at: Vec<f64> = at.iter().copied().collect::<Option<_>>()?;
        let normals = [0, 1].map(|axis| normal(frame.u, axis));
        let (at, phase) = lines_on_whole(drawing, frame, commons, &at)?;
        let corners = corners(drawing, frame, commons, &at, phase)?;
        let reach = frame.reach();
        let put = |corners: &[&Corner], every: bool| Whole {
            at: at.clone(),
            corners: corners.iter().map(|c| (c.point, c.to)).collect(),
            every,
        };
        let near = |c: &&Corner| c.crossed || c.off <= MM_ALIGNED;
        let all: Vec<&Corner> = corners.iter().collect();
        if all.iter().all(near) && Placed::of(&all, reach).is_some() {
            return Some(put(&all, true));
        }
        // An arc and a wall at an angle end anywhere, and so does a joint:
        // the others say it, and at least two of them.
        let framed: Vec<&Corner> = all.into_iter().filter(|c| c.framed).collect();
        let crossed = |c: &&&Corner| c.crossed;
        if framed.iter().filter(crossed).count() < 2 {
            return None;
        }
        let whole: Vec<&Corner> = framed.iter().copied().filter(near).collect();
        let (whole, placed) = match Placed::of(&whole, reach) {
            Some(placed) => (whole, placed),
            None => {
                let sure: Vec<&Corner> = framed.iter().filter(crossed).copied().collect();
                let placed = Placed::of(&sure, reach)?;
                let on = |c: &&Corner| c.crossed || placed.off(c).len() <= reach;
                (framed.iter().copied().filter(on).collect(), placed)
            }
        };
        // The line of a corner that says nothing along it.
        let beside = |c: &Corner| {
            let off = placed.off(c);
            let across = normals.map(|n| off.dot(n).abs());
            across[0].min(across[1]) <= MM_ALIGNED
        };
        framed
            .iter()
            .all(|c| c.crossed || beside(c))
            .then(|| put(&whole, false))
    }
}

/// The lines of the `frame` on whole centimetres from the first of their
/// direction, moved by the mean of what they are off them, and one such place
/// for each direction. `None` where two lines would become one.
fn lines_on_whole(
    drawing: &Drawing,
    frame: &Frame,
    commons: &[Common],
    at: &[f64],
) -> Option<(Vec<f64>, [f64; 2])> {
    work::tick(2 * commons.len());
    let mut to = at.to_vec();
    let mut phase = [0.0; 2];
    for (axis, one) in phase.iter_mut().enumerate() {
        let lines = || (0..commons.len()).filter(|&k| commons[k].axis == axis);
        let Some(first) = lines().next().map(|k| at[k]) else {
            // No line runs that way: any corner says where.
            let &w = frame.walls.first()?;
            *one = drawing.points[w].dot(normal(frame.u, axis));
            continue;
        };
        let steps = |v: f64| ((v - first) / MEANT_STEP).round() * MEANT_STEP;
        let (n, sum) =
            (lines().map(|k| at[k])).fold((0.0, 0.0), |(n, sum), v| (n + 1.0, sum + v - steps(v)));
        *one = sum / n;
        let mut last = f64::NEG_INFINITY;
        // The lines of one direction come by where they run.
        for k in lines() {
            to[k] = *one + steps(at[k]);
            if to[k] - last < MEANT_STEP / 2.0 {
                return None;
            }
            last = to[k];
        }
    }
    Some((to, phase))
}

/// The corners of the outlines that have a wall of the `frame`.
fn corners(
    drawing: &Drawing,
    frame: &Frame,
    commons: &[Common],
    at: &[f64],
    phase: [f64; 2],
) -> Option<Vec<Corner>> {
    let n = drawing.points.len();
    work::tick(2 * n);
    let normals = [0, 1].map(|axis| normal(frame.u, axis));
    let mut line = vec![None; n];
    for (common, &at) in commons.iter().zip(at) {
        common
            .walls
            .iter()
            .for_each(|&w| line[w] = Some((common.axis, at)));
    }
    let mut of_frame = vec![false; drawing.ring.last()? + 1];
    (frame.walls.iter()).for_each(|&w| of_frame[drawing.ring[w]] = true);
    let mut out = Vec::new();
    for a in (0..n).filter(|&a| of_frame[drawing.ring[a]] && drawing.sides[a].is_some()) {
        let Some(b) = drawing.wall_from(drawing.next[a]) else {
            continue;
        };
        let drawn = drawing.points[b];
        let mut said = [None; 2];
        for (axis, at) in [line[a], line[b]].into_iter().flatten() {
            // Two lines of one direction have no corner.
            if said[axis].replace(at).is_some_and(|v| v != at) {
                return None;
            }
        }
        let nearest = |axis: usize| {
            let v = drawn.dot(normals[axis]) - phase[axis];
            phase[axis] + (v / MEANT_STEP).round() * MEANT_STEP
        };
        let to = [0, 1].map(|axis| said[axis].unwrap_or_else(|| nearest(axis)));
        let off = [0, 1].map(|axis| match said[axis] {
            Some(_) => 0.0,
            None => (drawn.dot(normals[axis]) - to[axis]).abs(),
        });
        out.push(Corner {
            point: b,
            drawn,
            to: normals[0] * to[0] + normals[1] * to[1],
            crossed: said.iter().all(Option::is_some),
            framed: said.iter().any(Option::is_some),
            off: off[0].max(off[1]),
        });
    }
    Some(out)
}

/// An outline laid on the drawn one: turned about the middle between two of
/// its corners, then moved.
#[derive(Debug, Clone, Copy)]
struct Placed {
    about: V2,
    turn: f64,
    by: V2,
}

/// The most corners the place of an outline is sought by: it is held by four.
const HELD_BY: usize = 32;
/// Each part of the range of turns that is left, of the one before; 40 of
/// them leave a thousand-millionth of it, far less than a nanometre at a corner.
const GOLDEN: f64 = 0.618_033_988_749_894_9;
const NARROWED: usize = 40;

impl Placed {
    /// How far the corner lies off its own as placed.
    fn off(&self, c: &Corner) -> V2 {
        self.turned(c) - self.by
    }

    /// The same without the move.
    fn turned(&self, c: &Corner) -> V2 {
        let (s, k) = self.turn.sin_cos();
        let v = c.to - self.about;
        (c.drawn - self.about) - (v * k + v.left() * s)
    }

    /// A place that has every one of `corners` within `reach` of its own, if
    /// there is one. It is sought for a few corners, to which the farthest is
    /// added while it lies out of reach: where those few have no place all have
    /// none.
    fn of(corners: &[&Corner], reach: f64) -> Option<Placed> {
        work::tick(2 * corners.len());
        let far = |from: V2| {
            let by =
                |a: &&&Corner, b: &&&Corner| (a.to - from).len().total_cmp(&(b.to - from).len());
            corners.iter().max_by(by).copied()
        };
        let one = far(corners.first()?.to)?;
        let other = far(one.to)?;
        let across = other.to - one.to;
        let about = (one.to + other.to) * 0.5;
        // Both are in reach only where the turn is that of the wall between
        // them to twice the reach over its length.
        let (middle, half) = match across.len() {
            0.0 => (0.0, 0.0),
            len => {
                let drawn = other.drawn - one.drawn;
                let turn = across.cross(drawn).atan2(across.dot(drawn));
                (turn, (2.0 * reach / len).min(1.0) * 1.1)
            }
        };
        let mut held = vec![one, other];
        while held.len() <= HELD_BY {
            let (placed, off) = Placed::best(&held, about, middle - half, middle + half);
            if off > reach {
                return None;
            }
            work::tick(corners.len());
            let by = |c: &&&Corner| placed.off(c).len();
            let worst = corners.iter().max_by(|a, b| by(a).total_cmp(&by(b)))?;
            if by(&worst) <= reach {
                return Some(placed);
            }
            held.push(worst);
        }
        None
    }

    /// The place with the least distance of the farthest of `held`, turned
    /// between `from` and `to`, and that distance: over the turns it falls to
    /// one place and rises from there.
    fn best(held: &[&Corner], about: V2, mut from: f64, mut to: f64) -> (Placed, f64) {
        let at = |turn: f64| {
            let by = V2::new(0.0, 0.0);
            let mut placed = Placed { about, turn, by };
            let off: Vec<V2> = held.iter().map(|c| placed.turned(c)).collect();
            let (middle, r) = around(&off);
            placed.by = middle;
            (placed, r)
        };
        let inner = |from: f64, to: f64| {
            let by = (to - from) * GOLDEN;
            (at(to - by), at(from + by))
        };
        let (mut low, mut high) = inner(from, to);
        for _ in 0..NARROWED {
            if low.1 <= high.1 {
                to = high.0.turn;
                high = low;
                low = at(to - (to - from) * GOLDEN);
            } else {
                from = low.0.turn;
                low = high;
                high = at(from + (to - from) * GOLDEN);
            }
        }
        if low.1 <= high.1 { low } else { high }
    }
}

/// The smallest circle round `points`: its middle and radius. Each point out of
/// the circle of those before it lies on the one with it, and so on for two
/// and three.
fn around(points: &[V2]) -> (V2, f64) {
    let out = |(c, r): (V2, f64), p: V2| (p - c).len() > r * (1.0 + 1e-12);
    let two = |a: V2, b: V2| ((a + b) * 0.5, (a - b).len() * 0.5);
    let mut circle = (points[0], 0.0);
    for (i, &p) in points.iter().enumerate() {
        work::tick(1);
        if !out(circle, p) {
            continue;
        }
        circle = (p, 0.0);
        for (j, &q) in points[..i].iter().enumerate() {
            work::tick(1);
            if !out(circle, q) {
                continue;
            }
            circle = two(p, q);
            for &s in &points[..j] {
                work::tick(1);
                if out(circle, s) {
                    circle = through(p, q, s).unwrap_or_else(|| {
                        // In one line: round the two farthest apart.
                        let pairs = [two(p, q), two(q, s), two(s, p)];
                        (pairs.into_iter()).fold(circle, |a, b| if b.1 > a.1 { b } else { a })
                    });
                }
            }
        }
    }
    circle
}

/// The circle through three points; `None` where they are in one line.
fn through(a: V2, b: V2, c: V2) -> Option<(V2, f64)> {
    let (u, v) = (b - a, c - a);
    let twice = 2.0 * u.cross(v);
    let to = (v.left() * -u.dot(u) + u.left() * v.dot(v)) * (1.0 / twice);
    let (middle, r) = (a + to, to.len());
    r.is_finite().then_some((middle, r))
}
