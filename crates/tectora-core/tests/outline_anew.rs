//! `INP-007`, an outline given anew (`edit::outline`): the walls of a house
//! that is moved, turned, scaled, mirrored or corrected keep their roofs
//! whichever corner the outline starts at and whichever way round it goes,
//! and a wall that is no old one gets an eave.

use tectora_core::calc::generate_project;
use tectora_core::diff::diff;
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

// ------------------------------- moved and changed in one call (OUTLINE-01)

/// The Z house of OUTLINE-01, two wings of 8 x 8 m that overlap from (6,4) to
/// (8,8), with the corner (4,0) inside its south wall.
const Z_CUT: &[Xy] = &[
    (0.0, 0.0),
    (4.0, 0.0),
    (8.0, 0.0),
    (8.0, 4.0),
    (14.0, 4.0),
    (14.0, 12.0),
    (6.0, 12.0),
    (6.0, 8.0),
    (0.0, 8.0),
];
/// The same footprint without that corner.
const Z: &[Xy] = &[
    (0.0, 0.0),
    (8.0, 0.0),
    (8.0, 4.0),
    (14.0, 4.0),
    (14.0, 12.0),
    (6.0, 12.0),
    (6.0, 8.0),
    (0.0, 8.0),
];
/// The L house of OUTLINE-01, with the corner (14,2.5) inside its east gable.
const L_CUT: &[Xy] = &[
    (0.0, 0.0),
    (14.0, 0.0),
    (14.0, 2.5),
    (14.0, 5.0),
    (8.0, 5.0),
    (8.0, 12.0),
    (0.0, 12.0),
];

fn moved(points: &[Xy], by: Xy) -> Vec<Xy> {
    turned(points, 0.0, by)
}

/// A building on `points`: 40 degrees from 3 m with 0.5 m of overhang, the
/// walls `gables` gables, past those of `continuing` the roof goes on.
fn plain_house(points: &[Xy], gables: &[usize], continuing: &[usize]) -> RoofPart {
    let edges = (points.iter().enumerate())
        .map(|(i, &p)| {
            let pitch = if gables.contains(&i) { 90.0 } else { 40.0 };
            let mut e = plain_edge(at(p), pitch, 3.0, 0.5);
            e.roof_continues = continuing.contains(&i);
            e
        })
        .collect();
    RoofPart::new("House", edges)
}

/// The walls of `part` that are so, from corner to corner.
fn walls_that(part: &RoofPart, are: impl Fn(&EdgeDef) -> bool) -> Vec<(Xy, Xy)> {
    let c = corners(part);
    (0..c.len())
        .filter(|&i| are(&part.edges[i]))
        .map(|i| (c[i], c[(i + 1) % c.len()]))
        .collect()
}

/// What is left out of the totals and the eaves (T) that count, m.
fn uncounted_and_eaves(part: &RoofPart) -> (f64, f64) {
    let long = |a: [f64; 3], b: [f64; 3]| {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    };
    let mut p = Project::new("House");
    p.parts.push(part.clone());
    let geos = generate_project(&p);
    let left_out = (geos.iter().flat_map(|g| &g.uncounted_lines))
        .map(|l| long(l.a, l.b))
        .sum();
    let eaves = (geos.iter().flat_map(|g| &g.lines))
        .filter(|l| l.dacad_code() == "T")
        .map(|l| long(l.a, l.b))
        .sum();
    (left_out, eaves)
}

/// The definitions of the walls in their order, without where they stand.
fn definitions(part: &RoofPart) -> Vec<EdgeDef> {
    (part.edges.iter())
        .map(|e| EdgeDef {
            start: at((0.0, 0.0)),
            ..e.clone()
        })
        .collect()
}

/// OUTLINE-01, the Z: moved by (5,2) and its corner (4,0) left out in one
/// call, the roof still goes on past the wall it went on past, (6,12)-(6,8),
/// which is (11,14)-(11,10) now, and every wall has its own roof.
#[test]
fn a_moved_z_that_loses_a_corner_continues_past_the_same_wall() {
    let old = plain_house(Z_CUT, &[2, 4, 6, 8], &[6]);
    let (new, told) = given(&old, &moved(Z, (5.0, 2.0)));
    assert_eq!(
        walls_that(&new, |e| e.roof_continues),
        [((11.0, 14.0), (11.0, 10.0))]
    );
    // The walls that run north or south, and no other.
    assert_eq!(
        walls_that(&new, EdgeDef::is_gable),
        walls_that(&new, |e| [1, 3, 5, 7]
            .iter()
            .any(|&i| new.edges[i].start == e.start)),
    );
    assert_eq!(told, Vec::<usize>::new());
    assert_eq!(definitions(&new), definitions(&given(&old, Z).0));
    // By hand: the north wing is 8 m wide (y 6 to 14), so its ridge is at
    // y = 10, where the wall ends. Its verge runs from the eave, 0.5 m past
    // y = 14, up to that ridge: 4.5 m in plan, 4.5 / cos 40 = 5.874 m.
    let want = 4.5 / 40f64.to_radians().cos();
    let (got, _) = uncounted_and_eaves(&new);
    assert!((got - want).abs() < 1e-3, "{got} m uncounted, want {want}");
}

/// OUTLINE-01, the L: moved by (5,2) and the corner inside its continuing
/// east gable left out in one call, the inner wall (8,5)-(8,12), which is
/// (13,7)-(13,14) now, stays the eave it was.
#[test]
fn a_moved_l_that_loses_a_corner_keeps_its_inner_eave() {
    let old = plain_house(L_CUT, &[1, 2, 6], &[1, 2]);
    let whole: Vec<Xy> = (L_CUT.iter().copied())
        .filter(|&p| p != (14.0, 2.5))
        .collect();
    let (new, told) = given(&old, &moved(&whole, (5.0, 2.0)));
    let (east, west) = (((19.0, 2.0), (19.0, 7.0)), ((5.0, 14.0), (5.0, 2.0)));
    assert_eq!(walls_that(&new, EdgeDef::is_gable), [east, west]);
    assert_eq!(walls_that(&new, |e| e.roof_continues), [east]);
    assert_eq!(told, Vec::<usize>::new());
    let here = given(&old, &whole).0;
    assert_eq!(definitions(&new), definitions(&here));
    // By hand, in the old place. Left out: the verges of the 5 m gable with
    // 0.5 m of overhang at both ends, 6 / cos 40 = 7.832 m. The eaves: south
    // from x = -0.5 to 14.5 (15 m), north of the wing from 14.5 to the valley
    // at 8.5 (6 m), east from y = 5.5 to 12.5 (7 m), north from x = 8.5 to
    // -0.5 (9 m): 37 m.
    let want = (6.0 / 40f64.to_radians().cos(), 37.0);
    for (what, part) in [("in place", &here), ("moved", &new)] {
        let got = uncounted_and_eaves(part);
        let near = (got.0 - want.0).abs() < 1e-3 && (got.1 - want.1).abs() < 1e-3;
        assert!(
            near,
            "{what}: {got:?} m uncounted and of eaves, want {want:?}"
        );
    }
}

