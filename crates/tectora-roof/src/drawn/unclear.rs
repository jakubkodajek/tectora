//! What a rounded drawing does not say (`docs/spec/model.md`, MODEL-026):
//! two walls so near one line that they may be meant on one or with a step
//! between them.
//!
//! Rounding spreads the corners of one line by up to `√2` steps of the grid.
//! How a frame lies is known only from its rounded walls, and a turn of it by
//! a milliradian moves two walls 10 m apart by a whole step of a centimetre
//! drawing. So both readings are weighed over every direction the walls of
//! the frame allow: in each, what the spread of a run leaves of `√2·g` is how
//! many ways its line has to lie there, and the product over the runs how
//! well the walls fit that direction.

use std::f64::consts::SQRT_2;

use super::{Common, Doubt, Drawing, Frame, Rounding, Run, two_as_drawn};
use crate::predicates::{CM_SPREAD, DRAWN_EPS, LEAST_LEFT, UNCLEAR};
use crate::work;

/// The directions looked at over the range the walls allow.
const TURNS: usize = 64;
/// Halvings of a range of milliradians: over the length of a building less
/// than a nanometre is left.
const HALVINGS: usize = 40;

/// Where the `lines` of `frame` may be meant otherwise: two runs of a line
/// that could as well be a step, and two lines kept apart that could as well
/// be one.
pub(super) fn doubts(drawing: &Drawing, frame: &Frame, lines: &[Common]) -> Vec<Doubt> {
    let as_rounded = frame.perhaps.map(|(rounding, step)| Frame {
        walls: frame.walls.clone(),
        grids: frame.grids.clone(),
        stray: frame.stray.clone(),
        rounding,
        step,
        ..*frame
    });
    let frame = as_rounded.as_ref().unwrap_or(frame);
    if frame.rounding == Rounding::Exact {
        return Vec::new();
    }
    let directions = Directions::of(drawing, frame, lines);
    let doubt = |a: &Run, b: &Run, joined: bool| Doubt {
        walls: [a.walls[0].min(b.walls[0]), a.walls[0].max(b.walls[0])].map(|w| drawing.wall(w)),
        gap: b.at - a.at,
        joined,
    };
    // A centimetre drawing says steps of two of its own or one line; a finer
    // one a step from `DRAWN_EPS` on.
    let readings = |a: &Run, b: &Run| match frame.rounding {
        Rounding::Centimetre => (0.0, (b.at - a.at).max(2.0 * frame.step)),
        _ if b.at - a.at < DRAWN_EPS => (b.at - a.at, DRAWN_EPS),
        _ => (DRAWN_EPS, b.at - a.at),
    };
    let mut out = Vec::new();
    for c in lines {
        let Some([a, b]) = c.outermost().filter(|_| c.runs.len() > 1) else {
            continue;
        };
        let (line, step) = readings(a, b);
        let sides = match frame.rounding {
            Rounding::Centimetre => c.either_side(),
            _ => vec![(vec![a], vec![b])],
        };
        let mut may_be = sides.iter();
        if may_be.any(|s| directions.may_be(drawing, frame, c.axis, s, step, line)) {
            out.push(doubt(a, b, true));
        }
    }
    let far = DRAWN_EPS + 2.0 * CM_SPREAD;
    for (k, a) in lines.iter().enumerate() {
        for b in lines[k + 1..].iter().take_while(|b| b.axis == a.axis) {
            if b.at - a.at > far {
                break;
            }
            let (Some([_, v]), Some([w, _])) = (a.outermost(), b.outermost()) else {
                continue;
            };
            let (line, step) = readings(v, w);
            if directions.may_be(drawing, frame, a.axis, &(vec![v], vec![w]), line, step)
                && !two_as_drawn(drawing, frame, a, b)
            {
                out.push(doubt(v, w, false));
            }
        }
    }
    out
}

/// The runs of a line on the two sides of a step there may be in it.
pub(super) type Sides<'a> = (Vec<&'a Run>, Vec<&'a Run>);

/// A corner across a line and along it.
type Corner = (f64, f64);

/// The directions the walls of a frame may be meant along, as turns away
/// from the frame's own, radians, each with how well the walls fit it: the
/// logarithm of the product of what their spread leaves.
struct Directions {
    fit: Vec<(f64, f64)>,
}

