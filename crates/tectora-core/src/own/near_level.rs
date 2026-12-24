//! Eaves of one building, or of two whose overhangs cross, so near one height
//! that nothing says whether they are meant level (`docs/spec/model.md`,
//! MODEL-017, MODEL-018).

use std::collections::BTreeMap;

use tectora_roof::NearLevel;
use tectora_roof::predicates::{DRAWN_EPS, segment_distance};

use crate::check::{EAVE_HEIGHT, RoofWarning, WarningKind};
use crate::geom::{Point2, signed_area};
use crate::model::RoofPart;

/// Two eaves less than this apart, m, are told: a drawing says heights to
/// the centimetre, and `DRAWN_EPS`, the half of it, decides whether they are
/// calculated as level.
pub(super) const TOLD_BELOW: f64 = 2.0 * DRAWN_EPS;
/// Heights that are one number, m, whatever the arithmetic left of it: eaves
/// a whole centimetre apart are two heights.
const SAME: f64 = 1e-6;
/// The least sine of the turn at an inner corner: the walls of a line drawn
/// a little askew have none.
const TURNS: f64 = 1e-3;

/// The walls of `part` whose eaves are near one height and not on it, each
/// with the difference, m: neighbours in one line with one overhang, where the
/// roof of one goes on over the other or ends beside it (MODEL-008), and in a
/// building with an inner corner, where the roof of one wall meets the overhang
/// of another, two walls for every two such heights that follow each other.
pub(super) fn near_level(part: &RoofPart) -> Vec<([usize; 2], f64)> {
    let mut heights: Vec<f64> = (part.edges.iter())
        .filter(|e| !e.is_gable())
        .map(|e| e.eave_height)
        .collect();
    heights.sort_by(f64::total_cmp);
    let near = |w: &&[f64]| is_near(w[1] - w[0]);
    let told: Vec<&[f64]> = heights.windows(2).filter(near).collect();
    if told.is_empty() {
        return Vec::new();
    }
    let mut out = in_line(part);
    let inner = inner_corners(part);
    if inner.contains(&true) {
        let named = |w: &[f64], out: &[([usize; 2], f64)]| {
            let one = |k: usize, z: f64| (part.edges[k].eave_height - z).abs() <= SAME;
            (out.iter())
                .any(|&([a, b], _)| one(a, w[0]) && one(b, w[1]) || one(a, w[1]) && one(b, w[0]))
        };
        for w in told {
            if !named(w, &out)
                && let Some(walls) = nearest(part, &inner, w[0], w[1])
            {
                out.push((walls, w[1] - w[0]));
            }
        }
    }
    out
}

/// Whether two eaves so far apart are told.
fn is_near(gap: f64) -> bool {
    gap > SAME && gap < TOLD_BELOW - SAME
}

/// The walls side by side in one line with one overhang whose eaves are near
/// one height and not on it: neighbours, and two of one line with only walls of
/// other heights between them, which are level with each other all the same
/// (MODEL-008).
fn in_line(part: &RoofPart) -> Vec<([usize; 2], f64)> {
    let pts = part.outline();
    let n = pts.len();
    // Whether the wall goes on in its line as the next.
    let goes_on: Vec<bool> = (0..n)
        .map(|i| {
            let j = (i + 1) % n;
            let (a, b) = (&part.edges[i], &part.edges[j]);
            let (p, q, r) = (pts[i], pts[j], pts[(j + 1) % n]);
            let along = (q.x - p.x) * (r.x - q.x) + (q.y - p.y) * (r.y - q.y);
            !a.is_gable()
                && !b.is_gable()
                && turn(p, q, r).abs() <= SAME
                && along > 0.0
                && (a.overhang - b.overhang).abs() <= SAME
        })
        .collect();
    let apart =
        |i: usize, j: usize| (part.edges[i % n].eave_height - part.edges[j % n].eave_height).abs();
    let mut out = Vec::new();
    for i in 0..n {
        let run = 1 + (i..i + n - 1).take_while(|k| goes_on[k % n]).count();
        crate::work::tick(run);
        for j in i + 1..i + run {
            let gap = apart(i, j);
            if is_near(gap) {
                out.push(([i.min(j % n), i.max(j % n)], gap));
            }
            // What lies beyond a wall near this one is told with that one.
            if gap < TOLD_BELOW - SAME {
                break;
            }
        }
    }
    out
}

