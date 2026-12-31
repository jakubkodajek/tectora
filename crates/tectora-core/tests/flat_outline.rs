//! MODEL-002, MODEL-012: the outline of a flat roof is the eave outline of the
//! pitched roof on the same walls, so a joint in a straight wall between two
//! overhangs is a step, square to the wall, in every pose (WALLS-01, WALLS-02).
//!
//! The figures by hand, the overhang 0.3 m (0.5) all round but for the part of
//! the front beyond the joint, which has 0.6 m (0.8):
//!
//! - 9 x 6 m, joint at (4, 0): 9.6 x 6.6 = 63.36 m2, and the front from the
//!   joint to the east eave, 9.3 - 4 = 5.3 m, another 0.3 m out: 1.59 m2;
//!   64.95 m2. The eave is that of the rectangle, 2 (9.6 + 6.6) = 32.4 m, and
//!   0.3 m more at the step and 0.3 m more on the east side: 33.0 m.
//! - 12 x 8 m, joint at (6, 0): 13 x 9 + 6.5 x 0.3 = 118.95 m2, and
//!   2 (13 + 9) + 2 x 0.3 = 44.6 m.

use tectora_core::calc::generate_project;
use tectora_core::check::WarningKind;
use tectora_core::edit::plain_edge;
use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, Project, RoofPart, RoofWindow};
use tectora_core::result::LineKind;
use tectora_core::work::{LIMIT, bounded_by};

/// A corner, and the overhang of the wall that starts there.
type Corner = (f64, f64, f64);

const SMALL: [Corner; 5] = [
    (0.0, 0.0, 0.3),
    (4.0, 0.0, 0.6),
    (9.0, 0.0, 0.3),
    (9.0, 6.0, 0.3),
    (0.0, 6.0, 0.3),
];
const LARGE: [Corner; 5] = [
    (0.0, 0.0, 0.5),
    (6.0, 0.0, 0.8),
    (12.0, 0.0, 0.5),
    (12.0, 8.0, 0.5),
    (0.0, 8.0, 0.5),
];
/// Each house with its area and its eave by hand.
const HOUSES: [(&[Corner], f64, f64); 2] = [(&SMALL, 64.95, 33.0), (&LARGE, 118.95, 44.6)];

fn house(corners: &[Corner]) -> Project {
    let wall = |&(x, y, over): &Corner| plain_edge(Point2::new(x, y), 45.0, 3.0, over);
    let mut p = Project::new("House");
    p.parts
        .push(RoofPart::new("House", corners.iter().map(wall).collect()));
    p.flat_roof = true;
    p
}

fn block(x: f64, y: f64, w: f64, d: f64) -> Chimney {
    let at = |x, y| Point2::new(x, y);
    Chimney {
        corners: vec![at(x, y), at(x + w, y), at(x + w, y + d), at(x, y + d)],
        height: 5.0,
    }
}

/// The area and the eave of the job.
fn figures(p: &Project) -> (f64, f64) {
    let geos = generate_project(p);
    let area = geos.iter().flat_map(|g| &g.faces).map(|f| f.area).sum();
    let eave = (geos.iter().flat_map(|g| &g.lines))
        .filter(|l| l.kind == LineKind::Eave)
        .map(|l| l.length())
        .sum();
    (area, eave)
}

/// The figures of `p` are `area` and `eave` to 1e-6 of each (MODEL-012).
fn has(p: &Project, area: f64, eave: f64, what: &str) {
    let got = figures(p);
    assert!(
        (got.0 - area).abs() <= 1e-6 * area && (got.1 - eave).abs() <= 1e-6 * eave,
        "{what}: {got:?} for {:?}",
        (area, eave)
    );
}

/// Turned by `deg` and moved, each corner stored to the millimetre.
fn turned(corners: &[Corner], deg: f64, by: (f64, f64)) -> Vec<Corner> {
    let (sin, cos) = deg.to_radians().sin_cos();
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    (corners.iter())
        .map(|&(x, y, over)| {
            (
                mm(x * cos - y * sin + by.0),
                mm(x * sin + y * cos + by.1),
                over,
            )
        })
        .collect()
}

/// Mirrored in the y axis, drawn the same way round: the wall from `i` to
/// `i + 1` starts at `i + 1` then.
fn mirrored(corners: &[Corner]) -> Vec<Corner> {
    let n = corners.len();
    (0..n)
        .rev()
        .map(|i| {
            let (x, y, _) = corners[(i + 1) % n];
            (-x, y, corners[i].2)
        })
        .collect()
}

