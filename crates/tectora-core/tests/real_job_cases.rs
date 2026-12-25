//! Roofs built from real technical drawings that a roofer could not finish
//! in Tectora, kept as a whole so the job keeps calculating.
//!
//! Vacková job (2026-11-29, drawings of a family house: roof framing plan,
//! roof plan, sections A-A and B-B): a 40° house with a lower east wing set
//! 0.89 m north at the house's gable, four 20° shed dormers (one with its
//! cheek on the wing's wall) and a 26° lean-to garage against the north
//! wall. Two things stopped it: the dormers beside the wing were refused
//! (`edit::probe` read the roof 132 km high on the house's north face) and
//! the garage drawn at the default height with its eave wall lowered left
//! its gables above the eave, where the core leaves the faces open.

mod support;

use support::generate_project;
use tectora_core::check::WarningKind;
use tectora_core::edit::dormers::{self, DormerKind};
use tectora_core::edit::plain_edge;
use tectora_core::geom::Point2;
use tectora_core::roof::RoofGeometry;
use tectora_core::{Chimney, Project, RoofPart, RoofWindow};

fn edge(x: f64, y: f64, pitch: f64, eave: f64, overhang: f64) -> tectora_core::EdgeDef {
    plain_edge(Point2::new(x, y), pitch, eave, overhang)
}

/// The house and its east wing, as two buildings.
fn house_and_wing() -> Project {
    let mut p = Project::new("Vackova");
    p.parts.push(RoofPart::new(
        "House",
        vec![
            edge(0.0, 0.0, 40.0, 3.41, 0.75),
            edge(11.0, 0.0, 90.0, 3.41, 0.0),
            edge(11.0, 10.5, 40.0, 3.41, 0.75),
            edge(0.0, 10.5, 90.0, 3.41, 0.5),
        ],
    ));
    p.parts.push(RoofPart::new(
        "Wing",
        vec![
            edge(11.0, 0.89, 40.0, 2.66, 0.75),
            edge(15.5, 0.89, 90.0, 2.66, 0.5),
            edge(15.5, 11.39, 40.0, 2.66, 0.75),
            edge(11.0, 11.39, 90.0, 2.66, 0.0),
        ],
    ));
    p
}

/// The 26° lean-to garage on the house's north wall, its gables at
/// `gable_eave` (the eave wall at 2.52 m).
fn garage(gable_eave: f64) -> RoofPart {
    RoofPart::new(
        "Garage",
        vec![
            edge(0.0, 10.5, 90.0, gable_eave, 0.0),
            edge(8.3, 10.5, 90.0, gable_eave, 0.25),
            edge(8.3, 13.83, 26.0, 2.52, 0.42),
            edge(0.0, 13.83, 90.0, gable_eave, 0.5),
        ],
    )
}

fn only_garage(gable_eave: f64) -> Project {
    let mut p = Project::new("Garage");
    p.parts.push(garage(gable_eave));
    p
}

fn area(g: &RoofGeometry) -> f64 {
    g.faces.iter().map(|f| f.area).sum()
}

fn kinds(g: &RoofGeometry) -> Vec<WarningKind> {
    g.warnings.iter().map(|w| w.kind).collect()
}

/// The garage's one plane by hand: 8.3 m and the gables' overhangs of 0.5
/// and 0.25 m long, 3.33 m and the eave's overhang of 0.42 m deep, at 26°.
fn garage_area() -> f64 {
    9.05 * 3.75 / 26f64.to_radians().cos()
}

fn assert_near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() < tol, "{what}: {a} vs {b}");
}

#[test]
fn a_lean_to_with_its_gables_above_the_eave_is_calculated_at_the_eave() {
    let want = generate_project(&only_garage(2.52));
    assert!(want[0].error.is_none());
    assert!(kinds(&want[0]).is_empty(), "{:?}", kinds(&want[0]));
    for gable_eave in [2.6, 3.0, 5.0] {
        let got = generate_project(&only_garage(gable_eave));
        assert!(got[0].error.is_none(), "{gable_eave}: {:?}", got[0].error);
        assert_near(
            area(&got[0]),
            area(&want[0]),
            1e-6,
            &format!("{gable_eave}"),
        );
        assert_near(area(&got[0]), garage_area(), 0.01, "by hand");
        assert!(kinds(&got[0]).is_empty(), "{:?}", kinds(&got[0]));
    }
}