/// The notices of the buildings `parts` whose overhangs cross and whose eaves
/// are near one height and not on it, by the building: for every two of them
/// and every such difference the two walls nearest to each other, then the
/// longest (MODEL-018).
pub(super) fn between(parts: &[RoofPart], near: &[NearLevel]) -> Vec<(usize, RoofWarning)> {
    let side = |(k, w): (usize, usize)| {
        let pts = parts[k].outline();
        let at = |i: usize| tectora_roof::V2::new(pts[i % pts.len()].x, pts[i % pts.len()].y);
        (at(w), at(w + 1))
    };
    // By the two buildings and the difference, how near and long the walls are.
    type Ranked<'a> = ((f64, f64), &'a NearLevel);
    let mut best: BTreeMap<(usize, usize, i64), Ranked<'_>> = BTreeMap::new();
    for found in near.iter().filter(|(_, gap)| is_near(*gap)) {
        let ([v, w], gap) = found;
        let ((a, b), (c, d)) = (side(*v), side(*w));
        let apart = [
            segment_distance(a, c, d),
            segment_distance(b, c, d),
            segment_distance(c, a, b),
            segment_distance(d, a, b),
        ];
        let apart = apart.into_iter().fold(f64::INFINITY, f64::min);
        // To the micrometre: the last digits of a turned plan decide nothing.
        let key = |x: f64| (x / SAME).round();
        let rank = (key(apart), -key((b - a).len() + (d - c).len()));
        let to = (v.0, w.0, key(*gap) as i64);
        if best.get(&to).is_none_or(|(r, _)| rank < *r) {
            best.insert(to, (rank, found));
        }
    }
    (best.into_values())
        .flat_map(|(_, (walls, gap))| {
            walls.map(|(k, w)| {
                let notice = RoofWarning {
                    edges: vec![w],
                    code: Some(EAVE_HEIGHT.to_string()),
                    ..RoofWarning::new(WarningKind::WallsNearLine, *gap)
                };
                (k, notice)
            })
        })
        .collect()
}

/// How far `r` lies beside the line from `p` to `q`, to its left positive.
fn turn(p: Point2, q: Point2, r: Point2) -> f64 {
    ((q.x - p.x) * (r.y - q.y) - (q.y - p.y) * (r.x - q.x)) / p.distance(q)
}

/// Whether the outline of `part` turns inwards at the start of each wall.
fn inner_corners(part: &RoofPart) -> Vec<bool> {
    let pts = part.outline();
    let n = pts.len();
    let way = signed_area(&pts).signum();
    (0..n)
        .map(|i| {
            let (p, q, r) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            way * turn(p, q, r) < -TURNS * q.distance(r)
        })
        .collect()
}

/// The two walls with eaves at `low` and `high` that follow each other round
/// the outline with the fewest walls between them, those with an inner
/// corner between them first, then the longest.
fn nearest(part: &RoofPart, inner: &[bool], low: f64, high: f64) -> Option<[usize; 2]> {
    let n = part.edges.len();
    let at = |i: usize, z: f64| {
        let e = &part.edges[i];
        !e.is_gable() && (e.eave_height - z).abs() <= SAME
    };
    let pts = part.outline();
    let long = |i: usize| pts[i].distance(pts[(i + 1) % n]);
    let mut best: Option<((bool, usize, f64), [usize; 2])> = None;
    for i in 0..n {
        let other = if at(i, low) {
            high
        } else if at(i, high) {
            low
        } else {
            continue;
        };
        let Some(steps) = (1..n).find(|k| at((i + k) % n, other)) else {
            continue;
        };
        crate::work::tick(steps);
        let j = (i + steps) % n;
        let turns = (1..=steps).any(|k| inner[(i + k) % n]);
        let key = (!turns, steps, -(long(i) + long(j)));
        if best.is_none_or(|(b, _)| key < b) {
            best = Some((key, [i.min(j), i.max(j)]));
        }
    }
    best.map(|(_, walls)| walls)
}

#[cfg(test)]
mod tests {
    use crate::calc::{Engine, generate_project_with};
    use crate::check::{RoofWarning, WarningKind};
    use crate::geom::Point2;
    use crate::model::{Project, RoofPart};
    use crate::result::RoofGeometry;

    /// The 12 x 8 m house with 40 degrees, its eaves at 3 m and gables at its
    /// ends, and a bay of 3 x 0.5 m with 20 degrees and its eaves at `eave`
    /// before its front, all with 0.5 m of overhang.
    fn bay(eave: f64) -> Vec<(f64, f64, f64, f64)> {
        vec![
            (4.5, 0.0, 20.0, eave),
            (7.5, 0.0, 20.0, eave),
            (7.5, 0.5, 40.0, 3.0),
            (12.0, 0.5, 90.0, 3.0),
            (12.0, 8.5, 40.0, 3.0),
            (0.0, 8.5, 90.0, 3.0),
            (0.0, 0.5, 40.0, 3.0),
            (4.5, 0.5, 20.0, eave),
        ]
    }