impl Directions {
    fn of(drawing: &Drawing, frame: &Frame, lines: &[Common]) -> Self {
        let runs: Vec<(Vec<Corner>, f64)> = (lines.iter())
            .flat_map(|c| c.runs.iter().map(move |r| (c, r)))
            .map(|(c, r)| (drawing.corners(&r.walls, frame.u, c.axis), wide(frame, r)))
            .filter(|(c, wide)| spread(c, 0.0) < *wide)
            .collect();
        let count = runs.iter().map(|(c, _)| c.len()).sum::<usize>();
        work::tick(count * (TURNS + 2 * HALVINGS));
        let fits = |t: f64| runs.iter().all(|(c, wide)| spread(c, t) < *wide);
        // The runs allow one range of directions, the frame's own in it.
        let edge = |mut out: f64| {
            let mut within = 0.0;
            for _ in 0..HALVINGS {
                let middle = f64::midpoint(within, out);
                if fits(middle) {
                    within = middle;
                } else {
                    out = middle;
                }
            }
            within
        };
        let (from, to) = (edge(-1.0), edge(1.0));
        let fit = (0..TURNS)
            .map(|k| from + (to - from) * (k as f64 + 0.5) / TURNS as f64)
            .map(|t| {
                let left = |(c, wide): &(Vec<Corner>, f64)| (wide - spread(c, t)).ln();
                (t, runs.iter().map(left).sum())
            })
            .collect();
        Directions { fit }
    }

    /// Whether the runs on the two `sides`, along the direction `axis` of
    /// `frame`, may be meant `otherwise` apart, though they are taken to be
    /// `taken` apart: all directions together say more than [`UNCLEAR`] times
    /// as much for it, or nothing for what is taken.
    fn may_be(
        &self,
        drawing: &Drawing,
        frame: &Frame,
        axis: usize,
        (near, far): &Sides,
        otherwise: f64,
        taken: f64,
    ) -> bool {
        let runs: Vec<(Vec<Corner>, bool)> = (near.iter().map(|r| (r, false)))
            .chain(far.iter().map(|r| (r, true)))
            .map(|(r, far)| (drawing.corners(&r.walls, frame.u, axis), far))
            .collect();
        let count = runs.iter().map(|(c, _)| c.len()).sum::<usize>();
        work::tick(2 * TURNS * count);
        // Where they are drawn wider than that, they are as wide as drawn.
        let rounded = near.iter().chain(far).map(|r| wide(frame, r));
        let drawn = runs.iter().map(|(c, _)| spread(c, 0.0));
        let wide = rounded.chain(drawn).fold(0.0, f64::max) * (1.0 + LEAST_LEFT);
        let best = (self.fit.iter()).fold(f64::MIN, |m, &(_, fit)| m.max(fit));
        let mut sums = [0.0, 0.0];
        for &(t, fit) in &self.fit {
            let ends: Vec<(f64, f64)> = runs.iter().map(|(c, _)| ends(c, t)).collect();
            let alone: f64 = (ends.iter())
                .map(|(least, most)| (wide - (most - least)).max(wide * LEAST_LEFT) / wide)
                .product();
            for (sum, by) in sums.iter_mut().zip([otherwise, taken]) {
                let all = (ends.iter().zip(&runs)).fold(NONE, |all, (&(least, most), (_, far))| {
                    let by = if *far { by } else { 0.0 };
                    (all.0.min(least - by), all.1.max(most - by))
                });
                *sum += (fit - best).exp() * (wide - (all.1 - all.0)).max(0.0) / alone;
            }
        }
        let [otherwise, taken] = sums;
        otherwise > UNCLEAR * taken || taken <= 0.0
    }
}

/// How far the corners of `run` are spread across its line at the most: by
/// rounding them, and by moving one of them on from where it was rounded to.
fn wide(frame: &Frame, run: &Run) -> f64 {
    let stray = frame.stray.iter().filter(|(w, _)| run.walls.contains(w));
    SQRT_2 * frame.step + stray.map(|&(_, by)| by).fold(0.0, f64::max)
}

/// How far `corners` are spread across their line in a direction turned by
/// `t` from the frame's.
fn spread(corners: &[Corner], t: f64) -> f64 {
    let (least, most) = ends(corners, t);
    most - least
}

/// No corner yet.
const NONE: (f64, f64) = (f64::INFINITY, f64::NEG_INFINITY);

/// Where `corners` lie across their line in a direction turned by `t` from the
/// frame's, at the least and at the most.
fn ends(corners: &[Corner], t: f64) -> (f64, f64) {
    let across = corners.iter().map(|(across, along)| across - t * along);
    across.fold(NONE, |(least, most), at| (least.min(at), most.max(at)))
}
