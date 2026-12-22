//! What a building and a dormer Tectora's own core refuses get (`DEP-006`):
//! the building the error `not_covered` with its reason and its walls, the
//! dormer a warning, every other roof as if they were not there, and
//! nothing from any other calculation. Every area is derived by hand.

mod support;

use support::*;
use tectora_core::calc::{Engine, generate_project_with, port_runs, wall_area_with};
use tectora_core::check::WarningKind;
use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
use tectora_core::geom::Point2;
use tectora_core::model::{Dormer, PitchBreak, RoofPart, RoofWindow};
use tectora_core::roof::{CalcErrorKind, NotCoveredReason as R, RoofGeometry};
use tectora_core::{EdgeDef, Project};

fn own(p: &Project) -> Vec<RoofGeometry> {
    generate_project_with(p, Engine::Own)
}

fn area(g: &RoofGeometry) -> f64 {
    g.faces.iter().map(|f| f.area).sum()
}

fn near(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() <= 1e-6, "{what}: {got}, by hand {want}");
}

/// A gable house `w` by 8 with its corner at `x`: eaves along x at 3 and
/// 40 degrees with overhang 0.5, gables without one. Its planes cover `w`
/// by 9 in plan.
fn house(x: f64, w: f64) -> RoofPart {
    RoofPart::new(
        "House",
        vec![
            edge(x, 0.0, 40.0, 3.0, 0.5),
            edge(x + w, 0.0, G, 3.0, 0.0),
            edge(x + w, 8.0, 40.0, 3.0, 0.5),
            edge(x, 8.0, G, 3.0, 0.0),
        ],
    )
}

fn house_area(w: f64) -> f64 {
    9.0 * w / cos(40.0)
}

fn job(parts: Vec<RoofPart>) -> Project {
    let mut p = Project::new("refusals");
    p.parts = parts;
    p
}

fn part(p: Project) -> RoofPart {
    p.parts.into_iter().next().unwrap()
}

/// Four upright gables: no wall carries a plane.
fn box_of_gables(x: f64) -> RoofPart {
    let corners = [(x, 0.0), (x + 6.0, 0.0), (x + 6.0, 6.0), (x, 6.0)];
    part(uniform(&corners, G, 3.0, 0.0))
}

/// Plate 1/9/2905 of `tectora-roof` (every wall 45 degrees at 6 over its
/// wall line): the definition leaves its overhangs undecided.
fn undecided_overhangs() -> RoofPart {
    let walls = [
        (0.0, 0.0, 0.5),
        (8.0, 0.0, 1.5),
        (8.0, 0.5, 1.5),
        (9.0, 0.5, 0.0),
        (9.0, 3.5, 1.5),
        (8.0, 3.5, 0.8),
        (8.0, 4.5, 0.0),
        (8.0, 6.0, 0.01),
        (0.0, 6.0, 0.0),
    ];
    let edges = walls.iter().map(|&(x, y, o)| edge(x, y, 45.0, 6.0 - o, o));
    RoofPart::new("A", edges.collect())
}

/// The house of `tectora-roof`'s
/// `a_courtyard_whose_roof_does_not_come_out_is_refused_by_name`: a yard of
/// 4 by 4 whose way out, 0.6 m wide, the overhangs close.
fn closed_courtyard() -> RoofPart {
    let pts = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 5.7),
        (8.0, 5.7),
        (8.0, 4.0),
        (4.0, 4.0),
        (4.0, 8.0),
        (8.0, 8.0),
        (8.0, 6.3),
        (12.0, 6.3),
        (12.0, 12.0),
        (0.0, 12.0),
    ];
    let mut p = part(uniform(&pts, 30.0, 3.0, 0.5));
    for i in [0, 1, 3] {
        p.edges[i].pitch_deg = G;
    }
    p
}

/// A hipped house of 10 by 10 whose wall `i` comes in 1 m under a plane of
/// 45 degrees and leans out 2 m again above it: past its eave line
/// (MODEL-023).
fn leaning_past(i: usize) -> RoofPart {
    let pts = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
    let mut p = part(uniform(&pts, 45.0, 3.0, 0.0));
    let at = |height, pitch_deg| PitchBreak { height, pitch_deg };
    p.edges[i].breaks = vec![at(4.0, 135.0), at(6.0, 45.0)];
    p
}

