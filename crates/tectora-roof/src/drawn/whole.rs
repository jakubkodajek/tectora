//! The whole centimetres a turned drawing was drawn on (`docs/spec/model.md`,
//! MODEL-026).
//!
//! Turning a drawing and storing it to a grid moves each corner by half a step
//! at the most in each direction of the grid, and nothing else moves one. So
//! the corners go back to whole centimetres where some turn and move of an
//! outline on them has every corner that near its own ([`Placed`]).

use super::{Common, Drawing, Frame, Rounding, Stored, normal};
use std::f64::consts::SQRT_2;

use crate::predicates::{MEANT_STEP, MM_ALIGNED, V2, meet};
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
        let laid = (frame.stored().into_iter())
            .find_map(|to| laid(&corners, to).or_else(|| one_by_one(&corners, to)))?;
        let whole = laid.iter().filter(|l| l.along.is_none());
        let mut whole: Vec<(usize, V2)> = whole.map(|l| (l.corner.point, l.corner.to)).collect();
        let every = whole.len() == corners.len();
        if !every {
            let mut placed = vec![false; drawing.points.len()];
            whole.iter().for_each(|&(point, _)| placed[point] = true);
            let free = corners.iter().filter(|c| !placed[c.point]);
            let onto =
                free.filter_map(|c| Some((c.point, on_a_wall(drawing, frame, commons, &at, c)?)));
            whole.extend(onto.collect::<Vec<_>>());
        }
        Some(Whole {
            at,
            every,
            corners: whole,
        })
    }
}

/// Where the corner `c` of two walls at an angle, or of one, stands on another
/// wall of its outline: as near its line as storing leaves what is on it. It is on
/// it then, as far along it as drawn or where its own line crosses it.
fn on_a_wall(
    drawing: &Drawing,
    frame: &Frame,
    commons: &[Common],
    at: &[f64],
    c: &Corner,
) -> Option<V2> {
    work::tick(commons.len());
    let on = |common: &Common, at: f64| -> Option<V2> {
        let across = normal(frame.u, common.axis);
        let own = match c.on {
            On::One(n) if n.dot(across).abs() > 0.5 => return None,
            On::One(n) => n * (c.to - c.drawn).dot(n),
            _ => V2::new(0.0, 0.0),
        };
        let off = at - c.drawn.dot(across);
        if off.abs() > MM_ALIGNED {
            return None;
        }
        work::tick(common.walls.len());
        let stands = |&&w: &&usize| {
            let [a, b] = drawing.ends(w, across.left());
            let s = c.drawn.dot(across.left());
            drawing.ring[w] == c.ring && s > a.min(b) + MM_ALIGNED && s < a.max(b) - MM_ALIGNED
        };
        (common.walls.iter().find(stands)).map(|_| c.drawn + across * off + own)
    };
    commons
        .iter()
        .zip(at)
        .find_map(|(common, &at)| on(common, at))
}

