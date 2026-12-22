//! What Tectora's own core leaves out of a job instead of refusing all of
//! it (orchestrator decision 2026-12-22): a dormer beside its building
//! with no roof under it (`MODEL-020`), and a building it refuses alone
//! while the others get its roof (`DEP-006`). Each roof is checked by hand.

use tectora_core::calc::{Engine, generate_project, with_engine};
use tectora_core::check::WarningKind;
use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
use tectora_core::geom::Point2;
use tectora_core::result::RoofGeometry;
use tectora_core::{EdgeDef, Project, RoofPart};

/// A gable wall.
const G: f64 = 90.0;

fn edge(x: f64, y: f64, pitch: f64) -> EdgeDef {
    serde_json::from_value(serde_json::json!({
        "start": { "x": x, "y": y }, "pitch_deg": pitch,
        "eave_height": 3.0, "overhang": 0.5,
    }))
    .unwrap()
}

/// A gable house 12 m by 8 m at 40 degrees, its eaves along x: two planes
/// 13 m long (with the gables' overhangs) and 4.5 m deep in plan.
fn house() -> RoofPart {
    RoofPart::new(
        "A",
        vec![
            edge(0.0, 0.0, 40.0),
            edge(12.0, 0.0, G),
            edge(12.0, 8.0, 40.0),
            edge(0.0, 8.0, G),
        ],
    )
}

/// The house's roof area by hand, m².
fn house_area() -> f64 {
    2.0 * 13.0 * 4.5 / 40f64.to_radians().cos()
}

/// A box of four gables 30 m away: no core gives it a roof.
fn box_of_gables() -> RoofPart {
    RoofPart::new(
        "B",
        vec![
            edge(40.0, 0.0, G),
            edge(46.0, 0.0, G),
            edge(46.0, 6.0, G),
            edge(40.0, 6.0, G),
        ],
    )
}

fn area(g: &RoofGeometry) -> f64 {
    g.faces.iter().map(|f| f.area).sum()
}

fn dormer(x: f64, y: f64) -> tectora_core::Dormer {
    dormer_at(x, y, 3.5)
}

fn dormer_at(x: f64, y: f64, eave: f64) -> tectora_core::Dormer {
    build_dormer(&default_params(
        DormerKind::Gable,
        Point2::new(x, y),
        0.0,
        eave,
    ))
}

fn two_buildings() -> Project {
    let mut p = Project::new("two");
    p.parts = vec![house(), box_of_gables()];
    p
}

#[test]
fn a_box_of_four_gables_is_left_out_and_the_other_building_keeps_the_own_roof() {
    let p = two_buildings();
    let geos = with_engine(Engine::Own, || generate_project(&p));
    assert_eq!(geos.len(), 2);
    assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
    assert_eq!(geos[0].calculated_by, Engine::Own);
    assert!(
        (area(&geos[0]) - house_area()).abs() < 1e-6,
        "{} vs {}",
        area(&geos[0]),
        house_area()
    );
    // The house's roof is the own core's roof of the house alone.
    let mut alone = Project::new("alone");
    alone.parts = vec![house()];
    let own_alone = with_engine(Engine::Own, || generate_project(&alone));
    assert_eq!(geos[0].faces, own_alone[0].faces);
    assert_eq!(geos[0].lines, own_alone[0].lines);
    // The box is left out with the port path's error for it.
    let port = with_engine(Engine::Port, || generate_project(&p));
    let e = geos[1].error.as_ref().expect("the box is left out");
    assert_eq!(e.parts, [1], "{e:?}");
    assert_eq!(Some(e.kind), port[1].error.as_ref().map(|e| e.kind));
    assert!(geos[1].faces.is_empty());
}

#[test]
fn the_port_leaves_out_the_box_of_four_gables_as_before() {
    let p = two_buildings();
    let geos = with_engine(Engine::Port, || generate_project(&p));
    assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
    assert_eq!(geos[0].calculated_by, Engine::Port);
    // The port reads its input in float32.
    assert!(
        (area(&geos[0]) - house_area()).abs() < 1e-3,
        "{} vs {}",
        area(&geos[0]),
        house_area()
    );
    let e = geos[1].error.as_ref().expect("the box fails");
    assert_eq!(e.parts, [1], "{e:?}");
    assert!(geos.iter().all(|g| g.calculated_by == Engine::Port));
}

