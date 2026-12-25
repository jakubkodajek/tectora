//! The windows, chimneys and openings of a job, and the naming of the tower
//! a failure is due to, through the whole calculation.

use super::*;
use crate::result::OpeningKind;

/// A 10 × 8 m gable roof, 45°, eave 3 m, no overhang; ridge along x at y = 4.
fn gable() -> Project {
    let e = |x: f64, y: f64, pitch: f64| {
        serde_json::json!({ "start": { "x": x, "y": y }, "pitch_deg": pitch,
            "eave_height": 3.0, "overhang": 0.0 })
    };
    let part = serde_json::json!({ "name": "A", "edges": [
        e(0.0, 0.0, 45.0), e(10.0, 0.0, 90.0), e(10.0, 8.0, 45.0), e(0.0, 8.0, 90.0)] });
    let mut p = Project::new("t");
    p.parts.push(serde_json::from_value(part).unwrap());
    p
}

fn square(x: f64, y: f64, w: f64, d: f64) -> Chimney {
    let c = |x, y| Point2::new(x, y);
    Chimney {
        corners: vec![c(x, y), c(x + w, y), c(x + w, y + d), c(x, y + d)],
        height: 0.0,
    }
}

#[test]
fn a_chimney_without_plan_area_in_an_old_file_leaves_the_roof_as_it_is() {
    // ERR-002: a collapsed chimney from a file written before the guard
    // took the whole roof area to zero.
    let plain = crate::report::calc(&gable())["totals"]["roof_area"]
        .as_f64()
        .unwrap();
    assert!(plain > 100.0);
    for flat in [
        square(4.0, 1.5, 0.0, 0.0),
        square(4.0, 1.5, 0.0, 0.6),
        square(4.0, 1.5, 0.6, 0.0),
    ] {
        let mut p = gable();
        p.chimneys.push(flat.clone());
        p.roof_openings.push(flat);
        let v = crate::report::calc(&p);
        assert_eq!(v["totals"]["roof_area"].as_f64().unwrap(), plain);
    }
}

#[test]
fn a_window_with_its_corner_on_the_ridge_or_a_hip_is_still_deducted() {
    // DACAD takes a window's full width × height off its face wherever
    // it lies; a corner exactly on a line must not drop it.
    let area = |p: &Project| -> f64 {
        generate_project(p)
            .iter()
            .flat_map(|g| &g.faces)
            .map(|f| f.area)
            .sum()
    };
    let window = |x, y| RoofWindow {
        x,
        y,
        width: 0.78,
        height: 1.18,
    };
    let bare = gable();
    let gross = area(&bare);
    // The own core takes off what of the window lies on its face
    // (MODEL-019): with its lower corner on the ridge nothing, 1 cm
    // below it a strip of that centimetre, on the eave all of it.
    let strip = 0.78 * 0.01 / 45f64.to_radians().cos();
    for (x, y, want) in [
        (5.0, 4.0, 0.0),
        (5.0, 3.99, strip),
        (0.0, 4.0, 0.0),
        (5.0, 0.0, 0.78 * 1.18),
    ] {
        let mut p = gable();
        p.windows.push(window(x, y));
        let cut = gross - area(&p);
        assert!((cut - want).abs() < 1e-9, "({x}, {y}): {cut} of {want}");
    }
}

fn total(geo: &RoofGeometry, code: &str) -> f64 {
    geo.lines
        .iter()
        .filter(|l| l.dacad_code() == code)
        .map(|l| l.length())
        .sum()
}

#[test]
fn roof_opening_sides_are_roof_edges() {
    let mut p = gable();
    let before = generate_project(&p)[0]
        .faces
        .iter()
        .map(|f| f.area)
        .sum::<f64>();
    p.roof_openings.push(square(4.0, 1.0, 1.0, 2.0));
    let geo = &generate_project(&p)[0];
    let s = 2f64.sqrt();
    // Uphill side is an eave, downhill side a Pult, the sides verges.
    assert!((total(geo, "T") - 21.0).abs() < 1e-6);
    assert!((total(geo, "P") - 1.0).abs() < 1e-6);
    assert!((total(geo, "OL") - (8.0 * s + 2.0 * s)).abs() < 1e-6);
    assert!((total(geo, "OR") - (8.0 * s + 2.0 * s)).abs() < 1e-6);
    assert!(total(geo, "WV") + total(geo, "WH") + total(geo, "WS") < 1e-9);
    let after = geo.faces.iter().map(|f| f.area).sum::<f64>();
    // DACAD's core writes its areas as f32.
    assert!((before - after - 2.0 * s).abs() < 1e-5);
    assert_eq!(geo.openings[0].kind, OpeningKind::Hole);
}