/// Each class of refusal on a building alone and beside a house 30 m
/// away: its error says `not_covered` and why, names the walls at fault
/// where they are known, and the house keeps its roof by hand.
#[test]
fn a_refused_building_carries_the_own_cores_reason() {
    for (name, b, reason, walls) in [
        ("gables", box_of_gables(0.0), R::NoRoofPlane, vec![]),
        ("overhangs", undecided_overhangs(), R::Overhang, vec![]),
        ("courtyard", closed_courtyard(), R::Courtyard, vec![]),
        ("leaning", leaning_past(2), R::Lean, vec![2]),
    ] {
        let alone = own(&job(vec![b.clone()]));
        let e = alone[0].error.as_ref().unwrap_or_else(|| panic!("{name}"));
        assert_eq!(e.kind, CalcErrorKind::NotCovered, "{name}: {e:?}");
        assert_eq!(e.reason, Some(reason), "{name}: {e:?}");
        assert_eq!(e.edges, walls, "{name}");
        assert!(e.parts.is_empty(), "{name}: one building needs no name");
        assert!(alone[0].faces.is_empty() && alone[0].lines.is_empty());
        let json = serde_json::to_value(e).unwrap();
        assert_eq!(json["kind"], "not_covered");
        assert!(json["reason"].is_string(), "{json}");

        let two = own(&job(vec![house(40.0, 10.0), b.clone()]));
        assert!(two[0].error.is_none(), "{name}: {:?}", two[0].error);
        near(area(&two[0]), house_area(10.0), name);
        let e = two[1].error.as_ref().unwrap_or_else(|| panic!("{name}"));
        assert_eq!((e.reason, &e.parts), (Some(reason), &vec![1]), "{name}");
        assert_eq!(e.edges, walls, "{name}");
    }
}

/// The walls at fault come in the user's numbering of a building drawn
/// clockwise: wall 2 of 4 listed the other way round is wall 1.
#[test]
fn the_leaning_wall_of_a_clockwise_building_is_named_as_the_user_numbers_it() {
    let ccw = leaning_past(2);
    let n = ccw.edges.len();
    let edges = (0..n).rev().map(|i| EdgeDef {
        start: ccw.edges[(i + 1) % n].start,
        ..ccw.edges[i].clone()
    });
    let cw = RoofPart::new("A", edges.collect());
    let geos = own(&job(vec![cw]));
    assert_eq!(geos[0].error.as_ref().unwrap().edges, [1]);
}

/// Buildings left out for one reason are named together, those of another
/// reason are not, and the house between them keeps its roof.
#[test]
fn an_error_names_the_buildings_left_out_for_its_reason() {
    let parts = vec![
        box_of_gables(100.0),
        house(40.0, 10.0),
        leaning_past(0),
        box_of_gables(200.0),
    ];
    let geos = own(&job(parts));
    let of = |k: usize| {
        let e = geos[k].error.as_ref().unwrap();
        (e.reason.unwrap(), e.parts.clone())
    };
    assert_eq!(of(0), (R::NoRoofPlane, vec![0, 3]));
    assert_eq!(of(3), (R::NoRoofPlane, vec![0, 3]));
    assert_eq!(of(2), (R::Lean, vec![2]));
    near(area(&geos[1]), house_area(10.0), "the house");
}

/// Buildings that touch and are refused only together: the one with the
/// wall at fault is left out and the other keeps its roof.
///
/// - A gable leaning out from its eave line over the house at its foot
///   (`own_cases.rs`): the house of 6 by 6 at 30 degrees keeps `36 / cos 30`.
/// - A clad gable with a small house against its middle: the small one, 3
///   by 1.5 at 45 degrees, keeps `4.5 / cos 45`.
#[test]
fn a_leaning_building_is_left_out_and_the_one_it_leans_over_keeps_its_roof() {
    let ten = [(0.0, 0.0), (10.0, 0.0), (10.0, 6.0), (0.0, 6.0)];
    let six = [(10.0, 0.0), (16.0, 0.0), (16.0, 6.0), (10.0, 6.0)];
    let small = [(10.0, 2.0), (13.0, 2.0), (13.0, 3.5), (10.0, 3.5)];
    let gables = |pts: &[(f64, f64)], pitch, eave| {
        let mut b = part(uniform(pts, pitch, eave, 0.0));
        b.edges[1].pitch_deg = G;
        b.edges[3].pitch_deg = G;
        b
    };
    let mut leaning = gables(&ten, 45.0, 0.0);
    leaning.edges[1].pitch_deg = 115.0;
    let mut clad = gables(&ten, 45.0, 3.0);
    clad.edges[1].clad = true;
    for (name, bad, good, reason, want) in [
        (
            "lean",
            leaning,
            gables(&six, 30.0, 0.0),
            R::Lean,
            36.0 / cos(30.0),
        ),
        (
            "clad",
            clad,
            gables(&small, 45.0, 2.5),
            R::CladGable,
            4.5 / cos(45.0),
        ),
    ] {
        // Alone it is calculated: 10 by 6 at 45 degrees, and where the
        // gable leans the ridge, 3 above the eaves, runs on by 3·tan 25.
        let lean = if name == "lean" { 9.0 * tan(25.0) } else { 0.0 };
        let alone = own(&job(vec![bad.clone()]));
        near(area(&alone[0]), (60.0 + lean) / cos(45.0), name);
        for bad_first in [true, false] {
            let (b, g) = if bad_first { (0, 1) } else { (1, 0) };
            let mut parts = vec![good.clone(); 2];
            parts[b] = bad.clone();
            let geos = own(&job(parts));
            let e = geos[b].error.as_ref().unwrap_or_else(|| panic!("{name}"));
            assert_eq!(e.reason, Some(reason), "{name}: {e:?}");
            assert_eq!((&e.edges, &e.parts), (&vec![1], &vec![b]), "{name}");
            assert!(geos[g].error.is_none(), "{name}: {:?}", geos[g].error);
            near(area(&geos[g]), want, name);
        }
    }
}

