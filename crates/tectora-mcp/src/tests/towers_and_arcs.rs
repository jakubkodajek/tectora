//! Audit round 3 test review (2026-11-28-towers-r3-2f87935, test.md): MCP
//! cases of towers and arcs the suite did not pin (TEST-003, TEST-005,
//! TEST-008), each named by the mutant it kills.
//! fails on the mutant named.

use serde_json::json;
use tectora_core::store::{Store, now_ms};

use crate::Server;

fn setup() -> (Server, String) {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tectora-mcp-r3-{}-{}-{n}",
        now_ms(),
        std::process::id()
    ));
    let mut s = Server::new(Store::new(dir).unwrap());
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "Test", "type": "gable", "length": 10, "width": 8, "pitch_deg": 40, "summary": "start" }),
        )
        .unwrap();
    (s, r["id"].as_str().unwrap().to_string())
}

/// M296 (and M221 in the core): `pitch_deg` on an upper tier is measured
/// from the tier below it, not from the tower's width.
#[test]
fn m01_a_pitch_on_an_upper_tier_uses_the_tier_below() {
    let (mut s, id) = setup();
    s.call_tool(
        "set_tower",
        &json!({ "id": id, "summary": "t", "center": [5, 4], "width": 4, "base_height": 15,
                 "tiers": [{ "rise": 1, "top_width": 2 }, { "pitch_deg": 60, "top_width": 0 }] }),
    )
    .unwrap();
    let t = &s.store.load(&id).unwrap().towers[0];
    let want = 60f64.to_radians().tan();
    assert!(
        (t.tiers[1].rise - want).abs() < 1e-3,
        "{} vs {want}",
        t.tiers[1].rise
    );
    let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
    assert_eq!(
        c["towers"][0]["tiers"][1]["pitch_deg"],
        json!(60.0),
        "{}",
        c["towers"][0]
    );
}

/// M295: `rise` and `pitch_deg` together are refused and nothing is saved.
#[test]
fn m02_rise_and_pitch_together_are_refused() {
    let (mut s, id) = setup();
    let e = s
        .call_tool(
            "set_tower",
            &json!({ "id": id, "summary": "t", "center": [5, 4], "width": 4, "base_height": 15,
                     "tiers": [{ "rise": 1, "pitch_deg": 60, "top_width": 0 }] }),
        )
        .unwrap_err();
    assert!(e.contains("not both"), "{e}");
    assert!(s.store.load(&id).unwrap().towers.is_empty());
}

/// M291: `reshape_arc` makes the arc of the bulge given (outward 1 m),
/// not only an arc of that many walls.
#[test]
fn m03_reshape_arc_gives_the_bulge_asked_for() {
    let (mut s, id) = setup();
    let p0 = s.store.load(&id).unwrap();
    let (a, b) = (p0.parts[0].edges[0].start, p0.parts[0].edges[1].start);
    s.call_tool(
        "edit_walls",
        &json!({ "id": id, "summary": "a", "part": 0,
        "operations": [{ "op": "bend_wall", "index": 0, "bulge": 2, "segments": 8 }] }),
    )
    .unwrap();
    s.call_tool(
        "edit_walls",
        &json!({ "id": id, "summary": "b", "part": 0,
        "operations": [{ "op": "reshape_arc", "index": 3, "bulge": 1, "segments": 4 }] }),
    )
    .unwrap();
    let p = s.store.load(&id).unwrap();
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l = dx.hypot(dy);
    // Signed distance of every corner from wall 0's line, positive outward (right of a counter-clockwise wall).
    let out: Vec<f64> = p.parts[0]
        .outline()
        .iter()
        .map(|q| ((q.x - a.x) * dy - (q.y - a.y) * dx) / l)
        .collect();
    let far = out.iter().cloned().fold(f64::MIN, f64::max);
    assert!(
        (far - 1.0).abs() < 0.02,
        "the arc's crown is {far} m outside the wall line: {out:?}"
    );
    let run = tectora_core::edit::arcs::arc_run(&p.parts[0], 1).expect("an arc");
    assert!((run.bulge - 1.0).abs() < 2e-3, "{run:?}");
}

