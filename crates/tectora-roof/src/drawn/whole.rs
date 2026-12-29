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
#[derive(Debug)]
struct Corner {
    point: usize,
    ring: usize,
    drawn: V2,
    /// Its whole centimetre, beside the lines as they run.
    to: V2,
    /// The lines of the frame it lies on.
    on: On,
    /// How far off `to` it lies along the lines that do not say where it is.
    off: f64,
}

/// The lines of a frame that run through a corner.
#[derive(Debug, Clone, Copy, PartialEq)]
enum On {
    /// Two that meet there.
    Both,
    /// One, square to this direction as a normal.
    One(V2),
    /// None: a point of an arc.
    None,
}

/// A corner as it is laid on the drawn one: at its whole centimetre, or
/// anywhere on its line.
#[derive(Debug, Clone, Copy)]
struct Laid<'a> {
    corner: &'a Corner,
    along: Option<V2>,
}

impl Laid<'_> {
    fn of(corner: &Corner, whole: bool) -> Laid<'_> {
        let along = match corner.on {
            On::One(normal) if !whole => Some(normal),
            _ => None,
        };
        Laid { corner, along }
    }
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
        let (at, phase) = lines_on_whole(drawing, frame, commons, &at)?;
        let corners = corners(drawing, frame, commons, &at, phase)?;
        let reach = frame.reach();
        let laid = laid(&corners, reach).or_else(|| one_by_one(&corners, reach))?;
        let whole = laid.iter().filter(|l| l.along.is_none());
        let whole: Vec<(usize, V2)> = whole.map(|l| (l.corner.point, l.corner.to)).collect();
        Some(Whole {
            at,
            every: whole.len() == corners.len(),
            corners: whole,
        })
    }
}

/// The `corners` on whole centimetres, and those that lie on none on their
/// lines, where one place has all of them within `reach`.
fn laid(corners: &[Corner], reach: f64) -> Option<Vec<Laid<'_>>> {
    work::tick(3 * corners.len());
    let near = |c: &Corner| c.on == On::Both || c.off <= MM_ALIGNED;
    if corners.iter().all(near) {
        let all: Vec<Laid> = corners.iter().map(|c| Laid::of(c, true)).collect();
        if Placed::of(&all, reach).is_some() {
            return Some(all);
        }
    }
    // An arc and a wall at an angle end anywhere, and so does a joint: the
    // others say it, and at least two of them.
    let framed = || corners.iter().filter(|c| c.on != On::None);
    if framed().filter(|c| c.on == On::Both).count() < 2 {
        return None;
    }
    let most: Vec<Laid> = framed().map(|c| Laid::of(c, near(c))).collect();
    if Placed::of(&most, reach).is_some() {
        return Some(most);
    }
    let mut sure: Vec<Laid> = framed().map(|c| Laid::of(c, false)).collect();
    let placed = Placed::of(&sure, reach)?;
    for l in &mut sure {
        *l = Laid::of(l.corner, placed.off(l.corner).len() <= reach);
    }
    Some(sure)
}

/// The same for outlines turned and stored one after the other: each has a place
/// of its own, and two of them are up to twice the reach apart. So a place
/// between the two has the corners of both within twice the reach.
fn one_by_one(corners: &[Corner], reach: f64) -> Option<Vec<Laid<'_>>> {
    if corners.first()?.ring == corners.last()?.ring {
        return None;
    }
    let mut left: Vec<Vec<Laid>> = (corners.chunk_by(|a, b| a.ring == b.ring))
        .map(|outline| laid(outline, reach))
        .collect::<Option<_>>()?;
    let mut done = vec![left.pop()?];
    while !left.is_empty() {
        let beside = |next: &Vec<Laid>| {
            (done.iter()).any(|d| Placed::of(&[&d[..], next].concat(), 2.0 * reach).is_some())
        };
        let k = left.iter().position(beside)?;
        done.push(left.swap_remove(k));
    }
    Some(done.concat())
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
            ring: drawing.ring[b],
            drawn,
            to: normals[0] * to[0] + normals[1] * to[1],
            on: match said {
                [Some(_), Some(_)] => On::Both,
                [Some(_), None] => On::One(normals[0]),
                [None, Some(_)] => On::One(normals[1]),
                [None, None] => On::None,
            },
            off: off[0].max(off[1]),
        });
    }
    Some(out)
}

/// A drawn outline laid on the one on whole centimetres: turned about the
/// middle between two corners, then moved.
#[derive(Debug, Clone, Copy)]
struct Placed {
    about: V2,
    turn: f64,
    by: V2,
}

/// The most corners the place of an outline is sought by: it is held by four.
const HELD_BY: usize = 32;
/// Each part of a range that is left, of the one before; 40 of them leave a
/// thousand-millionth of it, far less than a nanometre at a corner.
const GOLDEN: f64 = 0.618_033_988_749_894_9;
const NARROWED: usize = 40;

impl Placed {
    /// How far the corner lies off its whole centimetre as placed.
    fn off(&self, c: &Corner) -> V2 {
        self.turned(c) - self.by
    }

    /// The same without the move.
    fn turned(&self, c: &Corner) -> V2 {
        let (s, k) = self.turn.sin_cos();
        let v = c.drawn - self.about;
        v * k - v.left() * s - (c.to - self.about)
    }