    /// The building of `walls` (corner, pitch, eave) turned by `pose % 4`
    /// quarters, from `pose` 4 on mirrored first.
    fn job(walls: &[(f64, f64, f64, f64)], pose: usize) -> Project {
        let at = |x: f64, y: f64| {
            let p = if pose >= 4 { (-x, y) } else { (x, y) };
            let (x, y) = (0..pose % 4).fold(p, |(x, y), _| (-y, x));
            Point2::new(x, y)
        };
        let n = walls.len();
        let edge = |i: usize| {
            // Mirrored, the outline runs the other way round: a wall starts
            // where it ended.
            let (own, from) = if pose >= 4 {
                (n - 1 - i, n - i)
            } else {
                (i, i)
            };
            let (x, y) = (walls[from % n].0, walls[from % n].1);
            crate::edit::plain_edge(at(x, y), walls[own].2, walls[own].3, 0.5)
        };
        let mut p = Project::new("near level");
        p.parts = vec![RoofPart::new("house", (0..n).map(edge).collect())];
        p
    }

    fn told(g: &RoofGeometry) -> Vec<&RoofWarning> {
        let near = |w: &&RoofWarning| w.kind == WarningKind::WallsNearLine;
        g.warnings.iter().filter(near).collect()
    }

    /// MODEL-017: where the bay's eaves are 4.9 mm below the house's they are
    /// level and its front goes on over the house, 136.53 m2; 5.1 mm below, the
    /// bay runs under the house's overhang, 155.48 m2 (`Kind::LevelGoesOn` and
    /// `Kind::Under` of `tests/bays.rs` of the kernel, by hand). Both say so,
    /// with a wall of the bay and the house's wall it meets in an inner corner.
    /// Level eaves and eaves a centimetre or more apart say nothing.
    #[test]
    fn eaves_less_than_a_centimetre_apart_are_told_in_every_pose() {
        for pose in 0..8 {
            for (below, area) in [(0.0049, 136.53), (0.0051, 155.48)] {
                let p = job(&bay(3.0 - below), pose);
                let geos = generate_project_with(&p, Engine::Own);
                let got: f64 = geos[0].faces.iter().map(|f| f.area).sum();
                assert!((got - area).abs() < 0.02, "pose {pose} {below}: {got}");
                let said = told(&geos[0]);
                let [w] = said[..] else {
                    panic!("pose {pose} {below}: {:?}", geos[0].warnings);
                };
                assert!((w.value - below).abs() < 1e-9, "{}", w.value);
                assert_eq!(w.code.as_deref(), Some("eave_height"));
                let [a, b] = w.edges[..] else {
                    panic!("two walls: {:?}", w.edges);
                };
                let eaves = [a, b].map(|k| p.parts[0].edges[k].eave_height);
                assert_ne!(eaves[0], eaves[1]);
                let corner = p.parts[0].edges[if b == a + 1 { b } else { a }].start;
                let is_inner = [(4.5, 0.5), (7.5, 0.5)].iter().any(|&(x, y)| {
                    let mirrored = if pose >= 4 { (-x, y) } else { (x, y) };
                    let at = (0..pose % 4).fold(mirrored, |(x, y): (f64, f64), _| (-y, x));
                    corner == Point2::new(at.0, at.1)
                });
                assert!(is_inner, "pose {pose}: {a} {b} meet at {corner:?}");
            }
            for below in [0.0, 0.01, 0.02, 0.5] {
                let geos = generate_project_with(&job(&bay(3.0 - below), pose), Engine::Own);
                assert!(told(&geos[0]).is_empty(), "pose {pose} {below}");
            }
        }
    }

