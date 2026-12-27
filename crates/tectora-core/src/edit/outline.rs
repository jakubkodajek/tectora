//! A building's outline given anew (MCP `set_outline`): which of its old
//! walls each new wall is (`INP-007`).

use crate::geom::{Point2, signed_area};
use crate::model::{EdgeDef, RoofPart};

/// Corners this near are one, m: a corner written to millimetres.
const SAME_CORNER: f64 = 1e-3;
/// Walls this far apart lie along one line, m: corners written to centimetres.
const SAME_LINE: f64 = 0.01;
/// Cosine of the turn up to which two walls run one way (2.5 degrees).
const PARALLEL: f64 = 0.999;
/// Cosine of the turn a wall may take when one of its corners is moved.
const ONE_WAY: f64 = 0.5;

type Wall = (Point2, Point2);

/// How a new wall may be an old one, the surest first.
#[derive(Clone, Copy)]
enum Same {
    /// Between the same two corners, either way round.
    Corners,
    /// Along the same line the same way.
    Line,
    /// From the same first corner, or to the same last one, one way.
    Start,
    End,
    /// Moved: the same way, elsewhere.
    Moved,
}

/// Gives each wall of `new`, which took its definitions by their number, the
/// definition of the wall of `old` it is: the one between the same two
/// corners, else the one it lies along by the longest piece, else the one
/// with one of its corners, else the nearest that runs the same way (and so
/// lies on the same side of the building). An old wall is one new wall, so of
/// a wall cut in two the longer piece keeps the roof. A wall that is no old
/// one takes `fresh`, or in an outline of as many walls the old one after the
/// wall before it. Neither the first corner nor the way round the outline is
/// given changes any of this. An outline without a wall of the old one, a
/// house turned, keeps its definitions by number.
pub fn keep_walls(old: &RoofPart, new: &mut RoofPart, fresh: &EdgeDef) {
    // The way round the outline was drawn before.
    let turned = signed_area(&old.outline()) * signed_area(&new.outline()) < 0.0;
    let mut was = walls(old);
    if turned {
        for w in &mut was {
            *w = (w.1, w.0);
        }
    }
    let now = walls(new);
    let (n, m) = (now.len(), was.len());
    crate::work::tick(5 * n * m);
    let mut from: Vec<Option<usize>> = vec![None; n];
    let mut used = vec![false; m];
    for how in [
        Same::Corners,
        Same::Line,
        Same::Start,
        Same::End,
        Same::Moved,
    ] {
        // Every pair that is the same wall this way, the best first; of two
        // as good the one nearer the old wall's start.
        let mut pairs: Vec<(f64, f64, usize, usize)> = Vec::new();
        for (k, w) in now.iter().enumerate().filter(|(k, _)| from[*k].is_none()) {
            for (j, o) in was.iter().enumerate().filter(|(j, _)| !used[*j]) {
                if let Some(worse) = apart(how, o, w) {
                    pairs.push((worse, o.0.distance(w.0), k, j));
                }
            }
        }
        // Rounded: figures that are equal but for the last bit are.
        let mm = |v: f64| (v * 1000.0).round();
        pairs.sort_by(|a, b| {
            (mm(a.0).total_cmp(&mm(b.0)))
                .then(mm(a.1).total_cmp(&mm(b.1)))
                .then((a.3, a.2).cmp(&(b.3, b.2)))
        });
        for (_, _, k, j) in pairs {
            if from[k].is_none() && !used[j] {
                from[k] = Some(j);
                used[j] = true;
            }
        }
    }
    if from.iter().all(Option::is_none) {
        return;
    }
    if n == m {
        // The walls left over follow the one before them.
        let first = from.iter().position(Option::is_some).unwrap_or(0);
        for i in 1..n {
            let (k, before) = ((first + i) % n, (first + i - 1) % n);
            if from[k].is_some() {
                continue;
            }
            let j = from[before].map(|j| (j + if turned { m - 1 } else { 1 }) % m);
            if let Some(j) = j.filter(|j| !used[*j]) {
                from[k] = Some(j);
                used[j] = true;
            }
        }
    }
    for (k, kept) in from.iter().enumerate() {
        let e = kept.map_or(fresh, |j| &old.edges[j]);
        new.edges[k] = EdgeDef {
            start: new.edges[k].start,
            direction_rad: None,
            ..e.clone()
        };
    }
}

/// How far the new wall `w` is from being the old wall `o` in the way `how`,
/// less being better; `None` where it is not.
fn apart(how: Same, o: &Wall, w: &Wall) -> Option<f64> {
    let near = |a: Point2, b: Point2| a.distance(b) <= SAME_CORNER;
    let (long, wide) = (o.0.distance(o.1), w.0.distance(w.1));
    if !(long > 2.0 * SAME_CORNER && wide > 2.0 * SAME_CORNER) {
        return None;
    }
    let u = [(o.1.x - o.0.x) / long, (o.1.y - o.0.y) / long];
    // Along the old wall from its start, and to its left.
    let at = |p: Point2| {
        let (x, y) = (p.x - o.0.x, p.y - o.0.y);
        (x * u[0] + y * u[1], y * u[0] - x * u[1])
    };
    let ((s, off_s), (e, off_e)) = (at(w.0), at(w.1));
    let way = (e - s) / wide;
    match how {
        Same::Corners => {
            let same = near(o.0, w.0) && near(o.1, w.1);
            (same || (near(o.0, w.1) && near(o.1, w.0))).then_some(0.0)
        }
        Same::Line => {
            let shared = e.min(long) - s.max(0.0);
            let on = off_s.abs() <= SAME_LINE && off_e.abs() <= SAME_LINE;
            (on && way > PARALLEL && shared > 2.0 * SAME_CORNER).then_some(-shared)
        }
        Same::Start => (near(o.0, w.0) && way > ONE_WAY).then_some(0.0),
        Same::End => (near(o.1, w.1) && way > ONE_WAY).then_some(0.0),
        Same::Moved => (way > PARALLEL).then_some(((off_s + off_e) / 2.0).abs()),
    }
}

fn walls(part: &RoofPart) -> Vec<Wall> {
    let p = part.outline();
    (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).collect()
}