#[test]
fn a_lean_to_with_high_gables_against_the_house_calculates_joined() {
    let joined = |gable_eave: f64| {
        let mut p = house_and_wing();
        p.parts.push(garage(gable_eave));
        generate_project(&p)
    };
    let want = joined(2.52);
    let got = joined(3.0);
    for (k, (a, b)) in want.iter().zip(&got).enumerate() {
        assert!(b.error.is_none(), "part {k}: {:?}", b.error);
        assert_near(area(b), area(a), 1e-6, &format!("part {k}"));
    }
    // By hand (40°, eaves at the overhang's edge): the house's two planes of
    // 11.5 x 6 m less the 8.3 x 0.75 m of eave the garage takes, the wing's
    // two of 5 x 6 m.
    let c = 40f64.to_radians().cos();
    assert_near(
        area(&got[0]),
        (2.0 * 11.5 * 6.0 - 8.3 * 0.75) / c,
        0.01,
        "house",
    );
    assert_near(area(&got[1]), 2.0 * 5.0 * 6.0 / c, 0.01, "wing");
    assert_near(area(&got[2]), garage_area(), 0.01, "garage");
    assert!(kinds(&got[2]).is_empty(), "{:?}", kinds(&got[2]));
    assert!(kinds(&got[0]).is_empty(), "{:?}", kinds(&got[0]));
    assert!(kinds(&got[1]).is_empty(), "{:?}", kinds(&got[1]));
}

/// A building whose roof closes keeps its gables as drawn, however high
/// (a gable wall standing above a lower roof is a real wall, DACAD case
/// KRUPA006).
#[test]
fn a_roof_that_closes_keeps_its_high_gables() {
    let mut p = Project::new("Gable");
    p.parts.push(RoofPart::new(
        "A",
        vec![
            edge(0.0, 0.0, 40.0, 3.0, 0.5),
            edge(10.0, 0.0, 90.0, 6.0, 0.5),
            edge(10.0, 8.0, 40.0, 5.0, 0.5),
            edge(0.0, 8.0, 90.0, 6.0, 0.5),
        ],
    ));
    let g = generate_project(&p);
    assert!(g[0].error.is_none());
    assert!(kinds(&g[0]).is_empty(), "{:?}", kinds(&g[0]));
}

/// The whole roof from the drawings: house, wing, garage drawn at the
/// default 3 m and lowered at its eave, four shed dormers, the chimney and
/// two roof windows.
#[test]
fn the_vackova_roof_calculates_with_every_object() {
    let mut p = house_and_wing();
    let geos = dormers::host_roof(&p);
    for (x, y, angle) in [
        (2.25, 0.0, 0.0),
        (7.5, 0.0, 0.0),
        (5.75, 10.5, std::f64::consts::PI),
        (11.0, 10.5, std::f64::consts::PI),
    ] {
        let mut d = dormers::default_params(DormerKind::Shed, Point2::new(x, y), angle, 5.71);
        d.width = 3.5;
        d.front_pitch_deg = 20.0;
        d.overhang = 0.45;
        let host = dormers::host_slope_in(&geos, &d).expect("on the roof");
        assert!(dormers::check_params(&d, Some(host)).is_ok(), "{x} {y}");
        p.dormers.push(dormers::build_dormer(&d));
    }
    p.parts.push(garage(3.0));
    p.chimneys.push(Chimney {
        corners: vec![
            Point2::new(4.86, 5.17),
            Point2::new(5.31, 5.17),
            Point2::new(5.31, 5.77),
            Point2::new(4.86, 5.77),
        ],
        height: 9.24,
    });
    for (x, y) in [(7.0, 10.0), (6.23, 0.5)] {
        p.windows.push(RoofWindow {
            x,
            y,
            width: 0.74,
            height: 1.18,
        });
    }
    let g = generate_project(&p);
    for (k, geo) in g.iter().enumerate() {
        assert!(geo.error.is_none(), "part {k}: {:?}", geo.error);
        assert!(!geo.faces.is_empty(), "part {k}");
    }
    let total: f64 = g.iter().map(area).sum();
    // 279.794 m² with every object; without the four dormers it is
    // 286.006 m², so the range alone could not tell (review 2026-11-30
    // TEST-002 of PR #62).
    assert_near(total, vackova_by_hand(), 0.001, "total");
    assert!(
        g.iter().flat_map(|geo| &geo.warnings).all(|w| !matches!(
            w.kind,
            WarningKind::DormerOffRoof | WarningKind::DormerNotCalculated
        )),
        "a dormer left out"
    );
    let dormer_faces = g
        .iter()
        .flat_map(|geo| &geo.faces)
        .filter(|f| f.edge == usize::MAX)
        .count();
    assert!(dormer_faces >= 4, "{dormer_faces} dormer faces");
}

