//! The jobs of `tests/fixtures` turned as the editor turns them, corners
//! stored to the millimetre (MODEL-012, MODEL-026): what was drawn on whole
//! centimetres has the roof it has as drawn, to the last digit.
//!
//! The oracle is the same job as drawn, whose figures the DACAD suite
//! compares with DACAD's. A turn changes nothing a roof is made of.

#[path = "support/fixture_jobs.rs"]
mod fixture_jobs;
mod support;

use std::collections::BTreeSet;
use std::f64::consts::SQRT_2;

use fixture_jobs::{fixtures_in, project};
use support::{Roof, calc};
use tectora_core::Project;
use tectora_core::check::WarningKind;
use tectora_core::edit::transform::{PlanMap, part_centre, transform_part};
use tectora_core::geom::Point2;

/// How far a figure of a turned job may be from the drawn job's, m or m2.
const SAME: f64 = 1e-6;

/// `job` turned as a whole by `deg` about the origin with the editor's own map:
/// every corner to the millimetre, every direction that is said turned
/// exactly.
fn turned(job: &Project, deg: f64) -> Project {
    let map = PlanMap::Rotate {
        centre: Point2::new(0.0, 0.0),
        deg,
    };
    let mut out = job.clone();
    let parts = out.parts.iter_mut().flat_map(|p| p.edges.iter_mut());
    let dormers = out.dormers.iter_mut().flat_map(|d| d.edges.iter_mut());
    for e in parts.chain(dormers) {
        e.start = map.apply(e.start);
        let said = |d| map.angle(d).rem_euclid(std::f64::consts::TAU);
        e.direction_rad = e.direction_rad.map(said);
    }
    for d in &mut out.dormers {
        d.end = map.apply(d.end);
        d.host_wall = d.host_wall.map(|w| w.map(|p| map.apply(p)));
    }
    out
}

/// The errors of a roof and its notices, but for the one about the rounding
/// itself (MODEL-012).
fn said(roof: &Roof) -> (Vec<String>, Vec<Vec<WarningKind>>) {
    let errors = roof.geos.iter().map(|g| format!("{:?}", g.error)).collect();
    let notices = (0..roof.geos.len()).map(|k| {
        let mut kinds = support::kinds(roof, k);
        kinds.retain(|k| *k != WarningKind::WallsNearLine);
        kinds
    });
    (errors, notices.collect())
}

/// What `roof` has otherwise than the roof as drawn, its figures by more than
/// `within`; empty where nothing. A line code one of them lacks counts as 0 m
/// there.
fn differs(roof: &Roof, drawn: &Roof, within: f64) -> Vec<String> {
    let mut out = Vec::new();
    let (got, want) = (said(roof), said(drawn));
    if got != want {
        out.push(format!("{got:?} for {want:?}"));
    }
    let mut figure = |what: &str, got: f64, want: f64| {
        let off = (got - want).abs();
        if off.is_nan() || off > within {
            out.push(format!("{what} {got:.7} for {want:.7}"));
        }
    };
    figure("area", roof.area, drawn.area);
    let codes: BTreeSet<&String> = roof.lines.keys().chain(drawn.lines.keys()).collect();
    for code in codes {
        figure(code, roof.line(code), drawn.line(code));
    }
    out
}

/// The fixture `name` of `sub`, read as the importer reads it.
fn fixture(sub: &str, name: &str) -> Project {
    let all = fixtures_in(sub);
    let found = all.iter().find(|(n, _)| n.starts_with(name));
    let (n, case) = found.unwrap_or_else(|| panic!("no fixture {name}"));
    project(n, case)
}

/// The fixture `name` turned by `deg`, and as drawn.
fn turned_and_drawn(sub: &str, name: &str, deg: f64) -> (Roof, Roof) {
    let job = fixture(sub, name);
    let (roof, drawn) = (calc(&turned(&job, deg)), calc(&job));
    for r in [&roof, &drawn] {
        assert!(r.geos.iter().all(|g| g.error.is_none()), "{name} at {deg}");
    }
    (roof, drawn)
}

fn has(what: &str, got: f64, want: f64) {
    assert!((got - want).abs() <= SAME, "{what}: {got} for {want}");
}

