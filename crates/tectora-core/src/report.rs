//! The roof calculation as the desktop app shows it: geometry and
//! quantities per part, totals, DACAD line codes, and the problems that
//! kept a part from being calculated.

use serde_json::{Value, json};

use crate::Project;
use crate::quantities::{dacad_line_totals_of, part_quantities, settled_area, totals_with};

/// One tower in the report: its roof ([`crate::tower::TowerResult`], `null`
/// for a tower with problems), the roof area and the area of its vertical
/// walls, and where its shaft meets the roofs.
pub fn tower_report(
    t: &crate::tower::Tower,
    r: Option<&crate::tower::TowerResult>,
    project: &Project,
    geos: &[crate::result::RoofGeometry],
) -> Value {
    match r {
        None => json!({ "label": t.label, "result": null }),
        Some(r) => {
            let mut shaft = crate::tower::shaft(t, project, geos);
            shaft.wall_area = settled_area(shaft.wall_area);
            json!({
                "label": t.label,
                "result": r.settled(),
                "roof_area": settled_area(r.roof_area()),
                "wall_area": settled_area(r.wall_area()),
                "shaft": shaft,
            })
        }
    }
}

/// Roof geometry and quantities for every part, the area of each
/// hand-drawn face (`manual_faces`, already in the totals), plus totals. A part the
/// engine could not take has empty geometry; `problems` says why, and a
/// DACAD error the calculation ended with is in each part's
/// `geometry.error`.
pub fn calc(project: &Project) -> Value {
    calc_of(project, &crate::calc::generate_project(project))
}