    /// MODEL-017: a gable between the two eaves hides nothing: the house front
    /// at 3 m and the front of the wing before it 4 mm lower are told, though
    /// they do not meet. A rectangle has no roof before another: its eaves 4 mm
    /// apart are what they are drawn, and nothing is said.
    #[test]
    fn a_gable_between_the_eaves_is_told_and_a_rectangle_is_not() {
        let mut wing = bay(2.996);
        wing[7].2 = 90.0;
        wing[1].2 = 90.0;
        let geos = generate_project_with(&job(&wing, 0), Engine::Own);
        assert_eq!(told(&geos[0]).len(), 1, "{:?}", geos[0].warnings);
        assert_eq!(told(&geos[0])[0].edges, [0, 2]);
        let house = [
            (0.0, 0.0, 40.0, 3.0),
            (12.0, 0.0, 40.0, 2.996),
            (12.0, 8.0, 40.0, 3.0),
            (0.0, 8.0, 40.0, 3.0),
        ];
        let geos = generate_project_with(&job(&house, 0), Engine::Own);
        assert!(geos[0].error.is_none() && told(&geos[0]).is_empty());
    }

    /// MODEL-008: the front of a 12 x 8 m house of 40 degrees goes on from its
    /// middle at 25 degrees with an eave `up` higher. Within 5 mm the two are
    /// level and part at a step, 147.01 m2 (by hand in the kernel's
    /// `eaves_in_line_within_drawn_eps_are_level_in_every_pose`); farther apart
    /// the flatter plane goes on along the whole front, 141.30 m2. Both name the
    /// two walls, though the house has no inner corner, and so does an L-shaped
    /// one, whose walls at its inner corner have eaves at the same two heights.
    #[test]
    fn eaves_in_line_less_than_a_centimetre_apart_are_told_in_every_pose() {
        let house = |up: f64| {
            vec![
                (0.0, 0.0, 40.0, 3.0),
                (6.0, 0.0, 25.0, 3.0 + up),
                (12.0, 0.0, 40.0, 3.0),
                (12.0, 8.0, 40.0, 3.0),
                (0.0, 8.0, 40.0, 3.0),
            ]
        };
        let ell = |up: f64| {
            let mut walls = house(up);
            walls.splice(4..4, [(6.0, 8.0, 40.0, 3.0), (6.0, 12.0, 40.0, 3.0)]);
            walls[6].1 = 12.0;
            walls
        };
        for pose in 0..8 {
            for (up, area) in [(0.0049, 147.01), (0.0051, 141.30)] {
                let geos = generate_project_with(&job(&house(up), pose), Engine::Own);
                let got: f64 = geos[0].faces.iter().map(|f| f.area).sum();
                assert!((got - area).abs() < 0.05, "pose {pose} {up}: {got}");
                for walls in [house(up), ell(up)] {
                    let p = job(&walls, pose);
                    let geos = generate_project_with(&p, Engine::Own);
                    let said = told(&geos[0]);
                    let [w] = said[..] else {
                        panic!("pose {pose} {up}: {:?}", geos[0].warnings);
                    };
                    assert!(
                        (w.value - up).abs() < 1e-9 && w.code.as_deref() == Some("eave_height")
                    );
                    let pitches: Vec<f64> = (w.edges.iter())
                        .map(|&k| p.parts[0].edges[k].pitch_deg)
                        .collect();
                    let [a, b] = w.edges[..] else {
                        panic!("two walls: {:?}", w.edges);
                    };
                    assert!(pitches.contains(&25.0) && pitches.contains(&40.0));
                    // Side by side along the outline, and in one line.
                    let pts = p.parts[0].outline();
                    let at = |k: usize| pts[k % pts.len()];
                    let line = |k: usize| (at(k).x - at(k + 1).x).abs() < 1e-9;
                    assert!(b == a + 1 && line(a) == line(b), "pose {pose}: {a} {b}");
                }
            }
            for up in [0.0, 0.01, 0.02] {
                let geos = generate_project_with(&job(&house(up), pose), Engine::Own);
                assert!(told(&geos[0]).is_empty(), "pose {pose} {up}");
            }
        }
    }

