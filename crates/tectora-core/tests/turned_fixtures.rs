//! The jobs of `tests/fixtures` turned as the editor turns them, corners
//! stored to the millimetre (MODEL-012, MODEL-026): what was drawn on whole
//! centimetres has the roof it has as drawn, to the last digit.
//!
//! The oracle is the same job as drawn, whose figures the DACAD suite
//! compares with DACAD's. A turn changes nothing a roof is made of.

#[path = "support/fixture_jobs.rs"]
mod fixture_jobs;
mod support;

use std::collections::{BTreeMap, BTreeSet};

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
/// from its place at the house, and in one turn of five no one drawing on
/// whole centimetres lies within `r` of both (MODEL-026). The roof has the
/// lines and the notices it has as drawn in every turn all the same, and its
/// figures within the bounds of a rounded house (MODEL-012, `q = r`): the area
/// by `r L / cos p`, `L` the length of all eave outlines, and each line by
/// `2 sqrt(2) r / cos p`.
///
/// Not so where the wing ends exactly under the ridge inside the house or on its
/// verge line (C63, C66): MODEL-012 leaves that open.
#[test]
fn a_house_and_its_wing_turned_one_after_the_other_keep_their_roof() {
    const G: f64 = support::G;
    let r = 1e-3 * std::f64::consts::SQRT_2 / 2.0;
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
        let round = |walls: &Walls| {
            let (w, d) = (walls[1].0 - walls[0].0, walls[2].1 - walls[1].1);
            2.0 * (w + d) + 8.0 * overhang
        };
        let area = r * (round(&house) + round(&wing)) / support::cos(40.0);
        let mut count: BTreeMap<String, u32> = BTreeMap::new();
        for line in drawn.geos.iter().flat_map(|g| &g.lines) {
            *count.entry(line.dacad_code().to_string()).or_default() += 1;
        }
        let mut whole = 0;
        let turns = turns();
        for &deg in &turns {
            let what = format!("{name}, turned by {deg}");
            let roof = calc(&turned_one_by_one(&job, deg, at));
            assert_eq!(said(&roof), said(&drawn), "{what}");
            let codes = |r: &Roof| r.lines.keys().cloned().collect::<Vec<_>>();
            assert_eq!(codes(&roof), codes(&drawn), "{what}");
            let off = (roof.area - drawn.area).abs();
            assert!(
                off <= area + SAME,
                "{what}: area {off} m2 off, {area} may be"
            );
            for (code, n) in &count {
                let each = 2.0 * std::f64::consts::SQRT_2 * r / support::cos(40.0);
                let may = f64::from(*n) * each + SAME;
                let off = (roof.line(code) - drawn.line(code)).abs();
                assert!(off <= may, "{what}: {code} {off} m off, {may} may be");
            }
            whole += usize::from(differs(&roof, &drawn, SAME).is_empty());
        }
        let some = turns.len() * 2 / 3..turns.len();
        assert!(some.contains(&whole), "{name}: {whole} given back whole");
    }
}