/// The whole roof of the Vacková job by hand, m².
fn vackova_by_hand() -> f64 {
    let (t40, c40) = (40f64.to_radians().tan(), 40f64.to_radians().cos());
    let (t20, c20) = (20f64.to_radians().tan(), 20f64.to_radians().cos());
    let house = (2.0 * 11.5 * 6.0 - 8.3 * 0.75) / c40;
    let wing = 2.0 * 5.0 * 6.0 / c40;
    // A dormer's plane starts 0.45 m before the wall at 5.71 m and meets
    // the house's plane (3.41 m at 0.75 m before the wall) at `y` behind
    // it. The house loses the plan from the wall to `y`.
    let y = (5.71 + 0.45 * t20 - 3.41 - 0.75 * t40) / (t40 - t20);
    let dormer = 3.5 * (y + 0.45) / c20 - 3.5 * y / c40;
    // The chimney's hole stands on one slope each side of the ridge; the
    // windows deduct their own size.
    let cuts = 0.45 * 0.6 / c40 + 2.0 * 0.74 * 1.18;
    house + wing + garage_area() + 4.0 * dormer - cuts
}

/// A dormer the core gives no roof: its front wall runs along y at `x` from
/// 6.0 to 8.9 m and its two side planes fall towards each other instead of
/// away, so they never close over it. Its front meets the front of the good dormer at (12, 9).
fn inside_out_dormer(x: f64) -> tectora_core::model::Dormer {
    let wall = |y: f64, pitch: f64, direction_rad| tectora_core::EdgeDef {
        direction_rad,
        ..edge(x, y, pitch, 4.0, 0.0)
    };
    tectora_core::model::Dormer {
        edges: vec![
            wall(6.0, 45.0, Some(std::f64::consts::PI)),
            wall(6.0, 90.0, None),
            wall(8.9, 45.0, Some(0.0)),
        ],
        end: Point2::new(x, 8.9),
        host_wall: None,
    }
}

/// An L house (gables at both wing ends) with a shed dormer at each of
/// `starts`; the one at the inner corner, (9.5, 9), is one the core gives no
/// roof ([`inside_out_dormer`]).
fn l_house_with_dormers(starts: &[(f64, f64, f64)]) -> Project {
    let gable = |x: f64, y: f64| edge(x, y, 90.0, 3.2, 0.5);
    let eave = |x: f64, y: f64| edge(x, y, 40.0, 3.2, 0.5);
    let mut p = Project::new("L");
    p.parts.push(RoofPart::new(
        "L",
        vec![
            eave(0.0, 0.0),
            gable(16.0, 0.0),
            eave(16.0, 9.0),
            eave(9.0, 9.0),
            gable(9.0, 17.0),
            eave(0.0, 17.0),
        ],
    ));
    for &(x, y, angle) in starts {
        if (x, y) == (9.5, 9.0) {
            p.dormers.push(inside_out_dormer(x));
            continue;
        }
        // The dormer's eave at 4.0 m: there the dormer at (12, 9) is
        // calculated (at 3.2 m it was left out, so the tests kept no dormer;
        // review 2026-11-30 of PR #62).
        let mut d = dormers::default_params(DormerKind::Shed, Point2::new(x, y), angle, 4.0);
        d.width = 3.0;
        d.front_pitch_deg = 15.0;
        p.dormers.push(dormers::build_dormer(&d));
    }
    p
}

