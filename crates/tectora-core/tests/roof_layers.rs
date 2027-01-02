//! MODEL-002, MODEL-012, MODEL-017, MODEL-024: one building whose overhangs
//! close a recess, lie over a lower roof or end at a neighbour's eave line, by
//! hand and in every pose with the corners stored to a millimetre.

mod support;

use support::*;
use tectora_core::geom::Point2;
use tectora_core::{EdgeDef, Project};

/// `p` with every corner where `to` puts it.
fn put(p: &Project, to: impl Fn(f64, f64) -> (f64, f64)) -> Project {
    let mut out = p.clone();
    for e in out.parts.iter_mut().flat_map(|q| &mut q.edges) {
        let (x, y) = to(e.start.x, e.start.y);
        e.start = Point2::new(x, y);
    }
    out
}

/// `p` drawn again turned by `deg`, the corners stored to the millimetre.
fn turned(p: &Project, deg: f64) -> Project {
    let (sin, cos) = deg.to_radians().sin_cos();
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    put(p, |x, y| (mm(x * cos - y * sin), mm(x * sin + y * cos)))
}

/// Every 5 degrees round, 30 among them, and 37.3.
fn degrees() -> impl Iterator<Item = f64> {
    (1..72).map(|k| 5.0 * f64::from(k)).chain([37.3])
}

/// `p` in every pose that leaves its lengths as they are but for the
/// arithmetic, with how far its figures may be off: as drawn, from another
/// corner on, moved, mirrored and turned.
fn exact_poses(p: &Project) -> Vec<(String, Project, f64)> {
    let mut mirrored = put(p, |x, y| (-x, y));
    mirrored.parts[0].normalize_ccw();
    let mut from_another = p.clone();
    from_another.parts[0].edges.rotate_left(2);
    let mut out = vec![
        ("as drawn".to_string(), p.clone()),
        ("from another corner".to_string(), from_another),
        ("mirrored".to_string(), mirrored),
    ];
    for (dx, dy) in [
        (3.7, 8.1),
        (50.0, 50.0),
        (137.31, -52.77),
        (1999.123, 1777.777),
    ] {
        out.push((format!("moved {dx} {dy}"), put(p, |x, y| (x + dx, y + dy))));
    }
    for deg in degrees() {
        let (sin, cos) = deg.to_radians().sin_cos();
        let q = put(p, |x, y| (x * cos - y * sin, x * sin + y * cos));
        out.push((format!("turned {deg}, not rounded"), q));
    }
    out.into_iter().map(|(n, q)| (n, q, 1e-4)).collect()
}

/// [`exact_poses`], and `p` and its mirror image turned with the corners stored
/// to the millimetre, whose figures may be off by what that leaves.
fn poses(p: &Project) -> Vec<(String, Project, f64)> {
    let mut out = exact_poses(p);
    let mirrored = out[2].1.clone();
    for deg in degrees() {
        out.push((format!("turned {deg}"), turned(p, deg), 0.03));
        let q = turned(&mirrored, deg);
        out.push((format!("mirrored, turned {deg}"), q, 0.03));
    }
    out
}

