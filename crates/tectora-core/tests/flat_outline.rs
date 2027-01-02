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

/// A recess the overhangs close is closed on a flat roof too (MODEL-002).
#[test]
fn a_recess_the_overhangs_close_is_closed_on_a_flat_roof() {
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
    for deg in [0.0, 10.0, 17.0, 30.0, 45.0, 73.0, 90.0] {
        let p = house(&turned(&notch, deg, (0.0, 0.0)));
        has(&p, 99.0, 40.0, &format!("a notch, {deg} degrees"));
    }
    // One side of the notch 1 m longer, its mouth a jog of the front: the west
    // part of the front lies 1 m farther out, up to x = 4.5 with its overhang.
    let jog = with(&[
        (0.0, -1.0),
        (4.0, -1.0),
        (4.0, 2.0),
        (4.8, 2.0),
        (4.8, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ]);
    for deg in [0.0, 10.0, 17.0, 30.0, 45.0, 73.0, 90.0] {
        let p = house(&turned(&jog, deg, (0.0, 0.0)));
        has(&p, 104.0, 42.0, &format!("a notch in a jog, {deg} degrees"));
    }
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

/// 10 x 10 m round a courtyard of 4 x 4 m that is drawn with a slit 0.5 m wide
/// to the front. The overhangs of 0.5 m close the slit, and the courtyard stays:
/// 11 x 11 - 3 x 3 = 112 m2, with 4·11 = 44 m of eave round the house and
/// 4·3 = 12 m round the courtyard.
const COURT: [Corner; 12] = [
    (0.0, 0.0, 0.5),
    (4.0, 0.0, 0.5),
    (4.0, 3.0, 0.5),
    (3.0, 3.0, 0.5),
    (3.0, 7.0, 0.5),
    (7.0, 7.0, 0.5),
    (7.0, 3.0, 0.5),
    (4.5, 3.0, 0.5),
    (4.5, 0.0, 0.5),
    (10.0, 0.0, 0.5),
    (10.0, 10.0, 0.5),
    (0.0, 10.0, 0.5),
];
/// Two rooms of 5 x 5 m that meet at (5, 5): 6 x 6 m each with the overhangs,
/// of which they share 1 x 1 m: 36 + 36 - 1 = 71 m2. Of the 2·24 m round the two
/// 4 m lie within the other: 44 m.
const ROOMS: [Corner; 8] = [
    (0.0, 0.0, 0.5),
    (5.0, 0.0, 0.5),
    (5.0, 5.0, 0.5),
    (10.0, 5.0, 0.5),
    (10.0, 10.0, 0.5),
    (5.0, 10.0, 0.5),
    (5.0, 5.0, 0.5),
    (0.0, 5.0, 0.5),
];

/// `corners` in every pose the joint is asked in: turned, moved as far as
/// 90 km, mirrored and begun at another corner.
fn in_every_pose(corners: &[Corner], area: f64, eave: f64, name: &str) {
    for deg in [0.0, 10.0, 17.0, 30.0, 45.0, 73.0, 90.0] {
        for by in [(0.0, 0.0), (123.457, -87.654), (-90_000.0, 90_000.0)] {
            for (way, drawn) in [("as is", corners.to_vec()), ("mirrored", mirrored(corners))] {
                for start in 0..corners.len() {
                    let mut from = turned(&drawn, deg, by);
                    from.rotate_left(start);
                    let what = format!("{name}, {way}, {deg} degrees, {by:?}, from {start}");
                    has(&house(&from), area, eave, &what);
                }
            }
        }
    }
}

/// MODEL-002: of a courtyard whose mouth the overhangs close the flat roof has
/// the plan under them once, with the eaves round what is left of it.
#[test]
fn a_courtyard_whose_mouth_the_overhangs_close_is_open_on_a_flat_roof() {
    in_every_pose(&COURT, 112.0, 56.0, "a courtyard");
    // A chimney of 1 x 1 m with half of it over the courtyard, whose west eave
    // is at x = 3.5: 0.5 m2 of it on the roof, and abutments of 0.5 + 1 + 0.5 m.
    let mut p = house(&COURT);
    p.chimneys.push(block(3.0, 4.5, 1.0, 1.0));
    has(&p, 111.5, 56.0, "a chimney at the courtyard");
    let geos = generate_project(&p);
    let sides = geos[0].lines.iter().filter(|l| l.kind != LineKind::Eave);
    let sides: f64 = sides.map(|l| l.length()).sum();
    assert!((sides - 2.0).abs() < 1e-6, "{sides}");
    // One in the courtyard takes nothing and is told.
    let mut p = house(&COURT);
    p.chimneys.push(block(4.5, 4.5, 1.0, 1.0));
    has(&p, 112.0, 56.0, "a chimney in the courtyard");
    let geos = generate_project(&p);
    let told: Vec<_> = geos[0].warnings.iter().map(|w| w.kind).collect();
    assert_eq!(told, [WarningKind::ChimneyOffRoof]);
}

/// MODEL-002: of two rooms that meet at a corner the flat roof has the plan
/// both overhangs cover once.
#[test]
fn two_rooms_that_meet_at_a_corner_share_their_overhangs_on_a_flat_roof() {
    in_every_pose(&ROOMS, 71.0, 44.0, "two rooms");
}

/// Of `width` x `height` from a corner on a line that runs at `deg` what lies
/// to the left of it: the plan of a window on a flat roof, whose sides run
/// along the axes, with its foot on the eave.
fn left_of(deg: f64, width: f64, height: f64) -> f64 {
    // Below the line from the corner up at `deg`, 0 to 90 degrees.
    let below = |deg: f64| {
        let tan = deg.to_radians().tan();
        if width * tan <= height {
            width * width * tan / 2.0
        } else {
            width * height - height * height / tan / 2.0
        }
    };
    match deg {
        d if d < 90.0 => width * height - below(d),
        d if d <= 180.0 => 0.0,
        d if d < 270.0 => below(d - 180.0),
        _ => width * height,
    }
}

/// MODEL-019, WIN-R1-01: a window with its foot on the eave of a flat roof takes
/// off what of it lies on the roof, whichever side of the eave rounding to the
/// millimetre puts its foot. 12 x 8 m with 0.5 m of overhang, 13 x 9 = 117 m2; the
/// foot moves by 0.71 mm at most, so the plan by no more than that times the
/// window's 1.41 m across.
#[test]
fn a_window_on_the_eave_of_a_flat_roof_is_on_it_in_every_pose() {
    let corners: [Corner; 4] = [
        (0.0, 0.0, 0.5),
        (12.0, 0.0, 0.5),
        (12.0, 8.0, 0.5),
        (0.0, 8.0, 0.5),
    ];
    let (width, height) = (0.78, 1.18);
    let mut lost = Vec::new();
    for step in 0..72 {
        let deg = f64::from(step) * 5.0;
        let foot = turned(&[(5.123, -0.5, 0.0)], deg, (0.0, 0.0))[0];
        let mut p = house(&turned(&corners, deg, (0.0, 0.0)));
        p.windows.push(RoofWindow {
            x: foot.0,
            y: foot.1,
            width,
            height,
        });
        let (got, want) = (figures(&p).0, 117.0 - left_of(deg, width, height));
        if (got - want).abs() > 0.001 {
            lost.push(format!("{deg}: {got:.4} for {want:.4}"));
        }
    }
    assert!(lost.is_empty(), "{} of 72: {lost:?}", lost.len());
}

/// MODEL-019: up to 2 cm past the eave a window is on the flat roof, farther
/// not: 0.78 x (1.18 - the distance) m2 of it lie on the roof.
#[test]
fn a_window_stands_on_a_flat_roof_up_to_2_cm_past_its_eave() {
    for (past, on) in [(0.001, true), (0.02, true), (0.021, false)] {
        let mut p = house(&[
            (0.0, 0.0, 0.5),
            (12.0, 0.0, 0.5),
            (12.0, 8.0, 0.5),
            (0.0, 8.0, 0.5),
        ]);
        p.windows.push(RoofWindow {
            x: 5.0,
            y: -0.5 - past,
            width: 0.78,
            height: 1.18,
        });
        let takes = if on { 0.78 * (1.18 - past) } else { 0.0 };
        has(&p, 117.0 - takes, 44.0, &format!("{past} m past the eave"));
    }
}

/// A window with its foot on the line between two flat roofs is taken off once,
/// off the one it lies on, whichever side rounding puts the foot.
#[test]
fn a_window_on_the_line_between_two_flat_roofs_is_taken_off_one_of_them() {
    for off in [-0.001, 0.0, 0.001] {
        let mut p = house(&[
            (0.0, 0.0, 0.0),
            (6.0, 0.0, 0.0),
            (6.0, 5.0, 0.0),
            (0.0, 5.0, 0.0),
        ]);
        let beside = house(&[
            (6.0, 0.0, 0.0),
            (12.0, 0.0, 0.0),
            (12.0, 5.0, 0.0),
            (6.0, 5.0, 0.0),
        ]);
        p.parts.extend(beside.parts);
        p.windows.push(RoofWindow {
            x: 6.0 + off,
            y: 2.0,
            width: 1.0,
            height: 1.0,
        });
        let geos = generate_project(&p);
        let areas: Vec<f64> = geos.iter().map(|g| g.faces[0].area).collect();
        assert!((areas[0] - 30.0).abs() < 1e-6, "{off}: {areas:?}");
        assert!((areas[1] - 29.0).abs() < 0.0011, "{off}: {areas:?}");
    }
}

/// MODEL-002: the flat roof is the plan of the pitched one on the same walls:
/// with one eave and 45 degrees all round that roof has √2 times its area. Plans
/// with recesses in the front, and others without a right angle.
#[test]
fn a_flat_roof_has_the_plan_of_the_pitched_roof_on_the_same_walls() {
    let mut seed = 12345_u64;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % 100_000) as f64 / 1e5
    };
    let cm = |v: f64| (v * 100.0).round() / 100.0;
    let mut asked = 0;
    for case in 0..300 {
        let walls = 4 + (random() * 10.0) as usize;
        let mut corners: Vec<Corner> = Vec::new();
        let mut over = || (random() * 10.0).floor() / 10.0;
        if case % 2 == 0 {
            let mut x = 0.0;
            for i in 0..2 + walls / 3 {
                let y = if i % 2 == 0 { 0.0 } else { cm(over() * 3.0) };
                corners.push((x, y, over()));
                x = cm(x + 0.3 + over() * 4.0);
                corners.push((x, y, over()));
            }
            corners.extend([(x, 8.0, 0.5), (0.0, 8.0, 0.3)]);
        } else {
            for i in 0..walls {
                let at = (i as f64 + over() * 0.8) / walls as f64 * std::f64::consts::TAU;
                let far = 3.0 + over() * 6.0;
                corners.push((cm(far * at.cos()), cm(far * at.sin()), over()));
            }
        }
        let flat = house(&corners);
        if flat.validate().is_err() {
            continue;
        }
        let mut pitched = flat.clone();
        pitched.flat_roof = false;
        let roofs = generate_project(&pitched);
        if roofs[0].error.is_some() {
            continue;
        }
        asked += 1;
        let of_pitched = roofs[0].faces.iter().map(|f| f.area).sum::<f64>();
        let (got, want) = (figures(&flat).0, of_pitched / std::f64::consts::SQRT_2);
        assert!(
            (got - want).abs() < 1e-5 * want,
            "{got} for {want}: {corners:?}"
        );
    }
    assert!(asked > 200, "{asked}");
}