/// A building with a leaning wall above a plane (`own_cases.rs`: 117·√2)
/// is refused with a roof window under it, not with one on a house 30 m
/// away: buildings apart are calculated apart.
#[test]
fn a_window_on_a_house_apart_does_not_refuse_a_leaning_building() {
    let pts = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
    let mut b = part(uniform(&pts, 45.0, 3.0, 0.0));
    let at = |height, pitch_deg| PitchBreak { height, pitch_deg };
    for e in &mut b.edges {
        e.breaks = vec![at(4.0, 90.0), at(5.0, 135.0), at(5.5, 45.0)];
    }
    let mut p = job(vec![b, house(40.0, 10.0)]);
    let window = |x, y| RoofWindow {
        x,
        y,
        width: 1.0,
        height: 1.0,
    };
    p.windows = vec![window(44.0, 1.0)];
    let geos = own(&p);
    near(area(&geos[0]), 117.0 * 2f64.sqrt(), "the leaning building");
    near(area(&geos[1]), house_area(10.0) - 1.0, "the house");
    p.windows.push(window(4.0, 2.0));
    let geos = own(&p);
    let e = geos[0].error.as_ref().expect("a window under the lean");
    assert_eq!((e.reason, &e.edges), (Some(R::Lean), &vec![0, 1, 2, 3]));
    near(area(&geos[1]), house_area(10.0) - 1.0, "the house");
}

/// A house of 10 by 8 at 25 degrees whose ridge runs along x at y = 4, its
/// eaves at 3 with overhang 0.5 (90 m² of plan), and a dormer on the ridge
/// whose front looks along it (`own_joined.rs`,
/// `a_dormer_on_a_ridge_whose_front_faces_down_neither_plane_is_refused_in_every_pose`).
fn ridge_house(x: f64) -> RoofPart {
    let mut h = house(x, 10.0);
    for i in [0, 2] {
        h.edges[i].pitch_deg = 25.0;
    }
    h
}

fn refused_dormer(x: f64) -> Dormer {
    use std::f64::consts::PI;
    let wall = |y, pitch, dir| EdgeDef {
        direction_rad: dir,
        ..edge(x + 5.644, y, pitch, 4.097, 0.0)
    };
    Dormer {
        edges: vec![
            wall(2.5, 45.0, Some(0.0)),
            wall(2.5, 90.0, None),
            wall(5.5, 45.0, Some(PI)),
        ],
        end: Point2::new(x + 5.644, 5.5),
        host_wall: None,
    }
}

/// A gable dormer on the south plane, its front on y = 1.
fn good_dormer(x: f64) -> Dormer {
    build_dormer(&default_params(
        DormerKind::Gable,
        Point2::new(x, 1.0),
        0.0,
        4.5,
    ))
}

fn not_calculated(g: &RoofGeometry) -> Vec<Option<usize>> {
    (g.warnings.iter())
        .filter(|w| w.kind == WarningKind::DormerNotCalculated)
        .map(|w| w.dormer)
        .collect()
}

/// A dormer the own core refuses is left out with a warning under its
/// number in the job: alone the house has its bare roof, `90 / cos 25`;
/// beside a good dormer, before or after it, the house with that dormer
/// alone.
#[test]
fn a_refused_dormer_is_left_out_and_its_building_keeps_its_roof() {
    let mut p = job(vec![ridge_house(0.0)]);
    p.dormers = vec![refused_dormer(0.0)];
    let geos = own(&p);
    assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
    near(area(&geos[0]), 90.0 / cos(25.0), "the bare house");
    assert_eq!(not_calculated(&geos[0]), [Some(0)]);
    assert!(geos[0].openings.is_empty());

    p.dormers = vec![good_dormer(1.0)];
    let good = own(&p);
    assert_eq!(good[0].openings.len(), 1);
    assert!(not_calculated(&good[0]).is_empty());
    for at in [0, 1] {
        p.dormers = vec![good_dormer(1.0)];
        p.dormers.insert(at, refused_dormer(0.0));
        let geos = own(&p);
        assert_eq!(not_calculated(&geos[0]), [Some(at)]);
        assert_eq!(geos[0].faces, good[0].faces);
        assert_eq!(geos[0].lines, good[0].lines);
    }
}