/// The turns the fixtures are looked at in: every whole degree, or every
/// tenth of one with `TECTORA_TURNED_TENTHS=1` (61,132 roofs).
fn turns() -> Vec<f64> {
    if std::env::var("TECTORA_TURNED_TENTHS").is_ok_and(|v| v == "1") {
        return (1..900).map(|k| f64::from(k) / 10.0).collect();
    }
    (1..90).map(f64::from).collect()
}

/// Every job of `dacad_cases` and `multiroof` that is walls alone, turned by
/// every whole degree: no error and no notice the drawn job lacks, the same
/// line codes, and the area and every line sum to 1e-6 (MODEL-012). The 26
/// jobs with a dormer, a chimney, a window or an opening are left out: only
/// the walls of a building go back onto common lines (MODEL-026), what stands
/// on its roof stays where rounding put it.
#[test]
fn every_fixture_turned_and_stored_to_a_millimetre_keeps_its_roof() {
    let (mut jobs, mut left_out, mut roofs, mut total) = (0, 0, 0, 0);
    // Fixture by fixture the turns with another roof (a notice, or a figure
    // more than 5 cm off) and those that are off by less.
    let (mut other, mut near) = (Vec::new(), Vec::new());
    for sub in ["dacad_cases", "multiroof"] {
        for (name, case) in fixtures_in(sub) {
            let job = project(&name, &case);
            let objects = job.chimneys.len() + job.windows.len() + job.roof_openings.len();
            if objects + job.dormers.len() > 0 {
                left_out += 1;
                continue;
            }
            jobs += 1;
            let drawn = calc(&job);
            let mut wrong = [Vec::new(), Vec::new()];
            for deg in turns() {
                roofs += 1;
                let roof = calc(&turned(&job, deg));
                let off = differs(&roof, &drawn, SAME);
                if !off.is_empty() {
                    total += 1;
                    let far = !differs(&roof, &drawn, 0.05).is_empty();
                    wrong[usize::from(!far)].push(format!("at {deg}: {}", off.join("; ")));
                }
            }
            for (list, of) in [&mut other, &mut near].into_iter().zip(&wrong) {
                if let Some(first) = of.first() {
                    list.push((
                        of.len(),
                        format!("{name}: {} turns, first {first}", of.len()),
                    ));
                }
            }
        }
    }
    assert_eq!((jobs, left_out), (68, 26), "the fixtures looked at");
    let count = |list: &[(usize, String)]| list.iter().map(|(n, _)| n).sum::<usize>();
    let shown = |list: &[(usize, String)]| {
        let lines: Vec<&str> = list.iter().take(8).map(|(_, l)| l.as_str()).collect();
        lines.join("\n")
    };
    assert!(
        total == 0,
        "{total} of {roofs} turned roofs differ.\n{} have another roof:\n{}\n{} are off by less than 5 cm:\n{}",
        count(&other),
        shown(&other),
        count(&near),
        shown(&near)
    );
}

/// A gable in two walls that meet under the ridge, one with an overhang of
/// 0.6 m and one with none (C43): the ridge is 10.5 m long and goes on 0.6 m
/// as the top of the one plane. A joint a part of a millimetre off made a
/// shed top and an abutment of the whole ridge.
#[test]
fn a_gable_joint_under_the_ridge_turned_keeps_ridge_and_shed_top() {
    let (roof, drawn) = turned_and_drawn("dacad_cases", "C43_", 65.0);
    for (what, r) in [("drawn", &drawn), ("turned by 65", &roof)] {
        has(&format!("F, {what}"), r.line("F"), 10.5);
        has(&format!("P, {what}"), r.line("P"), 0.6);
        has(&format!("WS, {what}"), r.line("WS"), 0.0);
    }
}

/// A wing whose plane is the house's from the depth of two points on (C72):
/// one plane, 335.4405 m2, with 39 m of eave and no shed top.
#[test]
fn two_points_at_one_depth_turned_keep_one_plane() {
    for deg in [65.0, 80.0] {
        let (roof, drawn) = turned_and_drawn("dacad_cases", "C72_", deg);
        assert!((drawn.area - 335.4405).abs() < 5e-5, "{}", drawn.area);
        for (what, r) in [("drawn", &drawn), ("turned", &roof)] {
            has(&format!("T, {what} {deg}"), r.line("T"), 39.0);
            has(&format!("P, {what} {deg}"), r.line("P"), 0.0);
        }
        has(&format!("area, turned {deg}"), roof.area, drawn.area);
    }
}

