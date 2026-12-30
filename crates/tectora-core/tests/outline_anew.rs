//! `INP-007`, an outline given anew (`edit::outline`): the walls of a house
//! that is moved, turned, scaled, mirrored or corrected keep their roofs
//! whichever corner the outline starts at and whichever way round it goes,
//! and a wall that is no old one gets an eave.

use tectora_core::edit::outline::{default_wall, keep_walls};
use tectora_core::edit::plain_edge;
use tectora_core::geom::Point2;
use tectora_core::model::{EdgeDef, HalfHip, Project, RoofPart};
use tectora_core::quantities::roof_totals;

type Xy = (f64, f64);

const RECT: &[Xy] = &[(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)];
const L: &[Xy] = &[
    (0.0, 0.0),
    (12.0, 0.0),
    (12.0, 5.0),
    (5.0, 5.0),
    (5.0, 12.0),
    (0.0, 12.0),
];
const T: &[Xy] = &[
    (0.0, 0.0),
    (14.0, 0.0),
    (14.0, 5.0),
    (10.0, 5.0),
    (10.0, 11.0),
    (5.0, 11.0),
    (5.0, 5.0),
    (0.0, 5.0),
];
const U: &[Xy] = &[
    (0.0, 0.0),
    (16.0, 0.0),
    (16.0, 11.0),
    (11.0, 11.0),
    (11.0, 5.0),
    (5.0, 5.0),
    (5.0, 9.0),
    (0.0, 9.0),
];
const STEP: &[Xy] = &[
    (0.0, 0.0),
    (12.0, 0.0),
    (12.0, 8.0),
    (7.0, 8.0),
    (7.0, 6.0),
    (0.0, 6.0),
];
/// With a slanted wall, whose direction a scale of one axis changes.
const SLANT: &[Xy] = &[(0.0, 0.0), (12.0, 0.0), (12.0, 6.0), (9.0, 9.0), (0.0, 9.0)];

fn at((x, y): Xy) -> Point2 {
    Point2::new(x, y)
}