/// MODEL-019, INP-006: a window is told to be off a flat roof exactly where it is
/// not taken off it, whichever way the house is turned: with its foot on the eave
/// it is never both, and 3 cm past the eave it is told in every turn.
#[test]
fn a_window_is_told_off_a_flat_roof_only_where_it_is_not_deducted() {
    let corners: [Corner; 4] = [
        (0.0, 0.0, 0.5),
        (12.0, 0.0, 0.5),
        (12.0, 8.0, 0.5),
        (0.0, 8.0, 0.5),
    ];
    let mut both = Vec::new();
    for step in 0..72 {
        let deg = f64::from(step) * 5.0;
        for past in [0.0, 0.03] {
            let foot = turned(&[(5.123, -0.5 - past, 0.0)], deg, (0.0, 0.0))[0];
            let mut p = house(&turned(&corners, deg, (0.0, 0.0)));
            p.windows.push(RoofWindow {
                x: foot.0,
                y: foot.1,
                width: 0.78,
                height: 1.18,
            });
            let geo = &generate_project(&p)[0];
            let told = (geo.warnings.iter()).any(|w| w.kind == WarningKind::WindowOffRoof);
            let taken = !geo.window_cuts.is_empty();
            if past > 0.0 {
                assert!(told && !taken, "{deg} degrees, {past} m past the eave");
            } else if told && taken {
                both.push(deg);
            }
        }
    }
    assert!(both.is_empty(), "{} of 72 both: {both:?}", both.len());
}

