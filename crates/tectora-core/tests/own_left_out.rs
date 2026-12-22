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
    build_dormer(&default_params(
        DormerKind::Gable,
        Point2::new(x, y),
        0.0,
        3.5,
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