#[test]
fn a_dormer_beside_its_house_is_left_out_and_the_house_is_the_own_cores() {
    let mut p = Project::new("dormer beside");
    p.parts = vec![house()];
    // Dormer 0 on the roof, dormer 1 beside the gable wall at x = 12
    // (its eave outline ends at 12.5): no face lies behind its front.
    p.dormers = vec![dormer(5.0, 1.0), dormer(14.0, 1.0)];
    let geos = with_engine(Engine::Own, || generate_project(&p));
    assert_eq!(geos[0].calculated_by, Engine::Own);
    assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
    let off: Vec<_> = geos[0]
        .warnings
        .iter()
        .filter(|w| w.kind == WarningKind::DormerOffRoof)
        .map(|w| (w.dormer, w.value))
        .collect();
    assert_eq!(off, [(Some(1), 0.0)], "{:?}", geos[0].warnings);
    // The roof is the own core's roof with dormer 0 alone.
    let mut kept = p.clone();
    kept.dormers.truncate(1);
    let own_kept = with_engine(Engine::Own, || generate_project(&kept));
    assert_eq!(geos[0].faces, own_kept[0].faces);
    assert_eq!(geos[0].lines, own_kept[0].lines);
    assert_eq!(geos[0].openings, own_kept[0].openings);
}

#[test]
fn a_dormer_beside_its_house_alone_leaves_the_house_as_without_it() {
    let mut p = Project::new("dormer beside");
    p.parts = vec![house()];
    p.dormers = vec![dormer(14.0, 1.0)];
    let geos = with_engine(Engine::Own, || generate_project(&p));
    assert_eq!(geos[0].calculated_by, Engine::Own);
    assert!((area(&geos[0]) - house_area()).abs() < 1e-6);
    assert_eq!(
        geos[0]
            .warnings
            .iter()
            .map(|w| (w.kind, w.dormer))
            .collect::<Vec<_>>(),
        [(WarningKind::DormerOffRoof, Some(0))]
    );
    // The port leaves it out the same way.
    let port = with_engine(Engine::Port, || generate_project(&p));
    assert_eq!(port[0].calculated_by, Engine::Port);
    assert_eq!(
        port[0]
            .warnings
            .iter()
            .map(|w| (w.kind, w.dormer))
            .collect::<Vec<_>>(),
        [(WarningKind::DormerOffRoof, Some(0))]
    );
}

/// The roof by `engine` of the house with the dormer `d` placed on the wall
/// `host`.
fn with_dormer_on(
    host: Option<[(f64, f64); 2]>,
    d: tectora_core::Dormer,
    engine: Engine,
) -> RoofGeometry {
    let mut p = Project::new("dormer on a wall");
    p.parts = vec![house()];
    let mut d = d;
    d.host_wall = host.map(|w| w.map(|(x, y)| Point2::new(x, y)));
    p.dormers = vec![d];
    let mut geos = with_engine(engine, || generate_project(&p));
    assert!(geos[0].error.is_none(), "{host:?}: {:?}", geos[0].error);
    assert_eq!(geos[0].calculated_by, engine, "{host:?}");
    geos.swap_remove(0)
}