/// A recess in the front, `back` wide at its back and `mouth` at its mouth, in an
/// outline whose other corners are `right` and `left`, with `over` all round.
fn recess(
    mouth: f64,
    back: f64,
    right: [(f64, f64); 2],
    left: (f64, f64),
    over: f64,
) -> Vec<Corner> {
    let front = [
        (0.0, 0.0),
        (4.0, 0.0),
        (4.0, 3.0),
        (4.0 + back, 3.0),
        (4.0 + mouth, 0.0),
    ];
    let rest = [(10.0, 0.0), right[1], left];
    assert_eq!(right[0], rest[0]);
    (front.iter().chain(&rest))
        .map(|&(x, y)| (x, y, over))
        .collect()
}

/// MODEL-002, REV1-01: a recess the overhangs close is closed whether its sides
/// are parallel or a hair from it. 10 x 8 m with 0.5 m of overhang and a recess
/// 0.80 m wide and 3 m deep, its mouth typed up to 1 cm narrower or wider: the
/// overhangs of its sides are 1.0 m together, so the eave is that of the
/// rectangle, 11 x 9 = 99 m2 and 2 (11 + 9) = 40 m. With the mouth 0.79 m wide
/// it had 105.72 m2 and 167.21 m.
#[test]
fn a_recess_a_hair_narrower_at_its_mouth_is_closed_on_a_flat_roof() {
    for mouth in [0.79, 0.795, 0.799, 0.8, 0.801, 0.805, 0.81] {
        let corners = recess(mouth, 0.8, [(10.0, 0.0), (10.0, 8.0)], (0.0, 8.0), 0.5);
        has(&house(&corners), 99.0, 40.0, &format!("mouth {mouth}"));
    }
}

