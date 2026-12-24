//! What a dormer takes along (`INP-005`): the chimneys, windows and openings
//! on its own roof stay where they are on the dormer when it is moved,
//! turned or copied, whichever edit did it. Without this the dormer's own
//! chimney would stand in its way.

use super::round_to;
use super::transform::{ItemKind, ItemRef, item_centre};
use crate::check::same_place::Places;
use crate::geom::Point2;
use crate::model::{Dormer, Project};

/// By how much the rounding of its corners to millimetres, before and after,
/// changes the distance of two of them, m: 0.71 mm for each.
const FIT: f64 = 3e-3;

fn corners(d: &Dormer) -> Vec<Point2> {
    d.edges.iter().map(|e| e.start).chain([d.end]).collect()
}

/// The way a dormer went: `from` came to `to`, turned by the angle of `cos`
/// and `sin`. Read off the dormer as it stood and as it stands, not off the
/// edit, so that what it carries keeps its place on it however often it is
/// moved.
struct Motion {
    from: Point2,
    to: Point2,
    cos: f64,
    sin: f64,
}

impl Motion {
    /// `None` when `new` stands where `old` stood or is of another shape.
    fn new(old: &Dormer, new: &Dormer) -> Option<Motion> {
        let (a, b) = (corners(old), corners(new));
        if a.len() != b.len() || a == b {
            return None;
        }
        let (from, to) = (*a.first()?, *b.first()?);
        let along = |d: &Dormer, s: Point2| (d.end.x - s.x, d.end.y - s.y);
        let ((ax, ay), (bx, by)) = (along(old, from), along(new, to));
        let (long, both) = (ax.hypot(ay), ax.hypot(ay) * bx.hypot(by));
        if both.is_nan() || both <= 0.0 {
            return None;
        }
        let motion = Motion {
            from,
            to,
            cos: (ax * bx + ay * by) / both,
            sin: (ax * by - ay * bx) / both,
        };
        // Farther out than the front is wide its rounding turns a corner by
        // more.
        let fits = |p: Point2, q: Point2| {
            motion.apply(p).distance(q) <= FIT * (p.distance(from) / long).max(1.0)
        };
        a.iter()
            .zip(&b)
            .all(|(p, q)| fits(*p, *q))
            .then_some(motion)
    }

    /// Rounded to nanometres: to millimetres it would drift off the dormer
    /// by many small edits.
    fn apply(&self, p: Point2) -> Point2 {
        let (x, y) = (p.x - self.from.x, p.y - self.from.y);
        Point2::new(
            round_to(self.to.x + x * self.cos - y * self.sin, 9),
            round_to(self.to.y + x * self.sin + y * self.cos, 9),
        )
    }

    /// Object `it` of `p` where the motion takes it, or a copy of it there;
    /// the top of a chimney raised by `rise`.
    fn take(&self, p: &mut Project, it: ItemRef, copy: bool, rise: f64) -> ItemRef {
        let i = it.index;
        let index = match it.kind {
            ItemKind::Chimney => put(&mut p.chimneys, i, copy, |c| {
                c.corners.iter_mut().for_each(|q| *q = self.apply(*q));
                c.height = round_to(c.height + rise, 3);
            }),
            ItemKind::RoofOpening => put(&mut p.roof_openings, i, copy, |c| {
                c.corners.iter_mut().for_each(|q| *q = self.apply(*q));
            }),
            ItemKind::Window => put(&mut p.windows, i, copy, |w| {
                let q = self.apply(Point2::new(w.x, w.y));
                (w.x, w.y) = (q.x, q.y);
            }),
            // Nothing else lies on a dormer (`Places::on_dormer`).
            _ => i,
        };
        ItemRef { index, ..it }
    }
}

fn put<T: Clone>(all: &mut Vec<T>, i: usize, copy: bool, change: impl Fn(&mut T)) -> usize {
    let at = if copy {
        all.push(all[i].clone());
        all.len() - 1
    } else {
        i
    };
    change(&mut all[at]);
    at
}

/// Whether `p` has anything a dormer could carry.
pub fn has_objects(p: &Project) -> bool {
    !(p.chimneys.is_empty() && p.windows.is_empty() && p.roof_openings.is_empty())
}

/// Completes the edit from `before` to `after` that moved, turned or copied
/// dormers: `dormers` pairs each one's number before with its number after.
/// What lies on the own roof of a dormer (as the overlap rule tells it) and
/// is not `listed`, which the edit moved itself, stands on the dormer after
/// the edit as it did before; a copied dormer (another number) gets copies.
/// The tops of its chimneys rise with the dormer's eave. Returns the objects
/// moved and made, by their numbers after. Calculates the roof with each
/// dormer: an entry point runs it inside the work bound.
pub fn carry(
    before: &Project,
    after: &mut Project,
    dormers: &[(usize, usize)],
    listed: &[ItemRef],
) -> Vec<ItemRef> {
    if !has_objects(before) {
        return Vec::new();
    }
    let places = Places::new(before, crate::calc::current_engine());
    let mut out: Vec<ItemRef> = Vec::new();
    for &(from, to) in dormers {
        let (Some(old), Some(new)) = (before.dormers.get(from), after.dormers.get(to)) else {
            continue;
        };
        let Some(motion) = Motion::new(old, new) else {
            continue;
        };
        let eave = |d: &Dormer| d.edges.first().map_or(0.0, |e| e.eave_height);
        let rise = eave(new) - eave(old);
        let copy = from != to;
        let own: Vec<ItemRef> = (places.on_dormer(from).into_iter())
            .filter(|it| !listed.contains(it) && item_centre(after, *it).is_some())
            // On two dormers that share a place it goes with the first.
            .filter(|it| copy || !out.contains(it))
            .collect();
        for it in own {
            out.push(motion.take(after, it, copy, rise));
        }
    }
    out
}