/// DACAD run OP1: 12 × 8 m hip roof, 35°, eave 3 m, opening 5..6 × 1..2.
#[test]
fn roof_opening_matches_dacad_op1() {
    let e = |x: f64, y: f64| {
        serde_json::json!({ "start": { "x": x, "y": y }, "pitch_deg": 35.0,
            "eave_height": 3.0, "overhang": 0.0 })
    };
    let part = serde_json::json!({ "name": "A", "edges": [
        e(0.0, 0.0), e(12.0, 0.0), e(12.0, 8.0), e(0.0, 8.0)] });
    let mut p = Project::new("op1");
    p.parts.push(serde_json::from_value(part).unwrap());
    p.roof_openings.push(square(5.0, 1.0, 1.0, 1.0));
    let geo = &generate_project(&p)[0];
    let area = geo.faces.iter().map(|f| f.area).sum::<f64>();
    assert!((area - 115.974).abs() < 1e-3, "{area}");
    assert!((total(geo, "P") - 1.0).abs() < 1e-6);
    assert!((total(geo, "OL") - 1.221).abs() < 1e-3);
    assert!((total(geo, "OR") - 1.221).abs() < 1e-3);
    let west = geo.lines.iter().find(|l| l.dacad_code() == "OR").unwrap();
    assert!((west.a[0] - 5.0).abs() < 1e-9);
}

#[test]
fn rotated_roof_opening_has_only_oblique_verges() {
    let mut p = gable();
    let c = Point2::new(5.0, 2.0);
    let (s, co) = (30f64.to_radians().sin(), 30f64.to_radians().cos());
    let mut corners = Vec::new();
    for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
        corners.push(Point2::new(c.x + u * co - v * s, c.y + u * s + v * co));
    }
    p.roof_openings.push(Chimney {
        corners,
        height: 0.0,
    });
    let geo = &generate_project(&p)[0];
    // Base gable: T 20, OL = OR = 8√2; the opening adds four OS sides.
    assert!((total(geo, "T") - 20.0).abs() < 1e-6);
    assert!(total(geo, "P") < 1e-9);
    assert!(total(geo, "OS") > 4.0);
}

/// Audit ERR-005: a non-convex-opening error names the towers whose
/// shaft the core does not take as convex (a round shaft 300 km from
/// the origin, where the core's float32 reads fold a corner in), and
/// only those; a chimney's error names
/// none.
#[test]
fn a_non_convex_opening_error_names_the_towers_whose_shaft_is_not_convex() {
    use crate::result::{CalcError, CalcErrorKind};
    use crate::tower::{Tower, TowerShape};
    // Audit r2 MATH-011 made the 10 cm rounded hexagon at 9 km this
    // test used a convex square; a 1 m round shaft 300 km out still
    // folds under the core's float32 reads.
    let mut bad = Tower::pyramid(Point2::new(300_000.0, 300_000.0), 1.0, 16.0, 1.0);
    bad.shape = TowerShape::Circle;
    assert!(bad.problems().is_empty());
    assert!(!turns_one_way(&bad.footprint()));
    let good = Tower::pyramid(Point2::new(9003.0, 9000.0), 1.0, 16.0, 1.0);
    let mut p = gable();
    p.towers = vec![good.clone(), bad];
    let error = |kind| CalcError {
        kind,
        code: None,
        message_id: None,
        message: String::new(),
        parts: Vec::new(),
        edges: Vec::new(),
        towers: Vec::new(),
        reason: None,
    };
    let mut geos = vec![RoofGeometry {
        error: Some(error(CalcErrorKind::NonConvexOpening)),
        ..RoofGeometry::default()
    }];
    blame_tower_shafts(&p, &mut geos);
    assert_eq!(geos[0].error.as_ref().unwrap().towers, vec![1]);
    // Another error is no shaft's doing; nor is any with convex shafts.
    let mut geos = vec![RoofGeometry {
        error: Some(error(CalcErrorKind::Cut)),
        ..RoofGeometry::default()
    }];
    blame_tower_shafts(&p, &mut geos);
    assert!(geos[0].error.as_ref().unwrap().towers.is_empty());
    p.towers = vec![good];
    let mut geos = vec![RoofGeometry {
        error: Some(error(CalcErrorKind::NonConvexOpening)),
        ..RoofGeometry::default()
    }];
    blame_tower_shafts(&p, &mut geos);
    assert!(geos[0].error.as_ref().unwrap().towers.is_empty());
}