/// MODEL-012, REV1-01: a recess with parallel sides that lean 0.3 rad from the
/// square to the front, in a house without right angles, turned and stored to the
/// millimetre, which leaves the sides a hair off parallel. The
/// eave is that of (0, 0), (10, 0), (10.7, 8), (0, 8.9) without the recess: moved
/// out by `o` it covers `A + P o + o² Σ tan(turn / 2)`, with the area `A` = 87.615
/// m2, its length round `P` and the turn at each corner, and it is
/// `P + 2 o Σ tan(turn / 2)` long: 107.446 m2 for 0.5 m. One of 72 degrees had
/// 5912.66 m2 and 98,627.5 m.
#[test]
fn a_closed_recess_without_right_angles_has_its_figures_in_every_turn() {
    let (right, left) = ([(10.0, 0.0), (10.7, 8.0)], (0.0, 8.9));
    let ring = [(0.0, 0.0), right[0], right[1], left];
    for (width, over) in [(0.5, 0.5), (0.8, 0.5), (0.8, 0.7)] {
        let (mut twice, mut round, mut tans) = (0.0, 0.0, 0.0);
        for i in 0..4 {
            let (a, b, c): ((f64, f64), _, _) = (ring[i], ring[(i + 1) % 4], ring[(i + 2) % 4]);
            let (u, v) = ((b.0 - a.0, b.1 - a.1), (c.0 - b.0, c.1 - b.1));
            twice += a.0 * b.1 - b.0 * a.1;
            round += u.0.hypot(u.1);
            let turn = (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1);
            tans += (turn / 2.0).tan();
        }
        let area = twice / 2.0 + round * over + over * over * tans;
        let eave = round + 2.0 * over * tans;
        for deg in (0..90).step_by(3).map(f64::from) {
            let mut drawn = recess(width, width, right, left, over);
            let (lean, deep) = 0.3_f64.sin_cos();
            (drawn[2].0, drawn[2].1) = (4.0 - 3.0 * lean, 3.0 * deep);
            (drawn[3].0, drawn[3].1) = (4.0 + width - 3.0 * lean, 3.0 * deep);
            let corners = turned(&drawn, deg, (0.0, 0.0));
            let flat = house(&corners);
            let mut pitched = flat.clone();
            pitched.flat_roof = false;
            let roofs = generate_project(&pitched);
            assert!(roofs[0].error.is_none(), "{deg}");
            let of_pitched: f64 = roofs[0].faces.iter().map(|f| f.area).sum();
            let plan = of_pitched / std::f64::consts::SQRT_2;
            let got = figures(&flat);
            let what = format!("{width} m, {over} m, {deg} degrees: {got:?}");
            assert!((got.0 - plan).abs() < 0.02, "{what} for the pitched {plan}");
            // Storing moves a corner by 0.71 mm, so the eave lines by as much.
            assert!((got.0 - area).abs() < 0.00071 * eave, "{what} for {area}");
            assert!((got.1 - eave).abs() < 0.01, "{what} for {eave}");
        }
    }
}