/// A dormer in the middle of the south plane whose named host wall is no
/// wall of the house (the south wall is `(0, 0)-(12, 0)`; the names end 1 m
/// short of its end and half a millimetre past it) is not left out: the
/// first stands on the face under its front, the second on the wall it
/// means (`MODEL-020`; Fable decision 2026-12-22, own-core-64 decision 5).
/// The roof is the one of the dormer placed on the south wall, and the
/// port's: with the front `[5, 7]` on `y = 1`, 45 degrees and no overhang.
///
/// By hand with the dormer's eave 4.5: its planes `z = 4.5 + u`, `u` 0 to 1
/// in from each side, come down to the south plane `3 + (y + 0.5)·tan 40`
/// at `y = (1.5 + u) / tan 40 - 0.5`, so each half has the plan
/// `2 / tan 40 - 1.5` and the area is the house's with twice that taken off
/// at 40 degrees and put on at 45. With the eave 3.5 (the decision's input)
/// the dormer stands above the south plane only from `u = 4.258649 - 3.5 =
/// 0.758649`, at most 0.24 m high: each half a triangle of the plan `(1 -
/// 0.758649)² / (2·tan 40)`; the port books no face for so small a dormer
/// and has the bare house's area there.
#[test]
fn a_dormer_whose_named_host_wall_is_no_wall_stands_on_the_face_under_its_front() {
    let (t, c) = (40f64.to_radians().tan(), 40f64.to_radians().cos());
    let above = 1.0 - (3.0 + 1.5 * t - 3.5);
    let with = |plan: f64| house_area() + 2.0 * plan * (2f64.sqrt() - 1.0 / c);
    for (eave, want, ports) in [
        (4.5, with(2.0 / t - 1.5), with(2.0 / t - 1.5)),
        (3.5, with(above * above / (2.0 * t)), house_area()),
    ] {
        let d = || dormer_at(5.0, 1.0, eave);
        let south = with_dormer_on(Some([(0.0, 0.0), (12.0, 0.0)]), d(), Engine::Own);
        assert_eq!(south.openings.len(), 1, "{:?}", south.openings);
        for host in [[(0.0, 0.0), (11.0, 0.0)], [(0.0, 0.0), (12.0005, 0.0)]] {
            let own = with_dormer_on(Some(host), d(), Engine::Own);
            assert!(
                own.warnings
                    .iter()
                    .all(|w| w.kind != WarningKind::DormerOffRoof),
                "{eave} {host:?}: {:?}",
                own.warnings
            );
            assert!(
                (area(&own) - want).abs() < 1e-6,
                "{eave} {host:?}: {}, by hand {want}",
                area(&own)
            );
            assert_eq!(own.faces, south.faces, "{eave} {host:?}");
            assert_eq!(own.lines, south.lines, "{eave} {host:?}");
            assert_eq!(own.openings, south.openings, "{eave} {host:?}");
            let port = with_dormer_on(Some(host), d(), Engine::Port);
            assert!(
                (area(&port) - ports).abs() < 1e-3,
                "{eave} {host:?}: port {}, by hand {ports}",
                area(&port)
            );
        }
    }
}

/// A wall is the one a dormer names where both its ends lie within
/// `DRAWN_EPS` (5 mm) of the name's (`MODEL-020`): 4.9 mm off it is still
/// the south wall, 5.1 mm off no wall is named and the face under the front
/// is taken. The dormer stands just behind the ridge (`y = 4`), so the
/// south wall's plane and the face there (the north one) are two hosts and
/// give two roofs.
#[test]
fn a_host_wall_is_the_named_one_within_five_millimetres_at_both_ends() {
    let roof = |host| {
        let r = with_dormer_on(host, dormer(5.0, 4.5), Engine::Own);
        (r.faces, r.lines)
    };
    let (named, unnamed) = (roof(Some([(0.0, 0.0), (12.0, 0.0)])), roof(None));
    assert_ne!(named, unnamed, "the two hosts give two roofs");
    for (host, want) in [
        ([(0.0, 0.0), (12.0049, 0.0)], &named),
        ([(12.0, 0.0), (0.0, 0.0049)], &named),
        ([(0.0, 0.0), (12.0051, 0.0)], &unnamed),
        ([(0.0, 0.0051), (12.0, 0.0)], &unnamed),
    ] {
        assert_eq!(&roof(Some(host)), want, "{host:?}");
    }
}

/// A dormer whose named host wall is no wall and behind whose front no face
/// lies either is left out, as one that names none (`MODEL-020`).
#[test]
fn a_dormer_beside_its_house_whose_named_host_wall_is_no_wall_is_left_out() {
    let g = with_dormer_on(
        Some([(0.0, 0.0), (11.0, 0.0)]),
        dormer(14.0, 1.0),
        Engine::Own,
    );
    assert!((area(&g) - house_area()).abs() < 1e-6);
    assert_eq!(
        g.warnings
            .iter()
            .map(|w| (w.kind, w.dormer))
            .collect::<Vec<_>>(),
        [(WarningKind::DormerOffRoof, Some(0))]
    );
}