/// A dormer that stops the roof calculation on its own is left out with a
/// warning; the roof and the other dormers are calculated (catalogue of
/// invented drawings, 2026-11-29).
#[test]
fn a_dormer_that_stops_the_roof_is_left_out_with_a_warning() {
    let pi = std::f64::consts::PI;
    let good = (12.0, 9.0, pi);
    let bad = (9.5, 9.0, pi);
    let want = generate_project(&l_house_with_dormers(&[good]));
    assert!(want[0].error.is_none(), "{:?}", want[0].error);
    assert!(
        !kinds(&want[0]).contains(&WarningKind::DormerNotCalculated),
        "the good dormer is calculated: {:?}",
        kinds(&want[0])
    );
    let bare = generate_project(&l_house_with_dormers(&[]));
    assert!(
        (area(&want[0]) - area(&bare[0])).abs() > 0.1,
        "the good dormer changes the roof"
    );
    let got = generate_project(&l_house_with_dormers(&[bad, good]));
    assert!(got[0].error.is_none(), "{:?}", got[0].error);
    assert_near(area(&got[0]), area(&want[0]), 1e-6, "area");
    let w = got[0]
        .warnings
        .iter()
        .find(|w| w.kind == WarningKind::DormerNotCalculated)
        .unwrap_or_else(|| panic!("{:?}", kinds(&got[0])));
    assert_eq!(w.dormer, Some(0));
    assert!(!w.kind.is_notice());
}

/// A lean-to garage drawn with high gables and a dormer that stops the
/// roof on its own: both departures apply together (generated catalogue,
/// 2026-11-29).
#[test]
fn a_dormer_left_out_on_a_job_with_high_gables_still_calculates() {
    let pi = std::f64::consts::PI;
    let mut p = l_house_with_dormers(&[(9.5, 9.0, pi)]);
    p.parts.push(RoofPart::new(
        "Garage",
        vec![
            edge(6.0, 0.0, 90.0, 3.0, 0.0),
            edge(2.0, 0.0, 90.0, 3.0, 0.3),
            edge(2.0, -4.0, 12.0, 2.5, 0.4),
            edge(6.0, -4.0, 90.0, 3.0, 0.3),
        ],
    ));
    let g = generate_project(&p);
    for (k, geo) in g.iter().enumerate() {
        assert!(geo.error.is_none(), "part {k}: {:?}", geo.error);
    }
    assert!(kinds(&g[1]).is_empty(), "{:?}", kinds(&g[1]));
    let left: Vec<Option<usize>> = (g.iter().flat_map(|geo| &geo.warnings))
        .filter(|w| w.kind == WarningKind::DormerNotCalculated)
        .map(|w| w.dormer)
        .collect();
    assert_eq!(left, [Some(0)]);
}

/// A clad gable keeps its height: the cladding is counted above it, so
/// lowering it would add area (verification of PR #62, D1).
#[test]
fn a_clad_gable_above_the_eave_is_not_lowered() {
    let mut p = only_garage(4.4);
    p.parts[0].edges[1].clad = true;
    let g = generate_project(&p);
    // The gable's eave at 4.4 m is above the roof's highest point over
    // it (2.52 + 3.75 tan 26° = 4.349 m): nothing of it is clad roof
    // (MODEL-022), and the plane is the whole roof.
    assert!(g[0].error.is_none(), "{:?}", g[0].error);
    assert_near(area(&g[0]), garage_area(), 1e-6, "plane");
    assert_near(g[0].clad_area, 0.0, 1e-9, "cladding");
    assert!(kinds(&g[0]).is_empty(), "{:?}", kinds(&g[0]));
}

/// A dormer left out of the result overlaps nothing (verification of
/// PR #62, D3).
#[test]
fn a_dormer_left_out_is_not_counted_as_overlapping() {
    let pi = std::f64::consts::PI;
    let g = generate_project(&l_house_with_dormers(&[(12.0, 9.0, pi), (9.5, 9.0, pi)]));
    let all: Vec<WarningKind> = g.iter().flat_map(kinds).collect();
    assert!(all.contains(&WarningKind::DormerNotCalculated), "{all:?}");
    assert!(!all.contains(&WarningKind::ObjectsOverlap), "{all:?}");
}

/// An all-gable box far away whose roof the standard calculation stops on.
fn failing_box() -> RoofPart {
    RoofPart::new(
        "Box",
        vec![
            edge(30.0, 0.0, 90.0, 3.0, 0.0),
            edge(36.0, 0.0, 90.0, 3.0, 0.0),
            edge(36.0, 5.0, 90.0, 3.0, 0.0),
            edge(30.0, 5.0, 90.0, 3.0, 0.0),
        ],
    )
}