/// A roof by hand: its area, its highest point and its lines by code; the codes
/// not named have none.
struct Meant {
    area: f64,
    top: f64,
    lines: Vec<(&'static str, f64)>,
}

/// What is wrong with the roof in any of `poses` against `want`.
fn against(name: &str, poses: Vec<(String, Project, f64)>, want: &Meant) -> Vec<String> {
    let mut wrong = Vec::new();
    for (pose, q, slack) in poses {
        let roof = calc(&q);
        if let Some(e) = &roof.geos[0].error {
            wrong.push(format!("{name} {pose}: {e:?}"));
            continue;
        }
        let mut ask = |what: &str, got: f64, want: f64| {
            if (got - want).abs() > slack {
                wrong.push(format!("{name} {pose}: {what} {got:.4} by hand {want:.4}"));
            }
        };
        ask("area", roof.area, want.area);
        ask("top", roof.max_z(), want.top);
        for (code, len) in &want.lines {
            ask(code, roof.line(code), *len);
        }
        for (code, len) in &roof.lines {
            if !want.lines.iter().any(|(c, _)| c == code) {
                ask(code, *len, 0.0);
            }
        }
    }
    wrong
}

fn none(wrong: &[String]) {
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// A wall of `walls`: `x`, `y`, pitch, eave height, overhang.
type Drawn = (f64, f64, f64, f64, f64);

fn walls(of: &[Drawn]) -> Vec<EdgeDef> {
    of.iter()
        .map(|&(x, y, pitch, eave, over)| edge(x, y, pitch, eave, over))
        .collect()
}

/// An 11 x 8 m hipped house, 35 degrees from 3.0, overhang 0.5, with a recess
/// 2 m deep and `wide` in the south from `x = 5` on, whose sides have the
/// overhangs `left` and `right`.
fn with_recess(left: f64, right: f64, wide: f64) -> Project {
    let far = 5.0 + wide;
    project(walls(&[
        (0.0, 0.0, 35.0, 3.0, 0.5),
        (5.0, 0.0, 35.0, 3.0, left),
        (5.0, 2.0, 35.0, 3.0, 0.5),
        (far, 2.0, 35.0, 3.0, right),
        (far, 0.0, 35.0, 3.0, 0.5),
        (11.0, 0.0, 35.0, 3.0, 0.5),
        (11.0, 8.0, 35.0, 3.0, 0.5),
        (0.0, 8.0, 35.0, 3.0, 0.5),
    ]))
}

/// MODEL-002, MODEL-012 (MATH-R1-01): two facing overhangs 5 mm short of each
/// other are `DRAWN_EPS` apart and meet, whatever the last digits of the corners.
/// The closed recess leaves the hip roof of the eave outline, `12 x 9`: the area
/// `108 / cos 35 = 131.8437`, the eaves `2 (12 + 9) = 42`, the ridge `12 - 9 = 3`
/// at `3 + 4.5 tan 35 = 6.1509`, and four hips over `4.5 x 4.5` of plan. Where the
/// corners are whole centimetres and the 5 mm are in the overhangs a drawing
/// turned and stored to the millimetre gives them back (`MODEL-026`), and the
/// recess is closed there too. 6 mm short it stays open: the slit `0.006 x 2` is
/// no roof and its two sides are eaves, `42 + 2 · 2 = 46`.
#[test]
fn overhangs_five_millimetres_short_of_each_other_close_a_recess_in_every_pose() {
    let hip = slant(4.5f64.hypot(4.5), 4.5 * tan(35.0));
    let want = Meant {
        area: 108.0 / cos(35.0),
        top: 3.0 + 4.5 * tan(35.0),
        lines: vec![("F", 3.0), ("G", 4.0 * hip), ("T", 42.0)],
    };
    let mut wrong = Vec::new();
    for (left, right) in [
        (0.5, 0.5),
        (0.3, 0.3),
        (0.4, 0.6),
        (0.25, 0.35),
        (0.8, 0.2),
        (0.5, 0.0),
        (0.0, 0.33),
    ] {
        let p = with_recess(left, right, left + right + 0.005);
        wrong.extend(against(
            &format!("{left} + {right}"),
            exact_poses(&p),
            &want,
        ));
    }
    for (left, right) in [(0.5, 0.495), (0.3, 0.295), (0.595, 0.4), (0.495, 0.0)] {
        let p = with_recess(left, right, left + right + 0.005);
        wrong.extend(against(&format!("{left} + {right}"), poses(&p), &want));
    }
    none(&wrong);
    let open = calc(&with_recess(0.5, 0.5, 1.006));
    assert!(
        (open.area - 107.988 / cos(35.0)).abs() < 1e-4,
        "{}",
        open.area
    );
    assert!((open.line("T") - 46.0).abs() < 1e-4, "{}", open.line("T"));
}