/// A box in the plane of the house whose back wall stands under the ridge
/// (C63): its plane ends with the house's in the ridge, which has no shed top
/// beside it.
#[test]
fn a_box_to_the_ridge_turned_has_no_shed_top() {
    let (roof, drawn) = turned_and_drawn("dacad_cases", "C63_", 4.0);
    for (what, r) in [("drawn", &drawn), ("turned by 4", &roof)] {
        has(&format!("P, {what}"), r.line("P"), 0.0);
        has(&format!("F, {what}"), r.line("F"), 11.0);
    }
}

/// A box in the plane of the house whose side wall is on the house's verge
/// line (C66): the house's two gables are alike, and so are the sums of the
/// left and the right verges.
#[test]
fn a_box_to_the_gable_edge_turned_has_one_verge() {
    let (roof, drawn) = turned_and_drawn("dacad_cases", "C66_", 6.0);
    // Two sides 4.5 m deep in plan under 40 degrees.
    let verge = 9.0 / support::cos(40.0);
    for (what, r) in [("drawn", &drawn), ("turned by 6", &roof)] {
        has(&format!("OR, {what}"), r.line("OR"), verge);
        has(&format!("OL, {what}"), r.line("OL"), verge);
    }
}

/// A direction said along the house by a wall without length is the house's
/// when both are turned (C73): the editor turns it exactly while the walls'
/// corners are rounded, so the walls run up to a tenth of a milliradian off it.
#[test]
fn a_direction_said_along_the_frame_is_the_frames() {
    let job = fixture("dacad_cases", "C73_");
    let drawn = calc(&job);
    for deg in turns() {
        let roof = calc(&turned(&job, deg));
        for code in ["F", "K", "OL", "OR"] {
            assert!(drawn.line(code) > 1.0, "{code}");
            let what = format!("{code}, turned by {deg}");
            has(&what, roof.line(code), drawn.line(code));
        }
    }
}

/// A direction said a degree off the house is meant so and stays as it is
/// said: the wing's stub has two hips it has not along the house (12.4 m), and
/// turned they are as long but for the rounding (MODEL-012).
#[test]
fn a_direction_said_a_degree_off_stays_as_said() {
    let along = fixture("dacad_cases", "C73_");
    let mut askew = along.clone();
    for e in &mut askew.parts[0].edges {
        e.direction_rad = e.direction_rad.map(|d| d + 1f64.to_radians());
    }
    let drawn = calc(&askew);
    assert!(calc(&along).line("G") < SAME && drawn.line("G") > 12.0);
    for deg in turns() {
        let roof = calc(&turned(&askew, deg));
        for code in drawn.lines.keys().chain(roof.lines.keys()) {
            let (got, want) = (roof.line(code), drawn.line(code));
            assert!(
                (got - want).abs() < 5e-3,
                "{code}, turned by {deg}: {got} for {want}"
            );
        }
    }
}

/// `job` turned by `deg` one building after the other, each about its own
/// centre as the editor offers it, and every one after the first then moved
/// back so that the point `at`, which both share, is one again.
fn turned_one_by_one(job: &Project, deg: f64, at: Point2) -> Project {
    let mut out = job.clone();
    let mut went = Vec::new();
    for k in 0..out.parts.len() {
        let centre = part_centre(&out.parts[k]);
        let turn = PlanMap::Rotate { centre, deg };
        went.push(turn.apply(at));
        transform_part(&mut out, k, turn, 0);
    }
    for k in 1..out.parts.len() {
        let (dx, dy) = (went[0].x - went[k].x, went[0].y - went[k].y);
        transform_part(&mut out, k, PlanMap::Move { dx, dy }, 0);
    }
    out
}

/// A wall by its first corner and its pitch, degrees.
type Walls = [(f64, f64, f64)];

/// A house and a wing with their eaves at these heights and the same overhang.
fn house_and_wing(house: &Walls, wing: &Walls, eaves: [f64; 2], overhang: f64) -> Project {
    let part = |walls: &Walls, height: f64| {
        let edge = |&(x, y, pitch): &_| support::edge(x, y, pitch, height, overhang);
        support::project(walls.iter().map(edge).collect())
    };
    let mut job = part(house, eaves[0]);
    job.parts.extend(part(wing, eaves[1]).parts);
    job
}