/// A building that fails elsewhere in the job does not take the lowered
/// gables or the left-out dormer from the buildings that calculate alone
/// (review 2026-11-30 of PR #62, MATH-001).
#[test]
fn a_failing_building_elsewhere_keeps_the_others_fallbacks() {
    let pi = std::f64::consts::PI;
    let mut p = l_house_with_dormers(&[(9.5, 9.0, pi), (12.0, 9.0, pi)]);
    p.parts.push(failing_box());
    let alone = generate_project(&l_house_with_dormers(&[(9.5, 9.0, pi), (12.0, 9.0, pi)]));
    let g = generate_project(&p);
    assert!(g[0].error.is_none(), "{:?}", g[0].error);
    assert_near(area(&g[0]), area(&alone[0]), 1e-6, "L house area");
    let left: Vec<Option<usize>> = (g[0].warnings.iter())
        .filter(|w| w.kind == WarningKind::DormerNotCalculated)
        .map(|w| w.dormer)
        .collect();
    assert_eq!(left, [Some(0)]);

    let mut p = only_garage(4.4);
    p.parts.push(failing_box());
    let g = generate_project(&p);
    assert!(g[0].error.is_none(), "{:?}", g[0].error);
    assert!(kinds(&g[0]).is_empty(), "{:?}", kinds(&g[0]));
}

/// A building whose lowered gables still give no sound roof is skipped,
/// not every building of the job (review 2026-11-30 of PR #62, ERR-001).
#[test]
fn one_lean_to_that_cannot_be_lowered_keeps_the_others_lowered() {
    let mut p = Project::new("Two");
    p.parts.push(RoofPart::new(
        "Garage",
        vec![
            edge(6.0, 0.0, 90.0, 3.0, 0.0),
            edge(2.0, 0.0, 90.0, 3.0, 0.3),
            edge(2.0, -4.0, 12.0, 2.5, 0.4),
            edge(6.0, -4.0, 90.0, 3.0, 0.3),
        ],
    ));
    p.parts.push(RoofPart::new(
        "Steep",
        vec![
            edge(56.0, 0.0, 90.0, 3.0, 0.0),
            edge(52.0, 0.0, 90.0, 3.0, 0.3),
            edge(52.0, -4.0, 89.0, 2.5, 0.4),
            edge(56.0, -4.0, 90.0, 3.0, 0.3),
        ],
    ));
    let g = generate_project(&p);
    assert!(g[0].error.is_none(), "{:?}", g[0].error);
    assert!(kinds(&g[0]).is_empty(), "{:?}", kinds(&g[0]));
}

/// The gable roof of `a_roof_that_closes_keeps_its_high_gables` (gables at
/// 6 m over eaves at 3 and 5 m, DACAD case KRUPA006), moved by `dx`.
fn closing_with_high_gables(dx: f64) -> RoofPart {
    RoofPart::new(
        "A",
        vec![
            edge(dx, 0.0, 40.0, 3.0, 0.5),
            edge(dx + 10.0, 0.0, 90.0, 6.0, 0.5),
            edge(dx + 10.0, 8.0, 40.0, 5.0, 0.5),
            edge(dx, 8.0, 90.0, 6.0, 0.5),
        ],
    )
}

/// Audit r22 TEST-2102 P01: where another building's high gables are
/// lowered, a building whose own roof closes keeps its high gables (only
/// a building that does not close alone is changed).
#[test]
fn a_closing_building_keeps_its_high_gables_when_another_is_lowered() {
    let mut p = only_garage(4.4);
    p.parts.push(closing_with_high_gables(30.0));
    let g = generate_project(&p);
    for (k, geo) in g.iter().enumerate() {
        assert!(geo.error.is_none(), "part {k}: {:?}", geo.error);
    }
    assert!(kinds(&g[0]).is_empty(), "{:?}", kinds(&g[0]));
    assert!(kinds(&g[1]).is_empty(), "{:?}", kinds(&g[1]));
    // Its roof is the one it has alone, as drawn.
    let mut alone = Project::new("A");
    alone.parts.push(closing_with_high_gables(30.0));
    assert_near(
        area(&g[1]),
        area(&generate_project(&alone)[0]),
        // The core works in f32: the same roof in another job differs in
        // the fourth decimal.
        0.01,
        "A's area",
    );
}

