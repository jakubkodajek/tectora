//! Eaves of one building so near one height that nothing says whether they
//! are meant level (`docs/spec/model.md`, MODEL-017).

use tectora_roof::predicates::{DRAWN_EPS, LEVEL_SLACK, SURFACE_EPS};

use crate::geom::signed_area;
use crate::model::RoofPart;

use super::walls::profile;

/// Two eaves less than this apart, m, are told: a drawing says heights to
/// the centimetre, and `DRAWN_EPS`, the half of it, decides whether they are
/// calculated as level.
const TOLD_BELOW: f64 = 2.0 * DRAWN_EPS;
/// Heights that are one number, m, whatever the arithmetic left of it: eaves
/// a whole centimetre apart are two heights.
const SAME: f64 = 1e-6;
/// The least sine of the turn at an inner corner: the walls of a line drawn
/// a little askew have none.
const TURNS: f64 = 1e-3;

/// The walls of `part` whose eaves are near one height and not on it, each
/// with the difference, m: two walls for every two such heights that follow
/// each other. Only a building with an inner corner has any: there the roof
/// of one wall meets the overhang of another, and goes under it or joins it.
pub(super) fn near_level(part: &RoofPart) -> Vec<([usize; 2], f64)> {
    let mut heights: Vec<f64> = (part.edges.iter())
        .filter(|e| !e.is_gable())
        .map(|e| e.eave_height)
        .collect();
    heights.sort_by(f64::total_cmp);
    let near = |w: &&[f64]| w[1] - w[0] > SAME && w[1] - w[0] < TOLD_BELOW - SAME;
    let told: Vec<&[f64]> = heights.windows(2).filter(near).collect();
    if told.is_empty() {
        return Vec::new();
    }
    let inner = inner_corners(part);
    if !inner.contains(&true) {
        return Vec::new();
    }
    (told.iter())
        .filter_map(|w| Some((nearest(part, &inner, w[0], w[1])?, w[1] - w[0])))
        .collect()
}

/// The neighbours in line of `part` whose planes are so near one height on their
/// wall line that nothing says whether they are meant level, each with the
/// difference, m (MODEL-008): which of them is higher there decides, by a
/// millimetre, whether the steeper of the two ends at the other, which goes on
/// over both walls, or a step stands between them. Where the one comes in there
/// over its overhang and the other starts there or comes in at another pitch,
/// they are told within `DRAWN_EPS`; within `SURFACE_EPS` the kernel has the two
/// level, and there is nothing to tell. Two planes that start on one
/// eave line, or come in at one pitch, part at a step at one height: they are
/// told as two eaves are, less than a centimetre apart and not level.
pub(super) fn near_tie(part: &RoofPart) -> Vec<([usize; 2], f64)> {
    let pts = part.outline();
    let n = pts.len();
    // The height of a wall's plane on its wall line, and its pitch there and
    // just outside, 0 where it starts there.
    let on_line = |i: usize| {
        let e = &part.edges[i];
        let own = profile(e).ok().filter(|_| !e.is_gable())?;
        let (_, z, _) = own.delayed(e.overhang)?;
        let came = if e.overhang > 0.0 {
            own.slope_before(z)
        } else {
            0.0
        };
        Some((z, own.slope_after(z), came))
    };
    let apart = |a: f64, b: f64| (a - b).abs() > SAME;
    (0..n)
        .filter_map(|i| {
            crate::work::tick(1);
            let j = (i + 1) % n;
            let (p, q, r) = (pts[i], pts[j], pts[(j + 1) % n]);
            let (ux, uy, vx, vy) = (q.x - p.x, q.y - p.y, r.x - q.x, r.y - q.y);
            let long = p.distance(q) * q.distance(r);
            let in_line = (ux * vy - uy * vx).abs() < TURNS * long && ux * vx + uy * vy > 0.0;
            let (a, b) = (on_line(i).filter(|_| in_line)?, on_line(j)?);
            let [e, f] = [i, j].map(|k| &part.edges[k]);
            let walls = [i.min(j), i.max(j)];
            let (after, came) = (apart(a.1, b.1), apart(a.2, b.2));
            let tie = (a.0 - b.0).abs();
            if after && came && tie <= DRAWN_EPS + LEVEL_SLACK {
                return (tie > SURFACE_EPS).then_some((walls, tie));
            }
            // Both from one line: that of their eaves, or the wall line.
            let start = if !apart(e.overhang, f.overhang) {
                (e.eave_height - f.eave_height).abs()
            } else if !came {
                tie
            } else {
                return None;
            };
            let near = start > SAME && start < TOLD_BELOW - SAME;
            ((after || came) && near).then_some((walls, start))
        })
        .collect()
}