/// A house and its wing turned one after the other, each about its own centre,
/// and put together again are stored as two drawings: the wing lies up to `2 r`
/// from its place at the house. They are one drawing on whole centimetres all
/// the same (MODEL-026), and the roof is the one as drawn in every turn: its
/// lines, its notices and its figures.
#[test]
fn a_house_and_its_wing_turned_one_after_the_other_keep_their_roof() {
    const G: f64 = support::G;
    let gabled = [
        (0.0, 0.0, 40.0),
        (10.0, 0.0, G),
        (10.0, 8.0, 40.0),
        (0.0, 8.0, G),
    ];
    let hipped = gabled.map(|(x, y, _)| (x, y, 40.0));
    let beside = |y: f64, to: f64| {
        [
            (10.0, y, 40.0),
            (14.0, y, G),
            (14.0, to, 40.0),
            (10.0, to, G),
        ]
    };
    let before = |x: f64, to: f64| [(x, -3.0, G), (to, -3.0, 40.0), (to, 0.0, G), (x, 0.0, 40.0)];
    let level = [3.0, 3.0];
    let at_the_gable = beside(1.0, 4.4);
    let cases = [
        ("at the gable", gabled, at_the_gable, level, 0.5),
        ("fronts in line", gabled, beside(0.0, 5.0), level, 0.5),
        ("no overhang", gabled, beside(0.0, 5.0), level, 0.0),
        ("as deep, lower", gabled, beside(0.0, 8.0), [3.0, 2.0], 0.5),
        ("to the ridge", gabled, beside(0.0, 4.0), level, 0.5),
        ("at the hip", hipped, beside(1.0, 5.0), level, 0.5),
        ("before the eave", gabled, before(3.0, 6.4), level, 0.5),
        ("lower eave", gabled, before(3.0, 6.4), [4.0, 3.0], 0.5),
        ("gables in line", gabled, before(0.0, 4.0), level, 0.5),
    ];
    for (name, house, wing, eaves, overhang) in cases {
        let job = house_and_wing(&house, &wing, eaves, overhang);
        let shared = if wing[0].1 < 0.0 { wing[3] } else { wing[0] };
        let at = Point2::new(shared.0, shared.1);
        let drawn = calc(&job);
        for deg in turns() {
            let roof = calc(&turned_one_by_one(&job, deg, at));
            let off = differs(&roof, &drawn, SAME);
            assert!(off.is_empty(), "{name}, turned by {deg}: {off:?}");
        }
    }
}

/// So has every fixture of two or three buildings without anything on its roof,
/// a box that ends exactly under the ridge (C63) and one on the verge line (C66)
/// among them: 137 and 17 of 899 turns had 2.00 m of shed top and 1.96 m of
/// verge more before the two were put on one lattice (MODEL-026).
#[test]
fn every_fixture_of_several_buildings_turned_one_by_one_keeps_its_roof() {
    let mut wrong = Vec::new();
    let mut names = Vec::new();
    for sub in ["dacad_cases", "multiroof"] {
        for (name, case) in fixtures_in(sub) {
            let job = project(&name, &case);
            let objects = job.chimneys.len() + job.windows.len() + job.roof_openings.len();
            if objects + job.dormers.len() > 0 || job.parts.len() < 2 {
                continue;
            }
            let drawn = calc(&job);
            let at = job.parts[1].edges[0].start;
            for deg in turns() {
                let off = differs(&calc(&turned_one_by_one(&job, deg, at)), &drawn, SAME);
                if !off.is_empty() {
                    wrong.push(format!("{name} at {deg}: {}", off.join("; ")));
                }
            }
            names.push(name);
        }
    }
    assert_eq!(names.len(), 30, "the fixtures looked at: {names:?}");
    let has = |n: &str| names.iter().any(|name| name.starts_with(n));
    assert!(has("C63_") && has("C66_"), "{names:?}");
    let first = wrong[..wrong.len().min(8)].join("\n");
    assert!(wrong.is_empty(), "{} roofs differ:\n{first}", wrong.len());
}