/// [`calc`] of roofs already calculated (`calc::generate_project`), so
/// a caller that needs them for more calculates them once.
pub fn calc_of(project: &Project, geos: &[crate::result::RoofGeometry]) -> Value {
    let parts: Vec<Value> = project
        .parts
        .iter()
        .zip(geos)
        .map(|(part, geometry)| {
            // Net of the core's negative lines, as the totals.
            let q = part_quantities(geometry);
            json!({ "name": part.name, "geometry": geometry.settled(), "quantities": q })
        })
        .collect();
    // Towers and turrets (`tower`): their roofs in the totals, each one's
    // tiers, lines and shaft to list and draw.
    let tower_results = crate::tower::results(project);
    // The lines and faces added by hand are in them too.
    let of_towers = crate::tower::quantities_of(&tower_results);
    let total = totals_with(geos, project, &of_towers);
    let towers: Vec<Value> = project
        .towers
        .iter()
        .zip(&tower_results)
        .map(|(t, r)| tower_report(t, r.as_ref(), project, geos))
        .collect();
    // Each hand-drawn face's area, to list beside the parts' (already in
    // the totals; display only).
    let manual_faces: Vec<Value> = project
        .manual_faces
        .iter()
        .map(|f| json!({ "label": f.label, "pitch_deg": f.pitch_deg, "area": settled_area(f.area()), "material": crate::result::counted_material(f.material) }))
        .collect();
    let codes = dacad_line_totals_of(geos, project);
    let groups = crate::quantities::line_group_totals(&codes, &total);
    // The roof of the walls alone, which the objects are measured on.
    let objects = !(project.dormers.is_empty()
        && project.chimneys.is_empty()
        && project.windows.is_empty()
        && project.roof_openings.is_empty());
    let bare = if objects {
        crate::edit::position::bare_roof(project)
    } else {
        Vec::new()
    };
    let mut out = json!({
        "parts": parts,
        "manual_faces": manual_faces,
        "towers": towers,
        "totals": total,
        "codes": codes,
        // The O and W rows' totals (audit r24 ARCH-2304).
        "code_groups": groups,
        // Tiles' lines and each other covering's, on a roof of both
        // (`null` otherwise): the Results panel's line rows.
        "covering_lines": crate::export::covering_lines_of(project, geos),
        "problems": project.problems(),
        // The objects on the roof, off it and left out, as MCP counts them.
        "objects": crate::quantities::object_counts(project, geos),
        // Each object's distances from the eave and the sides of its face
        // (editor dimension lines; `edit::position`).
        "placements": crate::edit::position::placements_of(project, &bare, Some(geos)),
        // Every roof line's heights, slope and faces, for the editor's line
        // details on hover (display only; `lineinfo`).
        "line_details": crate::lineinfo::line_details_of(project, geos),
    });
    // The verges past which the roof goes on, which none of the above counts.
    if let Some(u) = crate::quantities::uncounted_lines_of(geos) {
        out["uncounted"] = serde_json::to_value(u).unwrap_or(Value::Null);
    }
    // Warnings that belong to no building (a crossing hand-drawn face in a
    // job without one, ERR-1901).
    let job = crate::check::job_warnings(project, geos);
    if !job.is_empty() {
        out["warnings"] = serde_json::to_value(job).unwrap_or(Value::Null);
    }
    // How far each chimney's top stands above the roof, as `get_project` gives
    // it (`placements.chimneys[].above_roof`), for the object bar.
    if !project.chimneys.is_empty() {
        let above =
            |c: &crate::model::Chimney| crate::edit::facts::above_roof(geos, &c.corners, c.height);
        let tops: Vec<_> = project.chimneys.iter().map(above).collect();
        out["chimney_tops"] = serde_json::to_value(tops).unwrap_or(Value::Null);
    }
    // What of the objects on the roof is unusual or lies under it (INP-007),
    // for the Results panel; the wall values' notices the editor marks live.
    let objects = crate::notices::object_notices(project, &bare, geos);
    if !objects.is_empty() {
        out["object_notices"] = serde_json::to_value(objects).unwrap_or(Value::Null);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::examples;

    #[test]
    fn reports_input_problems_per_edge() {
        let mut p = examples::find("gable").unwrap().project();
        p.parts[0].edges[1].pitch_deg = 0.0;
        p.parts[0].edges[2].overhang = -0.5;
        let v = calc(&p);
        let problems = v["problems"].as_array().unwrap();
        assert_eq!(problems.len(), 2);
        assert_eq!(problems[0]["code"], "pitch_range");
        assert_eq!(problems[0]["item"], "part");
        assert_eq!(problems[0]["edge"], 1);
        assert_eq!(problems[1]["code"], "overhang_negative");
        // The part is not calculated.
        assert_eq!(
            v["parts"][0]["geometry"]["faces"].as_array().unwrap().len(),
            0
        );
    }

    #[test]
    fn the_hand_drawn_faces_are_listed_and_the_listed_areas_add_up_to_the_total() {
        // UX-009: the Results area list had no row for a hand-drawn face
        // although it counts in the total.
        let mut p = examples::find("gable").unwrap().project();
        let alone = calc(&p)["totals"]["roof_area"].as_f64().unwrap();
        let pt = crate::geom::Point2::new;
        p.manual_faces.push(crate::model::ManualFace {
            points: vec![pt(20.0, 0.0), pt(22.0, 0.0), pt(22.0, 3.0)],
            pitch_deg: 60.0,
            label: "Stříška".into(),
            material: 1,
        });
        p.manual_faces.push(crate::model::ManualFace {
            points: vec![pt(30.0, 0.0), pt(34.0, 0.0), pt(34.0, 2.0), pt(30.0, 2.0)],
            pitch_deg: 0.0,
            label: String::new(),
            material: 1,
        });
        let v = calc(&p);
        let faces = v["manual_faces"].as_array().unwrap();
        assert_eq!(faces.len(), 2);
        assert_eq!(faces[0]["label"], "Stříška");
        assert_eq!(faces[0]["pitch_deg"], 60.0);
        assert!((faces[0]["area"].as_f64().unwrap() - 6.0).abs() < 1e-9);
        assert!((faces[1]["area"].as_f64().unwrap() - 8.0).abs() < 1e-9);
        let total = v["totals"]["roof_area"].as_f64().unwrap();
        // The total is what it was plus the faces: display data only.
        assert!((total - alone - 14.0).abs() < 1e-9, "{total} vs {alone}");
        let listed: f64 = v["parts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["quantities"]["roof_area"].as_f64().unwrap())
            .chain(faces.iter().map(|f| f["area"].as_f64().unwrap()))
            .sum();
        assert!((listed - total).abs() < 1e-9, "{listed} vs {total}");
        // Without hand-drawn faces the list is empty.
        let none = calc(&examples::find("gable").unwrap().project());
        assert_eq!(none["manual_faces"], json!([]));
    }

    #[test]
    fn a_chimney_or_opening_without_area_is_a_problem() {
        // ERR-002: four corners on one point, as width 0 gives them.
        let mut p = examples::find("gable").unwrap().project();
        let dot = crate::model::Chimney {
            corners: vec![crate::geom::Point2::new(2.0, 2.0); 4],
            height: 6.0,
        };
        p.chimneys.push(dot.clone());
        p.roof_openings.push(dot);
        let codes: Vec<(String, String)> = p
            .problems()
            .iter()
            .map(|x| (format!("{:?}", x.item), x.code.to_string()))
            .collect();
        assert_eq!(
            codes,
            [
                ("Chimney".to_string(), "bad_size".to_string()),
                ("Opening".to_string(), "bad_size".to_string())
            ]
        );
        // A small real one (2 cm x 2 cm) is fine.
        p.roof_openings.clear();
        p.chimneys[0] = crate::edit::probe::chimney_from_rect(2.0, 2.0, 0.02, 0.02, 0.0, 6.0);
        assert!(p.problems().is_empty(), "{:?}", p.problems());
    }

    /// The objects on and off the roof, once for the Results panel and MCP:
    /// one on no face is off it, one with a problem of its own is left out
    /// of the calculation (MODEL-019), so neither is on it.
    #[test]
    fn the_calc_result_counts_the_objects_on_off_and_left_out() {
        use crate::geom::Point2;
        let mut p = examples::find("gable").unwrap().project();
        let o = p.parts[0].edges[0].start;
        let of = |c: &[(f64, f64)]| crate::model::Chimney {
            corners: (c.iter().map(|&(x, y)| Point2::new(o.x + x, o.y + y))).collect(),
            height: 9.0,
        };
        let sound = |x: f64| of(&[(x, 1.0), (x + 0.5, 1.0), (x + 0.5, 1.5), (x, 1.5)]);
        let bow = of(&[(2.0, 1.0), (4.0, 1.0), (2.5, 2.5), (3.0, 2.5)]);
        let window = |x: f64, width: f64| crate::RoofWindow {
            x: o.x + x,
            y: o.y + 1.0,
            width,
            height: 0.5,
        };
        // Crossing, on the roof, off it, without a size, without corners.
        p.chimneys = vec![
            bow.clone(),
            sound(1.0),
            sound(500.0),
            of(&[(1.0, 1.0); 4]),
            of(&[]),
        ];
        p.roof_openings = vec![bow];
        p.windows = vec![window(5.0, 0.0), window(5.0, 0.5)];
        let v = calc_of(&p, &crate::calc::generate_project(&p));
        assert_eq!(
            v["objects"],
            json!({
                "dormers": { "total": 0, "on_roof": 0, "off_roof": [], "left_out": [] },
                "chimneys": { "total": 5, "on_roof": 1, "off_roof": [2], "left_out": [0, 3, 4] },
                "windows": { "total": 2, "on_roof": 1, "off_roof": [], "left_out": [0] },
                "roof_openings": { "total": 1, "on_roof": 0, "off_roof": [], "left_out": [0] },
            })
        );
        // A dormer is told by its warning, and by its own index only.
        let d = examples::EXAMPLES.iter().map(|e| e.project());
        if let Some(q) = d.into_iter().find(|q| !q.dormers.is_empty()) {
            use crate::check::{RoofWarning, WarningKind as K};
            let mut q = q;
            let one = q.dormers[0].clone();
            q.dormers = vec![one; 4];
            let mut g = crate::result::RoofGeometry::default();
            let named = |kind, dormer, item| RoofWarning {
                dormer,
                item,
                ..RoofWarning::new(kind, 0.0)
            };
            g.warnings = vec![
                named(K::DormerNotCalculated, Some(0), None),
                named(K::DormerOffRoof, Some(2), None),
                named(K::DormerNotCalculated, Some(2), None),
                named(K::DormerOffRoof, None, Some(1)),
                named(K::DormerOffRoof, Some(9), None),
            ];
            assert_eq!(
                calc_of(&q, &[g])["objects"]["dormers"],
                json!({ "total": 4, "on_roof": 2, "off_roof": [2], "left_out": [0] })
            );
        }
    }

    /// The editor's line card reads its figures from the calculation
    /// result: every line of the roof is there, with the length the
    /// results count.
    #[test]
    fn the_calc_result_carries_every_lines_details() {
        let p = examples::find("hip").unwrap().project();
        let geos = crate::calc::generate_project(&p);
        let v = calc_of(&p, &geos);
        let d = v["line_details"].as_array().expect("line_details in calc");
        assert_eq!(d.len(), geos[0].lines.len());
        for l in d {
            assert!(l["counted_length"].as_f64().is_some(), "{l}");
            assert!(!l["faces"].as_array().unwrap().is_empty(), "{l}");
        }
    }

    #[test]
    fn a_valid_project_has_no_problems() {
        let p = examples::find("gable").unwrap().project();
        let v = calc(&p);
        assert!(v["problems"].as_array().unwrap().is_empty());
        assert!(v["totals"]["roof_area"].as_f64().unwrap() > 0.0);
    }

    #[test]
    fn part_lines_are_net_of_deductions_like_the_totals() {
        // MATH-004: a chimney on the ridge books a negative ridge line
        // (DACAD's minus line); the part's figures must match the totals.
        let mut p = Project::new("chimney");
        p.parts.push(crate::examples::standard_roof(
            crate::examples::StandardRoof::Gable,
            12.0,
            8.0,
            40.0,
            3.0,
            0.5,
        ));
        let pt = crate::geom::Point2::new;
        p.chimneys.push(crate::model::Chimney {
            corners: vec![pt(5.0, 3.5), pt(6.0, 3.5), pt(6.0, 4.5), pt(5.0, 4.5)],
            height: 8.0,
        });
        let geos = crate::calc::generate_project(&p);
        // The core draws the ridge outside the chimney (MODEL-019) and has
        // nothing to book.
        assert_eq!(geos[0].minus_lines, vec![]);
        let v = calc(&p);
        // 12 m and the gables' overhangs, less the chimney's metre.
        let ridge = v["totals"]["ridge_length"].as_f64().unwrap();
        assert!((ridge - 12.0).abs() < 1e-3, "{ridge}");
        let part = &v["parts"][0]["quantities"];
        let total = &v["totals"];
        for key in [
            "ridge_length",
            "eave_length",
            "verge_length",
            "abutment_length",
        ] {
            let (a, b) = (part[key].as_f64().unwrap(), total[key].as_f64().unwrap());
            assert!((a - b).abs() < 1e-9, "{key}: part {a}, total {b}");
        }
    }

    /// Audit r24 ARCH-2304: the Results O and W rows come from the core,
    /// each the sum of its codes as `codes` lists them (to the cent), so a
    /// row equals the sum of the parts shown under it.
    #[test]
    fn the_o_and_w_rows_are_the_sums_of_their_listed_codes() {
        let mut p = examples::find("gable").unwrap().project();
        p.chimneys.push(crate::model::Chimney {
            corners: [(5.0, 1.0), (5.6, 1.0), (5.6, 1.6), (5.0, 1.6)]
                .map(|(x, y)| crate::geom::Point2::new(x, y))
                .to_vec(),
            height: 9.0,
        });
        let v = calc(&p);
        let codes = &v["codes"];
        for (group, subs) in crate::quantities::LINE_GROUPS {
            let sum: f64 = subs.iter().filter_map(|c| codes[*c].as_f64()).sum();
            let got = v["code_groups"][group].as_f64().unwrap();
            assert!(
                (got - (sum * 100.0).round() / 100.0).abs() < 1e-9,
                "{group}: {got} {sum}"
            );
            assert!(got > 0.0, "{group}: {v}");
        }
    }
}