/// Audit r22 TEST-2102 P03: the warnings of the calculation without the
/// left-out dormer name the job's own dormer numbers: dormer 0 stops the
/// roof, dormer 1 lies off the roof and is named 1, not 0.
#[test]
fn warnings_name_the_jobs_own_dormer_numbers_after_one_is_left_out() {
    let pi = std::f64::consts::PI;
    let g = generate_project(&l_house_with_dormers(&[
        (9.5, 9.0, pi),
        (40.0, 40.0, 0.0),
        (12.0, 9.0, pi),
    ]));
    assert!(g[0].error.is_none(), "{:?}", g[0].error);
    let named = |kind: WarningKind| -> Vec<Option<usize>> {
        (g[0].warnings.iter())
            .filter(|w| w.kind == kind)
            .map(|w| w.dormer)
            .collect()
    };
    assert_eq!(named(WarningKind::DormerNotCalculated), [Some(0)]);
    assert_eq!(named(WarningKind::DormerOffRoof), [Some(1)]);
}

/// Audit r22 TEST-2102 P05: the dormer left out is named on the building
/// nearest to it, here the second one.
#[test]
fn a_dormer_left_out_is_named_on_the_nearest_building() {
    let pi = std::f64::consts::PI;
    let l = l_house_with_dormers(&[(9.5, 9.0, pi)]);
    let mut p = Project::new("Two");
    p.parts.push(RoofPart::new(
        "Box",
        vec![
            edge(-40.0, 0.0, 40.0, 3.0, 0.5),
            edge(-30.0, 0.0, 40.0, 3.0, 0.5),
            edge(-30.0, 8.0, 40.0, 3.0, 0.5),
            edge(-40.0, 8.0, 40.0, 3.0, 0.5),
        ],
    ));
    p.parts.extend(l.parts);
    p.dormers = l.dormers;
    let g = generate_project(&p);
    for (k, geo) in g.iter().enumerate() {
        assert!(geo.error.is_none(), "part {k}: {:?}", geo.error);
    }
    assert!(
        !kinds(&g[0]).contains(&WarningKind::DormerNotCalculated),
        "{:?}",
        kinds(&g[0])
    );
    assert!(
        kinds(&g[1]).contains(&WarningKind::DormerNotCalculated),
        "{:?}",
        kinds(&g[1])
    );
}

/// Audit r23 TEST-2201: the round-22 job of about 1900 walls (15 round
/// buildings of 128 walls and the L house with a dormer at its inner corner
/// that has no roof) keeps every roof and names that one dormer.
#[test]
fn a_job_of_1900_walls_leaves_out_its_one_bad_dormer() {
    let pi = std::f64::consts::PI;
    let mut p = l_house_with_dormers(&[(9.5, 9.0, pi)]);
    for k in 0..15 {
        let c = Point2::new(60.0 + (k % 5) as f64 * 40.0, (k / 5) as f64 * 40.0);
        let walls = (0..128)
            .map(|i| {
                let a = f64::from(i) * std::f64::consts::TAU / 128.0;
                let mm = |v: f64| (v * 1000.0).round() / 1000.0;
                edge(
                    mm(c.x + 6.0 * a.cos()),
                    mm(c.y + 6.0 * a.sin()),
                    35.0,
                    3.0,
                    0.3,
                )
            })
            .collect();
        p.parts.push(RoofPart::new(format!("R{k}"), walls));
    }
    let walls: usize = p.parts.iter().map(|q| q.edges.len()).sum();
    assert_eq!(walls, 1926);
    let g = generate_project(&p);
    assert!(g[0].error.is_none(), "{:?}", g[0].error);
    assert!(kinds(&g[0]).contains(&WarningKind::DormerNotCalculated));
}

/// The L house of [`l_house_with_dormers`] with the stopping dormer and a
/// good one, and `n` boxes of 8 x 6 m standing clear of it and of each
/// other (audit r23 TEST-2201).
fn l_house_and_boxes(n: usize) -> Project {
    let pi = std::f64::consts::PI;
    let mut p = l_house_with_dormers(&[(9.5, 9.0, pi), (12.0, 9.0, pi)]);
    for k in 0..n {
        let (x0, y0) = (40.0 + (k % 20) as f64 * 20.0, (k / 20) as f64 * 20.0);
        let e = |x: f64, y: f64| edge(x0 + x, y0 + y, 35.0, 3.0, 0.3);
        p.parts.push(RoofPart::new(
            format!("B{k}"),
            vec![e(0.0, 0.0), e(8.0, 0.0), e(8.0, 6.0), e(0.0, 6.0)],
        ));
    }
    p
}

