//! The plan operations of the checks, counted (`INP-004`).
//!
//! The checks run after the roof is calculated, inside the same work bound,
//! and one call of the clipper cannot be stopped: so every call counts its
//! steps here before it starts, by the corners it is given and by how often
//! their sides cross, and a job over the bound stops before the call it has
//! no steps left for. No check calls the clipper past this module
//! (`every_plan_operation_is_counted`). The flat roof is cut with it too
//! (`crate::flat`), and so are the joins of the roof (`crate::own`).

use geo::algorithm::bool_ops::FillRule;
use geo::{BooleanOps, Buffer, Coord, Line, LineString, MultiPolygon, OpType, Polygon};

/// Steps a call of the clipper takes whatever it is given.
const CALL: usize = 64;
/// Steps for a corner given to the clipper: it sorts the sides and sweeps
/// over them, some ten comparisons for each.
const CORNER: usize = 8;
/// Steps for two sides that cross: the clipper cuts both there, sorts the
/// pieces and links them again (0.2 microseconds of a release build, where
/// a step is some 0.02).
const CROSSING: usize = 12;
/// The same for the segments [`narrowed`] lays: dozens of them cross in one
/// spot, and each cut there moves the others a little, so that they are cut
/// again.
const NARROWED_CROSSING: usize = 180;
/// The pieces of the arcs the clipper lays round a corner, rad (`geo`'s join).
const ARC_PIECE: f64 = 0.2;
/// Up to this many sides the crossings are not looked for: all they can be
/// (28) are little beside the call.
const FEW: usize = 8;

/// Counts one call on `a` and `b` before it starts.
fn count(a: &MultiPolygon<f64>, b: &MultiPolygon<f64>) {
    let rings = || {
        a.iter()
            .chain(b)
            .flat_map(|p| std::iter::once(p.exterior()).chain(p.interiors()))
    };
    crate::work::tick(CALL + CORNER * rings().map(|r| r.0.len()).sum::<usize>());
    if rings().map(|r| r.0.len().saturating_sub(1)).sum::<usize>() > FEW {
        count_crossings(rings().flat_map(|r| r.lines()).collect(), CROSSING);
    }
}

/// Counts `each` for every two of `sides` that cross, and a step for
/// every two compared to find them: those whose extents along x, or along
/// y where the sides are shorter that way, overlap.
fn count_crossings(sides: Vec<Line<f64>>, each: usize) {
    let long = |of: fn(Coord<f64>) -> f64| -> f64 {
        (sides.iter())
            .map(|l| (of(l.end) - of(l.start)).abs())
            .sum()
    };
    let turn = long(|c| c.x) > long(|c| c.y);
    let at = |c: Coord<f64>| if turn { (c.y, c.x) } else { (c.x, c.y) };
    // Each side from its lower end along the axis, by that end.
    let mut sides: Vec<[(f64, f64); 2]> = (sides.iter())
        .map(|l| (at(l.start), at(l.end)))
        .map(|(p, q)| if p.0 <= q.0 { [p, q] } else { [q, p] })
        .collect();
    sides.sort_unstable_by(|a, b| a[0].0.total_cmp(&b[0].0));
    // On which side of `a` the point lies.
    let off = |a: &[(f64, f64); 2], p: (f64, f64)| {
        (a[1].0 - a[0].0) * (p.1 - a[0].1) - (a[1].1 - a[0].1) * (p.0 - a[0].0)
    };
    let apart = |a: &[(f64, f64); 2], b: &[(f64, f64); 2]| off(a, b[0]) * off(a, b[1]) < 0.0;
    for (i, a) in sides.iter().enumerate() {
        let near = sides[i + 1..].iter().take_while(|b| b[0].0 < a[1].0);
        let (mut seen, mut crossing) = (0, 0);
        for b in near {
            seen += 1;
            crossing += usize::from(apart(a, b) && apart(b, a));
        }
        crate::work::tick(seen + each * crossing);
    }
}

/// The plan `a` and `b` share.
pub(crate) fn intersection(a: &MultiPolygon<f64>, b: &MultiPolygon<f64>) -> MultiPolygon<f64> {
    count(a, b);
    a.intersection(b)
}

/// The plan of `a` outside `b`.
pub(crate) fn difference(a: &MultiPolygon<f64>, b: &MultiPolygon<f64>) -> MultiPolygon<f64> {
    count(a, b);
    a.difference(b)
}

/// The plan of `a` and `b` together.
pub(crate) fn union(a: &MultiPolygon<f64>, b: &MultiPolygon<f64>) -> MultiPolygon<f64> {
    count(a, b);
    a.union(b)
}

/// The plan of all polygons of `a` outside all of `b`, which may lie over each
/// other (each anticlockwise), in one call: every corner comes onto one grid.
pub(crate) fn overlay(a: &MultiPolygon<f64>, b: &MultiPolygon<f64>) -> MultiPolygon<f64> {
    count(a, b);
    a.boolean_op_with_fill_rule(b, OpType::Difference, FillRule::NonZero)
}