    /// MODEL-008: three walls of one line at 3, 3.008 and 3.004: the last is level
    /// with the first and the middle one is not, and both differences are told; so
    /// is the one between the first and the last where a wall of another height
    /// stands between them. At 3, 3.005, 3.01 and 3.015 all three are.
    #[test]
    fn eaves_of_one_line_that_stay_near_each_other_are_told() {
        let told_of = |eaves: &[f64], pose: usize| {
            let n = eaves.len();
            let mut walls: Vec<(f64, f64, f64, f64)> = (eaves.iter().enumerate())
                .map(|(k, z)| (12.0 * k as f64 / n as f64, 0.0, 40.0 - 5.0 * k as f64, *z))
                .collect();
            walls.extend([
                (12.0, 0.0, 90.0, 3.0),
                (12.0, 8.0, 40.0, 3.0),
                (0.0, 8.0, 90.0, 3.0),
            ]);
            let p = job(&walls, pose);
            let geos = generate_project_with(&p, Engine::Own);
            let mut out: Vec<[f64; 2]> = (told(&geos[0]).iter())
                .map(|w| {
                    let mut z = [0, 1].map(|k| p.parts[0].edges[w.edges[k]].eave_height);
                    z.sort_by(f64::total_cmp);
                    z
                })
                .collect();
            out.sort_by(|a, b| a.partial_cmp(b).unwrap());
            out
        };
        for pose in 0..8 {
            assert_eq!(
                told_of(&[3.0, 3.008, 3.004], pose),
                [[3.0, 3.008], [3.004, 3.008]]
            );
            assert_eq!(told_of(&[3.0, 3.5, 3.004], pose), [[3.0, 3.004]]);
            assert_eq!(
                told_of(&[3.0, 3.005, 3.01, 3.015], pose),
                [[3.0, 3.005], [3.005, 3.01], [3.01, 3.015]]
            );
            assert!(told_of(&[3.0, 3.5, 3.01], pose).is_empty());
        }
    }

    /// MODEL-018: two gable houses of 12 x 8 and 12 x 6 m, 1.2 m apart, 40
    /// degrees, 1 m of overhang. Eaves within 5 mm meet in a gutter,
    /// 14 x 17.2 / cos 40 = 314.34 m2; farther apart they run under each other,
    /// 14 x 18 / cos 40 = 328.96. Each house says so with its wall in the gap. So
    /// far apart that no overhang meets the other's, nothing is said.
    #[test]
    fn eaves_of_two_buildings_less_than_a_centimetre_apart_are_told() {
        let both_at = |low: f64, gap: f64, up: f64, pose: usize| {
            let house = |y: f64, depth: f64, z: f64| {
                vec![
                    (0.0, y, 40.0, z),
                    (12.0, y, 90.0, z),
                    (12.0, y + depth, 40.0, z),
                    (0.0, y + depth, 90.0, z),
                ]
            };
            let mut p = job(&house(0.0, 8.0, low), pose);
            let other = job(&house(8.0 + gap, 6.0, low + up), pose);
            p.parts.extend(other.parts);
            for e in p.parts.iter_mut().flat_map(|r| &mut r.edges) {
                e.overhang = 1.0;
            }
            p
        };
        let both = |gap: f64, up: f64, pose: usize| both_at(3.0, gap, up, pose);
        for pose in 0..8 {
            for (up, area) in [(0.0049, 314.3421), (0.0051, 328.9626)] {
                for up in [up, -up] {
                    let p = both(1.2, up, pose);
                    let geos = generate_project_with(&p, Engine::Own);
                    let faces = geos.iter().flat_map(|g| &g.faces);
                    let got: f64 = faces.map(|f| f.area).sum();
                    assert!((got - area).abs() < 1e-3, "pose {pose} {up}: {got}");
                    let walls = [0, 1].map(|k| {
                        let said = told(&geos[k]);
                        let [w] = said[..] else {
                            panic!("pose {pose} {up}: {:?}", geos[k].warnings);
                        };
                        assert!((w.value - up.abs()).abs() < 1e-9);
                        assert_eq!(w.code.as_deref(), Some("eave_height"));
                        let [e] = w.edges[..] else {
                            panic!("one wall: {:?}", w.edges);
                        };
                        let pts = p.parts[k].outline();
                        let (a, b) = (pts[e], pts[(e + 1) % pts.len()]);
                        Point2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
                    });
                    assert!((walls[0].distance(walls[1]) - 1.2).abs() < 1e-9);
                }
            }
            // Half a centimetre is level whatever its digits say (MATH-004 of math
            // review own-core-90): 8.005 - 8 is more than 0.005 as binary numbers.
            for low in [3.0, 8.0] {
                let geos = generate_project_with(&both_at(low, 1.2, 0.005, pose), Engine::Own);
                let faces = geos.iter().flat_map(|g| &g.faces);
                let got: f64 = faces.map(|f| f.area).sum();
                assert!((got - 314.3421).abs() < 1e-3, "pose {pose} {low}: {got}");
            }
            for (gap, up) in [(1.2, 0.0), (1.2, 0.01), (2.1, 0.004), (2.1, 0.006)] {
                let geos = generate_project_with(&both(gap, up, pose), Engine::Own);
                assert!(geos.iter().all(|g| told(g).is_empty()), "{pose} {gap} {up}");
            }
        }
    }
}
