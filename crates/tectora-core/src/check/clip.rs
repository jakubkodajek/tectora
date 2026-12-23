//! The plan operations of the checks, counted (`INP-004`).
//!
//! The checks run after the roof is calculated, inside the same work bound,
//! and one call of the clipper cannot be stopped: so every call counts its
//! steps here before it starts, by the corners it is given, and a job over
//! the bound stops before the call it has no steps left for. No check calls
//! the clipper past this module (`every_plan_operation_is_counted`).

use geo::{BooleanOps, MultiPolygon, Polygon};

/// Steps a call of the clipper takes whatever it is given.
const CALL: usize = 64;
/// Steps for a corner given to the clipper: it sorts the sides and sweeps
/// over them, some ten comparisons for each.
const CORNER: usize = 8;

/// Counts one call on `a` and `b` before it starts.
fn count(a: &MultiPolygon<f64>, b: &MultiPolygon<f64>) {
    let corners = |m: &MultiPolygon<f64>| -> usize {
        m.iter()
            .flat_map(|p| std::iter::once(p.exterior()).chain(p.interiors()))
            .map(|r| r.0.len())
            .sum()
    };
    crate::work::tick(CALL + CORNER * (corners(a) + corners(b)));
}

/// The plan `a` and `b` share.
pub(super) fn intersection(a: &MultiPolygon<f64>, b: &MultiPolygon<f64>) -> MultiPolygon<f64> {
    count(a, b);
    a.intersection(b)
}

/// The plan of `a` outside `b`.
pub(super) fn difference(a: &MultiPolygon<f64>, b: &MultiPolygon<f64>) -> MultiPolygon<f64> {
    count(a, b);
    a.difference(b)
}

/// The plan of `a` and `b` together.
pub(super) fn union(a: &MultiPolygon<f64>, b: &MultiPolygon<f64>) -> MultiPolygon<f64> {
    count(a, b);
    a.union(b)
}

/// The plan of all `parts` together, joined two by two, then the pairs two
/// by two and so on: each part is in a logarithm of their number of calls.
/// Added one by one to a growing union they are in as many calls as there
/// are parts after them, and a thousand faces took minutes. Two parts are
/// joined as [`union`] joins them, so a part that crosses itself counts as
/// it does there.
pub(super) fn union_all(mut parts: Vec<MultiPolygon<f64>>) -> MultiPolygon<f64> {
    let nothing = MultiPolygon::new(Vec::new());
    if let [only] = parts.as_slice() {
        return union(&nothing, only);
    }
    while parts.len() > 1 {
        let mut next = Vec::with_capacity(parts.len().div_ceil(2));
        let mut left = parts.into_iter();
        while let Some(a) = left.next() {
            next.push(match left.next() {
                Some(b) => union(&a, &b),
                None => a,
            });
        }
        parts = next;
    }
    parts.pop().unwrap_or(nothing)
}

/// One polygon as the operations here take it.
pub(super) fn one(poly: Polygon<f64>) -> MultiPolygon<f64> {
    MultiPolygon::new(vec![poly])
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::{Area, Coord, LineString};

    /// The rectangle from `(x, 0)` to `(x + w, 1)`.
    fn strip(x: f64, w: f64) -> MultiPolygon<f64> {
        let ring = [(x, 0.0), (x + w, 0.0), (x + w, 1.0), (x, 1.0)];
        let ring = ring.map(|(x, y)| Coord { x, y }).to_vec();
        one(Polygon::new(LineString::new(ring), vec![]))
    }

    /// Strips 1.5 m wide, one every metre: `n + 0.5` m² together, whether
    /// their number is odd or even, and the two apart are kept apart.
    #[test]
    fn the_union_of_all_is_their_plan_together() {
        assert_eq!(union_all(Vec::new()).unsigned_area(), 0.0);
        for n in 1..=9 {
            let all = union_all((0..n).map(|i| strip(f64::from(i), 1.5)).collect());
            let want = f64::from(n) + 0.5;
            assert!((all.unsigned_area() - want).abs() < 1e-6, "{n}: {all:?}");
            assert_eq!(all.0.len(), 1, "{n}");
        }
        let apart = union_all(vec![strip(0.0, 1.0), strip(5.0, 1.0)]);
        assert_eq!(apart.0.len(), 2);
    }

    /// A call is counted before it starts: with too few steps left it does
    /// not run. Two rectangles of five corners (the first one again).
    #[test]
    fn a_call_is_counted_before_it_starts() {
        let (a, b) = (strip(0.0, 1.0), strip(0.5, 1.0));
        let steps = (CALL + CORNER * 10) as u64;
        for call in [union, intersection, difference] {
            let run = |limit| crate::work::bounded_by(limit, || call(&a, &b).unsigned_area());
            assert!(run(steps).0.is_ok());
            assert_eq!(run(steps).1, steps);
            assert_eq!(run(steps - 1).0, Err(crate::work::TooComplex));
        }
    }

    /// No other file of the checks imports the clipper's trait, so none can
    /// call it uncounted.
    #[test]
    fn every_plan_operation_is_counted() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/check");
        let mut files = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            // The hand-drawn faces have a budget of their own
            // (`MANUAL_CLIP_BUDGET`): a warning never refuses a job.
            let own = ["clip.rs", "manual.rs"].map(|n| path.ends_with(n));
            if own.contains(&true) {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let raw = ["BooleanOps", "unary_union", "i_overlay"];
            for word in raw {
                assert!(!text.contains(word), "{}: {word}", path.display());
            }
            files += 1;
        }
        assert!(files >= 7, "{files} files");
    }
}