/// How a job is turned, moved and stored.
#[derive(Debug, Clone, Copy)]
struct Pose {
    deg: f64,
    centre: (f64, f64),
    by: (f64, f64),
    grid: f64,
}

/// `job` turned about a centre and moved in one, and stored to a grid once; every
/// direction that is said turned exactly.
fn posed(job: &Project, pose: Pose) -> Project {
    let (s, c) = pose.deg.to_radians().sin_cos();
    let on = |v: f64| (v / pose.grid).round() * pose.grid;
    let mut out = job.clone();
    for e in out.parts.iter_mut().flat_map(|p| p.edges.iter_mut()) {
        let (x, y) = (e.start.x - pose.centre.0, e.start.y - pose.centre.1);
        e.start = Point2::new(
            on(x * c - y * s + pose.centre.0 + pose.by.0),
            on(x * s + y * c + pose.centre.1 + pose.by.1),
        );
        let said = |d: f64| (d + pose.deg.to_radians()).rem_euclid(std::f64::consts::TAU);
        e.direction_rad = e.direction_rad.map(said);
    }
    out
}

/// The 68 fixtures that are walls alone.
fn walls_alone() -> Vec<(String, Project)> {
    let mut out = Vec::new();
    for sub in ["dacad_cases", "multiroof"] {
        for (name, case) in fixtures_in(sub) {
            let job = project(&name, &case);
            let objects = job.chimneys.len() + job.windows.len() + job.roof_openings.len();
            if objects + job.dormers.len() == 0 {
                out.push((name, job));
            }
        }
    }
    assert_eq!(out.len(), 68, "the fixtures looked at");
    out
}

/// Whether rounding left a building of the turned `job` an exact drawing, which
/// stays as it is stored (MODEL-026): no corner of it moves.
fn stays_as_stored(job: &Project) -> bool {
    job.parts.iter().any(|part| {
        let corners = part.edges.iter().map(|e| e.start);
        let ring = corners.map(|c| tectora_roof::V2::new(c.x, c.y)).collect();
        tectora_roof::straightened(&[ring]).is_none()
    })
}

/// What `roof`, that of `job`, has otherwise than the one as drawn. The walls of
/// an exact drawing are within a micrometre of what was drawn (MODEL-026), so
/// its corners lie `q` = 1.42 micrometres off at the most, and MODEL-012 says how
/// much of the figures that is: `q L / cos p` of the area, L the length of all
/// eave outlines, and `2 sqrt(2) q / cos p` of each line. Every other drawing is
/// given back whole: nothing but the last digits.
fn otherwise(job: &Project, roof: &Roof, drawn: &Roof) -> Vec<String> {
    let off = differs(roof, drawn, SAME);
    if off.is_empty() || !stays_as_stored(job) || said(roof) != said(drawn) {
        return off;
    }
    let q = SQRT_2 * 1e-6;
    let (mut round, mut steepest) = (0.0, 0.0);
    for part in &job.parts {
        let n = part.edges.len();
        for (k, e) in part.edges.iter().enumerate() {
            round += e.start.distance(part.edges[(k + 1) % n].start) + 2.0 * e.overhang;
            if !e.is_gable() {
                steepest = f64::max(steepest, e.pitch_deg);
            }
        }
    }
    let cos = support::cos(steepest);
    let lines = drawn.geos.iter().map(|g| g.lines.len()).sum::<usize>();
    let within = q / cos * f64::max(round, 2.0 * SQRT_2 * lines as f64);
    differs(roof, drawn, within)
}

/// The `wrong` roofs of `roofs`, one line each.
fn none_wrong(wrong: &[String], roofs: usize) {
    let first = wrong[..wrong.len().min(12)].join("\n");
    assert!(
        wrong.is_empty(),
        "{} of {roofs} roofs differ:\n{first}",
        wrong.len()
    );
}