/// The area of the pitched roof of `corners` in plan: one eave, 45 degrees all
/// round. `None` where it has none.
fn pitched_plan(corners: &[Corner]) -> Option<f64> {
    let mut p = house(corners);
    p.flat_roof = false;
    let roof = &generate_project(&p)[0];
    let area: f64 = roof.faces.iter().map(|f| f.area).sum();
    (roof.error.is_none() && area > 0.0).then_some(area / std::f64::consts::SQRT_2)
}

/// Nine walls in a zigzag with overhangs of 0 to 2 m: sound walls whose pitched
/// roof is refused.
const ZIGZAG: [Corner; 9] = [
    (-5.03, -3.99, 2.0),
    (-2.97, -6.01, 1.0),
    (-3.24, -3.77, 0.5),
    (-2.01, -5.6, 0.0),
    (0.0, -8.59, 0.5),
    (3.04, -5.02, 0.5),
    (2.49, -5.74, 0.0),
    (6.0, -4.99, 0.0),
    (5.02, -1.05, 0.0),
];

/// Area and eave of the eave outline of nine walls drawn as [`ZIGZAG`], by plane
/// geometry. The third and the fourth wall are in one line with 0.5 m and no
/// overhang, so the eave steps at their joint, square to them. The second wall,
/// moved out by its 1 m, ends on that step: the third has no eave. Nor has the
/// sixth, in the notch the overhangs close. Each corner is where two lines meet.
fn zigzag_outline(walls: &[Corner; 9]) -> (f64, f64) {
    // A line by a point and its direction.
    let eave = |k: usize| {
        let ((ax, ay, over), (bx, by, _)) = (walls[k], walls[(k + 1) % 9]);
        let len = (bx - ax).hypot(by - ay);
        let (x, y) = ((bx - ax) / len, (by - ay) / len);
        ((ax + y * over, ay - x * over), (x, y))
    };
    let (joint, (x, y)) = eave(3);
    let step = (joint, (-y, x));
    let lines = [
        eave(8),
        eave(0),
        eave(1),
        step,
        eave(3),
        eave(4),
        eave(6),
        eave(7),
    ];
    let corners: Vec<(f64, f64)> = (0..8)
        .map(|k| {
            let ((p, u), (q, v)) = (lines[k], lines[(k + 1) % 8]);
            let s = ((q.0 - p.0) * v.1 - (q.1 - p.1) * v.0) / (u.0 * v.1 - u.1 * v.0);
            (p.0 + u.0 * s, p.1 + u.1 * s)
        })
        .collect();
    let sides = (0..8).map(|k| (corners[k], corners[(k + 1) % 8]));
    let twice: f64 = sides.clone().map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
    (
        twice / 2.0,
        sides.map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1)).sum(),
    )
}

/// MODEL-002, FLAT-R1-01: a flat roof does not depend on whether the pitched roof
/// on its walls comes out: 53.85 m2 and 41.15 m by plane geometry. With the second
/// corner 1 and 2 cm farther east the pitched roof comes out, with a plan of 53.88
/// and 53.91 m2: the same 3.3 dm2 for each centimetre.
#[test]
fn a_flat_roof_whose_pitched_roof_is_refused_has_its_eave_outline() {
    assert_eq!(pitched_plan(&ZIGZAG), None);
    let want = zigzag_outline(&ZIGZAG);
    assert!((want.0 - 53.847).abs() < 1e-3 && (want.1 - 41.151).abs() < 1e-3);
    let [one, two] = [0.01, 0.02].map(|by| {
        let mut beside = ZIGZAG;
        beside[1].0 += by;
        pitched_plan(&beside).expect("the neighbour has a roof")
    });
    assert!((2.0 * one - two - want.0).abs() < 1e-3, "{one} {two}");
    for deg in [0.0, 17.0, 73.0] {
        let got = figures(&house(&turned(&ZIGZAG, deg, (0.0, 0.0))));
        assert!(
            (got.0 - want.0).abs() < 0.02 && (got.1 - want.1).abs() < 0.02,
            "{deg} degrees: {got:?} for {want:?}"
        );
    }
}