/// The shifts of the sweep, m.
const SHIFTS: [Xy; 6] = [
    (3.0, 0.0),
    (0.0, 3.0),
    (5.0, 2.0),
    (30.0, 5.0),
    (-7.0, -4.0),
    (0.5, 0.0),
];

/// One outline given anew: the old building and the new corners in the place
/// of the old ones.
struct Given {
    what: String,
    old: RoofPart,
    points: Vec<Xy>,
}

/// How the new outline of the sweep differs from the old one, but for the move.
#[derive(Clone, Copy, Debug)]
enum Changed {
    /// A corner inside a wall is left out.
    Dropped,
    /// A corner is put inside a wall.
    Put,
    /// A corner is put 1 m before a wall, which makes two walls of it.
    Bent,
    /// A corner of the house is cut off, by a wall that is new.
    CutOff,
    /// A corner inside a wall is left out and one is put inside the wall so
    /// many walls further on: as many corners as before.
    Swapped(usize),
}

/// `points` as a building in which no two walls have the same roof: gables at
/// `gables`, past those of `continuing` the roof goes on.
fn unlike_walls(points: &[Xy], gables: &[usize], continuing: &[usize]) -> RoofPart {
    let mut part = building(points, gables, false);
    for (i, e) in part.edges.iter_mut().enumerate() {
        if !gables.contains(&i) {
            e.pitch_deg = 30.0 + i as f64;
        }
        e.material = 1 + (i % 5) as u8;
        e.roof_continues = continuing.contains(&i);
    }
    part
}

/// `points` with `more` after corner `k`.
fn with_corner(points: &[Xy], k: usize, more: Xy) -> Vec<Xy> {
    let mut out = points.to_vec();
    out.insert(k + 1, more);
    out
}

/// The outlines of the sweep: a rectangle, an L, a T and a Z, changed so at
/// each of their walls (corners), with each gable in turn continuing.
fn changed_outlines(how: Changed) -> Vec<Given> {
    let shapes: [(&str, &[Xy], &[usize]); 4] = [
        ("rectangle", RECT, &[1, 3]),
        ("L", L, &[1, 4]),
        ("T", T, &[1, 4, 7]),
        ("Z", Z, &[1, 3, 5, 7]),
    ];
    let mut out = Vec::new();
    for (name, shape, gables) in shapes {
        if matches!(how, Changed::Swapped(on) if on >= shape.len()) {
            continue;
        }
        for k in 0..shape.len() {
            let (a, b) = (shape[k], shape[(k + 1) % shape.len()]);
            let long = (b.0 - a.0).hypot(b.1 - a.1);
            let (ux, uy) = ((b.0 - a.0) / long, (b.1 - a.1) / long);
            // Not halfway, so that one piece is the longer one; `out` to the
            // outside of the wall.
            let on = |along: f64, out: f64| {
                (
                    mm(a.0 + along * ux + out * uy),
                    mm(a.1 + along * uy - out * ux),
                )
            };
            let inside = with_corner(shape, k, on(0.4 * long, 0.0));
            // The gables of the old outline, and which of them continue.
            let split: Vec<usize> = (0..inside.len())
                .filter(|&i| gables.contains(&if i > k { i - 1 } else { i }))
                .collect();
            let (points, was, gables) = match how {
                Changed::Dropped => (shape.to_vec(), &inside[..], &split[..]),
                Changed::Swapped(on) => {
                    let j = (k + on) % shape.len();
                    let (c, d) = (shape[j], shape[(j + 1) % shape.len()]);
                    let put = (mm(0.7 * c.0 + 0.3 * d.0), mm(0.7 * c.1 + 0.3 * d.1));
                    (with_corner(shape, j, put), &inside[..], &split[..])
                }
                Changed::Put => (inside.clone(), shape, gables),
                Changed::Bent => (with_corner(shape, k, on(0.4 * long, 1.0)), shape, gables),
                Changed::CutOff => {
                    let before = shape[(k + shape.len() - 1) % shape.len()];
                    let back = (before.0 - a.0).hypot(before.1 - a.1);
                    let mut points = with_corner(shape, k, on(1.3, 0.0));
                    points[k] = (
                        mm(a.0 + 0.9 * (before.0 - a.0) / back),
                        mm(a.1 + 0.9 * (before.1 - a.1) / back),
                    );
                    (points, shape, gables)
                }
            };
            let mut flags: Vec<Vec<usize>> = gables.iter().map(|&g| vec![g]).collect();
            if was.len() > shape.len() && gables.contains(&k) {
                // Both pieces of the wall that is made one.
                flags.push(vec![k, k + 1]);
            }
            for on in flags {
                out.push(Given {
                    what: format!("{name}, {how:?} at {k}, {on:?} continuing"),
                    old: unlike_walls(was, gables, &on),
                    points: points.clone(),
                });
            }
        }
    }
    out
}

/// The ways a corner's walls run: the one that ends there and the one that
/// starts there.
fn runs(p: &[Xy], i: usize) -> (Xy, Xy) {
    let way = |a: Xy, b: Xy| {
        let long = (b.0 - a.0).hypot(b.1 - a.1);
        ((b.0 - a.0) / long, (b.1 - a.1) / long)
    };
    let n = p.len();
    (way(p[(i + n - 1) % n], p[i]), way(p[i], p[(i + 1) % n]))
}

/// How many corners of `old` land on a corner of `new` of the same kind (its
/// two walls run the same ways) when it is moved by `by`.
fn landing(old: &[Xy], new: &[Xy], by: Xy) -> usize {
    let same_way = |a: Xy, b: Xy| a.0 * b.0 + a.1 * b.1 > 0.999;
    let lands = |i: usize| {
        let (o, (oi, oo)) = (old[i], runs(old, i));
        (0..new.len()).any(|j| {
            let (n, (ni, no)) = (new[j], runs(new, j));
            (o.0 + by.0 - n.0).hypot(o.1 + by.1 - n.1) <= 1e-3
                && same_way(oi, ni)
                && same_way(oo, no)
        })
    };
    (0..old.len()).filter(|&i| lands(i)).count()
}

/// The walls of `new` between the same two corners as a wall of `old`, with
/// the building on the same side: both run counter-clockwise.
fn kept_walls(old: &[Xy], new: &[Xy]) -> Vec<(Xy, Xy)> {
    let near = |a: Xy, b: Xy| (a.0 - b.0).hypot(a.1 - b.1) <= 1e-3;
    let walls = |p: &[Xy]| -> Vec<(Xy, Xy)> {
        (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).collect()
    };
    let was = walls(old);
    (walls(new).into_iter())
        .filter(|w| was.iter().any(|o| near(o.0, w.0) && near(o.1, w.1)))
        .collect()
}