/// Whether the outline of `part` turns inwards at the start of each wall.
fn inner_corners(part: &RoofPart) -> Vec<bool> {
    let pts = part.outline();
    let n = pts.len();
    let way = signed_area(&pts).signum();
    (0..n)
        .map(|i| {
            let (p, q, r) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            let cross = (q.x - p.x) * (r.y - q.y) - (q.y - p.y) * (r.x - q.x);
            way * cross < -TURNS * p.distance(q) * q.distance(r)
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
    use crate::model::{PitchBreak, Project, RoofPart};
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

    /// MODEL-008: mixed roof 3/21/323 (`tests/pitches_apart.rs` of the kernel,
    /// by hand). Without an overhang the first wall starts at 3.506, and the
    /// one in line with it comes in over its overhang at `3.006 + 0.5 tan 45`,
    /// the same height: the steeper ends there, 150.93 m2. With the first wall
    /// 1 mm lower, its plane is ahead from the start and they part at a step,
    /// 143.2 m2; 1 mm higher it catches up with the other 2 mm behind the line.
    /// Within `SURFACE_EPS` of the height the kernel has the tie's roof and nothing
    /// is said, as of any two equal heights; from there on to 5 mm on both sides it
    /// is, and at 7 mm nothing again. Two walls in line that both
    /// start on the line at one height part at a step, and say nothing.
    ///
    /// The areas by hand, as `tied_on_the_line` there has them, for the first
    /// wall at `3.506 + off` and its pitch break at 3.906: from the tie on the 45
    /// degree plane is there as far as `y0 = off / (tan 45 - tan 30)`. Below it the
    /// first plane is roof on its own metre only, and there as far as the 45
    /// degree plane comes up to its 70 degrees.
    #[test]
    fn two_planes_that_tie_on_their_wall_line_are_told_on_both_sides() {
        let house = |z: f64, over: f64, pose: usize| {
            let rows = [
                (0.0, 0.0, 30.0, z),
                (1.0, 0.0, 45.0, 3.506 - over),
                (10.0, 0.0, 45.0, 3.505),
                (10.0, 8.0, 60.0, 3.5),
                (0.0, 8.0, 30.0, 3.5),
                (0.0, 6.0, 45.0, 2.997),
            ];
            let mut p = job(&rows, pose);
            for e in &mut p.parts[0].edges {
                e.overhang = match (e.pitch_deg, e.eave_height) {
                    (30.0, h) if h == z => 0.0,
                    (30.0, _) => 1.5,
                    (45.0, 3.505) => 0.3,
                    (45.0, h) if h == 3.506 - over => over,
                    _ => 0.5,
                };
                if e.overhang == 0.0 && e.pitch_deg == 30.0 {
                    let (height, pitch_deg) = (3.906, 70.0);
                    e.breaks.push(PitchBreak { height, pitch_deg });
                }
            }
            p
        };
        for pose in 0..8 {
            for (off, want) in [
                (-0.005, 143.203385),
                (-0.001, 143.204440),
                (-1.1e-6, 143.204692),
                (-5e-7, 150.930823),
                (0.0, 150.930823),
                (5e-7, 150.930823),
                (1.1e-6, 150.930823),
                (0.001, 150.939391),
                (0.005, 150.973633),
            ] {
                let p = house(3.506 + off, 0.5, pose);
                let geos = generate_project_with(&p, Engine::Own);
                let got: f64 = geos[0].faces.iter().map(|f| f.area).sum();
                // A micrometre of height moves the roof by some 1e-5 m2.
                let near = if off != 0.0 && f64::abs(off) < 2e-6 {
                    2e-5
                } else {
                    1e-6
                };
                assert!((got - want).abs() < near, "pose {pose} {off}: {got}");
                let said = told(&geos[0]);
                if f64::abs(off) < 1e-6 {
                    assert!(said.is_empty(), "pose {pose} {off}: {said:?}");
                    continue;
                }
                let [w] = said[..] else {
                    panic!("pose {pose} {off}: {:?}", geos[0].warnings);
                };
                assert!((w.value - off.abs()).abs() < 1e-9, "{}", w.value);
                assert_eq!(w.code.as_deref(), Some("eave_height"));
                let edges = if pose >= 4 { [4, 5] } else { [0, 1] };
                assert_eq!(w.edges, edges, "pose {pose} {off}");
            }
            for (off, over) in [(-0.007, 0.5), (0.007, 0.5), (0.0, 0.0)] {
                let p = house(3.506 + off, over, pose);
                let geos = generate_project_with(&p, Engine::Own);
                assert!(!geos[0].faces.is_empty(), "pose {pose} {off} {over}");
                assert!(told(&geos[0]).is_empty(), "pose {pose} {off} {over}");
            }
        }
    }

    /// MODEL-008: a shed `8 x 5` whose eave wall is two halves of 20 and 35
    /// degrees without overhang (or with one alike). At one height they part at
    /// a step; with the flatter a little higher it goes on over both, 3.1 m2 less.
    /// Less than a centimetre apart they say so, whichever is the higher; level
    /// and from a centimetre on nothing.
    #[test]
    fn two_planes_that_start_on_one_line_a_few_millimetres_apart_are_told() {
        for pose in 0..8 {
            for over in [0.0, 0.5] {
                for off in [
                    -0.01, -0.009, -0.0051, -0.005, -0.001, 0.0, 0.001, 0.005, 0.0051, 0.009, 0.01,
                ] {
                    let rows = [
                        (0.0, 0.0, 20.0, 3.0 + off),
                        (4.0, 0.0, 35.0, 3.0),
                        (8.0, 0.0, 90.0, 3.0),
                        (8.0, 5.0, 90.0, 3.0),
                        (0.0, 5.0, 90.0, 3.0),
                    ];
                    let mut p = job(&rows, pose);
                    for e in &mut p.parts[0].edges {
                        e.overhang = if e.is_gable() { 0.0 } else { over };
                    }
                    let found = super::near_tie(&p.parts[0]);
                    let gap = f64::abs(off);
                    let what = format!("pose {pose}, overhang {over}, {off}: {found:?}");
                    if !(1e-9..=0.01 - 1e-6).contains(&gap) {
                        assert!(found.is_empty(), "{what}");
                    } else {
                        let edges = if pose >= 4 { [3, 4] } else { [0, 1] };
                        assert!(
                            matches!(found[..], [(w, g)] if w == edges && (g - gap).abs() < 1e-9),
                            "{what}"
                        );
                    }
                    let geos = generate_project_with(&p, Engine::Own);
                    assert_eq!(told(&geos[0]).len(), found.len(), "{what}");
                }
            }
        }
    }
}