/// The same for 3,000 such plans, every corner up to 5 cm aside on whole
/// centimetres: the area is that of the pitched plan and, where that roof is
/// refused, that by plane geometry.
#[test]
fn flat_roofs_of_zigzag_walls_have_their_plan_whether_or_not_a_pitched_roof_comes_out() {
    let mut seed = 8_u64;
    let mut aside = move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        ((seed >> 33) % 11) as f64 / 100.0 - 0.05
    };
    let cm = |v: f64| (v * 100.0).round() / 100.0;
    let (mut refused, mut wrong) = (0, Vec::new());
    for _ in 0..3000 {
        let corners = ZIGZAG.map(|(x, y, over)| (cm(x + aside()), cm(y + aside()), over));
        // The notch may come to lie across the wall beside it: no valid job.
        if house(&corners).validate().is_err() {
            continue;
        }
        let plan = pitched_plan(&corners).unwrap_or_else(|| {
            refused += 1;
            zigzag_outline(&corners).0
        });
        let got = figures(&house(&corners)).0;
        if (got - plan).abs() > 0.02 {
            wrong.push(format!("{got:.3} for {plan:.3}: {corners:?}"));
        }
    }
    assert!(refused > 20, "{refused}");
    assert!(
        wrong.is_empty(),
        "{} of {refused} wrong: {wrong:#?}",
        wrong.len()
    );
}

/// INP-004, REV2-02: four buildings of 500 walls, the most a job may have, their
/// corners in turn 32 and 40 m from the middle: 25,094.94 m2. The outline alone is
/// far less work than the pitched roof over it, which is over the bound.
#[test]
fn a_flat_job_at_the_limits_of_its_walls_calculates() {
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    let mut p = Project::new("zigzag");
    p.flat_roof = true;
    for k in 0..4 {
        let star: Vec<Corner> = (0..500)
            .map(|i| {
                let (sin, cos) = (f64::from(i) * 0.72).to_radians().sin_cos();
                let far = if i % 2 == 0 { 32.0 } else { 40.0 };
                (mm(far * cos) + 100.0 * f64::from(k), mm(far * sin), 0.5)
            })
            .collect();
        p.parts.extend(house(&star).parts);
    }
    let (got, steps) = bounded_by(LIMIT, || figures(&p));
    let area = got.expect("within the bound").0;
    assert!((area - 25_094.94).abs() < 0.01, "{area}");
    assert!(steps < LIMIT / 2, "{steps}");
}

/// MODEL-012, MODEL-013, REV2-01: the eave round a courtyard has the same lines in
/// every pose, none shorter than two points that are one (1e-7 m): 4 of 11 m round
/// the house, the front one too where the overhangs close the slit in it, and 4
/// of 3 m round the courtyard. 112 m2 and 56 m.
#[test]
fn the_eave_round_a_courtyard_has_the_same_lines_in_every_turn() {
    for deg in (0..72).map(|k| f64::from(k) * 5.0).chain([13.0]) {
        let geo = &generate_project(&house(&turned(&COURT, deg, (0.0, 0.0))))[0];
        let mut eaves: Vec<f64> = (geo.lines.iter().map(|l| l.length())).collect();
        eaves.sort_by(f64::total_cmp);
        let want = [3.0, 3.0, 3.0, 3.0, 11.0, 11.0, 11.0, 11.0];
        let same = |(a, b): (&f64, &f64)| (a - b).abs() < 1e-5;
        assert!(
            eaves.len() == want.len() && eaves.iter().zip(&want).all(same),
            "{deg} degrees: {eaves:?}"
        );
        assert!((geo.faces[0].area - 112.0).abs() < 1e-4, "{deg}");
    }
}

/// MODEL-002, FLAT-R1-01: walls that neither cross nor touch and still have no
/// eave outline, here three in one line, have no flat roof and say why, as the
/// pitched roof on them does; the building beside them keeps its roof.
#[test]
fn a_flat_roof_without_an_eave_outline_says_so_as_a_pitched_one_does() {
    let mut p = house(&[(0.0, 0.0, 0.5), (5.0, 0.0, 0.5), (9.0, 0.0, 0.5)]);
    for beside in [false, true] {
        if beside {
            let block = [(20.0, 0.0), (29.0, 0.0), (29.0, 6.0), (20.0, 6.0)];
            p.parts
                .extend(house(&block.map(|(x, y)| (x, y, 0.5))).parts);
        }
        let errors = [true, false].map(|flat| {
            p.flat_roof = flat;
            let geo = generate_project(&p).swap_remove(0);
            assert!(geo.faces.is_empty() && geo.lines.is_empty());
            geo.error.expect("says why").reason
        });
        assert_eq!(errors[0], errors[1]);
    }
    p.flat_roof = true;
    let roof = &generate_project(&p)[1];
    assert!(roof.error.is_none() && (roof.faces[0].area - 70.0).abs() < 1e-9);
}