    /// How far it lies off where it is laid: its whole centimetre or its line.
    fn miss(&self, l: &Laid) -> f64 {
        let off = self.off(l.corner);
        l.along.map_or(off.len(), |normal| off.dot(normal).abs())
    }

    /// A place that has every one of `corners` within `reach` of where it is
    /// laid, if there is one. It is sought for a few of them, to which the
    /// farthest is added while it lies out of reach: where those few have no
    /// place all have none.
    fn of(corners: &[Laid], reach: f64) -> Option<Placed> {
        work::tick(3 * corners.len());
        let whole = || corners.iter().filter(|l| l.along.is_none());
        let far = |from: V2| {
            let by = |l: &&Laid| (l.corner.to - from).len();
            whole().max_by(|a, b| by(a).total_cmp(&by(b))).copied()
        };
        let one = far(whole().next()?.corner.to)?;
        let other = far(one.corner.to)?;
        let across = other.corner.to - one.corner.to;
        let about = (one.corner.to + other.corner.to) * 0.5;
        // Both are in reach only where the turn is that of the wall between
        // them to twice the reach over its length.
        let (middle, half) = match across.len() {
            0.0 => (0.0, 0.0),
            len => {
                let drawn = other.corner.drawn - one.corner.drawn;
                let turn = across.cross(drawn).atan2(across.dot(drawn));
                (turn, (2.0 * reach / len).min(1.0) * 1.1)
            }
        };
        let mut held = vec![one, other];
        while held.len() <= HELD_BY {
            let at = |turn: f64| Placed::moved(&held, about, turn);
            let (placed, off) = least(at, middle - half, middle + half);
            if off > reach {
                return None;
            }
            work::tick(corners.len());
            let by = |l: &&Laid| placed.miss(l);
            let worst = corners.iter().max_by(|a, b| by(a).total_cmp(&by(b)))?;
            if by(&worst) <= reach {
                return Some(placed);
            }
            held.push(*worst);
        }
        None
    }

    /// The place turned by `turn` with the least distance of the farthest of
    /// `held`, and that distance.
    fn moved(held: &[Laid], about: V2, turn: f64) -> (Placed, f64) {
        let by = V2::new(0.0, 0.0);
        let mut placed = Placed { about, turn, by };
        let off: Vec<V2> = held.iter().map(|l| placed.turned(l.corner)).collect();
        let (by, r) = match held.iter().find_map(|l| l.along) {
            Some(normal) => between(held, &off, normal),
            None => around(&off),
        };
        placed.by = by;
        (placed, r)
    }
}

/// The least of `f` between `from` and `to`, where it falls to one place and
/// rises from there, as the farthest of some distances does.
fn least<T: Copy>(f: impl Fn(f64) -> (T, f64), mut from: f64, mut to: f64) -> (T, f64) {
    let low = |from: f64, to: f64| to - (to - from) * GOLDEN;
    let high = |from: f64, to: f64| from + (to - from) * GOLDEN;
    let (mut x, mut y) = (low(from, to), high(from, to));
    let (mut a, mut b) = (f(x), f(y));
    for _ in 0..NARROWED {
        if a.1 <= b.1 {
            (to, y, b) = (y, x, a);
            x = low(from, to);
            a = f(x);
        } else {
            (from, x, a) = (x, y, b);
            y = high(from, to);
            b = f(y);
        }
    }
    if a.1 <= b.1 { a } else { b }
}

/// The place nearest to all of `held`, whose corners lie at `off`: to a
/// corner at its whole centimetre itself, to another across its line. All
/// lines run along `normal` or square to it.
fn between(held: &[Laid], off: &[V2], normal: V2) -> (V2, f64) {
    let square = normal.left();
    // Each by where it lies in the two directions that count for it.
    let sides: Vec<[Option<f64>; 2]> = (held.iter().zip(off))
        .map(|(l, p)| {
            [normal, square].map(|n| {
                let counts = l.along.is_none_or(|along| along.dot(n).abs() > 0.5);
                counts.then(|| p.dot(n))
            })
        })
        .collect();
    let first = || sides.iter().filter_map(|s| s[0]);
    let from = first().fold(f64::INFINITY, f64::min);
    let to = first().fold(f64::NEG_INFINITY, f64::max);
    let across = |x: f64| {
        work::tick(sides.len() * sides.len() / 2);
        // Where `x` is given, each is off by the root of `a + (y - b)²`; the
        // farthest of all is least where that of some two of them is.
        let given = |s: &[Option<f64>; 2]| {
            let a = s[0].map_or(0.0, |v| (v - x) * (v - x));
            (a, s[1])
        };
        // One that lies on a line along `normal` says nothing of `y`.
        let mut best = (0.0, f64::NEG_INFINITY);
        let mut any = 0.0_f64;
        for (i, s) in sides.iter().enumerate() {
            let (a, b) = given(s);
            let Some(b) = b else {
                any = any.max(a);
                continue;
            };
            let mut try_one = |y: f64, off: f64| {
                if off > best.1 {
                    best = (y, off);
                }
            };
            try_one(b, a);
            for (c, d) in sides[..i].iter().map(given) {
                let Some(d) = d else { continue };
                let y = (b + d + (a - c) / (b - d)) / 2.0;
                if y > b.min(d) && y < b.max(d) {
                    try_one(y, a + (y - b) * (y - b));
                }
            }
        }
        (V2::new(x, best.0), best.1.max(any).sqrt())
    };
    let (at, r) = least(across, from, to);
    (normal * at.x + square * at.y, r)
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