#[test]
fn the_eave_of_a_flat_roof_steps_at_a_joint_between_two_overhangs() {
    for (corners, area, eave) in HOUSES {
        has(&house(corners), area, eave, "as drawn");
        let geos = generate_project(&house(corners));
        for l in &geos[0].lines {
            let (dx, dy) = (l.b[0] - l.a[0], l.b[1] - l.a[1]);
            assert!(dx.abs() < 1e-9 || dy.abs() < 1e-9, "a slanting eave: {l:?}");
        }
    }
}

#[test]
fn a_flat_roof_with_a_joint_has_the_same_figures_in_every_pose() {
    for (corners, area, eave) in HOUSES {
        for deg in [0.0, 10.0, 17.0, 30.0, 45.0, 73.0, 90.0] {
            for by in [(0.0, 0.0), (123.457, -87.654)] {
                for (way, drawn) in [("as is", corners.to_vec()), ("mirrored", mirrored(corners))] {
                    for start in 0..corners.len() {
                        let mut from = turned(&drawn, deg, by);
                        from.rotate_left(start);
                        let what = format!("{way}, {deg} degrees, {by:?}, from corner {start}");
                        has(&house(&from), area, eave, &what);
                    }
                }
            }
        }
    }
}

/// The joint typed off the line: the roof is no larger than the plan grown by
/// the larger overhang and has no more eave than twice the walls.
#[test]
fn a_joint_typed_off_the_line_leaves_a_sane_flat_roof() {
    for (corners, _, _) in HOUSES {
        let (w, d) = (corners[2].0, corners[3].1);
        let most = corners[1].2;
        for off in [0.001, 0.01, 0.05] {
            for off in [off, -off] {
                for deg in [0.0, 10.0, 17.0, 30.0, 45.0, 73.0, 90.0] {
                    let mut drawn = corners.to_vec();
                    drawn[1].1 = off;
                    let got = figures(&house(&turned(&drawn, deg, (0.0, 0.0))));
                    let largest = (w + 2.0 * most) * (d + 2.0 * most + off.abs());
                    let what = format!("{off} off, {deg} degrees: {got:?}");
                    assert!(got.0 > w * d && got.0 < largest, "{what}");
                    assert!(got.1 > 2.0 * (w + d) && got.1 < 4.0 * (w + d), "{what}");
                }
            }
        }
    }
}