/// A box in the plane of the house or at its verge, and a house with a
/// step, turned by thousandths of a degree about a point of the plan and stored
/// to the millimetre (MODEL-012). Read as drawn along the axes with a wall a
/// step aside they had 9.47 m (C46), 2.83 m (C55, C56) and 10.44 m (C63 to C65) of
/// lines more or less. Each building of C49 comes out exactly square, a part of
/// a step off the other (MODEL-026).
#[test]
fn a_box_turned_by_a_few_thousandths_of_a_degree_keeps_its_roof() {
    let (origin, beside) = ((0.0, 0.0), (3.3, -1.7));
    let mut wrong = Vec::new();
    let cases = [
        ("C46_", 0.018, beside),
        ("C49_", 0.027, origin),
        ("C49_", 0.027, beside),
        ("C55_", 0.003, origin),
        ("C56_", 0.003, origin),
        ("C60_", 0.003, origin),
        ("C63_", 0.003, origin),
        ("C64_", 0.003, origin),
        ("C65_", 0.003, origin),
        ("C66_", 0.003, beside),
    ];
    for (name, deg, centre) in cases {
        let drawn = fixture("dacad_cases", name);
        let job = posed(&drawn, hair(deg, centre));
        let off = otherwise(&job, &calc(&job), &calc(&drawn));
        if !off.is_empty() {
            wrong.push(format!(
                "{name} at {deg} about {centre:?}: {}",
                off.join("; ")
            ));
        }
    }
    none_wrong(&wrong, cases.len());
}

/// A turn by `deg` about `centre`, stored to the millimetre.
fn hair(deg: f64, centre: (f64, f64)) -> Pose {
    Pose {
        deg,
        centre,
        by: (0.0, 0.0),
        grid: 1e-3,
    }
}

/// Every fixture that is walls alone keeps its roof turned by a hair, too
/// (MODEL-012): by every thousandth of a degree up to 0.02 to either side of 0
/// about two points, and by some of them beside 45, 90, 180 and 270 degrees; with
/// `TECTORA_TURNED_TENTHS=1` up to 0.12 beside each. Where every corner is
/// rounded back to its place the job is the drawn one.
#[test]
fn every_fixture_turned_by_a_hair_keeps_its_roof() {
    let every = turns().len() > 89;
    let (mut wrong, mut roofs) = (Vec::new(), 0);
    for (name, job) in walls_alone() {
        let drawn = calc(&job);
        for (axis, centre) in [
            (0.0, (0.0, 0.0)),
            (0.0, (3.3, -1.7)),
            (45.0, (3.3, -1.7)),
            (90.0, (3.3, -1.7)),
            (180.0, (3.3, -1.7)),
            (270.0, (3.3, -1.7)),
        ] {
            let hairs: Vec<i32> = match (every, axis > 0.0) {
                (true, _) => (1..=120).collect(),
                (_, true) => vec![3, 18],
                _ => (1..=20).collect(),
            };
            for thousandths in hairs.iter().flat_map(|k| [-k, *k]) {
                let deg = axis + f64::from(thousandths) * 1e-3;
                let turned = posed(&job, hair(deg, centre));
                roofs += 1;
                let off = otherwise(&turned, &calc(&turned), &drawn);
                if !off.is_empty() {
                    wrong.push(format!("{name} at {deg:.3}: {}", off.join("; ")));
                }
            }
        }
    }
    none_wrong(&wrong, roofs);
}

/// The angles the review of 2026-12-29 turned by: general ones, some beside 45
/// and 90 degrees, and those of right triangles in whole numbers.
fn reviewed() -> [f64; 17] {
    let of = |a: f64, b: f64| a.atan2(b).to_degrees();
    [
        0.3,
        7.7,
        29.9,
        44.95,
        45.0,
        45.05,
        60.0,
        89.7,
        133.7,
        200.3,
        311.1,
        of(3.0, 4.0),
        of(7.0, 24.0),
        of(5.0, 12.0),
        of(20.0, 21.0),
        of(1.0, 2.0),
        of(1.0, 10.0),
    ]
}