/// Audit r23 TEST-2201 (mutant B3): a job of about
/// 700 walls still leaves out the one dormer that stops it, so the
/// departure is not silently lost for a big job.
#[test]
fn a_big_job_still_leaves_out_its_one_bad_dormer() {
    let p = l_house_and_boxes(170);
    let walls: usize = p.parts.iter().map(|q| q.edges.len()).sum();
    assert!(walls > 680, "{walls}");
    let g = generate_project(&p);
    assert!(g[0].error.is_none(), "{:?}", g[0].error);
    let w = g[0]
        .warnings
        .iter()
        .find(|w| w.kind == WarningKind::DormerNotCalculated);
    assert_eq!(w.and_then(|w| w.dormer), Some(0));
}

/// Audit r23 TEST-2201 / MATH-2201 (HUNT-2201): 40 L houses (240 walls),
/// the stopping dormer on house 0 and a good dormer on each of houses 1 to
/// 23. House 0 keeps its roof with the dormer left out, as it does with
/// fewer houses: unrelated buildings must not take its roof.
#[test]
fn unrelated_buildings_do_not_take_the_roof_of_a_house_with_a_bad_dormer() {
    let pi = std::f64::consts::PI;
    let one = l_house_with_dormers(&[]);
    let mut p = l_house_with_dormers(&[(9.5, 9.0, pi)]);
    for k in 1..40 {
        let dx = 30.0 * k as f64;
        let mut part = one.parts[0].clone();
        for e in &mut part.edges {
            e.start = Point2::new(e.start.x + dx, e.start.y);
        }
        part.name = format!("L{k}");
        p.parts.push(part);
        if k <= 23 {
            let mut d =
                dormers::default_params(DormerKind::Shed, Point2::new(12.0 + dx, 9.0), pi, 4.0);
            d.width = 3.0;
            d.front_pitch_deg = 15.0;
            p.dormers.push(dormers::build_dormer(&d));
        }
    }
    let g = generate_project(&p);
    assert!(
        g[0].error.is_none(),
        "house 0 lost its roof: {:?}",
        g[0].error
    );
    assert!(
        g[0].warnings
            .iter()
            .any(|w| w.kind == WarningKind::DormerNotCalculated && w.dormer == Some(0))
    );
    // No other building names the dormer, and every house has its roof.
    for (k, geo) in g.iter().enumerate().skip(1) {
        assert!(geo.error.is_none(), "house {k}: {:?}", geo.error);
        assert!(
            !geo.warnings.iter().any(|w| w.dormer == Some(0)),
            "house {k}: {:?}",
            kinds(geo)
        );
    }
}

/// Audit r24 MATH-2301 (math's `cap_24`): the L house with the dormer that
/// stops its roof (dormer 0) and a 90 x 10 m gable house "Long" 40 m away
/// carrying `n` small gable dormers that all calculate.
fn l_house_and_long_house(n: usize) -> Project {
    let pi = std::f64::consts::PI;
    let mut p = l_house_with_dormers(&[(9.5, 9.0, pi)]);
    let e = |x: f64, y: f64, pitch: f64| edge(x, y, pitch, 3.0, 0.5);
    p.parts.push(RoofPart::new(
        "Long",
        vec![
            e(0.0, -40.0, 40.0),
            e(90.0, -40.0, 90.0),
            e(90.0, -30.0, 40.0),
            e(0.0, -30.0, 90.0),
        ],
    ));
    for k in 0..n {
        p.dormers.push(gable_dormer(2.0 + 2.8 * k as f64, -40.0));
    }
    p
}

/// A 1.5 m gable dormer at `(x, y)` on an eave wall running along +x.
fn gable_dormer(x: f64, y: f64) -> tectora_core::model::Dormer {
    let mut d = dormers::default_params(DormerKind::Gable, Point2::new(x, y), 0.0, 4.43);
    d.width = 1.5;
    dormers::build_dormer(&d)
}