/// Audit r2 ERR-002: a building that fails with a tower's shaft and
/// calculates without it names that tower, whatever the error's kind
/// and whether or not the convexity test finds anything; a failure the
/// building has without the shafts too names none.
#[test]
fn the_whole_calculation_names_the_tower_a_failure_goes_with() {
    // Audit r3 TEST-004: through `generate_project`'s own steps, with a
    // calculation that fails while the culprit's shaft is cut.
    use crate::result::{CalcError, CalcErrorKind};
    use crate::tower::Tower;
    let culprit = Tower::pyramid(Point2::new(3.0, 2.0), 1.0, 16.0, 1.0);
    let other = Tower::pyramid(Point2::new(7.0, 6.0), 1.0, 16.0, 1.0);
    let mut p = gable();
    p.towers = vec![other, culprit.clone()];
    let culprit_fp = culprit.footprint();
    let calc = |q: &Project| -> Vec<RoofGeometry> {
        let shafted = with_tower_shafts(q);
        if shafted.chimneys.iter().any(|c| c.corners == culprit_fp) {
            vec![RoofGeometry {
                error: Some(CalcError {
                    kind: CalcErrorKind::OpenFaces,
                    code: None,
                    message_id: None,
                    message: String::new(),
                    parts: Vec::new(),
                    edges: Vec::new(),
                    towers: Vec::new(),
                    reason: None,
                }),
                ..RoofGeometry::default()
            }]
        } else {
            generate_valid(&shafted)
        }
    };
    let geos = generate_project_by(&p, calc);
    assert_eq!(geos[0].error.as_ref().unwrap().towers, vec![1]);
    // Moved off, the tower is named no more and the roof calculates.
    p.towers[1].center = Point2::new(500.0, 500.0);
    let geos = generate_project_by(&p, calc);
    assert!(geos[0].error.is_none());
    // And the production path is this one.
    assert_eq!(
        generate_project(&p),
        generate_project_by(&p, |q| generate_valid(&with_tower_shafts(q)))
    );
}

#[test]
fn a_failure_that_goes_with_a_shaft_names_its_tower() {
    use crate::result::{CalcError, CalcErrorKind};
    use crate::tower::Tower;
    let culprit = Tower::pyramid(Point2::new(3.0, 2.0), 1.0, 16.0, 1.0);
    let other = Tower::pyramid(Point2::new(7.0, 6.0), 1.0, 16.0, 1.0);
    let far = Tower::pyramid(Point2::new(500.0, 500.0), 1.0, 16.0, 1.0);
    let mut p = gable();
    p.towers = vec![other.clone(), culprit.clone(), far];
    let culprit_fp = culprit.footprint();
    let error = || CalcError {
        kind: CalcErrorKind::OpenFaces,
        code: None,
        message_id: None,
        message: String::new(),
        parts: Vec::new(),
        edges: Vec::new(),
        towers: Vec::new(),
        reason: None,
    };
    // The calculation fails while the culprit's shaft is cut.
    let calc = |q: &Project| -> Vec<RoofGeometry> {
        let shafted = with_tower_shafts(q);
        if shafted.chimneys.iter().any(|c| c.corners == culprit_fp) {
            vec![RoofGeometry {
                error: Some(error()),
                ..RoofGeometry::default()
            }]
        } else {
            generate_valid(&shafted)
        }
    };
    let mut geos = calc(&p);
    blame_by_result(&p, &mut geos, calc);
    assert_eq!(geos[0].error.as_ref().unwrap().towers, vec![1]);
    // Failing without any shaft too: no tower is named.
    let mut geos = vec![RoofGeometry {
        error: Some(error()),
        ..RoofGeometry::default()
    }];
    blame_by_result(&p, &mut geos, |_| {
        vec![RoofGeometry {
            error: Some(error()),
            ..RoofGeometry::default()
        }]
    });
    assert!(geos[0].error.as_ref().unwrap().towers.is_empty());
}
