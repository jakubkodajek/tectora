//! `MODEL-012`, `MODEL-026`: a corner in a straight wall stays a joint in it
//! once the house is turned and its corners are stored to the millimetre, also
//! in an outline without right angles, where no frame says so (WALLS-03: 4.4 m
//! of hip more on a straight wall).
//!
//! The expected figures need no roof of their own. With one definition all
//! round the joint is nothing, so the stored house has to the last digits the
//! figures of the same stored house without the joint. Against the house as
//! drawn every figure may be off by what the moved corners change.

use std::collections::BTreeMap;

use tectora_core::Project;
use tectora_core::geom::Point2;

mod support;

use support::{G, calc, cos, edge, project};

/// What storing to the millimetre moves a corner by at the most.
const R: f64 = 1e-3 * std::f64::consts::SQRT_2 / 2.0;

/// An outline on whole centimetres and its corners that lie on the straight
/// line between their neighbours.
type Outline = (&'static str, &'static [(f64, f64)], &'static [usize]);

/// No two walls of these are square to each other or parallel, but for those in
/// one line.
const OUTLINES: [Outline; 7] = [
    (
        "the reported house, five corners",
        &[
            (0.0, 0.0),
            (9.0, 0.0),
            (10.0, 2.5),
            (11.0, 5.0),
            (4.0, 9.0),
            (-1.0, 6.0),
        ],
        &[2],
    ),
    (
        "three corners",
        &[(0.0, 0.0), (11.0, 1.0), (4.0, 8.0), (2.0, 4.0)],
        &[3],
    ),
    (
        "four corners",
        &[(0.0, 0.0), (5.0, 0.5), (10.0, 1.0), (9.0, 7.0), (1.0, 5.0)],
        &[1],
    ),
    (
        "four corners, two joints in one wall",
        &[
            (0.0, 0.0),
            (3.0, 0.5),
            (6.0, 1.0),
            (12.0, 2.0),
            (10.0, 9.0),
            (1.0, 7.0),
        ],
        &[1, 2],
    ),
    (
        "five corners, near an end",
        &[
            (0.0, 0.0),
            (9.0, -1.0),
            (9.3, -0.5),
            (12.0, 4.0),
            (6.0, 9.0),
            (-1.0, 5.0),
        ],
        &[2],
    ),
    (
        "five corners, one of them inside",
        &[
            (0.0, 0.0),
            (5.0, 0.5),
            (10.0, 1.0),
            (11.0, 8.0),
            (6.0, 5.0),
            (1.0, 9.0),
        ],
        &[1],
    ),
    (
        "six corners, near an end",
        &[
            (0.0, 0.0),
            (9.0, 1.0),
            (12.0, 5.0),
            (10.0, 10.0),
            (3.0, 11.0),
            (2.5, 10.5),
            (-2.0, 6.0),
        ],
        &[5],
    ),
];

const TURNS: [f64; 7] = [0.0, 10.0, 23.0, 25.0, 33.0, 37.0, 123.456];

/// `p` turned by `deg` and stored to the millimetre, then moved or not,
/// mirrored or not and begun at the corner `first`.
fn stored(p: &Project, deg: f64, far: bool, mirrored: bool, first: usize) -> Project {
    let (s, c) = deg.to_radians().sin_cos();
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    let by = if far {
        (1234.567, -987.654)
    } else {
        (0.0, 0.0)
    };
    let mut p = p.clone();
    for part in &mut p.parts {
        for e in &mut part.edges {
            let Point2 { x, y } = e.start;
            e.start = Point2::new(mm(mm(x * c - y * s) + by.0), mm(mm(x * s + y * c) + by.1));
        }
        if mirrored {
            // Wall `i` runs from corner `i`: backwards, from the one after.
            let starts: Vec<Point2> = part.edges.iter().map(|e| e.start).collect();
            for (i, e) in part.edges.iter_mut().enumerate() {
                let q = starts[(i + 1) % starts.len()];
                e.start = Point2::new(-q.x, q.y);
            }
            part.edges.reverse();
        }
        let n = part.edges.len();
        part.edges.rotate_left(first % n);
    }
    p
}

/// The area under the key `area` and the length of each line code, the left
/// verges of a mirrored house as its right ones.
fn figures(what: &str, p: &Project, mirrored: bool) -> BTreeMap<String, f64> {
    let roof = calc(p);
    for g in &roof.geos {
        assert!(g.error.is_none(), "{what}: {:?}", g.error);
    }
    let named = |code: String| match (mirrored, code.as_str()) {
        (true, "OL") => "OR".to_string(),
        (true, "OR") => "OL".to_string(),
        _ => code,
    };
    let mut out: BTreeMap<String, f64> = (roof.lines.into_iter())
        .map(|(code, l)| (named(code), l))
        .collect();
    out.insert("area".into(), roof.area);
    out
}

/// The first figure of `got` that is farther from that of `want` than `off`
/// allows for it.
fn differs(
    got: &BTreeMap<String, f64>,
    want: &BTreeMap<String, f64>,
    off: impl Fn(&str) -> f64,
) -> Option<String> {
    let keys = got.keys().chain(want.keys());
    keys.map(|k| (k, got.get(k).unwrap_or(&0.0), want.get(k).unwrap_or(&0.0)))
        .find(|(k, g, w)| (*g - *w).abs() > off(k))
        .map(|(k, g, w)| format!("{k} {g:.4} for {w:.4}"))
}

/// How far a figure of `p` may go by its corners moving by `R` (`MODEL-012`):
/// the area by `R` times the length of the walls and overhangs over the cosine
/// of the pitch, a line by `2 √2 R` over it for each of its ends where two walls
/// are square to each other. Two lines that cross at an angle `a` meet up to
/// `1 / sin a` times what they move off, so a line here has that instead of the
/// `√2`, at its sharpest corner half the angle, and there are fewer than three
/// lines for each wall in one code.
fn bounds(p: &Project, pitch: f64) -> (f64, f64) {
    let edges = &p.parts[0].edges;
    let n = edges.len();
    let at = |i: usize| edges[i % n].start;
    let (mut round, mut sharpest) = (0.0, f64::INFINITY);
    for (i, edge) in edges.iter().enumerate() {
        let (a, b, c) = (at(i), at(i + 1), at(i + 2));
        round += a.distance(b) + 2.0 * edge.overhang;
        let (u, v) = ((a.x - b.x, a.y - b.y), (c.x - b.x, c.y - b.y));
        let angle = (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1).abs();
        sharpest = f64::min(sharpest, (angle / 2.0).sin());
    }
    let area = R * round / cos(pitch);
    (area, 3.0 * n as f64 * 2.0 * R / sharpest / cos(pitch))
}

/// Every pose of `p` has the figures it has as drawn, within the bounds, and
/// where the joints are nothing those of the same pose without them.
fn alike(name: &str, p: &Project, joints: Option<&[usize]>, bad: &mut Vec<String>) {
    let want = figures(name, p, false);
    let (area, line) = bounds(p, 40.0);
    let within = |k: &str| if k == "area" { area } else { line };
    let n = p.parts[0].edges.len();
    for deg in TURNS {
        for (far, mirrored) in [(false, false), (true, false), (false, true), (true, true)] {
            for first in 0..n {
                let what =
                    format!("{name}, {deg} deg, far {far}, mirrored {mirrored}, from {first}");
                let got = figures(&what, &stored(p, deg, far, mirrored, first), mirrored);
                if let Some(by) = differs(&got, &want, within) {
                    bad.push(format!("{what}: {by} as drawn"));
                }
                let Some(joints) = joints.filter(|_| first == 0) else {
                    continue;
                };
                let mut plain = p.clone();
                let mut k = 0;
                plain.parts[0].edges.retain(|_| {
                    k += 1;
                    !joints.contains(&(k - 1))
                });
                let plain = figures(&what, &stored(&plain, deg, far, mirrored, 0), mirrored);
                if let Some(by) = differs(&got, &plain, |_| 1e-5) {
                    bad.push(format!("{what}: {by} without the joint"));
                }
            }
        }
    }
}

fn none(bad: Vec<String>) {
    let first = bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n");
    assert!(bad.is_empty(), "{} differ:\n{first}", bad.len());
}

/// The house `outline`, each wall with the pitch and the overhang `of` gives it.
fn house(outline: &[(f64, f64)], of: impl Fn(usize) -> (f64, f64)) -> Project {
    let wall = |(i, &(x, y)): (usize, &(f64, f64))| {
        let (pitch, overhang) = of(i);
        edge(x, y, pitch, 3.0, overhang)
    };
    project(outline.iter().enumerate().map(wall).collect())
}

/// WALLS-03: the reported house has its 34.21 m of hip in every pose.
#[test]
fn a_joint_in_a_straight_wall_adds_no_hip_when_the_house_is_turned() {
    let mut bad = Vec::new();
    for (name, outline, joints) in OUTLINES {
        for overhang in [0.0, 0.5] {
            let p = house(outline, |_| (35.0, overhang));
            alike(
                &format!("{name}, overhang {overhang}"),
                &p,
                Some(joints),
                &mut bad,
            );
        }
    }
    none(bad);
    let (name, outline, _) = OUTLINES[0];
    let reported = house(outline, |_| (35.0, 0.5));
    for deg in TURNS {
        let hips = figures(name, &stored(&reported, deg, false, false, 0), false)["G"];
        assert!((hips - 34.21).abs() < 0.02, "{deg}: {hips}");
    }
}

/// The two parts of the wall have overhangs of their own.
#[test]
fn a_joint_between_two_overhangs_is_one_in_every_pose() {
    let mut bad = Vec::new();
    for (name, outline, joints) in OUTLINES {
        let p = house(outline, |i| {
            (35.0, if joints.contains(&i) { 0.6 } else { 0.3 })
        });
        alike(name, &p, None, &mut bad);
    }
    none(bad);
}

/// A gable drawn as two walls, past one of which the roof goes on, and a gable
/// beside an eave on one line.
#[test]
fn a_joint_between_two_kinds_of_wall_is_one_in_every_pose() {
    let mut bad = Vec::new();
    for (name, outline, joints) in OUTLINES {
        let on_line = |i: usize| joints.contains(&i) || joints.contains(&(i + 1));
        let mut split = house(outline, |i| (if on_line(i) { G } else { 35.0 }, 0.4));
        for &j in joints {
            split.parts[0].edges[j].roof_continues = true;
        }
        alike(
            &format!("{name}, gable that goes on"),
            &split,
            None,
            &mut bad,
        );
        let half = house(outline, |i| {
            (if joints.contains(&i) { G } else { 35.0 }, 0.4)
        });
        alike(
            &format!("{name}, gable beside an eave"),
            &half,
            None,
            &mut bad,
        );
    }
    none(bad);
}

/// A square garage has a corner at the joint of the house without right angles,
/// and a wall on the house's wall behind it: the joint is one all the same, and
/// the garage has its square corners.
#[test]
fn a_garage_at_the_joint_leaves_it_in_line_in_every_pose() {
    let mut p = house(
        &[
            (0.0, 0.0),
            (6.0, -4.5),
            (12.0, -9.0),
            (16.0, 3.0),
            (3.0, 9.0),
        ],
        |_| (35.0, 0.0),
    );
    // Its corner is the joint (6, -4.5); 5 m of it on the wall, 4 m deep.
    let garage = [(6.0, -4.5), (3.6, -7.7), (7.6, -10.7), (10.0, -7.5)];
    let garage = house(&garage, |_| (20.0, 0.0));
    p.parts.push(garage.parts[0].clone());
    let want = figures("as drawn", &p, false);
    let mut bad = Vec::new();
    for deg in TURNS {
        for (far, mirrored) in [(false, false), (true, false), (false, true)] {
            let what = format!("{deg} deg, far {far}, mirrored {mirrored}");
            let got = figures(&what, &stored(&p, deg, far, mirrored, 0), mirrored);
            if let Some(by) = differs(&got, &want, |_| 0.03) {
                bad.push(format!("{what}: {by}"));
            }
        }
    }
    none(bad);
}

/// 2, 5 and 10 mm beside the line as drawn is a corner and has its hip or
/// valley, 5 and 10 mm in every pose: storing takes off at the most the
/// `2 R` that make a joint.
#[test]
fn a_corner_drawn_beside_the_line_stays_a_corner() {
    // No wall square to another; corner 1 is on the first wall, or beside it.
    let with = |off: f64| {
        let outline = [(0.0, 0.0), (4.0, off), (9.0, 0.0), (11.1, 5.2), (3.3, 7.6)];
        house(&outline, |_| (35.0, 0.5))
    };
    let inclined = |f: BTreeMap<String, f64>| -> f64 {
        let on = |k: &str| ["G", "K", "F"].contains(&k);
        f.iter().filter(|(k, _)| on(k)).map(|(_, l)| l).sum()
    };
    let straight = inclined(figures("straight", &with(0.0), false));
    for off in [0.002f64, 0.005, 0.01] {
        for off in [off, -off] {
            for deg in TURNS {
                if off.abs() <= 4.0 * R && deg != 0.0 {
                    continue;
                }
                let what = format!("{off} m beside, {deg} deg");
                let p = stored(&with(off), deg, false, false, 0);
                let got = inclined(figures(&what, &p, false));
                // The line from the corner to the ridge is metres long.
                assert!(got > straight + 1.0, "{what}: {got} for {straight}");
            }
        }
    }
}

/// Stored finer than to the millimetre a joint comes to lie a nanometre beside
/// its wall, which over a wall of 0.4 m is more than the kernel takes for
/// parallel: the step between two overhangs on that wall is there in every
/// degree and however finely the corners are stored, pitched and flat.
#[test]
fn a_joint_a_nanometre_off_a_short_wall_keeps_the_step_between_two_overhangs() {
    let front = [(0.0, 0.0), (4.0, 0.0), (4.4, 0.0), (9.0, 0.0)];
    let square = [(9.0, 6.0), (0.0, 6.0)];
    let free = [(10.1, 6.2), (-0.7, 7.0)];
    let mut bad = Vec::new();
    for (name, back) in [("square", square), ("free", free)] {
        let outline = [&front[..], &back[..]].concat();
        for flat in [false, true] {
            let mut p = house(&outline, |i| (45.0, if i == 1 { 0.6 } else { 0.3 }));
            p.flat_roof = flat;
            let want = figures(name, &p, false);
            if (name, flat) == ("square", false) {
                for (code, is) in [("area", 89.77), ("OL", 5.09), ("OR", 5.09), ("WS", 9.33)] {
                    assert!((want[code] - is).abs() < 0.006, "{code} {}", want[code]);
                }
            }
            let (area, line) = bounds(&p, 45.0);
            let within = |k: &str| if k == "area" { area } else { line };
            for decimals in [3, 6, 9, 12] {
                for deg in 1..90 {
                    let (s, c) = f64::from(deg).to_radians().sin_cos();
                    let to = |v: f64| format!("{v:.decimals$}").parse::<f64>().unwrap();
                    let mut turned = p.clone();
                    for e in &mut turned.parts[0].edges {
                        let Point2 { x, y } = e.start;
                        e.start = Point2::new(to(x * c - y * s), to(x * s + y * c));
                    }
                    let what = format!("{name}, flat {flat}, {deg} deg, {decimals} decimals");
                    let got = figures(&what, &turned, false);
                    if let Some(by) = differs(&got, &want, within) {
                        bad.push(format!("{what}: {by}"));
                    }
                }
            }
        }
    }
    none(bad);
}
