//! `INP-006`: no edit puts a roof object off the roof. The house is 12 x 8 m
//! with a gable roof of 40 degrees over the long walls, eaves at 3 m and a
//! 0.5 m overhang, so its roof reaches from (-0.5, -0.5) to (12.5, 8.5) in
//! plan.

use tectora_core::commands;
use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
use tectora_core::edit::onroof::misplaced;
use tectora_core::edit::plain_edge;
use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, Dormer, Project, RoofPart, RoofWindow};

fn house() -> Project {
    let mut p = Project::new("House");
    let e = |x, y, pitch| plain_edge(Point2::new(x, y), pitch, 3.0, 0.5);
    p.parts.push(RoofPart::new(
        "House",
        vec![
            e(0.0, 0.0, 40.0),
            e(12.0, 0.0, 90.0),
            e(12.0, 8.0, 40.0),
            e(0.0, 8.0, 90.0),
        ],
    ));
    p
}

/// The house and, 28 m away, a building of gable walls only, which has no
/// roof plane: the core refuses it (`not_covered`).
fn house_and_failing_building() -> Project {
    let mut p = house();
    let e = |x, y| plain_edge(Point2::new(x, y), 90.0, 3.0, 0.5);
    p.parts.push(RoofPart::new(
        "Shed",
        vec![e(40.0, 0.0), e(46.0, 0.0), e(46.0, 6.0), e(40.0, 6.0)],
    ));
    let geos = tectora_core::calc::generate_project(&p);
    assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
    assert!(geos[1].error.is_some(), "the shed fails");
    p
}

fn window(x: f64, y: f64) -> RoofWindow {
    RoofWindow {
        x,
        y,
        width: 0.78,
        height: 1.18,
    }
}

fn square(x: f64, y: f64, s: f64) -> Chimney {
    Chimney {
        corners: vec![
            Point2::new(x, y),
            Point2::new(x + s, y),
            Point2::new(x + s, y + s),
            Point2::new(x, y + s),
        ],
        height: 9.0,
    }
}

/// A gable dormer 2 m wide whose front starts at `(x, y)` on the south
/// slope, its eave 10 cm above the roof there (the eave height is measured
/// from the overhang's edge).
fn dormer(x: f64, y: f64, width: f64) -> Dormer {
    let eave = 3.0 + (y + 0.5).max(0.0) * 40f64.to_radians().tan() + 0.1;
    let mut d = default_params(DormerKind::Gable, Point2::new(x, y), 0.0, eave);
    d.width = width;
    build_dormer(&d)
}

fn refusal(before: &Project, after: &Project) -> Option<String> {
    misplaced(Some(before), after).map(|m| m.message())
}

#[test]
fn a_window_past_the_eave_is_refused_while_another_building_fails() {
    let base = house_and_failing_building();
    let mut p = base.clone();
    // 1.5 m below the overhang's edge.
    p.windows.push(window(5.0, -2.0));
    let why = refusal(&base, &p).expect("refused");
    assert!(why.starts_with("object_off_roof: roof window 0"), "{why}");
    assert!(commands::check_write(Some(&base), &p).is_err());
}

#[test]
fn a_chimney_and_an_opening_past_the_verge_are_refused_while_another_building_fails() {
    let base = house_and_failing_building();
    let mut p = base.clone();
    p.chimneys.push(square(12.2, 2.0, 0.6));
    let why = refusal(&base, &p).expect("chimney refused");
    assert!(why.starts_with("object_off_roof: chimney 0"), "{why}");
    let mut p = base.clone();
    p.roof_openings.push(square(-1.2, 2.0, 1.0));
    let why = refusal(&base, &p).expect("opening refused");
    assert!(why.starts_with("object_off_roof: roof opening 0"), "{why}");
}

#[test]
fn a_window_on_the_roof_passes_while_another_building_fails() {
    let base = house_and_failing_building();
    let mut p = base.clone();
    p.windows.push(window(5.0, 1.0));
    assert_eq!(refusal(&base, &p), None);
}

/// The failing building has no roof to judge against: what stands on it,
/// or on its overhang, is not refused (its error says enough).
#[test]
fn an_object_on_a_failing_building_is_not_judged() {
    let base = house_and_failing_building();
    for (x, y) in [(42.0, 2.0), (39.7, 2.0)] {
        let mut p = base.clone();
        p.windows.push(window(x, y));
        p.chimneys.push(square(x + 1.5, y + 1.5, 0.4));
        assert_eq!(refusal(&base, &p), None, "at ({x}, {y})");
    }
}

#[test]
fn a_dormer_on_the_roof_passes() {
    let base = house();
    let mut p = base.clone();
    p.dormers.push(dormer(4.0, 1.5, 2.0));
    assert_eq!(refusal(&base, &p), None);
    assert!(commands::check_write(Some(&base), &p).is_ok());
}

#[test]
fn a_dormer_hanging_past_the_verge_is_refused() {
    let base = house();
    let mut p = base.clone();
    // Its front from 11.5 to 13.5: 1 m of it beyond the overhang.
    p.dormers.push(dormer(11.5, 1.5, 2.0));
    let why = refusal(&base, &p).expect("refused");
    assert!(
        why.starts_with("object_off_roof: dormer 0 would stand"),
        "{why}"
    );
    let e = commands::check_dormer(&p, 0).expect_err("the dormer's dialog refuses it");
    assert_eq!(e.code, "object_off_roof", "{}", e.detail);
}

#[test]
fn a_dormer_beside_the_roof_is_refused() {
    let base = house();
    let mut p = base.clone();
    p.dormers.push(dormer(20.0, 1.5, 2.0));
    let why = refusal(&base, &p).expect("refused");
    assert!(
        why.starts_with("object_off_roof: dormer 0 would stand"),
        "{why}"
    );
    assert!(commands::check_write(Some(&base), &p).is_err());
}

/// A job stored with a dormer off its building opens and stays editable:
/// an edit that does not take it further off passes (only what a write
/// introduces is judged).
#[test]
fn a_stored_dormer_off_the_roof_stays_editable() {
    let mut base = house();
    base.dormers.push(dormer(11.5, 1.5, 2.0));
    let mut p = base.clone();
    p.windows.push(window(3.0, 1.0));
    assert_eq!(refusal(&base, &p), None);
    // Made narrower: less of it is beside the building.
    let mut q = base.clone();
    q.dormers[0] = dormer(11.5, 1.5, 1.5);
    assert_eq!(refusal(&base, &q), None);
    // Made wider: refused.
    let mut r = base.clone();
    r.dormers[0] = dormer(11.5, 1.5, 3.0);
    assert!(refusal(&base, &r).is_some());
}

/// The overhang at a failing building's outside corner is its reach too.
#[test]
fn an_object_in_a_failing_buildings_corner_overhang_is_not_judged() {
    let base = house_and_failing_building();
    for (x, y) in [(46.1, -0.4), (39.6, -0.45), (45.9, -0.4)] {
        let mut p = base.clone();
        p.windows.push(RoofWindow {
            x,
            y,
            width: 0.3,
            height: 0.3,
        });
        assert_eq!(refusal(&base, &p), None, "at ({x}, {y})");
    }
}