/// The shift of the building: none where it keeps a wall, or a corner of the
/// same kind; else the move that lands the most corners, two or more, of
/// several the shortest, then the first by (x, y).
fn shift_of(old: &[Xy], new: &[Xy]) -> Option<Xy> {
    if !kept_walls(old, new).is_empty() || landing(old, new, (0.0, 0.0)) > 0 {
        return None;
    }
    (old.iter())
        .flat_map(|o| new.iter().map(|n| (mm(n.0 - o.0), mm(n.1 - o.1))))
        .map(|d| (landing(old, new, d), d))
        .filter(|&(n, _)| n >= 2)
        .min_by(|(n, a), (m, b)| {
            (m.cmp(n))
                .then(mm(a.0.hypot(a.1)).total_cmp(&mm(b.0.hypot(b.1))))
                .then(a.0.total_cmp(&b.0))
                .then(a.1.total_cmp(&b.1))
        })
        .map(|(_, d)| d)
}

/// Asks `wrong` of every outline of the sweep in every order: the building,
/// what is given in its place and what is given moved (each with the walls
/// told as new), and the move.
type Answer = (RoofPart, Vec<usize>);
fn moved_is_as_in_place(
    kinds: &[Changed],
    wrong: impl Fn(&RoofPart, &Answer, &Answer, Xy) -> Option<String>,
) {
    let (mut bad, mut all) = (Vec::new(), 0);
    let mut by_kind = String::new();
    for &how in kinds {
        let (bad_before, all_before) = (bad.len(), all);
        for Given { what, old, points } in changed_outlines(how) {
            for by in SHIFTS {
                let there = moved(&points, by);
                assert_eq!(shift_of(&corners(&old), &there), Some(by), "{what}");
                for first in 0..points.len() {
                    for back in [false, true] {
                        let here = given(&old, &from_corner(&points, first, back));
                        let gone = given(&old, &from_corner(&there, first, back));
                        all += 1;
                        if let Some(w) = wrong(&old, &here, &gone, by) {
                            bad.push(format!("{what}, by {by:?}, from {first}, back {back}: {w}"));
                        }
                    }
                }
            }
        }
        assert!(all > all_before, "{how:?}: no outline");
        // The first of each kind.
        if let Some(first) = bad.get(bad_before) {
            by_kind += &format!(
                "\n{how:?}: {} of {} wrong: {first}",
                bad.len() - bad_before,
                all - all_before
            );
        }
    }
    assert!(bad.is_empty(), "{} of {all} wrong:{by_kind}", bad.len());
}

/// Each wall of the outline given moved has the roof (every field), the place
/// but for the move, and the word whether it is new, of the one given in place.
fn walls_as_in_place(_: &RoofPart, here: &Answer, gone: &Answer, by: Xy) -> Option<String> {
    let (want, got) = (definitions(&here.0), definitions(&gone.0));
    let name = |e: &EdgeDef| (e.pitch_deg, e.overhang, e.roof_continues);
    if got != want {
        let names = |w: &[EdgeDef]| w.iter().map(name).collect::<Vec<_>>();
        return Some(format!(
            "(pitch, overhang, continues) {:?}, in place {:?}",
            names(&got),
            names(&want)
        ));
    }
    if gone.1 != here.1 {
        return Some(format!("new walls {:?}, in place {:?}", gone.1, here.1));
    }
    let place = moved(&corners(&here.0), by);
    (corners(&gone.0) != place).then(|| format!("corners {:?}, want {place:?}", corners(&gone.0)))
}

/// OUTLINE-01: moved and a corner inside a wall left out is that corner left
/// out, then moved.
#[test]
fn a_moved_outline_that_drops_a_corner_is_the_one_in_place_moved() {
    moved_is_as_in_place(&[Changed::Dropped], walls_as_in_place);
}

/// OUTLINE-01: moved and a corner put inside a wall.
#[test]
fn a_moved_outline_with_a_corner_put_into_a_wall_is_the_one_in_place_moved() {
    moved_is_as_in_place(&[Changed::Put], walls_as_in_place);
}

/// OUTLINE-01: moved and a wall bent outward at a new corner.
#[test]
fn a_moved_outline_with_a_wall_bent_is_the_one_in_place_moved() {
    moved_is_as_in_place(&[Changed::Bent], walls_as_in_place);
}

/// OUTLINE-01: moved and a corner of the house cut off by a new wall.
#[test]
fn a_moved_outline_with_a_corner_cut_off_is_the_one_in_place_moved() {
    moved_is_as_in_place(&[Changed::CutOff], walls_as_in_place);
}

/// OUTLINE-01: moved, a corner inside a wall left out and one put into another
/// wall: as many corners as before, and still the walls and the new ones as in
/// place.
#[test]
fn a_moved_outline_with_a_corner_in_another_wall_is_the_one_in_place_moved() {
    let kinds: Vec<Changed> = (1..Z.len()).map(Changed::Swapped).collect();
    moved_is_as_in_place(&kinds, walls_as_in_place);
}

// What the shift of the building must not change.

/// A corner left out where the house stands: the longer piece of the wall it
/// was in gives the roof, every other wall keeps its own.
#[test]
fn a_corner_dropped_in_place_leaves_every_other_wall_as_it_was() {
    // The corner (4,0) parts a wall of 8 m in 3 and 5 m here.
    let mut cut = Z_CUT.to_vec();
    cut[1] = (3.0, 0.0);
    let old = unlike_walls(&cut, &[2, 4, 6, 8], &[6]);
    let mut want = old.clone();
    let first = want.edges.remove(0);
    want.edges[0].start = first.start;
    every_order(&old, Z, |new, what| same_walls(new, &want, what));
}

/// The outline as it was, in its place, from any corner: each wall as it was,
/// the flag included.
#[test]
fn an_outline_given_where_it_stands_leaves_every_wall_as_it_was() {
    for (shape, gables) in [(Z, [1, 3, 5, 7]), (T, [1, 4, 7, 7])] {
        let old = unlike_walls(shape, &gables, &[gables[1]]);
        every_order(&old, shape, |new, what| same_walls(new, &old, what));
    }
}

/// A house that is only moved: each wall as it was, the flag included.
#[test]
fn a_house_only_moved_keeps_every_wall_and_its_flag() {
    for (shape, gables) in [(Z, [1, 3, 5, 7]), (T, [1, 4, 7, 7])] {
        let old = unlike_walls(shape, &gables, &[gables[1]]);
        for by in SHIFTS {
            let points = moved(shape, by);
            let want = placed(&old, &points);
            every_order(&old, &points, |new, what| same_walls(new, &want, what));
        }
    }
}

