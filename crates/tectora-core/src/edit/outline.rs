//! A building's outline given anew (MCP `set_outline`): which of its old
//! walls each new wall is (`INP-007`).

use crate::geom::Point2;
use crate::model::{EdgeDef, RoofPart};

/// Corners this near are one, m: a corner written to millimetres.
const SAME_CORNER: f64 = 1e-3;

/// Gives each wall of `new`, which took its definitions by their number, the
/// definition of the wall of `old` between the same two corners, whichever
/// way round and from whichever corner the outline is given. A wall with one
/// corner moved is the old one that starts or ends at its other corner; one
/// that is no old wall takes `fresh`, or in an outline of as many walls the
/// next old one round. An outline without a wall of the old one keeps its
/// definitions by number.
pub fn keep_walls(old: &RoofPart, new: &mut RoofPart, fresh: &EdgeDef) {
    let (was, now) = (walls(old), walls(new));
    let (n, m) = (now.len(), was.len());
    let near = |a: Point2, b: Point2| a.distance(b) <= SAME_CORNER;
    let long = |w: &(Point2, Point2)| w.0.distance(w.1) > 2.0 * SAME_CORNER;
    crate::work::tick(3 * n * m);
    let mut from: Vec<Option<usize>> = vec![None; n];
    let mut used = vec![false; m];
    // The way round the outline was drawn before, if it is told by a wall.
    let mut turned = false;
    for (k, w) in now.iter().enumerate().filter(|(_, w)| long(w)) {
        let same = |o: &(Point2, Point2)| near(o.0, w.0) && near(o.1, w.1);
        let back = |o: &(Point2, Point2)| near(o.0, w.1) && near(o.1, w.0);
        let j = (0..m).find(|&j| !used[j] && long(&was[j]) && (same(&was[j]) || back(&was[j])));
        if let Some(j) = j {
            turned |= back(&was[j]);
            used[j] = true;
            from[k] = Some(j);
        }
    }
    let Some(first) = from.iter().position(Option::is_some) else {
        return;
    };
    // One corner moved: the wall starts, or ends, where the old one did.
    let ends = |o: &(Point2, Point2)| if turned { (o.1, o.0) } else { *o };
    for at_start in [true, false] {
        for (k, w) in now.iter().enumerate() {
            if from[k].is_some() || !long(w) {
                continue;
            }
            let at = |w: (Point2, Point2)| if at_start { w.0 } else { w.1 };
            let j = (0..m).find(|&j| !used[j] && long(&was[j]) && near(at(ends(&was[j])), at(*w)));
            if let Some(j) = j {
                used[j] = true;
                from[k] = Some(j);
            }
        }
    }
    let base = from[first].unwrap_or(0);
    for (k, kept) in from.iter().enumerate() {
        let next = |by: usize| {
            if turned {
                (base + m - by % m) % m
            } else {
                (base + by) % m
            }
        };
        let j = kept.or_else(|| {
            let j = next((k + n - first) % n);
            (n == m && !std::mem::replace(&mut used[j], true)).then_some(j)
        });
        let e = j.map_or(fresh, |j| &old.edges[j]);
        new.edges[k] = EdgeDef {
            start: new.edges[k].start,
            direction_rad: None,
            ..e.clone()
        };
    }
}

fn walls(part: &RoofPart) -> Vec<(Point2, Point2)> {
    let p = part.outline();
    (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).collect()
}