/// M299: an arc reshaped across another arc is refused as a bent wall is,
/// and nothing is saved.
#[test]
fn m04_an_arc_reshaped_across_the_outline_is_refused() {
    let (mut s, id) = setup();
    s.call_tool(
        "edit_walls",
        &json!({ "id": id, "summary": "a", "part": 0,
        "operations": [{ "op": "bend_wall", "index": 0, "bulge": -5 }] }),
    )
    .unwrap();
    let n = s.store.load(&id).unwrap().parts[0].edges.len();
    let top = n - 2;
    s.call_tool(
        "edit_walls",
        &json!({ "id": id, "summary": "b", "part": 0,
        "operations": [{ "op": "bend_wall", "index": top, "bulge": -1, "segments": 6 }] }),
    )
    .unwrap();
    let before = s.store.load(&id).unwrap();
    let e = s
        .call_tool(
            "edit_walls",
            &json!({ "id": id, "summary": "c", "part": 0,
            "operations": [{ "op": "reshape_arc", "index": top + 2, "bulge": -5 }] }),
        )
        .unwrap_err();
    assert!(
        e.contains("(arc_invalid)") || e.contains("(arc_touches)"),
        "{e}"
    );
    assert_eq!(s.store.load(&id).unwrap(), before);
}

/// M301: `set_outline` to a smaller outline deletes the tower left on no
/// building and keeps the one still on it.
#[test]
fn m05_set_outline_takes_the_towers_left_outside() {
    let (mut s, id) = setup();
    for c in [[2, 2], [9, 7]] {
        s.call_tool(
            "set_tower",
            &json!({ "id": id, "summary": "t", "center": c, "width": 1, "base_height": 15 }),
        )
        .unwrap();
    }
    s.call_tool(
        "set_outline",
        &json!({ "id": id, "part": 0, "summary": "smaller",
        "points": [[0, 0], [6, 0], [6, 5], [0, 5]] }),
    )
    .unwrap();
    let p = s.store.load(&id).unwrap();
    assert_eq!(p.towers.len(), 1, "{:?}", p.towers);
    assert_eq!(p.towers[0].center.x, 2.0);
}

/// M302: `calc` tells the AI that a tower's roof starts below the roof
/// around it, by how much, and which tower.
#[test]
fn m06_calc_warns_of_a_tower_sunk_into_the_roof_with_its_depth() {
    let (mut s, id) = setup();
    let eave = s.store.load(&id).unwrap().parts[0].edges[0].eave_height;
    s.call_tool(
        "set_tower",
        &json!({ "id": id, "summary": "t", "center": [5, 4], "width": 1,
        "base_height": eave + 1.0, "label": "Lantern" }),
    )
    .unwrap();
    let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
    let text = c.to_string();
    // The ridge over the tower's axis, less the tower's base.
    let ridge = c["parts"][0]["quantities"]["ridge_height"]
        .as_f64()
        .unwrap();
    let depth = ridge - (eave + 1.0);
    assert!(depth > 2.0, "{depth}");
    assert!(text.contains("below this building's roof"), "{text}");
    assert!(
        text.contains(&format!("starts {depth:.2} m below")),
        "{depth:.2}: {}",
        &text[..text.len().min(3000)]
    );
}

/// M71: with tiers of two materials `calc` lists the tower's lines under
/// each material.
#[test]
fn m07_calc_lists_a_towers_lines_by_material() {
    let (mut s, id) = setup();
    s.call_tool(
        "set_tower",
        &json!({ "id": id, "summary": "t", "center": [50, 50], "width": 2, "base_height": 5,
        "tiers": [{ "rise": 2, "top_width": 0, "material": 4 }] }),
    )
    .unwrap();
    let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
    let by = c["total"]["lines_by_material_m"]
        .as_array()
        .unwrap_or_else(|| panic!("no lines_by_material_m: {c}"));
    let slate = by
        .iter()
        .find(|m| m["material"] == 4)
        .unwrap_or_else(|| panic!("{by:?}"));
    assert_eq!(slate["lines_by_dacad_code_m"]["T"], json!(8.0), "{slate}");
}

