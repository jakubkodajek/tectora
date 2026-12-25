//! A second building a few mm off the first and turned by a fraction of a
//! degree made the join of the former core split its pieces without end until
//! the process ran out of memory and aborted (review MATH-004, 2026-11-14):
//! the app or the MCP server died, and the saved job crashed it again on open.

use tectora_core::calc::generate_project;
use tectora_core::{EdgeDef, Project, RoofPart};

fn part(name: &str, corners: &[(f64, f64)]) -> RoofPart {
    RoofPart {
        height: None,
        drawn_to: 0.0,
        name: name.into(),
        edges: corners
            .iter()
            .map(|&(x, y)| -> EdgeDef {
                serde_json::from_value(serde_json::json!({
                    "start": { "x": x, "y": y }, "pitch_deg": 40.0,
                    "eave_height": 3.0, "overhang": 0.0,
                }))
                .unwrap()
            })
            .collect(),
    }
}

#[test]
fn a_wing_5_mm_off_and_turned_0_2_degrees_is_calculated_without_running_out_of_memory() {
    let mut p = Project::new("turned wing");
    p.parts.push(part(
        "A",
        &[(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)],
    ));
    p.parts.push(part(
        "B",
        &[
            (10.005, 3.0),
            (18.004951261262324, 3.02792521132179),
            (17.98400735277098, 9.027888657268532),
            (9.98405609150866, 8.999963445946742),
        ],
    ));
    let geos = generate_project(&p);
    assert_eq!(geos.len(), 2);
    for g in &geos {
        assert!(g.error.is_none(), "{:?}", g.error);
        assert!(!g.faces.is_empty());
    }
    // By hand: the wing's 6 m
    // west wall runs from x = 10.005 to 9.98406, so it crosses the
    // house's wall x = 10 1.4324 m from its corner and lies 12.45 mm
    // inside at the house's corner y = 8: they share a triangle of
    // 3.5676 * 0.01245 / 2 = 0.0222 m2 in plan, roofed once.
    let area: f64 = geos
        .iter()
        .flat_map(|g| &g.faces)
        .map(|f| f.area - f.deducted)
        .sum();
    let want = (80.0 + 48.0 - 0.0222) / 40f64.to_radians().cos();
    assert!((area - want).abs() < 1e-3, "{area} for {want}");
}