/// The fixture `name` turned by each of [`reviewed`] and stored to the millimetre
/// 3 and 10 km from the origin, at the 100 km a job may reach and at the
/// 1000 km of `MAX_COORD` has the roof it has as drawn: calculated, with its line
/// codes and notices but the one about the distance, and every figure to 1e-6
/// of its value, 1e-6 below one unit (MODEL-012).
fn holds_in_the_whole_range(name: &str) {
    /// As far out as a job is taken, less the size of the house, metres.
    const LIMIT: f64 = 1e5 - 100.0;
    let job = fixture("dacad_cases", name);
    let drawn = calc(&job);
    let near = |r: &Roof| {
        let (errors, mut notices) = said(r);
        for kinds in &mut notices {
            kinds.retain(|k| *k != WarningKind::FarFromOrigin);
        }
        (errors, notices)
    };
    let (mut wrong, mut roofs) = (Vec::new(), 0);
    for by in [3e3, 1e4, LIMIT, tectora_core::model::MAX_COORD - 100.0] {
        for (deg, side) in reviewed()
            .into_iter()
            .flat_map(|deg| [(deg, 1.0), (deg, -1.0)])
        {
            let pose = Pose {
                deg,
                centre: (3.3, -1.7),
                by: (side * by, -side * by),
                grid: 1e-3,
            };
            let far = posed(&job, pose);
            assert!(far.check_limits().is_ok() || by > LIMIT, "{by} m out");
            let roof = calc(&far);
            roofs += 1;
            let (got, want) = (near(&roof), near(&drawn));
            if got != want {
                wrong.push(format!("{name} {} m out at {deg:.2}: {got:?}", side * by));
                continue;
            }
            let codes = roof.lines.keys().chain(drawn.lines.keys());
            let mut figures = vec![("area", roof.area, drawn.area)];
            figures.extend(codes.map(|c| (c.as_str(), roof.line(c), drawn.line(c))));
            for (what, got, want) in figures {
                if (got - want).abs() > 1e-6 * f64::max(want, 1.0) {
                    let at = format!("{} m out at {deg:.2}", side * by);
                    wrong.push(format!("{name} {at}: {what} {got:.7} for {want:.7}"));
                }
            }
        }
    }
    none_wrong(&wrong, roofs);
}

/// C59, a cross gable from two walls without length that say their directions:
/// refused from 3 km on in some turns and from 10 km on in most, though it is
/// calculated unturned at any distance.
#[test]
fn a_cross_gable_from_points_keeps_its_roof_however_far_out() {
    holds_in_the_whole_range("C59_");
}

/// The other fixtures with a direction that is said: C43, C72 and C73.
#[test]
fn directions_that_are_said_keep_their_roof_however_far_out() {
    for name in ["C43_", "C72_", "C73_"] {
        holds_in_the_whole_range(name);
    }
}

/// Stored to half a millimetre and to a tenth of one the fixtures come back whole
/// as well, but for two drawings (MODEL-012): the pyramid of 8 by 8 m (C06),
/// stored to a tenth and turned by atan(1 / 10) and by 37 degrees, is exactly square as
/// stored and stays so (MODEL-026). Its sides are half a micrometre off, its
/// area up to 1.3e-5 m2 of 90.51 and its eaves up to 2.3e-6 m of 32.
#[test]
fn every_fixture_stored_finer_than_a_millimetre_keeps_its_roof() {
    let (mut wrong, mut exact, mut roofs) = (Vec::new(), Vec::new(), 0);
    for (name, job) in walls_alone() {
        let drawn = calc(&job);
        for grid in [5e-4, 1e-4] {
            for deg in reviewed().into_iter().chain([37.0]) {
                let turn = hair(deg, (3.3, -1.7));
                let turned = posed(&job, Pose { grid, ..turn });
                let roof = calc(&turned);
                roofs += 1;
                let off = differs(&roof, &drawn, SAME);
                if off.is_empty() {
                    continue;
                }
                let what = format!("{name} to {grid} at {deg:.2}");
                if !stays_as_stored(&turned) || said(&roof) != said(&drawn) {
                    wrong.push(format!("{what}: {}", off.join("; ")));
                    continue;
                }
                let area = (roof.area - drawn.area).abs();
                assert!(area < 1.3e-5, "{what}: {area} m2 off");
                for code in drawn.lines.keys().chain(roof.lines.keys()) {
                    let off = (roof.line(code) - drawn.line(code)).abs();
                    assert!(off < 2.3e-6, "{what}: {code} {off} m off");
                }
                exact.push(format!("{} {grid} {deg:.2}", &name[..3]));
            }
        }
    }
    none_wrong(&wrong, roofs);
    let pyramid = ["5.71", "37.00"].map(|deg| format!("C06 0.0001 {deg}"));
    assert_eq!(exact, pyramid, "exact as stored");
}