/// `PROD-007`: with tiles and another covering `calc` gives the app's line
/// rows, the tiles' lines apart from the slate tower's.
#[test]
fn calc_gives_the_apps_line_rows_by_covering() {
    let (mut s, id) = setup();
    let one = s.call_tool("calc", &json!({ "id": id })).unwrap();
    assert!(one["total"].get("covering_lines_m").is_none(), "{one}");
    s.call_tool(
        "set_tower",
        &json!({ "id": id, "summary": "t", "center": [50, 50], "width": 2, "base_height": 5,
        "tiers": [{ "rise": 2, "top_width": 0, "material": 4 }] }),
    )
    .unwrap();
    let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
    let by = &c["total"]["covering_lines_m"];
    // The tower stands apart, so the tiles' eave is the one it was.
    assert_eq!(
        by["tiles"]["codes"]["T"], one["total"]["lines_by_dacad_code_m"]["T"],
        "{c}"
    );
    assert_eq!(by["other"][0]["material"], json!(4), "{c}");
    assert_eq!(by["other"][0]["codes"]["T"], json!(8.0), "{c}");
}

/// `PROD-007` (REV-01 of the hunt 2026-12-31): one `calc` answer agrees with
/// itself about a tower with a tier of no size. Without a real tier of the
/// second covering no field names it; with one the tiles have the 12 m of the
/// break in the lines by material as in the line rows.
#[test]
fn calc_gives_no_line_to_a_tier_of_no_size_in_any_field() {
    let (mut s, _) = setup();
    let mut p = tectora_core::Project::new("tower");
    let tower = |top: u8| {
        json!({ "center": { "x": 0, "y": 0 }, "width": 4, "base_height": 5, "tiers": [
            { "rise": 1, "top_width": 3, "material": 1 },
            { "rise": 0, "top_width": 3, "material": 2 },
            { "rise": 1.5, "top_width": 0, "material": top }] })
    };
    let mut calc = |top: u8| {
        p.towers = vec![serde_json::from_value(tower(top)).unwrap()];
        let id = s.store.save(None, &p).unwrap();
        s.call_tool("calc", &json!({ "id": id })).unwrap()["total"].clone()
    };
    let one = calc(1);
    assert_eq!(one["area_by_material_m2"].as_array().unwrap().len(), 1);
    assert!(one.get("covering_lines_m").is_none(), "{one}");
    assert!(one.get("lines_by_material_m").is_none(), "{one}");
    let two = calc(2);
    let by = two["lines_by_material_m"].as_array().unwrap();
    assert_eq!(by.len(), 2, "{two}");
    let rows = &two["covering_lines_m"];
    assert_eq!(rows["tiles"]["codes"]["c"], json!(12.0), "{two}");
    for (of, shown) in by.iter().zip([&rows["tiles"], &rows["other"][0]]) {
        assert_eq!(of["lines_by_dacad_code_m"], shown["codes"], "{two}");
    }
}

/// `GEO-009` (hunt 2026-12-31, MATH-01): MCP `calc` gives a ridge of 3.495 m
/// between tiles and sheet metal as 3.50 m for both.
#[test]
fn calc_rounds_the_tiles_line_rows_as_the_others() {
    let (mut s, _) = setup();
    let made = s
        .call_tool(
            "create_project",
            &json!({ "name": "half", "summary": "t", "parts": [{
                "points": [[0, 0], [3.495, 0], [3.495, 8], [0, 8]],
                "defaults": { "pitch_deg": 40, "eave_height": 3, "overhang": 0 },
                "edges": [{}, { "gable": true }, { "material": 2 }, { "gable": true }]
            }] }),
        )
        .unwrap();
    let c = s.call_tool("calc", &json!({ "id": made["id"] })).unwrap();
    let by = &c["total"]["covering_lines_m"];
    for code in ["F", "T"] {
        assert_eq!(by["tiles"]["codes"][code], json!(3.5), "{c}");
        assert_eq!(by["other"][0]["codes"][code], json!(3.5), "{c}");
    }
    assert_eq!(c["total"]["lines_by_dacad_code_m"]["F"], json!(3.5), "{c}");
}