/// No move lands two corners, as the house is larger too: the walls are found
/// as before, each the nearest one that runs its way. Of the two pieces of the
/// south wall, on one line, that is the one that starts nearer: from (3,2) it
/// is 3.6 m to (0,0) and 2.7 m to (4.8,0).
#[test]
fn a_larger_moved_outline_that_drops_a_corner_goes_by_the_nearest_walls() {
    let old = unlike_walls(&with_corner(RECT, 0, (4.8, 0.0)), &[2, 4], &[]);
    let points: Vec<Xy> = (RECT.iter())
        .map(|&(x, y)| (1.25 * x + 3.0, 1.25 * y + 2.0))
        .collect();
    let was = corners(&old);
    for o in &was {
        for n in &points {
            assert!(landing(&was, &points, (n.0 - o.0, n.1 - o.1)) <= 1);
        }
    }
    let mut want = old.clone();
    want.edges.remove(0);
    let want = placed(&want, &points);
    every_order(&old, &points, |new, what| same_walls(new, &want, what));
}

/// As many corners land after a move as where the house stands (two and two,
/// its east side 3 m farther out): it stands where it stood, each wall its own.
#[test]
fn a_house_made_longer_that_drops_a_corner_stands_where_it_stood() {
    let old = unlike_walls(&with_corner(RECT, 0, (4.8, 0.0)), &[2, 4], &[4]);
    let points = [(0.0, 0.0), (15.0, 0.0), (15.0, 8.0), (0.0, 8.0)];
    let was = corners(&old);
    assert_eq!(landing(&was, &points, (0.0, 0.0)), 2);
    assert_eq!(landing(&was, &points, (3.0, 0.0)), 2);
    // The south wall is the longer piece of the two, 7.2 m of 12.
    let mut want = old.clone();
    want.edges.remove(0);
    let want = placed(&want, &points);
    every_order(&old, &points, |new, what| same_walls(new, &want, what));
}

// A building that keeps a wall stands (R1), else the nearest move with the most
// corners counts (R2).

/// The sum of the counted lines of `code`, m.
fn metres(part: &RoofPart, code: &str) -> f64 {
    let mut p = Project::new("House");
    p.parts.push(part.clone());
    (generate_project(&p).iter().flat_map(|g| &g.lines))
        .filter(|l| l.dacad_code() == code)
        .map(|l| {
            ((l.a[0] - l.b[0]).powi(2) + (l.a[1] - l.b[1]).powi(2) + (l.a[2] - l.b[2]).powi(2))
                .sqrt()
        })
        .sum()
}

#[track_caller]
fn near_mm(what: &str, got: f64, want: f64) {
    assert!((got - want).abs() < 1e-3, "{what}: {got} m, want {want}");
}

/// The T of N1: 18 x 7 m, its stem 4 m wide, a corner inside the south wall
/// and one inside the north wall.
const TEE: &[Xy] = &[
    (0.0, 0.0),
    (2.0, 0.0),
    (4.0, 0.0),
    (4.0, -3.0),
    (8.0, -3.0),
    (8.0, 0.0),
    (18.0, 0.0),
    (18.0, 7.0),
    (13.0, 7.0),
    (0.0, 7.0),
];
/// Its stem 3 m wider and the house so much longer; (2,0) left out.
const TEE_WIDER: &[Xy] = &[
    (0.0, 0.0),
    (4.0, 0.0),
    (4.0, -3.0),
    (11.0, -3.0),
    (11.0, 0.0),
    (21.0, 0.0),
    (21.0, 7.0),
    (16.0, 7.0),
    (0.0, 7.0),
];

/// N1: the stem of a T made 3 m wider in place. More corners go 3 m along
/// than stay, but the west wall stands: it is the gable it was.
#[test]
fn a_t_with_a_wider_stem_keeps_the_gable_that_did_not_move() {
    let old = plain_house(TEE, &[3, 6, 9], &[]);
    let (new, told) = given(&old, TEE_WIDER);
    let gables = [
        ((4.0, -3.0), (11.0, -3.0)),
        ((21.0, 0.0), (21.0, 7.0)),
        ((0.0, 7.0), (0.0, 0.0)),
    ];
    assert_eq!(walls_that(&new, EdgeDef::is_gable), gables);
    assert_eq!(told, Vec::<usize>::new());
    // By hand, 0.5 m of overhang all round. Eaves: south from x = -0.5 to the
    // valley at 3.5 (4 m) and from 11.5 to 21.5 (10 m), the stem's sides from
    // y = -3.5 to -0.5 (3 m each), north from -0.5 to 21.5 (22 m): 42 m.
    near_mm("T", metres(&new, "T"), 42.0);
    // House and stem are both 7 m wide, so their ridges are level: 22 m along
    // y = 3.5 and 7 m along x = 7.5 from y = -3.5 to 3.5.
    near_mm("F", metres(&new, "F"), 29.0);
}

/// N1 with the roof going on past the west gable: it still does.
#[test]
fn a_t_with_a_wider_stem_continues_past_the_wall_that_did_not_move() {
    let old = plain_house(TEE, &[3, 6, 9], &[9]);
    let (new, _) = given(&old, TEE_WIDER);
    assert_eq!(
        walls_that(&new, |e| e.roof_continues),
        [((0.0, 7.0), (0.0, 0.0))]
    );
    // By hand: 7 m of gable and 0.5 m of overhang at both ends, 8 m in plan.
    let want = 8.0 / 40f64.to_radians().cos();
    near_mm("uncounted", uncounted_and_eaves(&new).0, want);
}

/// CODE-001: a Z changed at three sides in place, the wall (8,0)-(8,4) stands.
/// By hand, wall by wall: that one between its two corners, the south wall,
/// (8,4)-(16,4) and (16,12)-(6,12) along their old lines, (6,12)-(6,10) along
/// its own from the same corner, and the walls 2 m aside the nearest that ran
/// their way: of the two pieces of the north wall the one that starts nearer.
#[test]
fn a_z_changed_in_place_keeps_the_wall_that_stands_and_its_gables() {
    let old_points = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 4.0),
        (14.0, 4.0),
        (14.0, 12.0),
        (6.0, 12.0),
        (6.0, 8.0),
        (3.6, 8.0),
        (0.0, 8.0),
    ];
    let points = [
        (2.0, 0.0),
        (8.0, 0.0),
        (8.0, 4.0),
        (16.0, 4.0),
        (16.0, 12.0),
        (6.0, 12.0),
        (6.0, 10.0),
        (2.0, 10.0),
    ];
    let old = unlike_walls(&old_points, &[1, 3, 5, 8], &[]);
    let (new, told) = given(&old, &points);
    let was = definitions(&old);
    let want = [0, 1, 2, 3, 4, 5, 6, 8].map(|i: usize| was[i].clone());
    assert_eq!(definitions(&new), want);
    assert_eq!(told, Vec::<usize>::new());
}