/// The plan of all `parts` together, joined two by two, then the pairs two
/// by two and so on: each part is in a logarithm of their number of calls.
/// Added one by one to a growing union they are in as many calls as there
/// are parts after them, and a thousand faces took minutes. Two parts are
/// joined as [`union`] joins them, so a part that crosses itself counts as
/// it does there.
pub(crate) fn union_all(mut parts: Vec<MultiPolygon<f64>>) -> MultiPolygon<f64> {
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

/// What the clipper cuts to narrow `ring` (a `hole` widens): every side moved
/// by `by` towards the plan, and between two of them one segment, or round a
/// corner that points into the plan an arc.
fn laid_for(ring: &LineString<f64>, hole: bool, by: f64, out: &mut Vec<Line<f64>>) {
    let twice: f64 = (ring.lines())
        .map(|l| {
            let o = ring.0[0];
            (l.start.x - o.x) * (l.end.y - o.y) - (l.end.x - o.x) * (l.start.y - o.y)
        })
        .sum();
    // To the left of a side is within a ring that runs anticlockwise.
    let left = if (twice > 0.0) == hole { -by } else { by };
    let sides: Vec<(Line<f64>, Coord<f64>)> = (ring.lines())
        .filter_map(|l| {
            let v = l.end - l.start;
            let len = v.x.hypot(v.y);
            (len > 0.0).then(|| (l, v / len))
        })
        .collect();
    let off = |d: Coord<f64>| Coord {
        x: -d.y * left,
        y: d.x * left,
    };
    for (i, &(l, d)) in sides.iter().enumerate() {
        let (_, next) = sides[(i + 1) % sides.len()];
        out.push(Line::new(l.start + off(d), l.end + off(d)));
        let (cross, dot) = (d.x * next.y - d.y * next.x, d.x * next.x + d.y * next.y);
        let turn = cross.atan2(dot);
        // Into the plan: away from the side the plan lies on.
        let pieces = if turn * left < 0.0 {
            ((turn.abs() / ARC_PIECE) as usize).max(1)
        } else {
            1
        };
        crate::work::tick(CORNER * (pieces + 1));
        let mut a = l.end + off(d);
        for k in 1..=pieces {
            let (sin, cos) = (turn * k as f64 / pieces as f64).sin_cos();
            let b = l.end
                + off(Coord {
                    x: d.x * cos - d.y * sin,
                    y: d.x * sin + d.y * cos,
                });
            out.push(Line::new(a, b));
            a = b;
        }
    }
}

/// What is left of `m` when `by` is taken off all round: nothing where no
/// circle of that radius fits into it.
pub(super) fn narrowed(m: &MultiPolygon<f64>, by: f64) -> MultiPolygon<f64> {
    count(m, &MultiPolygon::new(Vec::new()));
    for p in m {
        // The clipper narrows ring by ring and joins them after.
        for (ring, hole) in
            std::iter::once((p.exterior(), false)).chain(p.interiors().iter().map(|r| (r, true)))
        {
            let mut laid = Vec::new();
            laid_for(ring, hole, by, &mut laid);
            count_crossings(laid, NARROWED_CROSSING);
        }
    }
    m.buffer(-by)
}

/// One polygon as the operations here take it.
pub(crate) fn one(poly: Polygon<f64>) -> MultiPolygon<f64> {
    MultiPolygon::new(vec![poly])
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::Area;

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

    /// Sides that cross are counted, those that only meet are not: a grid
    /// of 9 upright and 9 level strips has 18 x 18 = 324 crossings, the 9
    /// level ones beside each other none, and turning the grid, so that its
    /// sides are compared along the other axis, changes nothing.
    #[test]
    fn crossings_are_counted() {
        let steps = |a: &MultiPolygon<f64>, b: &MultiPolygon<f64>| {
            crate::work::bounded_by(1_000_000, || count(a, b)).1 as usize
        };
        let strips = |up: bool| {
            let bar = |i: i32| {
                let (lo, hi) = (f64::from(i), f64::from(i) + 0.5);
                let ring = [(lo, -1.0), (hi, -1.0), (hi, 10.0), (lo, 10.0)];
                let ring = ring.map(|(x, y)| {
                    if up {
                        Coord { x, y }
                    } else {
                        Coord { x: y, y: x }
                    }
                });
                Polygon::new(LineString::new(ring.to_vec()), vec![])
            };
            MultiPolygon::new((0..9).map(bar).collect())
        };
        let (up, level) = (strips(true), strips(false));
        let corners = CALL + CORNER * 2 * 9 * 5;
        let compared = 72 * 71 / 2;
        for (a, b) in [(&up, &level), (&level, &up)] {
            let found = steps(a, b) - corners;
            assert!(found >= CROSSING * 324, "{found}");
            assert!(found <= CROSSING * 324 + compared, "{found}");
        }
        let none = MultiPolygon::new(Vec::new());
        let found = steps(&level, &none) - (CALL + CORNER * 9 * 5);
        assert!(found <= 36 * 35 / 2, "{found}");
    }

    /// A strip loses `by` on each side: 5 mm wide, 2.4 mm off leaves
    /// 0.2 x 995.2 mm, 2.6 mm off nothing. Uncounted it is not.
    #[test]
    fn a_strip_narrowed_by_half_its_width_is_gone() {
        let s = strip(0.0, 0.005);
        let left = narrowed(&s, 0.0024).unsigned_area();
        assert!((left - 0.0002 * 0.9952).abs() < 1e-6, "{left}");
        assert_eq!(narrowed(&s, 0.0026).unsigned_area(), 0.0);
        assert!(
            crate::work::bounded_by(CALL as u64, || narrowed(&s, 0.001))
                .0
                .is_err()
        );
    }

    /// A ring of `n` corners, 0.7 m across.
    fn ring(n: usize) -> MultiPolygon<f64> {
        let at = |i: usize| {
            let a = (i as f64 + 0.5) / n as f64 * std::f64::consts::TAU;
            Coord {
                x: 0.35 * a.cos(),
                y: 0.35 * a.sin(),
            }
        };
        one(Polygon::new(
            LineString::new((0..n).map(at).collect()),
            vec![],
        ))
    }

    /// Review round 2, R2-7: the sides of a plan that is narrowed by most of
    /// what it is wide are moved in past each other, and there each crosses most
    /// of the others. The clipper cuts them at every crossing: 48 sides take a
    /// millisecond, a union of two such rings a hundredth of that. So the call
    /// counts [`CROSSING`] for every two sides, as crossing sides count in every
    /// other call.
    #[test]
    fn narrowing_counts_the_sides_it_moves_past_each_other() {
        for n in [16, 48] {
            let (_, steps) = crate::work::bounded_by(u64::MAX, || narrowed(&ring(n), 0.3));
            let crossings = n * (n - 1) / 2;
            assert!(
                steps >= (CROSSING * crossings) as u64,
                "{n} corners: {steps} steps counted, {crossings} pairs of sides"
            );
        }
    }

    /// Review round 3: a plan with teeth. What is left of it is bounded by its
    /// sides and by the arcs round its inward corners, and nothing says without
    /// comparing which other side cuts one off: so a narrowing counts at least a
    /// step for every two sides and for every inward corner with every side.
    /// Counted by the corners and the crossings of the moved sides, a saw of 200
    /// corners came to 3500 steps for a call of 20 ms, and a plain save of four
    /// such chimneys took 42 s inside the bound.
    #[test]
    fn narrowing_counts_the_sides_and_the_inward_corners_it_compares() {
        let mut short = Vec::new();
        for (shape, inner) in [("round", 2.0), ("star", 1.0), ("saw", 1.9)] {
            for n in [16, 48, 200] {
                let at = |i: usize| {
                    let a = (i as f64 + 0.5) / n as f64 * std::f64::consts::TAU;
                    let r = if i.is_multiple_of(2) { 2.0 } else { inner };
                    Coord {
                        x: r * a.cos(),
                        y: r * a.sin(),
                    }
                };
                // The ring runs anticlockwise: a right turn points into it.
                let inward = (0..n)
                    .filter(|&i| {
                        let (a, b, c) = (at(i), at(i + 1), at(i + 2));
                        (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x) < 0.0
                    })
                    .count();
                let floor = (n * (n - 1) / 2 + inward * n) as u64;
                let ring = one(Polygon::new((0..n).map(at).collect(), vec![]));
                for by in [1.0, 1.9] {
                    let (_, steps) =
                        crate::work::bounded_by(u64::MAX, || drop(narrowed(&ring, by)));
                    if steps < floor {
                        short.push(format!("{shape} {n} by {by}: {steps} of {floor} steps"));
                    }
                }
            }
        }
        assert!(short.is_empty(), "{short:#?}");
    }

    /// No other file of the checks or of the roof's join (`own`) imports the
    /// clipper's trait, so none can call it uncounted.
    #[test]
    fn every_plan_operation_is_counted() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = 0;
        let dirs = ["check", "own"].map(|d| std::fs::read_dir(src.join(d)).unwrap());
        for entry in dirs.into_iter().flatten() {
            let path = entry.unwrap().path();
            // The hand-drawn faces have a budget of their own
            // (`MANUAL_CLIP_BUDGET`): a warning never refuses a job.
            let own = ["clip.rs", "manual.rs"].map(|n| path.ends_with(n));
            if own.contains(&true) {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let raw = ["BooleanOps", "Buffer", "unary_union", "i_overlay"];
            for word in raw {
                assert!(!text.contains(word), "{}: {word}", path.display());
            }
            files += 1;
        }
        assert!(files >= 14, "{files} files");
    }
}