/// `GEO-009` (hunt 2026-12-31, MATH-03): MCP `calc` gives a hand-drawn face of
/// 3.5 x 4.33 m as 15.16 m², in its own row as in the total, wherever it
/// lies, and a tower's flat top of that size too.
#[test]
fn calc_gives_an_area_on_half_a_hundredth_as_the_app() {
    for (x, y) in [(0.0, 0.0), (3.3, 7.1), (100.1, 33.3)] {
        let (mut s, _) = setup();
        let made = s
            .call_tool(
                "create_project",
                &json!({ "name": "half", "summary": "t", "parts": [] }),
            )
            .unwrap();
        let id = made["id"].clone();
        let face = json!([[x, y], [x + 3.5, y], [x + 3.5, y + 4.33], [x, y + 4.33]]);
        s.call_tool(
            "set_manual",
            &json!({ "id": id, "summary": "t", "faces": [{ "points": face, "pitch_deg": 0 }] }),
        )
        .unwrap();
        let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
        assert_eq!(c["total"]["roof_area_m2"], json!(15.16), "{c}");
        assert_eq!(c["manual_faces"][0]["area_m2"], json!(15.16), "{c}");
        let t = s
            .call_tool(
                "set_tower",
                &json!({ "id": id, "summary": "t", "center": [x + 30.0, y], "shape": "rectangle",
                    "width": 3.5, "depth": 4.33, "base_height": 5,
                    "tiers": [{ "rise": 1, "top_width": 3.5 }] }),
            )
            .unwrap();
        assert_eq!(t["roof_area_m2"], json!(15.16), "{t}");
        let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
        let t = &c["towers"][0];
        assert_eq!(t["roof_area_m2"], json!(15.16), "{t}");
        assert_eq!(t["flat_top_m2"], json!(15.16), "{t}");
    }
}

/// Audit 2026-12-13 ERR-001: a subnormal curve from an AI client gave a
/// tower of NaN figures (written as null), and the job could not leave the
/// draft. It is a straight tier now: a finite area, and the job moves on.
#[test]
fn a_curve_below_a_micrometre_answers_the_straight_tiers_area() {
    let (mut s, id) = setup();
    let straight = s
        .call_tool(
            "set_tower",
            &json!({ "id": id, "summary": "t", "center": [5, 4], "width": 2, "base_height": 8,
                     "tiers": [{ "rise": 3, "top_width": 0 }] }),
        )
        .unwrap();
    let want = straight["roof_area_m2"]
        .as_f64()
        .unwrap_or_else(|| panic!("{straight}"));
    let r = s
        .call_tool(
            "set_tower",
            &json!({ "id": id, "summary": "t", "index": 0, "center": [5, 4], "width": 2, "base_height": 8,
                     "tiers": [{ "rise": 3, "top_width": 0, "bulge": 5e-324 }] }),
        )
        .unwrap();
    let got = r["roof_area_m2"].as_f64().unwrap_or_else(|| panic!("{r}"));
    assert!(
        got.is_finite() && (got - want).abs() < 0.005,
        "{got} against {want}: {r}"
    );
    let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
    assert!(
        c["total"]["roof_area_m2"]
            .as_f64()
            .is_some_and(f64::is_finite),
        "{c}"
    );
    s.call_tool(
        "update_job",
        &json!({ "id": id, "summary": "offer", "status": "offer" }),
    )
    .unwrap();
    assert_eq!(
        s.store.load(&id).unwrap().job.status,
        tectora_core::model::JobStatus::Offer
    );
}