/// CODE-001: an L made narrower from the west in place, its inner wall 1 m
/// farther east with a corner put into it. The east gable stands.
#[test]
fn an_l_changed_in_place_continues_past_the_gable_that_stands() {
    let l = [
        (0.0, 0.0),
        (14.0, 0.0),
        (14.0, 5.0),
        (8.0, 5.0),
        (8.0, 12.0),
        (0.0, 12.0),
    ];
    let points = [
        (1.0, 0.0),
        (14.0, 0.0),
        (14.0, 5.0),
        (9.0, 5.0),
        (9.0, 7.8),
        (9.0, 12.0),
        (1.0, 12.0),
    ];
    let old = plain_house(&l, &[1, 5], &[1]);
    let (new, _) = given(&old, &points);
    let east = ((14.0, 0.0), (14.0, 5.0));
    assert_eq!(walls_that(&new, |e| e.roof_continues), [east]);
    assert_eq!(
        walls_that(&new, EdgeDef::is_gable),
        [east, ((1.0, 12.0), (1.0, 0.0))]
    );
    // By hand: 5 m of gable and 0.5 m at both ends, 6 m in plan: 7.832 m (two
    // verges of 3.916 m, which the tools round to 3.92 m each).
    let want = 6.0 / 40f64.to_radians().cos();
    near_mm("uncounted", uncounted_and_eaves(&new).0, want);
}

/// `n` bays of 6 m with a set-back each and an end house of 7 m.
fn terrace(n: usize) -> Vec<Xy> {
    let end = 6.0 * n as f64 + 7.0;
    let mut out = vec![
        (0.0, 0.0),
        (end, 0.0),
        (end, 10.0),
        (end - 2.0, 10.0),
        (end - 2.0, 11.0),
        (end - 6.0, 11.0),
        (end - 6.0, 10.0),
        (end - 7.0, 10.0),
    ];
    for i in (1..=n).rev() {
        let x = 6.0 * i as f64;
        out.extend([(x, 8.0), (x - 3.0, 8.0), (x - 3.0, 9.0), (x - 6.0, 9.0)]);
    }
    out
}

/// What is wrong with the walls `standing` of the new outline, which stand
/// where a wall of `old` stood, corner to corner: each has that wall's roof and is not told as new.
fn standing_walls_wrong(
    old: &RoofPart,
    standing: &[(Xy, Xy)],
    (new, told): &Answer,
) -> Option<String> {
    let c = corners(new);
    standing.iter().find_map(|&(a, b)| {
        let (got, want) = (roof_of(new, a, b), roof_of(old, a, b));
        let is_new = told.iter().any(|&k| c[k] == a);
        let short = |e: Option<EdgeDef>| e.map(|e| (e.pitch_deg, e.overhang, e.roof_continues));
        (got != want || is_new).then(|| {
            format!(
                "wall {a:?}-{b:?} (pitch, overhang, continues) {:?}, was {:?}, told new {is_new}",
                short(got),
                short(want)
            )
        })
    })
}

/// A bay put into a terrace before its end house: as many corners go 6 m along
/// as with a move, but the bays before it stand, every wall with its own roof.
#[test]
fn a_bay_put_into_a_terrace_leaves_the_other_bays_as_they_were() {
    let (was, now) = (terrace(3), terrace(4));
    let old = unlike_walls(&was, &[1, was.len() - 1], &[was.len() - 1]);
    // The three bays of four walls (the first one's last is the west wall),
    // without the set-back beside the end house, which is another one now.
    let standing = kept_walls(&was, &now);
    assert_eq!(standing.len(), 12);
    let answer = given(&old, &now);
    assert_eq!(standing_walls_wrong(&old, &standing, &answer), None);
}