/// What the overhangs close is closed on a flat roof too (MODEL-002).
#[test]
fn overhangs_that_meet_close_a_flat_roof_as_they_close_a_pitched_one() {
    let with = |corners: &[(f64, f64)]| -> Vec<Corner> {
        corners.iter().map(|&(x, y)| (x, y, 0.5)).collect()
    };
    // 10 x 8 m with a notch 0.8 m wide and 2 m deep: 11 x 9 m.
    let notch = with(&[
        (0.0, 0.0),
        (4.0, 0.0),
        (4.0, 2.0),
        (4.8, 2.0),
        (4.8, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ]);
    has(&house(&notch), 99.0, 40.0, "a notch");
    // 10 x 10 m round a courtyard of 4 x 4 m that is drawn with a slit of
    // 0.5 m to the front: 11 x 11 - 3 x 3 m2, 44 m of eave and 12 m.
    let court = with(&[
        (0.0, 0.0),
        (4.0, 0.0),
        (4.0, 3.0),
        (3.0, 3.0),
        (3.0, 7.0),
        (7.0, 7.0),
        (7.0, 3.0),
        (4.5, 3.0),
        (4.5, 0.0),
        (10.0, 0.0),
        (10.0, 10.0),
        (0.0, 10.0),
    ]);
    has(&house(&court), 112.0, 56.0, "a courtyard");
    // A chimney of 1 x 1 m half over the courtyard's eave, at x = 3.5.
    let mut p = house(&court);
    p.chimneys.push(block(3.0, 4.5, 1.0, 1.0));
    has(&p, 111.5, 56.0, "a chimney at the courtyard");
    // Two rooms of 5 x 5 m that meet at a corner: 6 x 6 m each, 1 x 1 m shared.
    let rooms = with(&[
        (0.0, 0.0),
        (5.0, 0.0),
        (5.0, 5.0),
        (10.0, 5.0),
        (10.0, 10.0),
        (5.0, 10.0),
        (5.0, 5.0),
        (0.0, 5.0),
    ]);
    has(&house(&rooms), 71.0, 44.0, "two rooms");
}

/// The objects lie on the stepped roof: 0.3 m of overhang up to x = 4, 0.6 m
/// beyond it.
#[test]
fn objects_on_a_flat_roof_follow_the_step() {
    // 0.5 x 0.7 m of the chimney before the joint, 0.5 x 1 m beyond it.
    let mut p = house(&SMALL);
    p.chimneys.push(block(3.5, -0.6, 1.0, 1.0));
    has(&p, 64.95 - 0.85, 33.0, "a chimney across the step");
    let off = |p: &Project| -> Vec<WarningKind> {
        let geos = generate_project(p);
        let all = geos.iter().flat_map(|g| &g.warnings);
        all.map(|w| w.kind).collect()
    };
    let window = |x: f64| {
        let mut p = house(&SMALL);
        p.windows.push(RoofWindow {
            x,
            y: -0.45,
            width: 0.5,
            height: 0.8,
        });
        p
    };
    has(&window(3.0), 64.95, 33.0, "a window beside the roof");
    has(&window(5.0), 64.55, 33.0, "a window on the roof");
    let chimney = |x: f64| {
        let mut p = house(&SMALL);
        p.chimneys.push(block(x, -0.5, 0.2, 0.15));
        p
    };
    assert_eq!(off(&chimney(3.7)), [WarningKind::ChimneyOffRoof]);
    assert_eq!(off(&chimney(5.0)), []);
}

/// Without a joint, and with a chimney and an opening, nothing changes.
#[test]
fn a_flat_roof_without_a_joint_keeps_its_figures() {
    let plain = [
        (0.0, 0.0, 0.3),
        (9.0, 0.0, 0.6),
        (9.0, 6.0, 0.3),
        (0.0, 6.0, 0.3),
    ];
    // 9.9 x 6.6 m.
    let mut p = house(&plain);
    has(&p, 65.34, 33.0, "plain");
    p.chimneys.push(block(2.0, 2.0, 1.0, 1.0));
    p.roof_openings.push(block(5.0, 2.0, 1.0, 2.0));
    has(&p, 62.34, 33.0, "with objects");
}

/// Walls that touch are no outline to the kernel, but a flat roof has always
/// had its figures for them: 10 x 8 m less a notch whose tip is on the front
/// (8 m2), with 0.3 m of overhang over the last 2 m of the front alone.
#[test]
fn a_flat_roof_of_walls_that_touch_steps_at_a_joint_too() {
    let corners = [
        (0.0, 0.0, 0.0),
        (8.0, 0.0, 0.3),
        (10.0, 0.0, 0.0),
        (10.0, 8.0, 0.0),
        (6.0, 8.0, 0.0),
        (5.0, 0.0, 0.0),
        (4.0, 8.0, 0.0),
        (0.0, 8.0, 0.0),
    ];
    // Round it: 10 + 8 + 4 + 2 sqrt 65 + 4 + 8 m, and the step twice.
    let eave = 34.6 + 2.0 * 65.0_f64.sqrt();
    has(&house(&corners), 72.6, eave, "walls that touch");
}

/// `INP-004`: the outline is found once for a building, not for each object on
/// it: 200 walls with 500 windows, the most a job may have, stay far within
/// the work bound.
#[test]
fn a_flat_roof_of_many_walls_and_windows_is_not_too_complex() {
    let corners: Vec<Corner> = (0..200)
        .map(|i| {
            let (sin, cos) = (f64::from(i) * 1.8).to_radians().sin_cos();
            (20.0 * cos, 20.0 * sin, 0.5)
        })
        .collect();
    let mut p = house(&corners);
    p.windows = (0..500)
        .map(|i| RoofWindow {
            x: -10.0 + f64::from(i % 25) * 0.8,
            y: -10.0 + f64::from(i / 25),
            width: 0.5,
            height: 0.5,
        })
        .collect();
    let (got, _) = bounded_by(LIMIT / 10, || figures(&p));
    // 200 triangles with an apothem of 20 cos 0.9 + 0.5 m, less 500 x 0.25 m2.
    let apothem = 20.0 * 0.9_f64.to_radians().cos() + 0.5;
    let area = 200.0 * apothem * apothem * 0.9_f64.to_radians().tan() - 125.0;
    let area_is = got.expect("within the bound").0;
    assert!((area_is - area).abs() < 1e-3, "{area_is} for {area}");
}