/// The `corners` on whole centimetres, and those that lie on none on their
/// lines, where one place has all of them as near as they are `stored`.
fn laid(corners: &[Corner], stored: Stored) -> Option<Vec<Laid<'_>>> {
    work::tick(3 * corners.len());
    let near = |c: &Corner| c.on == On::Both || c.off <= MM_ALIGNED;
    if corners.iter().all(near) {
        let all: Vec<Laid> = corners.iter().map(|c| Laid::of(c, true)).collect();
        if Placed::of(&all, stored).is_some() {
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
    if Placed::of(&most, stored).is_some() {
        return Some(most);
    }
    let mut sure: Vec<Laid> = framed().map(|c| Laid::of(c, false)).collect();
    let placed = Placed::of(&sure, stored)?;
    for l in &mut sure {
        *l = Laid::of(
            l.corner,
            placed.size(&Laid::of(l.corner, true), stored) <= 1.0,
        );
    }
    Some(sure)
}

/// The same for outlines turned and stored one after the other: each has a place
/// of its own, and two of them are up to a step apart in each direction of the
/// grid. So a place between the two has the corners of both within a step.
fn one_by_one(corners: &[Corner], stored: Stored) -> Option<Vec<Laid<'_>>> {
    if corners.first()?.ring == corners.last()?.ring {
        return None;
    }
    let mut left: Vec<Vec<Laid>> = (corners.chunk_by(|a, b| a.ring == b.ring))
        .map(|outline| laid(outline, stored))
        .collect::<Option<_>>()?;
    let twice = Stored {
        half: 2.0 * stored.half,
        ..stored
    };
    // Those on the lattice; from `asked` on none was asked for the ones left, so
    // each two are asked for once.
    let mut done = vec![left.pop()?];
    let mut asked = 0;
    while !left.is_empty() {
        let last = done.get(asked)?.clone();
        asked += 1;
        let beside =
            |next: &mut Vec<Laid>| Placed::of(&[&last[..], next].concat(), twice).is_some();
        done.extend(left.extract_if(.., beside));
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
        self.back(c.drawn - self.about) - (c.to - self.about)
    }

    /// `v` of the drawing as it runs beside the whole centimetres.
    fn back(&self, v: V2) -> V2 {
        let (s, k) = self.turn.sin_cos();
        v * k - v.left() * s
    }

    /// How the drawing was `stored`, beside the whole centimetres: the grid turns
    /// back with the corners. Left as it is, its squares stand askew to them by
    /// the turn, and one on the edge is nanometres outside.
    fn beside(&self, stored: Stored) -> Stored {
        Stored {
            u: self.back(stored.u),
            ..stored
        }
    }

    /// How far the corner lies off where it is laid, as a part of how far it may
    /// as `stored`: off its whole centimetre, or off its line, which the square
    /// round the corner reaches at 1.
    fn size(&self, l: &Laid, stored: Stored) -> f64 {
        let off = self.off(l.corner);
        let stored = self.beside(stored);
        let across = |n: V2| off.dot(n).abs() / (stored.half * stored.width(n));
        let both = || across(stored.u).max(across(stored.u.left()));
        l.along.map_or_else(both, across)
    }

    /// A place that has every one of `corners` as near where it is laid as it
    /// was `stored`, if there is one. It is sought for a few of them, to which the
    /// farthest is added while it lies too far: where those few have no place all
    /// have none.
    fn of(corners: &[Laid], stored: Stored) -> Option<Placed> {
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
        // Both are near only where the turn is that of the wall between them to
        // two diagonals of the square over its length.
        let (middle, half) = match across.len() {
            0.0 => (0.0, 0.0),
            len => {
                let drawn = other.corner.drawn - one.corner.drawn;
                let turn = across.cross(drawn).atan2(across.dot(drawn));
                let reach = 2.0 * SQRT_2 * stored.half;
                (turn, (reach / len).min(1.0) * 1.1)
            }
        };
        // The normals of the lines, all along one or square to it.
        let normal = corners.iter().find_map(|l| l.along);
        let mut held = vec![one, other];
        while held.len() <= HELD_BY {
            let at = |turn: f64| Placed::moved(&held, normal, stored, about, turn);
            // A corner goes no faster than it is far from where it turns about;
            // twice that covers the turn of the square with it.
            let far = |r: f64, l: &Laid| r.max((l.corner.drawn - about).len());
            let slope = 2.0 * held.iter().fold(0.0, far) / stored.half;
            let (placed, size) = least(at, (middle - half, middle + half), slope);
            if size > 1.0 {
                return None;
            }
            work::tick(corners.len());
            let by = |l: &&Laid| placed.size(l, stored);
            let worst = corners.iter().max_by(|a, b| by(a).total_cmp(&by(b)))?;
            if by(&worst) <= 1.0 {
                return Some(placed);
            }
            held.push(*worst);
        }
        None
    }

    /// The place turned by `turn` that has the farthest of `corners` nearest, and
    /// how large the square round it is, as a part of that of `stored`.
    fn moved(
        corners: &[Laid],
        normal: Option<V2>,
        stored: Stored,
        about: V2,
        turn: f64,
    ) -> (Placed, f64) {
        let mut placed = Placed {
            about,
            turn,
            by: V2::new(0.0, 0.0),
        };
        work::tick(corners.len());
        let stored = placed.beside(stored);
        // How far across each of the directions that count the corners lie.
        let normal = normal.unwrap_or(stored.u);
        let ways = [stored.u, stored.u.left(), normal, normal.left()];
        let mut spans = ways.map(|way| Span {
            way,
            from: f64::INFINITY,
            to: f64::NEG_INFINITY,
            width: stored.half * stored.width(way),
        });
        for l in corners {
            let off = placed.turned(l.corner);
            let along = |way: V2| l.along.is_some_and(|n| n.dot(way).abs() > 0.5);
            let counts = match l.along {
                None => [true, true, false, false],
                Some(_) => [false, false, along(ways[2]), along(ways[3])],
            };
            for (span, _) in spans.iter_mut().zip(counts).filter(|(_, c)| *c) {
                let v = off.dot(span.way);
                (span.from, span.to) = (span.from.min(v), span.to.max(v));
            }
        }
        let (by, size) = between(&spans);
        placed.by = by;
        (placed, size)
    }
}