fn mm(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// A building on `points`, counter-clockwise; every wall has an overhang of
/// its own, those in `gables` are gables, the first of them clipped with
/// `clipped`.
fn building(points: &[Xy], gables: &[usize], clipped: bool) -> RoofPart {
    let edges = (points.iter().enumerate())
        .map(|(i, &p)| {
            let gable = gables.contains(&i);
            let mut e = plain_edge(at(p), if gable { 90.0 } else { 35.0 }, 3.0, 0.0);
            e.overhang = mm(0.2 + 0.05 * i as f64);
            if clipped && gables.first() == Some(&i) {
                e.half_hip = Some(HalfHip {
                    height: 4.5,
                    pitch_deg: 50.0,
                });
            }
            e
        })
        .collect();
    RoofPart::new("House", edges)
}

fn houses() -> Vec<(&'static str, RoofPart)> {
    vec![
        ("hip", building(RECT, &[], false)),
        ("gable", building(RECT, &[1, 3], false)),
        ("clipped gable", building(RECT, &[1, 3], true)),
        ("L gables", building(L, &[1, 4], false)),
        ("L hip", building(L, &[], false)),
        ("T gables", building(T, &[1, 4, 7], false)),
        ("U gables", building(U, &[2, 6], true)),
        ("step", building(STEP, &[1, 5], false)),
        ("slant", building(SLANT, &[4], false)),
    ]
}

fn fresh() -> EdgeDef {
    plain_edge(at((0.0, 0.0)), 12.0, 3.0, 0.9)
}

/// `old` with the outline `points` as `set_outline` gives it, and the walls
/// it says are new.
fn given(old: &RoofPart, points: &[Xy]) -> (RoofPart, Vec<usize>) {
    let mut new = RoofPart::new("House", Vec::new());
    for (i, &p) in points.iter().enumerate() {
        let mut e = old.edges.get(i).cloned().unwrap_or_else(fresh);
        e.start = at(p);
        e.direction_rad = None;
        new.edges.push(e);
    }
    new.normalize_ccw();
    let told = keep_walls(old, &mut new, &fresh());
    (new, told)
}

/// `old` on the corners `points`, wall by wall.
fn placed(old: &RoofPart, points: &[Xy]) -> RoofPart {
    let mut p = old.clone();
    for (e, &q) in p.edges.iter_mut().zip(points) {
        e.start = at(q);
    }
    p.normalize_ccw();
    p
}

/// `points` from corner `first` on, the other way round with `back`.
fn from_corner(points: &[Xy], first: usize, back: bool) -> Vec<Xy> {
    let n = points.len();
    let mut out: Vec<Xy> = (0..n).map(|i| points[(first + i) % n]).collect();
    if back {
        out.reverse();
    }
    out
}

fn turned(points: &[Xy], deg: f64, by: Xy) -> Vec<Xy> {
    let (s, c) = deg.to_radians().sin_cos();
    (points.iter())
        .map(|&(x, y)| (mm(x * c - y * s + by.0), mm(x * s + y * c + by.1)))
        .collect()
}

fn corners(part: &RoofPart) -> Vec<Xy> {
    part.edges.iter().map(|e| (e.start.x, e.start.y)).collect()
}

/// The figures of the offer: area, every line length, the ridge.
fn figures(part: &RoofPart) -> Vec<f64> {
    let mut p = Project::new("House");
    p.parts.push(part.clone());
    let t = roof_totals(&p);
    assert!(t.roof_area > 10.0);
    let mut out = vec![t.roof_area];
    let lines = serde_json::to_value(&t).unwrap();
    out.extend(
        lines
            .as_object()
            .unwrap()
            .values()
            .filter_map(|v| v.as_f64()),
    );
    out
}

fn same_figures(a: &[f64], b: &[f64], what: &str) {
    assert_eq!(a.len(), b.len(), "{what}");
    for (x, y) in a.iter().zip(b) {
        assert!((x - y).abs() <= 0.03, "{what}: {a:?} {b:?}");
    }
}

/// The overhang of the wall from `a` to `b`: which wall it is.
fn roof_of(part: &RoofPart, a: Xy, b: Xy) -> Option<EdgeDef> {
    let n = part.edges.len();
    (0..n)
        .find(|&i| {
            part.edges[i].start.distance(at(a)) < 1e-6
                && part.edges[(i + 1) % n].start.distance(at(b)) < 1e-6
        })
        .map(|i| EdgeDef {
            start: at((0.0, 0.0)),
            ..part.edges[i].clone()
        })
}

/// Every wall of `now` has the roof of the wall of `want` in its place.
fn same_walls(now: &RoofPart, want: &RoofPart, what: &str) {
    let c = corners(want);
    let n = c.len();
    assert_eq!(now.edges.len(), n, "{what}");
    for i in 0..n {
        let (a, b) = (c[i], c[(i + 1) % n]);
        assert_eq!(roof_of(now, a, b), roof_of(want, a, b), "{what}, wall {i}");
    }
}

/// Every first corner and both ways round.
fn every_order(old: &RoofPart, points: &[Xy], check: impl Fn(&RoofPart, &str)) {
    for first in 0..points.len() {
        for back in [false, true] {
            let (new, told) = given(old, &from_corner(points, first, back));
            let what = format!("from {first}, back {back}, {points:?}");
            assert_eq!(told, Vec::<usize>::new(), "{what}");
            check(&new, &what);
        }
    }
}

/// R2-WALL-01: a house moved keeps its roofs, wall by wall.
#[test]
fn a_moved_outline_keeps_its_roofs() {
    for (name, old) in houses() {
        for by in [
            (5.0, 5.0),
            (0.0, -7.0),
            (3.0, 0.0),
            (30.0, 0.0),
            (-4.0, 2.0),
            (100.0, 40.0),
            (0.5, 0.0),
        ] {
            let points = turned(&corners(&old), 0.0, by);
            let want = placed(&old, &points);
            every_order(&old, &points, |new, what| {
                same_walls(new, &want, &format!("{name} by {by:?} {what}"));
            });
        }
    }
}

/// R2-WALL-01: a house turned keeps its roofs. An outline that looks the same
/// turned halfway (a rectangle) may be read either way, with the same figures.
#[test]
fn a_turned_outline_keeps_its_roofs() {
    for (name, old) in houses() {
        let was = figures(&old);
        for step in 0..=24 {
            let points = turned(&corners(&old), 15.0 * f64::from(step), (3.0, -2.0));
            let want = placed(&old, &points);
            let exact = corners(&old).len() != 4;
            // The figures once a turn: they do not hang on the order.
            let (new, _) = given(&old, &points);
            let what = format!("{name} turned by {}", 15 * step);
            same_figures(&figures(&new), &was, &what);
            if exact || step != 12 {
                same_walls(&new, &want, &what);
            }
            every_order(&old, &points, |new, order| {
                let what = format!("{what} {order}");
                if exact {
                    same_walls(new, &want, &what);
                    return;
                }
                let half = placed(&old, &from_corner(&points, 2, false));
                let one = |w: &RoofPart| {
                    let c = corners(w);
                    (0..4).all(|i| {
                        roof_of(new, c[i], c[(i + 1) % 4]) == roof_of(w, c[i], c[(i + 1) % 4])
                    })
                };
                // Turned by a right angle and from another corner it is also
                // the rectangle of the other shape, in the order of the list.
                let listed = placed(&old, &corners(new));
                let right_angle = step % 12 == 6;
                assert!(
                    one(&want) || one(&half) || (right_angle && one(&listed)),
                    "{what}"
                );
            });
        }
    }
}

/// R2-WALL-01: a house scaled, evenly or along one axis, also when it is moved
/// and turned with it, has the roof of the house built so.
#[test]
fn a_scaled_outline_has_the_roof_of_the_house_built_so() {
    for (name, old) in houses() {
        for (sx, sy) in [
            (0.8, 0.8),
            (1.1, 1.1),
            (1.25, 1.25),
            (1.5, 1.5),
            (1.2, 1.0),
            (1.0, 1.4),
            (0.8, 1.3),
        ] {
            let grown: Vec<Xy> = (corners(&old).iter())
                .map(|&(x, y)| (mm(x * sx), mm(y * sy)))
                .collect();
            let want = placed(&old, &grown);
            let what = format!("{name} times {sx}, {sy}");
            let (new, _) = given(&old, &grown);
            same_figures(&figures(&new), &figures(&want), &what);
            every_order(&old, &grown, |new, order| {
                same_walls(new, &want, &format!("{what} {order}"));
            });
            for deg in [30.0, 90.0, 137.0, 270.0] {
                // A rectangle of another size at a right angle is one that
                // stands as it stood and was given from another corner.
                if grown.len() == 4 && deg % 90.0 == 0.0 {
                    continue;
                }
                let points = turned(&grown, deg, (40.0, 7.0));
                let (new, told) = given(&old, &points);
                let what = format!("{what} turned by {deg}");
                assert!(told.is_empty(), "{what}");
                same_walls(&new, &placed(&old, &points), &what);
            }
        }
    }
}

/// R2-WALL-01: a corrected footprint: two walls of a T in one line do not swap.
#[test]
fn a_corrected_outline_keeps_its_roofs() {
    let old = building(T, &[1, 4, 7], false);
    for deg in [0.0, 30.0, 90.0, 137.0, 180.0] {
        let old = placed(&old, &turned(T, deg, (0.0, 0.0)));
        // The left wing 20 cm deeper, or both, and the stem moved.
        for (left, right, stem) in [(5.2, 5.0, 0.0), (5.2, 5.2, 0.0), (4.9, 5.3, 0.4)] {
            let mut p = T.to_vec();
            (p[6].1, p[7].1) = (left, left);
            (p[2].1, p[3].1) = (right, right);
            for q in &mut p[3..7] {
                q.0 += stem;
            }
            let points = turned(&p, deg, (0.0, 0.0));
            let want = placed(&old, &points);
            every_order(&old, &points, |new, what| {
                same_walls(new, &want, &format!("{deg}: {what}"));
            });
        }
    }
}

/// A rectangle measured again, nearly square now: it stands where it stood, so
/// it was not turned, whichever corner is given first.
#[test]
fn a_rectangle_measured_again_is_not_turned() {
    let old = building(RECT, &[1, 3], false);
    for points in [
        [(1.7, -1.5), (11.2, -1.5), (11.2, 8.5), (1.7, 8.5)],
        [(0.0, 0.0), (12.0, 0.0), (12.0, 13.0), (0.0, 13.0)],
        [(-0.5, -1.0), (8.0, -1.0), (8.0, 9.5), (-0.5, 9.5)],
    ] {
        let want = placed(&old, &points);
        every_order(&old, &points, |new, what| same_walls(new, &want, what));
    }
}

/// A mirrored house keeps its roofs, as it does by number in the order given.
#[test]
fn a_mirrored_outline_keeps_its_roofs() {
    for (name, old) in houses() {
        let points: Vec<Xy> = (corners(&old).iter())
            .map(|&(x, y)| (mm(-x + 2.0), y))
            .collect();
        let want = placed(&old, &points);
        let (new, told) = given(&old, &points);
        assert!(told.is_empty());
        // One that is its own mirror image may be read as turned.
        same_figures(&figures(&new), &figures(&want), name);
        if !matches!(corners(&old).len(), 4) && !name.starts_with('L') {
            same_walls(&new, &want, name);
        }
    }
}

/// A direction change at the start of wall `i`, halfway between the wall
/// before and this one: with the wall's own values, but no half-hip, pitch
/// break or cladding, and 35 degrees where the wall is a gable.
fn store_direction_change(part: &mut RoofPart, i: usize) {
    use std::f64::consts::{PI, TAU};
    let n = part.edges.len();
    let along = |k: usize| {
        let (a, b) = (part.edges[k].start, part.edges[(k + 1) % n].start);
        (b.y - a.y).atan2(b.x - a.x)
    };
    let before = along((i + n - 1) % n);
    let turn = (along(i) - before + PI).rem_euclid(TAU) - PI;
    let mut wall = part.edges[i].clone();
    wall.half_hip = None;
    wall.breaks.clear();
    wall.clad = false;
    if wall.is_gable() {
        wall.pitch_deg = 35.0;
    }
    wall.direction_rad = Some((before + turn / 2.0).rem_euclid(TAU));
    part.edges.insert(i, wall);
}

/// R2-WALL-06: the same corners give the same job, stored direction changes
/// too.
#[test]
fn the_same_corners_change_nothing() {
    for (name, mut old) in houses() {
        // Stored with two: no tool makes one (`INP-007`, owner decision
        // 2026-12-29).
        for i in [2, 0] {
            store_direction_change(&mut old, i);
        }
        let mut real = corners(&old);
        real.dedup();
        let was = figures(&old);
        // As `get_project` lists them, and each corner once.
        for points in [corners(&old), real.clone()] {
            let (new, told) = given(&old, &points);
            assert_eq!((&new, told), (&old, Vec::new()), "{name}");
        }
        for first in 0..real.len() {
            for back in [false, true] {
                let (new, told) = given(&old, &from_corner(&real, first, back));
                assert!(told.is_empty());
                assert_eq!(new.edges.len(), old.edges.len(), "{name}");
                same_figures(&figures(&new), &was, name);
            }
        }
        // Moved and turned with the house too.
        for (deg, by) in [(0.0, (5.0, 5.0)), (75.0, (1.0, 0.0)), (90.0, (0.0, 0.0))] {
            let (new, _) = given(&old, &turned(&real, deg, by));
            assert_eq!(new.edges.len(), old.edges.len(), "{name} {deg}");
            same_figures(&figures(&new), &was, name);
        }
    }
}

/// GAP-MATH-002: a bay on a house whose last wall is a gable gets eaves, and
/// the walls that are new are told.
#[test]
fn a_new_wall_gets_an_eave_and_is_told() {
    let mut old = building(RECT, &[1, 3], false);
    old.edges[2].overhang = 0.2;
    let eave = default_wall(&old).unwrap();
    assert!(!eave.is_gable());
    assert_eq!((eave.pitch_deg, eave.overhang), (35.0, 0.2));
    // The bay in the middle of the front eave.
    let points = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, -2.0),
        (6.0, -2.0),
        (6.0, 0.0),
        (12.0, 0.0),
        (12.0, 8.0),
        (0.0, 8.0),
    ];
    for first in 0..points.len() {
        for back in [false, true] {
            let mut new = RoofPart::new("House", Vec::new());
            for (i, p) in from_corner(&points, first, back).into_iter().enumerate() {
                let mut e = old.edges.get(i).unwrap_or(&eave).clone();
                e.start = at(p);
                new.edges.push(e);
            }
            new.normalize_ccw();
            let told = keep_walls(&old, &mut new, &eave);
            assert_eq!(told.len(), 4, "from {first}");
            for &k in &told {
                assert_eq!(new.edges[k].pitch_deg, 35.0, "from {first}");
            }
            let gables: Vec<f64> = (new.edges.iter())
                .filter(|e| e.is_gable())
                .map(|e| e.start.x)
                .collect();
            assert_eq!(gables.len(), 2, "from {first}: {gables:?}");
        }
    }
    // The most common eave, whatever the last wall is; none where all are gables.
    let all = building(RECT, &[0, 1, 2, 3], false);
    assert!(default_wall(&all).is_none());
    let mut odd = building(L, &[5], false);
    for (i, e) in odd.edges.iter_mut().enumerate() {
        e.overhang = if i == 0 { 1.0 } else { 0.4 };
    }
    assert_eq!(default_wall(&odd).unwrap().overhang, 0.4);
}