/// Edits in place: one side made longer or shorter, with a corner of the old
/// outline left out, one put in, both or neither. A wall that lies between the
/// two corners it had, the house on the same side, has the roof it had and is
/// no new wall.
#[test]
fn a_wall_that_keeps_its_two_corners_keeps_its_roof() {
    let terrace = terrace(3);
    let last = terrace.len() - 1;
    let tee: Vec<Xy> = (TEE.iter().copied())
        .filter(|p| ![(2.0, 0.0), (13.0, 7.0)].contains(p))
        .collect();
    let shapes: [(&str, &[Xy], Vec<usize>); 6] = [
        ("rectangle", RECT, vec![1, 3]),
        ("L", L, vec![1, 4]),
        ("T", T, vec![1, 4, 7]),
        ("Z", Z, vec![1, 3, 5, 7]),
        ("tee", &tee, vec![2, 5, 7]),
        ("terrace", &terrace, vec![1, last]),
    ];
    let inside = |p: &[Xy], k: usize, s: f64| {
        let (a, b) = (p[k], p[(k + 1) % p.len()]);
        let on = |a: f64, b: f64| mm((1.0 - s) * a + s * b);
        with_corner(p, k, (on(a.0, b.0), on(a.1, b.1)))
    };
    let (mut bad, mut all) = (Vec::new(), 0);
    for (name, shape, gables) in shapes {
        let n = shape.len();
        // Everything past a line, along x or y, goes `by` farther.
        let mut sides: Vec<(bool, f64)> = Vec::new();
        for of_x in [true, false] {
            let mut at: Vec<f64> = (shape.iter())
                .map(|p| if of_x { p.0 } else { p.1 })
                .collect();
            at.sort_by(f64::total_cmp);
            at.dedup();
            sides.extend(at.windows(2).map(|w| (of_x, (w[0] + w[1]) / 2.0)));
        }
        for (of_x, line) in sides {
            for by in [-0.5, 1.0, 3.0, 6.0] {
                let longer: Vec<Xy> = (shape.iter())
                    .map(|&(x, y)| match of_x {
                        true if x > line => (x + by, y),
                        false if y > line => (x, y + by),
                        _ => (x, y),
                    })
                    .collect();
                for k in 0..n {
                    for (dropped, put) in
                        [(false, false), (true, false), (false, true), (true, true)]
                    {
                        let on = [gables[k % gables.len()]];
                        let mut old = unlike_walls(shape, &gables, &on);
                        if dropped {
                            // The piece after the corner is a wall of its own.
                            let mut e = old.edges[k].clone();
                            e.start = at(inside(shape, k, 0.4)[k + 1]);
                            e.overhang = 1.5;
                            old.edges.insert(k + 1, e);
                        }
                        let points = match put {
                            true => inside(&longer, (k + 2) % n, 0.7),
                            false => longer.clone(),
                        };
                        let mut standing = kept_walls(&corners(&old), &points);
                        if !dropped && !put {
                            // The same walls in the same order, corrected: each
                            // is the one it was in the list (`INP-007`, 2), and
                            // in a terrace another one may come to lie where it
                            // lay.
                            standing.retain(|w| {
                                (0..n).any(|i| {
                                    let j = (i + 1) % n;
                                    *w == (shape[i], shape[j]) && *w == (longer[i], longer[j])
                                })
                            });
                        }
                        if standing.is_empty() {
                            continue;
                        }
                        for back in [false, true] {
                            all += 1;
                            let first = k % points.len();
                            let answer = given(&old, &from_corner(&points, first, back));
                            if let Some(w) = standing_walls_wrong(&old, &standing, &answer) {
                                bad.push(format!(
                                    "{name}, past {} = {line} by {by}, wall {k}: dropped {dropped}, put {put}, back {back}: {w}",
                                    if of_x { "x" } else { "y" }
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(all > 10_000, "{all} edits");
    let some = bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n");
    assert!(bad.is_empty(), "{} of {all} wrong:\n{some}", bad.len());
}

/// A house moved by just its own width or depth and a corner left out: a wall
/// of it lies between two corners of the old place, with the house on its
/// other side. It is moved: as in place, then moved.
#[test]
fn a_house_moved_by_its_own_width_that_drops_a_corner_is_the_one_in_place_moved() {
    let rect = with_corner(RECT, 0, (4.8, 0.0));
    // A corner in the L's west wall opposite the end of its east wall.
    let l = with_corner(L, 5, (0.0, 5.0));
    let l_cut = with_corner(&l, 0, (4.8, 0.0));
    let sideways = [(12.0, 0.0), (-12.0, 0.0)];
    // To the south the old wall there is in two pieces.
    let up = [(0.0, 8.0)];
    let mut bad = Vec::new();
    for (name, was, gables, points, shifts) in [
        (
            "rectangle",
            &rect,
            vec![2, 4],
            RECT,
            [&sideways[..], &up[..]].concat(),
        ),
        ("L", &l_cut, vec![2, 5], &l[..], sideways.to_vec()),
    ] {
        for &flag in &gables {
            let old = unlike_walls(was, &gables, &[flag]);
            for &by in &shifts {
                let there = moved(points, by);
                let mut round = there.clone();
                round.reverse();
                assert_eq!(kept_walls(was, &round).len(), 1, "{name} {by:?}");
                assert_eq!(shift_of(was, &there), Some(by), "{name}");
                for first in 0..points.len() {
                    for back in [false, true] {
                        let here = given(&old, &from_corner(points, first, back));
                        let gone = given(&old, &from_corner(&there, first, back));
                        if let Some(w) = walls_as_in_place(&old, &here, &gone, by) {
                            bad.push(format!("{name} by {by:?} from {first}, back {back}: {w}"));
                        }
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong:\n{}", bad.len(), bad.join("\n"));
}

/// N2: a T moved by (5,2), a corner left out and the stem 1 m wider. Four
/// corners land by (5,2) and four by (6,2): the shorter move counts, and the
/// house is the one changed in place, then moved.
#[test]
fn of_two_moves_that_land_as_many_corners_the_shorter_counts() {
    let was: Vec<Xy> = (TEE.iter().copied())
        .filter(|&p| p != (13.0, 7.0))
        .collect();
    let there = [
        (5.0, 2.0),
        (9.0, 2.0),
        (9.0, -1.0),
        (14.0, -1.0),
        (14.0, 2.0),
        (24.0, 2.0),
        (24.0, 9.0),
        (5.0, 9.0),
    ];
    assert_eq!(landing(&was, &there, (5.0, 2.0)), 4);
    assert_eq!(landing(&was, &there, (6.0, 2.0)), 4);
    assert_eq!(shift_of(&was, &there), Some((5.0, 2.0)));
    let old = plain_house(&was, &[3, 6, 8], &[8]);
    let gone = given(&old, &there);
    let west = ((5.0, 9.0), (5.0, 2.0));
    assert_eq!(
        walls_that(&gone.0, EdgeDef::is_gable),
        [
            ((9.0, -1.0), (14.0, -1.0)),
            ((24.0, 2.0), (24.0, 9.0)),
            west
        ]
    );
    assert_eq!(walls_that(&gone.0, |e| e.roof_continues), [west]);
    let here = given(&old, &moved(&there, (-5.0, -2.0)));
    assert_eq!(
        walls_as_in_place(&old, &here, &gone, (5.0, 2.0)),
        None,
        "as in place"
    );
    // By hand, in the old place. Eaves: south from x = -0.5 to 3.5 (4 m) and
    // from 9.5 to 19.5 (10 m), the stem's sides 3 m each, north from -0.5 to
    // 19.5 (20 m): 40 m. Left out: 7 m of gable and 1 m of overhang.
    near_mm("T", metres(&gone.0, "T"), 40.0);
    let want = 8.0 / 40f64.to_radians().cos();
    near_mm("uncounted", uncounted_and_eaves(&gone.0).0, want);
}

/// CODE-002: the change list takes no shift of its own. An L whose south wall
/// loses a corner and goes 2 m out and whose inner wall goes 2 m in still
/// continues past its east gable, and nothing is told of that.
#[test]
fn the_change_list_of_walls_changed_in_place_tells_no_flag_that_stayed() {
    let was = [
        (0.0, 0.0),
        (5.6, 0.0),
        (14.0, 0.0),
        (14.0, 5.0),
        (8.0, 5.0),
        (8.0, 12.0),
        (0.0, 12.0),
    ];
    let now = [
        (0.0, -2.0),
        (14.0, -2.0),
        (14.0, 5.0),
        (6.0, 5.0),
        (6.0, 12.0),
        (0.0, 12.0),
    ];
    let job = |part: RoofPart| {
        let mut p = Project::new("House");
        p.parts.push(part);
        p
    };
    let (a, b) = (plain_house(&was, &[2], &[2]), plain_house(&now, &[1], &[1]));
    let told: Vec<_> = (diff(&job(a), &job(b)).into_iter())
        .filter(|c| c.field == "roof_continues")
        .collect();
    assert_eq!(told, []);
}

// Round 2: a corner lands only on one of its kind (R6), and a building that
// keeps a corner stands (R7).

/// [`given`] as the tool calls it: a new wall gets the usual eave of `old`.
fn given_as_the_tool(old: &RoofPart, points: &[Xy]) -> Answer {
    let eave = default_wall(old).unwrap();
    let edges = (points.iter())
        .map(|&p| EdgeDef {
            start: at(p),
            ..eave.clone()
        })
        .collect();
    let mut new = RoofPart::new("House", edges);
    new.normalize_ccw();
    let told = keep_walls(old, &mut new, &eave);
    (new, told)
}

/// A rectangle of 12 x 8 m, its east and west walls gables, with the corner
/// (4.8,0) inside its south wall.
const RECT_CUT: &[Xy] = &[(0.0, 0.0), (4.8, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)];

/// M1d: a gable house moved by (20,5), 1 m longer, a corner left out. Its west
/// corners fit by (20,5), its east ones by (21,5), and by (8,5) the old east
/// wall would lie where the west wall is now: both gables stay.
#[test]
fn a_gable_house_moved_lengthened_and_losing_a_corner_keeps_both_gables() {
    let old = plain_house(RECT_CUT, &[2, 4], &[]);
    let points = [(20.0, 5.0), (33.0, 5.0), (33.0, 13.0), (20.0, 13.0)];
    assert_eq!(shift_of(RECT_CUT, &points), Some((20.0, 5.0)));
    let gables = [((33.0, 5.0), (33.0, 13.0)), ((20.0, 13.0), (20.0, 5.0))];
    every_order(&old, &points, |new, what| {
        let mut got = walls_that(new, EdgeDef::is_gable);
        got.sort_by(|a, b| b.0.0.total_cmp(&a.0.0));
        assert_eq!(got, gables, "{what}");
        // By hand: two eaves and a ridge of 13 m and 0.5 m of overhang at
        // both ends.
        near_mm("T", metres(new, "T"), 28.0);
        near_mm("F", metres(new, "F"), 14.0);
    });
}

/// M1: the same house moved by (8,5), 0.5 m longer, a corner put into its
/// south wall: both gables stay, and the south wall's shorter piece is new.
#[test]
fn a_gable_house_moved_lengthened_and_given_a_corner_keeps_both_gables() {
    let old = plain_house(RECT, &[1, 3], &[]);
    let points = [
        (8.0, 5.0),
        (12.8, 5.0),
        (20.5, 5.0),
        (20.5, 13.0),
        (8.0, 13.0),
    ];
    let (new, told) = given_as_the_tool(&old, &points);
    assert_eq!(
        walls_that(&new, EdgeDef::is_gable),
        [((20.5, 5.0), (20.5, 13.0)), ((8.0, 13.0), (8.0, 5.0))]
    );
    assert_eq!(told, [0]);
    // By hand: 12.5 m and 0.5 m at both ends, twice and once.
    near_mm("T", metres(&new, "T"), 27.0);
    near_mm("F", metres(&new, "F"), 13.5);
}

/// M1c: moved by (20,5), 1 m longer, a corner put in: the roof goes on past
/// the east gable, as it did.
#[test]
fn a_gable_house_moved_and_lengthened_continues_past_its_east_gable() {
    let old = plain_house(RECT, &[1, 3], &[1]);
    let points = [
        (20.0, 5.0),
        (24.8, 5.0),
        (33.0, 5.0),
        (33.0, 13.0),
        (20.0, 13.0),
    ];
    let (new, _) = given_as_the_tool(&old, &points);
    let (east, west) = (((33.0, 5.0), (33.0, 13.0)), ((20.0, 13.0), (20.0, 5.0)));
    assert_eq!(walls_that(&new, EdgeDef::is_gable), [east, west]);
    assert_eq!(walls_that(&new, |e| e.roof_continues), [east]);
    // By hand: 8 m of gable and 0.5 m of overhang at both ends, 9 m in plan.
    let want = 9.0 / 40f64.to_radians().cos();
    near_mm("uncounted", uncounted_and_eaves(&new).0, want);
}

/// CODE-003: moved by (-7,-4), the west wall 2 m farther out, the corner
/// inside the east gable left out: both gables stay, and the roof goes on past
/// the west one where it did.
#[test]
fn a_gable_house_moved_lengthened_and_losing_a_gable_corner_keeps_both_gables() {
    let was = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 3.2),
        (12.0, 8.0),
        (0.0, 8.0),
    ];
    let points = [(-9.0, -4.0), (5.0, -4.0), (5.0, 4.0), (-9.0, 4.0)];
    let (east, west) = (((5.0, -4.0), (5.0, 4.0)), ((-9.0, 4.0), (-9.0, -4.0)));
    for on in [vec![], vec![4]] {
        let (new, told) = given(&plain_house(&was, &[1, 2, 4], &on), &points);
        assert_eq!(walls_that(&new, EdgeDef::is_gable), [east, west], "{on:?}");
        let want = if on.is_empty() { vec![] } else { vec![west] };
        assert_eq!(walls_that(&new, |e| e.roof_continues), want, "{on:?}");
        assert_eq!(told, Vec::<usize>::new(), "{on:?}");
        // By hand: two eaves of 14 m and 0.5 m at both ends.
        near_mm("T", metres(&new, "T"), 30.0);
    }
}

/// CODE-003: a Z made a quarter larger in place, with a corner in its east
/// gable. The corner (0,0) stands. The wall (10,0)-(10,5) stays a gable; of the
/// two pieces of the east gable the one that starts nearer is the old one.
#[test]
fn a_z_enlarged_in_place_with_a_corner_put_in_keeps_its_gables() {
    let old = unlike_walls(Z, &[1, 3, 5, 7], &[]);
    let points = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 5.0),
        (17.5, 5.0),
        (17.5, 9.0),
        (17.5, 15.0),
        (7.5, 15.0),
        (7.5, 10.0),
        (0.0, 10.0),
    ];
    let (new, told) = given(&old, &points);
    assert_eq!(told, [4]);
    let was = definitions(&old);
    let mut got = definitions(&new);
    got.remove(4);
    assert_eq!(got, was);
}

/// P1 and its like to the east: 2 m longer on one side and a porch of 2 x 2 m
/// cut from a corner of the other, in place. No wall keeps both its corners,
/// but one corner stands, so the house does: both gables stay and the porch
/// has the new walls.
#[test]
fn a_gable_house_lengthened_in_place_with_a_porch_cut_out_keeps_both_gables() {
    let old = plain_house(RECT, &[1, 3], &[]);
    let (longer_west, longer_east) = (
        [
            (-2.0, 0.0),
            (12.0, 0.0),
            (12.0, 6.0),
            (10.0, 6.0),
            (10.0, 8.0),
            (-2.0, 8.0),
        ],
        [
            (0.0, 0.0),
            (14.0, 0.0),
            (14.0, 8.0),
            (2.0, 8.0),
            (2.0, 6.0),
            (0.0, 6.0),
        ],
    );
    for (what, points, gables, porch) in [
        (
            "west",
            longer_west,
            [((12.0, 0.0), (12.0, 6.0)), ((-2.0, 8.0), (-2.0, 0.0))],
            [2, 3],
        ),
        (
            "east",
            longer_east,
            [((14.0, 0.0), (14.0, 8.0)), ((0.0, 6.0), (0.0, 0.0))],
            [3, 4],
        ),
    ] {
        assert!(kept_walls(RECT, &points).is_empty());
        assert_eq!(landing(RECT, &points, (0.0, 0.0)), 1);
        let (new, told) = given_as_the_tool(&old, &points);
        assert_eq!(walls_that(&new, EdgeDef::is_gable), gables, "{what}");
        assert_eq!(told, porch, "{what}");
        // By hand: the long eave is 14 m and 0.5 m at both ends (15 m), the
        // other ends 0.5 m past the porch's side wall (12 + 1 m), and the
        // porch has two eaves of 2 m, from one overhang's edge to the next.
        near_mm(what, metres(&new, "T"), 32.0);
    }
}

/// A rectangle moved by just its own width or depth and given a corner: two of
/// its corners lie on old ones of another kind, as the house is on the other
/// side. It is moved: as in place, then moved.
#[test]
fn a_rectangle_moved_onto_corners_of_another_kind_is_moved() {
    for (k, at) in [(0, (4.8, 0.0)), (1, (12.0, 3.2))] {
        let points = with_corner(RECT, k, at);
        for flag in [1, 3] {
            let old = unlike_walls(RECT, &[1, 3], &[flag]);
            for by in [(12.0, 0.0), (-12.0, 0.0), (0.0, 8.0), (0.0, -8.0)] {
                let there = moved(&points, by);
                let on_old = (there.iter())
                    .filter(|p| RECT.iter().any(|q| q == *p))
                    .count();
                assert_eq!(on_old, 2, "{by:?}");
                assert_eq!(shift_of(RECT, &there), Some(by));
                for first in 0..points.len() {
                    for back in [false, true] {
                        let here = given(&old, &from_corner(&points, first, back));
                        let gone = given(&old, &from_corner(&there, first, back));
                        let wrong = walls_as_in_place(&old, &here, &gone, by);
                        assert_eq!(wrong, None, "{by:?} from {first}, back {back}");
                    }
                }
            }
        }
    }
}

/// Houses of several sizes moved by more than half their length to each side,
/// one side made longer or shorter, a corner inside a wall left out or put in.
/// By construction each wall is the old one in its place on the outline, a
/// piece of a cut wall one of its pieces: every gable is there, and no wall has
/// the roof of another one.
#[test]
fn a_house_moved_far_and_made_longer_keeps_every_wall_its_own_roof() {
    let rect = |w: f64, d: f64| vec![(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)];
    // An L whose east wing is `a` deep and whose north wing is `b` wide.
    let l = |w: f64, d: f64, a: f64, b: f64| {
        vec![(0.0, 0.0), (w, 0.0), (w, a), (b, a), (b, d), (0.0, d)]
    };
    let houses: [(&str, Vec<Xy>, [usize; 2]); 6] = [
        ("12 x 8", rect(12.0, 8.0), [1, 3]),
        ("10 x 9.5", rect(10.0, 9.5), [1, 3]),
        ("24 x 7", rect(24.0, 7.0), [1, 3]),
        ("L 12 x 12", l(12.0, 12.0, 5.0, 5.0), [1, 4]),
        ("L 20 x 13", l(20.0, 13.0, 6.0, 8.0), [1, 4]),
        ("L 9 x 16", l(9.0, 16.0, 7.0, 4.5), [1, 4]),
    ];
    let (mut bad, mut all) = (Vec::new(), 0);
    for (name, shape, gables) in houses {
        let n = shape.len();
        let long = shape.iter().map(|p| p.0.max(p.1)).fold(0.0, f64::max);
        // How each side is lengthened: everything past a line goes along.
        let (w, d) = (shape[1].0, shape[n - 1].1);
        for (side, more) in [
            (0, 1.0),
            (0, 0.5),
            (0, -0.7),
            (1, 1.0),
            (1, -0.7),
            (2, 2.0),
            (3, 2.0),
        ] {
            let changed: Vec<Xy> = (shape.iter())
                .map(|&(x, y)| match side {
                    0 if x > w - 0.1 => (x + more, y),
                    1 if y > d - 0.1 => (x, y + more),
                    2 if x < 0.1 => (x - more, y),
                    3 if y < 0.1 => (x, y - more),
                    _ => (x, y),
                })
                .collect();
            for k in 0..n {
                let inside = |p: &[Xy]| {
                    let (a, b) = (p[k], p[(k + 1) % n]);
                    with_corner(p, k, (mm(0.6 * a.0 + 0.4 * b.0), mm(0.6 * a.1 + 0.4 * b.1)))
                };
                for dropped in [true, false] {
                    let mut old = unlike_walls(&shape, &gables, &[gables[k % 2]]);
                    let mut points = changed.clone();
                    if dropped {
                        let mut e = old.edges[k].clone();
                        e.start = at(inside(&shape)[k + 1]);
                        e.overhang = 1.5;
                        old.edges.insert(k + 1, e);
                    } else {
                        points = inside(&changed);
                    }
                    let was = definitions(&old);
                    // Which old walls each new wall may be.
                    let own = |i: usize| match (dropped, i) {
                        (true, i) if i == k => vec![k, k + 1],
                        (true, i) if i > k => vec![i + 1],
                        (false, i) if i == k || i == k + 1 => vec![k],
                        (false, i) if i > k => vec![i - 1],
                        _ => vec![i],
                    };
                    for far in [0.55, 2.0 / 3.0, 1.0, 1.7] {
                        let v = mm(far * long);
                        for by in [(v, 5.0), (-v, -4.0), (3.0, v), (-2.0, -v)] {
                            let there = moved(&points, by);
                            // With a side made longer another shift may land as
                            // many corners and be shorter. Where it does not lay
                            // the wall k along its pieces these are unclear.
                            let shift = shift_of(&corners(&old), &there);
                            let (dx, dy) = shift.expect("moved");
                            let (a, b) = (there[k], there[(k + 1) % there.len()]);
                            let (x, y) = (shape[k].0 + dx - a.0, shape[k].1 + dy - a.1);
                            let unsure = (x * (b.1 - a.1) - y * (b.0 - a.0)).abs() > 0.01;
                            let piece = |i: usize| !dropped && (i == k || i == k + 1);
                            for back in [false, true] {
                                all += 1;
                                let first = (k + all) % points.len();
                                let (new, told) = given(&old, &from_corner(&there, first, back));
                                let wrong = (0..there.len()).find_map(|i| {
                                    let end = there[(i + 1) % there.len()];
                                    let got = roof_of(&new, there[i], end).unwrap();
                                    let may = own(i).iter().any(|&j| {
                                        let mut want = was[j].clone();
                                        // Unsure of a piece, the flag may go.
                                        want.roof_continues &=
                                            got.roof_continues || !(piece(i) && unsure);
                                        want == got
                                    });
                                    let told_new =
                                        told.iter().any(|&t| new.edges[t].start == at(there[i]));
                                    (!may && !(piece(i) && told_new)).then(|| {
                                        format!(
                                            "wall {i} (pitch {}, overhang {}, continues {})",
                                            got.pitch_deg, got.overhang, got.roof_continues
                                        )
                                    })
                                });
                                // Of a wall cut in two one piece is new, but
                                // none where the roof goes on past both.
                                let cut = usize::from(!dropped);
                                let counts = told.len() == cut
                                    || (told.is_empty() && old.edges[k].roof_continues);
                                let wrong =
                                    wrong.or((!counts).then(|| format!("new walls {told:?}")));
                                if let Some(w) = wrong {
                                    bad.push(format!("{name}, side {side} by {more}, wall {k}, dropped {dropped}, moved {by:?}, back {back}: {w}"));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let some = bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n");
    assert!(bad.is_empty(), "{} of {all} wrong:\n{some}", bad.len());
}