/// How far some corners lie across one direction, and how far they may lie off
/// their place there.
#[derive(Debug, Clone, Copy)]
struct Span {
    way: V2,
    from: f64,
    to: f64,
    width: f64,
}

/// The place nearest to the ends of all `spans`, each as a part of its width, and
/// how near that is. Where only the first two count, square to each other, it is
/// the middle of each. Else the farthest end is a function of planes, and where it
/// is least three of them meet.
fn between(spans: &[Span; 4]) -> (V2, f64) {
    let counts = |s: &Span| s.from <= s.to;
    let [x, y, others @ ..] = spans;
    if counts(x) && counts(y) && !others.iter().any(counts) {
        let middle = |s: &Span| s.way * ((s.from + s.to) / 2.0);
        let size = |s: &Span| (s.to - s.from) / (2.0 * s.width);
        return (middle(x) + middle(y), size(x).max(size(y)));
    }
    let planes: Vec<(V2, f64)> = (spans.iter())
        .filter(|s| counts(s))
        .flat_map(|s| {
            let way = s.way * (1.0 / s.width);
            [(-way, s.to / s.width), (way, -s.from / s.width)]
        })
        .collect();
    let size = |by: V2| {
        let each = planes.iter().map(|(way, at)| way.dot(by) + at);
        each.fold(f64::NEG_INFINITY, f64::max)
    };
    let mut best = (V2::new(0.0, 0.0), f64::INFINITY);
    let n = planes.len();
    work::tick(n * n * n / 6);
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                let ((a, d), (b, e), (c, f)) = (planes[i], planes[j], planes[k]);
                let (v, w) = (b - a, c - a);
                let Some(by) = meet(v, d - e, w, d - f) else {
                    continue;
                };
                let size = size(by);
                if size < best.1 {
                    best = (by, size);
                }
            }
        }
    }
    best
}

/// The least of `f` between `from` and `to`, where it falls to one place and
/// rises from there, as the farthest of some distances does. Where it is over 1
/// everywhere, and changes by no more than `slope`, some value over 1.
fn least<T: Copy>(
    f: impl Fn(f64) -> (T, f64),
    (mut from, mut to): (f64, f64),
    slope: f64,
) -> (T, f64) {
    let low = |from: f64, to: f64| to - (to - from) * GOLDEN;
    let high = |from: f64, to: f64| from + (to - from) * GOLDEN;
    let (mut x, mut y) = (low(from, to), high(from, to));
    let (mut a, mut b) = (f(x), f(y));
    for _ in 0..NARROWED {
        if a.1.min(b.1) - slope * (to - from) > 1.0 {
            break;
        }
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