/// Two refused dormers among twenty good ones on three buildings, one of
/// them without a roof: each is named on its own building, the dormer of
/// the building left out goes with it unnamed, and the good ones are built.
#[test]
fn refused_dormers_are_named_on_their_own_buildings() {
    let long = |x: f64| {
        let mut h = house(x, 40.0);
        for i in [0, 2] {
            h.edges[i].pitch_deg = 25.0;
        }
        h
    };
    let mut p = job(vec![long(0.0), box_of_gables(50.0), long(60.0)]);
    for k in 0..10 {
        p.dormers.push(good_dormer(8.0 + 3.0 * k as f64));
        p.dormers.push(good_dormer(68.0 + 3.0 * k as f64));
    }
    p.dormers.insert(7, refused_dormer(60.0));
    p.dormers.insert(15, refused_dormer(0.0));
    p.dormers.push(good_dormer(52.0));
    let geos = own(&p);
    assert_eq!(not_calculated(&geos[0]), [Some(15)]);
    assert_eq!(not_calculated(&geos[2]), [Some(7)]);
    assert!(not_calculated(&geos[1]).is_empty());
    assert_eq!(geos[1].error.as_ref().unwrap().parts, [1]);
    for k in [0, 2] {
        assert!(geos[k].error.is_none(), "{k}: {:?}", geos[k].error);
        assert_eq!(geos[k].openings.len(), 10, "{k}");
    }
    // Both houses are the same but for where they stand.
    near(area(&geos[0]), area(&geos[2]), "the two houses");
}

/// Whatever the own core refuses, no roof and no wall area comes from the
/// port: neither its core nor its sweep fallback starts, every geometry says
/// the own core, and a job with a building without a roof has no wall area.
#[test]
fn no_job_is_calculated_by_the_port_when_the_own_core_is_asked() {
    let mut dormers = job(vec![ridge_house(0.0)]);
    dormers.dormers = vec![refused_dormer(0.0)];
    for (name, p, has_area) in [
        ("gables", job(vec![box_of_gables(0.0)]), false),
        ("overhangs", job(vec![undecided_overhangs()]), false),
        ("courtyard", job(vec![closed_courtyard()]), false),
        ("lean", job(vec![leaning_past(1), house(40.0, 10.0)]), false),
        ("dormer", dormers, true),
    ] {
        // The count does count the port's.
        let before = port_runs();
        generate_project_with(&p, Engine::Port);
        assert!(port_runs() > before, "{name}: the port did not run");
        let before = port_runs();
        let geos = own(&p);
        assert_eq!(geos.len(), p.parts.len(), "{name}");
        assert!(
            geos.iter().all(|g| g.calculated_by == Engine::Own),
            "{name}"
        );
        assert_eq!(
            wall_area_with(&p, Engine::Own).is_some(),
            has_area,
            "{name}"
        );
        assert_eq!(port_runs(), before, "{name}: the port ran");
    }
    assert!(own(&Project::new("empty")).is_empty());
}

/// `MODEL-005`: the app reads a wall at 89.999 degrees as a gable, and so
/// does the own core: a gable house has the roof of its upright gables, and
/// a box of four such walls has none.
#[test]
fn a_wall_within_a_thousandth_of_a_degree_of_upright_is_a_gable() {
    for pitch in [tectora_core::model::GABLE_PITCH_DEG, 90.001 - 1e-12] {
        let mut h = house(0.0, 10.0);
        for i in [1, 3] {
            h.edges[i].pitch_deg = pitch;
            assert!(h.edges[i].is_gable());
        }
        let geos = own(&job(vec![h]));
        assert!(geos[0].error.is_none(), "{pitch}: {:?}", geos[0].error);
        assert_eq!(geos[0].faces.len(), 2, "{pitch}");
        near(area(&geos[0]), house_area(10.0), "the house");
        let mut b = box_of_gables(0.0);
        for e in &mut b.edges {
            e.pitch_deg = pitch;
        }
        let geos = own(&job(vec![b]));
        let e = geos[0].error.as_ref().expect("no roof");
        assert_eq!(e.reason, Some(R::NoRoofPlane), "{pitch}");
    }
}