/// The dormers named by warnings of `kind` on `g`.
fn warned(g: &RoofGeometry, kind: WarningKind) -> Vec<Option<usize>> {
    g.warnings
        .iter()
        .filter(|w| w.kind == kind)
        .map(|w| w.dormer)
        .collect()
}

/// Audit r24 MATH-2301 / TEST-2306: with 25 dormers in the job (24 of them
/// on another building) the house still keeps its roof without its one bad
/// dormer, as with 24; no count of dormers takes it (owner decision 2: the
/// retry budget is the one bound).
#[test]
fn a_house_keeps_its_roof_with_25_dormers_on_another_building() {
    for n in [23, 24, 30] {
        let g = generate_project(&l_house_and_long_house(n));
        assert!(
            g[0].error.is_none(),
            "{n}: L lost its roof: {:?}",
            g[0].error
        );
        assert!(g[0].quantities().roof_area > 300.0, "{n}");
        assert_eq!(
            warned(&g[0], WarningKind::DormerNotCalculated),
            vec![Some(0)],
            "{n}: {:?}",
            kinds(&g[0])
        );
        assert!(g[1].error.is_none(), "{n}: {:?}", g[1].error);
        assert!(
            warned(&g[1], WarningKind::DormerOffRoof).is_empty(),
            "{n}: {:?}",
            g[1].warnings
        );
    }
}

/// Audit r24 MATH-2301 (math's `cap1L_24`): one L house with a 90 m arm,
/// the bad dormer at its inner corner and 24 good gable dormers along the
/// long eave keeps its roof and the 24 dormers.
#[test]
fn a_house_with_25_dormers_keeps_its_roof_without_its_one_bad_dormer() {
    let mut p = l_house_with_dormers(&[(9.5, 9.0, std::f64::consts::PI)]);
    p.parts[0].edges[1].start.x = 90.0;
    p.parts[0].edges[2].start.x = 90.0;
    for k in 0..24 {
        p.dormers.push(gable_dormer(2.0 + 2.8 * k as f64, 0.0));
    }
    let g = generate_project(&p);
    assert!(g[0].error.is_none(), "{:?}", g[0].error);
    assert!(g[0].quantities().roof_area > 1000.0);
    assert_eq!(
        warned(&g[0], WarningKind::DormerNotCalculated),
        vec![Some(0)],
        "{:?}",
        kinds(&g[0])
    );
    assert!(warned(&g[0], WarningKind::DormerOffRoof).is_empty());
}

/// Audit r24 MATH-2301 / TEST-2306: the house with the bad dormer keeps its
/// roof beside a house with 24 good ones, and the other house does not name
/// that dormer.
#[test]
fn a_house_keeps_its_roof_when_its_own_try_carries_only_its_own_dormers() {
    let p = l_house_and_long_house(24);
    let g = generate_project(&p);
    assert!(g[0].error.is_none(), "{:?} {:?}", g[0].error, kinds(&g[0]));
    assert_eq!(
        warned(&g[0], WarningKind::DormerNotCalculated),
        vec![Some(0)],
        "{:?}",
        kinds(&g[0])
    );
    assert!(g[1].error.is_none(), "{:?}", g[1].error);
    assert!(
        warned(&g[1], WarningKind::DormerOffRoof).is_empty(),
        "{:?}",
        g[1].warnings
    );
}

/// r25 TEST (mutant D3): a dormer's number on its building differs from
/// its number in the job. The bad dormer is the job's last (24), not its
/// first: the warning must name dormer 24, never dormer 0 (a good dormer on the other
/// house, which the plan would then mark as left out).
#[test]
fn r25_the_own_try_names_the_left_out_dormer_by_its_number_in_the_job() {
    let mut p = l_house_and_long_house(24);
    let bad = p.dormers.remove(0);
    p.dormers.push(bad);
    let n = p.dormers.len() - 1;
    let g = generate_project(&p);
    assert!(g[0].error.is_none(), "{:?} {:?}", g[0].error, kinds(&g[0]));
    assert_eq!(
        warned(&g[0], WarningKind::DormerNotCalculated),
        vec![Some(n)],
        "{:?}",
        g[0].warnings
    );
    assert!(
        warned(&g[1], WarningKind::DormerOffRoof).is_empty(),
        "{:?}",
        g[1].warnings
    );
}
