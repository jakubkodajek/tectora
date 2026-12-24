//! Eaves of one building, or of two whose overhangs cross, so near one height
//! that nothing says whether they are meant level (`docs/spec/model.md`,
//! MODEL-017, MODEL-018).

use std::collections::BTreeMap;

use tectora_roof::NearLevel;
use tectora_roof::predicates::{DRAWN_EPS, SURFACE_EPS, level, same_slope, segment_distance};

use crate::check::{EAVE_HEIGHT, RoofWarning, WarningKind};
use crate::geom::{Point2, signed_area};
use crate::model::{EdgeDef, RoofPart};

use super::walls::profile;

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
/// Then the walls whose roof comes up at the eave of another one ([`arrivals`]).
pub(super) fn near_level(part: &RoofPart) -> Vec<([usize; 2], f64)> {
    let mut out = eaves_near_level(part);
    for found in arrivals(part) {
        if !out.iter().any(|(walls, _)| *walls == found.0) {
            out.push(found);
        }
    }
    out
}

/// The walls of `part` whose eaves themselves are near one height.
fn eaves_near_level(part: &RoofPart) -> Vec<([usize; 2], f64)> {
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

/// The walls of `part` whose roof comes up to the eave line of another wall of
/// its side of the building at the height of that eave, within `DRAWN_EPS`, each
/// with the other wall and the difference there, m: walls in one line with
/// different overhangs, the front of a bay and the house behind it, a recess
/// (MODEL-008). At that height the two planes come to lie in one line, and which
/// of them goes on is another roof on either side of it. Two planes with the same
/// pitches are one. Within `SURFACE_EPS` the kernel has the two level, as walls of
/// one wall top with other overhangs are, and there is nothing to tell.
fn arrivals(part: &RoofPart) -> Vec<([usize; 2], f64)> {
    let pts = part.outline();
    let n = pts.len();
    let way = signed_area(&pts).signum();
    // Of each wall with an eave the direction outwards.
    let outwards: Vec<Option<(f64, f64)>> = (0..n)
        .map(|i| {
            let (p, q) = (pts[i], pts[(i + 1) % n]);
            let long = p.distance(q);
            let (x, y) = (way * (q.y - p.y) / long, way * (p.x - q.x) / long);
            (long > DRAWN_EPS && !part.edges[i].is_gable()).then_some((x, y))
        })
        .collect();
    let mut out = Vec::new();
    for i in 0..n {
        let Some((x, y)) = outwards[i] else {
            continue;
        };
        let out_to = |k: usize| x * pts[k % n].x + y * pts[k % n].y;
        crate::work::tick(n);
        // Round the outline from this wall as far as nothing leaves the strip
        // between the lines of the two walls.
        for step in [1, n - 1] {
            let (mut low, mut high) = (out_to(i), out_to(i));
            for j in (1..n).map(|k| (i + k * step) % n) {
                crate::work::tick(1);
                let ends = [out_to(j), out_to(j + 1)];
                let along = (outwards[j])
                    .is_some_and(|(v, w)| (x * w - y * v).abs() <= SAME && x * v + y * w > 0.0);
                // A recess no deeper than an overhang between them parts no roof.
                let recess = part.edges[i].overhang.max(part.edges[j].overhang) + SAME;
                let in_strip =
                    low >= out_to(i).min(ends[0]) - recess && high <= out_to(i).max(ends[0]) + SAME;
                if along && in_strip {
                    let gap = arrival(&part.edges[i], out_to(i), &part.edges[j], ends[0]);
                    out.extend(gap.map(|gap| ([i.min(j), i.max(j)], gap)));
                }
                low = low.min(ends[0]).min(ends[1]);
                high = high.max(ends[0]).max(ends[1]);
            }
        }
    }
    out.sort_by_key(|(walls, _)| *walls);
    out.dedup_by_key(|(walls, _)| *walls);
    out
}

/// How far apart in height the plane of the wall `a` and the eave of the wall
/// `b` are on the eave line of `b`, where `a` comes up to it from farther out, is
/// not one plane with `b` and the two are level there; `at_a` and `at_b` say how far out
/// the two walls stand.
///
/// Two walls of one line that both come in over an overhang are asked on their
/// wall line, how far apart their planes are there ([`on_the_wall_line`]).
fn arrival(a: &EdgeDef, at_a: f64, b: &EdgeDef, at_b: f64) -> Option<f64> {
    if let Some(gap) = on_the_wall_line(a, b).filter(|_| (at_a - at_b).abs() <= SAME) {
        return Some(gap);
    }
    let far = at_a + a.overhang - at_b - b.overhang;
    let one_line = (at_a - at_b).abs() <= SAME && level(a.overhang, b.overhang);
    if far <= SAME || one_line {
        return None;
    }
    let (from, onto) = (profile(a).ok()?, profile(b).ok()?);
    let (from, z, _) = from.delayed(far)?;
    let one_plane = from.knots().len() == onto.knots().len()
        && (from.knots().iter().zip(onto.knots()))
            .all(|(p, q)| same_slope(p.slope, q.slope) && level(p.z, q.z));
    let gap = (z - b.eave_height).abs();
    (gap > SURFACE_EPS && level(z, b.eave_height) && !one_plane).then_some(gap)
}

/// How far apart in height the planes of the walls `a` and `b` of one line are on
/// that line, where both come in to it over an overhang at pitches of their own:
/// the steeper ends there where they are level, and beside that a step parts the
/// two or the flatter goes on over both (MODEL-008). As in [`arrival`] within
/// `DRAWN_EPS`, and not where the kernel has them level.
fn on_the_wall_line(a: &EdgeDef, b: &EdgeDef) -> Option<f64> {
    if a.overhang <= SAME || b.overhang <= SAME {
        return None;
    }
    let (p, q) = (profile(a).ok()?, profile(b).ok()?);
    let (_, y, _) = p.delayed(a.overhang)?;
    let (_, z, _) = q.delayed(b.overhang)?;
    let one_pitch = same_slope(p.slope_before(y), q.slope_before(z))
        || same_slope(p.slope_after(y), q.slope_after(z));
    let gap = (y - z).abs();
    (gap > SURFACE_EPS && level(y, z) && !one_pitch).then_some(gap)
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
                && level(a.overhang, b.overhang)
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

    /// MODEL-008: the front of a 12 x 8 m house of 40 degrees goes on from its
    /// middle at 25 degrees with an eave `up` higher. Within 5 mm the two are
    /// level and part at a step, 147.01 m2 (by hand in the kernel's
    /// `eaves_in_line_within_drawn_eps_are_level_in_every_pose`); farther apart
    /// too, as they are 18 cm apart on the wall line, 147.024146 m2 by hand there (the
    /// flatter plane went on along the whole front, 141.30, until the question of
    /// MODEL-008 was asked on the wall lines). Both name the two walls, though the house has no inner corner, and so does an L-shaped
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
            for (up, area) in [(0.0049, 147.01), (0.0051, 147.024)] {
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

    /// The building of `walls` (corner, pitch, eave, overhang) in the pose `pose`,
    /// its area and what its notices say.
    fn told_of(walls: &[(f64, f64, f64, f64, f64)], pose: usize) -> (f64, Vec<([f64; 2], f64)>) {
        let plain: Vec<_> = walls.iter().map(|w| (w.0, w.1, w.2, w.3)).collect();
        let mut p = job(&plain, pose);
        let n = walls.len();
        for (i, e) in p.parts[0].edges.iter_mut().enumerate() {
            e.overhang = walls[if pose >= 4 { n - 1 - i } else { i }].4;
        }
        let geos = generate_project_with(&p, Engine::Own);
        assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
        let said = (told(&geos[0]).iter())
            .map(|w| {
                assert_eq!(w.code.as_deref(), Some("eave_height"));
                let mut pitches = [0, 1].map(|k| p.parts[0].edges[w.edges[k]].pitch_deg);
                pitches.sort_by(f64::total_cmp);
                (pitches, w.value)
            })
            .collect();
        (geos[0].faces.iter().map(|f| f.area).sum(), said)
    }

    /// MODEL-008: overhangs of 0.5 and 0.501 are one eave line, on which eaves
    /// 1 mm and 2 um apart are level (math review own-core-90, MATH-006). The
    /// 12 x 8 m house of 40 degrees whose front has 25 degrees from its middle on
    /// has 147.0145 m2 either way, by hand in the kernel's
    /// `eaves_in_line_within_drawn_eps_are_level_in_every_pose`; the area jumped
    /// by 5.7. With 6 mm between the overhangs the steeper plane comes up at the
    /// other eave line 5 mm higher, and that is told.
    #[test]
    fn overhangs_a_millimetre_apart_are_one_eave_line_in_every_pose() {
        let house = |over: f64, up: f64| {
            [
                (0.0, 0.0, 40.0, 3.0, 0.5),
                (6.0, 0.0, 25.0, 3.0 + up, over),
                (12.0, 0.0, 40.0, 3.0, 0.5),
                (12.0, 8.0, 40.0, 3.0, 0.5),
                (0.0, 8.0, 40.0, 3.0, 0.5),
            ]
        };
        for pose in 0..8 {
            for over in [0.499, 0.501, 0.505] {
                for up in [-0.001, -2e-6, 0.0, 2e-6, 0.001] {
                    let (area, said) = told_of(&house(over, up), pose);
                    let name = format!("pose {pose}, {over}, {up}: {area} {said:?}");
                    assert!((area - 147.0145).abs() < 0.1, "{name}");
                    assert_eq!(said.len(), usize::from(up.abs() > 1e-6), "{name}");
                }
            }
            let (_, said) = told_of(&house(0.494, 0.005), pose);
            assert_eq!(said.len(), 1, "{said:?}");
        }
    }

    /// MODEL-008: walls in one line with other overhangs, whose planes come to lie
    /// in one line on the eave line of the inner one: 45 degrees from 3.0 on an
    /// overhang of 0.5 are at 3.5 on the wall line, on which `p` degrees start from
    /// 3.5 + d. Which goes on is decided there: at 30 degrees the area jumps from
    /// 147.27 to 142.77 m2, and both sides say so with the two walls and `d` (math
    /// review own-core-90, MATH-006). Within `SURFACE_EPS` the kernel has one height and
    /// one roof, and beyond it the notice begins, with no gap between the two (math
    /// review own-core-93, MATH-004). Nothing is said 6 mm off, on the tie, nor where
    /// the two have one pitch and are one plane.
    #[test]
    fn a_plane_that_comes_up_at_another_eave_of_its_line_is_told_in_every_pose() {
        let house = |p: f64, d: f64| {
            [
                (0.0, 0.0, 45.0, 3.0, 0.5),
                (6.0, 0.0, p, 3.5 + d, 0.0),
                (12.0, 0.0, 40.0, 3.0, 0.5),
                (12.0, 8.0, 40.0, 3.0, 0.5),
                (0.0, 8.0, 40.0, 3.0, 0.5),
            ]
        };
        for pose in 0..8 {
            for (p, below, tie, above) in [
                (30.0, 147.2714, 142.7683, 142.7683),
                (60.0, 151.7745, 151.7745, 156.1094),
            ] {
                for d in [-0.005, -0.001, -2e-6, -1.1e-6, 1.1e-6, 2e-6, 0.001, 0.005] {
                    let (area, said) = told_of(&house(p, d), pose);
                    let [(pitches, by)] = said[..] else {
                        panic!("pose {pose}, {p} {d}: {said:?}");
                    };
                    let mut want = [45.0, p];
                    want.sort_by(f64::total_cmp);
                    assert!(pitches == want && (by - f64::abs(d)).abs() < 1e-12);
                    // On either side the one roof or the other.
                    let want = if d < 0.0 { below } else { above };
                    let near = 1e-4 + 100.0 * d.abs();
                    assert!((area - want).abs() < near, "pose {pose}, {p} {d}: {area}");
                }
                for d in [-9e-7, -1e-7, -2e-9, 0.0, 2e-9, 1e-7, 9e-7] {
                    let (area, said) = told_of(&house(p, d), pose);
                    assert!((area - tie).abs() < 1e-4, "pose {pose}, {p} {d}: {area}");
                    assert!(said.is_empty(), "pose {pose}, {p} {d}: {said:?}");
                }
            }
            for (p, d) in [(30.0, -0.006), (30.0, 0.006), (45.0, 0.001)] {
                let (_, said) = told_of(&house(p, d), pose);
                assert!(said.is_empty(), "pose {pose}, {p} {d}: {said:?}");
            }
        }
    }

    /// MODEL-008: a west side as that of generated roof 3/23/470, 45 degrees from 3
    /// on 0.5 m of overhang, a recess of 0.5 x 0.5 m under that overhang and 60
    /// degrees from 3.497 without one: 3 mm apart on their wall line (math review
    /// own-core-90, MATH-006). A recess deeper than the overhangs parts the two.
    #[test]
    fn a_recess_between_two_eaves_of_one_line_hides_no_tie() {
        let house = |deep: f64| {
            [
                (0.0, 0.0, 90.0, 3.0, 0.5),
                (8.0, 0.0, 40.0, 3.0, 0.5),
                (8.0, 8.0, 90.0, 3.0, 0.5),
                (0.0, 8.0, 45.0, 3.0, 0.5),
                (0.0, 5.0, 90.0, 3.0, 0.0),
                (deep, 5.0, 90.0, 3.0, 0.0),
                (deep, 4.5, 90.0, 3.0, 0.0),
                (0.0, 4.5, 60.0, 3.497, 0.0),
            ]
        };
        for pose in 0..8 {
            let (_, said) = told_of(&house(0.5), pose);
            let [([45.0, 60.0], by)] = said[..] else {
                panic!("pose {pose}: {said:?}");
            };
            assert!((by - 0.003).abs() < 1e-9, "{by}");
            let (_, said) = told_of(&house(0.75), pose);
            assert!(said.is_empty(), "pose {pose}: {said:?}");
        }
    }

    /// MODEL-008: the front of a bay 3 x 1 m, 45 degrees from 3.0 on an overhang
    /// of 0.5, is at 4.5 on the line of the house wall behind it, whose plane of
    /// 60 degrees starts there at 4.5 + d without an overhang: 157.0647 m2 below,
    /// 172.5132 above (math review own-core-90, MATH-006). Both name the bay's
    /// front and the house walls beside it. The house's front 1.2 m behind it, or
    /// a tie at the back of the house, is another matter.
    #[test]
    fn a_bays_plane_that_comes_up_at_the_eave_behind_it_is_told_in_every_pose() {
        let house = |d: f64| {
            [
                (4.5, 0.0, 45.0, 3.0, 0.5),
                (7.5, 0.0, 45.0, 3.0, 0.5),
                (7.5, 1.0, 60.0, 4.5 + d, 0.0),
                (12.0, 1.0, 90.0, 3.0, 0.5),
                (12.0, 9.0, 40.0, 3.0, 0.5),
                (0.0, 9.0, 90.0, 3.0, 0.5),
                (0.0, 1.0, 60.0, 4.5 + d, 0.0),
                (4.5, 1.0, 45.0, 3.0, 0.5),
            ]
        };
        for pose in 0..8 {
            for (d, area) in [
                (-0.004, 157.0647),
                (-2e-6, 157.0647),
                (-1.1e-6, 157.0647),
                (1.1e-6, 172.5132),
                (2e-6, 172.5132),
                (0.004, 172.5132),
            ] {
                let (got, said) = told_of(&house(d), pose);
                let name = format!("pose {pose}, {d}: {got} {said:?}");
                assert!((got - area).abs() < 0.1, "{name}");
                assert_eq!(said.len(), 2, "{name}");
                assert!(said.iter().all(|s| s.0 == [45.0, 60.0]), "{name}");
            }
            for d in [-0.006, -9e-7, -2e-9, 0.0, 2e-9, 9e-7, 0.006, 0.2] {
                let (area, said) = told_of(&house(d), pose);
                assert!(said.is_empty(), "pose {pose}, {d}: {said:?}");
                // On the tie the roof below it.
                assert!(d.abs() > 1e-6 || (area - 157.0647).abs() < 1e-4, "{area}");
            }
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

    /// MODEL-008: the house `8 x 5` of the kernel's
    /// `a_tie_on_the_wall_line_holds_within_a_micrometre_on_either_side`, whose
    /// planes of 20 and 35 degrees both come in over an overhang and are at one
    /// height on the wall line, `off` apart: 65.423464 m2 and a strip of 2.15 m2 of
    /// plan at the tie, and 3.48 m2 more just below it. Both sides say so within
    /// 5 mm, with one overhang of 0.5 and with 0.5 beside 0.3.
    #[test]
    fn two_planes_that_come_in_and_tie_on_their_wall_line_are_told() {
        let t = |d: f64| d.to_radians().tan();
        for pose in 0..8 {
            for over in [0.5, 0.3] {
                for off in [
                    -0.006, -0.005, -0.001, -1.1e-6, -5e-7, 0.0, 5e-7, 1.1e-6, 0.001, 0.005, 0.006,
                ] {
                    let walls = [
                        (0.0, 0.0, 20.0, 3.0 + off - over * t(20.0), over),
                        (4.0, 0.0, 35.0, 3.0 - 0.5 * t(35.0), 0.5),
                        (8.0, 0.0, 45.0, 2.2, 1.5),
                        (8.0, 5.0, 45.0, 3.4, 0.3),
                        (0.0, 5.0, 45.0, 3.4, 0.3),
                    ];
                    let (area, said) = told_of(&walls, pose);
                    let name = format!("pose {pose}, {over}, {off}: {area} {said:?}");
                    if (1e-6..0.0055).contains(&f64::abs(off)) {
                        assert!(
                            matches!(said[..], [([20.0, 35.0], by)] if (by - off.abs()).abs() < 1e-9),
                            "{name}"
                        );
                    } else {
                        assert!(said.is_empty(), "{name}");
                    }
                    if over == 0.5 && off.abs() < 1e-5 {
                        let below = if off < -1e-6 { 3.47583 } else { 0.0 };
                        let want = 65.423464 + 4.3 * 0.5 / 20f64.to_radians().cos() + below;
                        assert!((area - want).abs() < 2e-5, "{name}, by hand {want}");
                    }
                }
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
                    let found = super::near_level(&p.parts[0]);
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