/// Hundreds of walls, and corners on one spot: an answer in no time, no panic.
#[test]
fn an_odd_outline_is_no_trouble() {
    let n = 1000;
    let round = |r: f64, by: f64| -> Vec<Xy> {
        (0..n)
            .map(|i| {
                let a = f64::from(i) * std::f64::consts::TAU / f64::from(n);
                (mm(r * a.cos() + by), mm(r * a.sin()))
            })
            .collect()
    };
    let old = building(&round(200.0, 0.0), &[7], false);
    let points = round(200.0, 30.0);
    let (new, told) = given(&old, &from_corner(&points, 400, false));
    assert!(told.is_empty());
    same_walls(&new, &placed(&old, &points), "round");
    let house = building(RECT, &[1, 3], false);
    for points in [
        vec![(1.0, 1.0); 4],
        vec![(0.0, 0.0), (5.0, 0.0), (10.0, 0.0), (15.0, 0.0)],
        vec![(0.0, 0.0), (0.0, 0.0), (10.0, 8.0), (0.0, 8.0)],
        vec![(1e6, 1e6), (-1e6, 1e6), (-1e6, -1e6), (1e6, -1e6)],
        vec![
            (f64::NAN, 0.0),
            (1.0, 0.0),
            (1.0, f64::INFINITY),
            (0.0, 1.0),
        ],
    ] {
        assert_eq!(given(&house, &points).0.edges.len(), 4);
    }
    let empty = RoofPart::new("House", Vec::new());
    assert_eq!(given(&empty, RECT).0.edges.len(), 4);
}
