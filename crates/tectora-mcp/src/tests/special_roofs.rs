//! `INP-007` over MCP for flat roofs, towers and hand-drawn items: what is
//! refused saves nothing, and what is odd is told by the tools.

use serde_json::{Value, json};

use super::session::server;
use crate::Server;

/// The 10 x 8 m gable house of 35 degrees, eaves at 3 m, 0.5 m of overhang.
fn house(s: &mut Server) -> String {
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "House", "type": "gable", "length": 10, "width": 8, "pitch_deg": 35, "eave_height": 3, "overhang": 0.5, "summary": "start" }),
        )
        .unwrap();
    r["id"].as_str().unwrap().to_string()
}

fn ok(s: &mut Server, id: &str, tool: &str, mut args: Value) -> Value {
    args["id"] = json!(id);
    args["summary"] = json!("x");
    s.call_tool(tool, &args)
        .unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
}

/// The call is refused with a text that names `code`, and the job and its log
/// stay as they were.
fn refused(s: &mut Server, id: &str, tool: &str, mut args: Value, code: &str) {
    args["id"] = json!(id);
    args["summary"] = json!("x");
    let (before, log) = (
        s.store.load(id).unwrap(),
        s.store.activity(id).unwrap().len(),
    );
    let e = s.call_tool(tool, &args).expect_err(code);
    assert!(e.contains(code), "{tool} {args}: {e}");
    assert_eq!(s.store.load(id).unwrap(), before, "{code}");
    assert_eq!(s.store.activity(id).unwrap().len(), log, "{code}");
}

fn tower(tiers: Value) -> Value {
    json!({ "center": [5, 4], "width": 2, "base_height": 7, "tiers": tiers })
}

fn dormer() -> Value {
    json!({ "kind": "gable", "start": [4, 1], "width": 2, "wall_height": 1 })
}

/// The warnings of `calc` with this kind, of every building and of the job.
fn told(s: &mut Server, id: &str, kind: &str) -> Vec<Value> {
    let r = s.call_tool("calc", &json!({ "id": id })).unwrap();
    let parts = r["parts"].as_array().unwrap().iter();
    let lists = parts
        .map(|p| &p["warnings"])
        .chain(std::iter::once(&r["warnings"]));
    lists
        .filter_map(Value::as_array)
        .flatten()
        .filter(|w| w["kind"] == kind)
        .cloned()
        .collect()
}

#[test]
fn what_no_flat_roof_or_tower_has_is_refused_and_saves_nothing() {
    let mut s = server();
    let id = house(&mut s);
    let wide = json!([{ "rise": 1, "top_width": 100 }, { "rise": 1, "top_width": 0 }]);
    refused(&mut s, &id, "set_tower", tower(wide), "tower_tier_size");
    ok(
        &mut s,
        &id,
        "set_roof_options",
        json!({ "flat_roof": true }),
    );
    refused(&mut s, &id, "add_dormer", dormer(), "flat_roof_dormer");
    let e = s
        .call_tool("add_dormer", &{
            let mut a = dormer();
            a["id"] = json!(id);
            a["summary"] = json!("x");
            a
        })
        .unwrap_err();
    assert_eq!(crate::protocol::error_code(&e), "flat_roof_dormer");
}

/// SPEC-07: the length of a hip is no negative number.
#[test]
fn the_hip_helper_refuses_a_negative_hip_and_saves_nothing() {
    let mut s = server();
    let r = s.call_tool(
        "create_standard_roof",
        &json!({ "name": "Hip", "type": "hip", "length": 10, "width": 8, "pitch_deg": 35, "eave_height": 3, "overhang": 0.5, "summary": "start" }),
    );
    let id = r.unwrap()["id"].as_str().unwrap().to_string();
    let hip = |v: f64| json!({ "edge": 0, "apply": true, "tool": "hip", "hip": v, "first": 5, "second": 5 });
    refused(&mut s, &id, "roof_helper", hip(-6.0), "no pitches fit");
    refused(&mut s, &id, "roof_helper", hip(0.0), "no pitches fit");
    ok(&mut s, &id, "roof_helper", hip(6.0));
}

/// SPEC-11: a line under the lowered eave names itself; nothing is clamped.
#[test]
fn a_building_is_not_lowered_past_what_stands_on_it() {
    let mut s = server();
    let id = house(&mut s);
    ok(
        &mut s,
        &id,
        "set_part_height",
        json!({ "part": 0, "height": 9 }),
    );
    ok(
        &mut s,
        &id,
        "set_manual",
        json!({ "lines": [{ "a": [1, 1, 2], "b": [9, 1, 2], "code": "X" }] }),
    );
    refused(
        &mut s,
        &id,
        "set_part_height",
        json!({ "part": 0, "height": 6 }),
        "line index 0",
    );
}

/// One writer widens the tower's roof with its shaft, the other narrows the
/// shaft: the job merged of both is judged again (SPEC-04).
#[test]
fn a_tower_merged_onto_another_writers_is_judged_again() {
    let mut s = server();
    let id = house(&mut s);
    let wide = json!({ "center": [100, 100], "width": 60, "base_height": 7, "tiers": [{ "rise": 2, "top_width": 0 }] });
    ok(&mut s, &id, "set_tower", wide);
    let base = s.store.load(&id).unwrap();
    let (mut theirs, mut mine) = (base.clone(), base.clone());
    theirs.towers[0].width = 2.0;
    mine.towers[0].tiers[0].top_width = 60.0;
    s.store
        .save_as(Some(id.clone()), &theirs, "app", "Narrow shaft")
        .unwrap();
    let e = s
        .commit(Some(&id), Some(&base), &mine, "Wide roof")
        .unwrap_err();
    assert!(e.contains("tower_tier_size: tower 0"), "{e}");
    assert_eq!(s.store.load(&id).unwrap(), theirs);
}

/// The other writer makes the roof flat while a dormer is being added: the
/// dormer is judged on the job as it is by then.
#[test]
fn a_change_merged_onto_a_roof_made_flat_is_judged_again() {
    let mut s = server();
    let id = house(&mut s);
    let base = s.store.load(&id).unwrap();
    ok(&mut s, &id, "add_dormer", dormer());
    let mine = s.store.load(&id).unwrap();
    let mut flat = base.clone();
    flat.flat_roof = true;
    s.store
        .save_as(Some(id.clone()), &flat, "app", "Flat roof")
        .unwrap();
    let e = s
        .commit(Some(&id), Some(&base), &mine, "Dormer")
        .unwrap_err();
    assert!(e.contains("flat_roof_dormer: dormer 0"), "{e}");
    assert_eq!(s.store.load(&id).unwrap(), flat);
}

/// SPEC-16: taken over MCP as from the tower dialog, and told by the answer
/// of the write and by `calc`.
#[test]
fn a_tier_on_a_point_is_taken_and_told() {
    let mut s = server();
    let id = house(&mut s);
    let on_point = json!([{ "rise": 2, "top_width": 0 }, { "rise": 1, "top_width": 1 }]);
    let r = ok(&mut s, &id, "set_tower", tower(on_point));
    assert!(r.to_string().contains("tower_tier_on_point"), "{r}");
    let w = told(&mut s, &id, "tower_tier_on_point");
    assert_eq!((w.len(), &w[0]["towers"]), (1, &json!([0])), "{w:?}");
}

/// SEQ-03 and SEQ-04: a house shortened by its wall leaves a porch face and a
/// tower where they were.
#[test]
fn what_a_shortened_house_leaves_behind_is_told() {
    let mut s = server();
    let id = house(&mut s);
    ok(
        &mut s,
        &id,
        "set_manual",
        json!({ "faces": [{ "points": [[10.5, 1], [13, 1], [13, 3], [10.5, 3]], "pitch_deg": 20 }] }),
    );
    ok(
        &mut s,
        &id,
        "set_tower",
        json!({ "center": [10, 6], "width": 2, "base_height": 7 }),
    );
    let kinds = ["manual_without_building", "tower_without_building"];
    for k in kinds {
        assert!(told(&mut s, &id, k).is_empty(), "{k}");
    }
    let r = ok(
        &mut s,
        &id,
        "edit_walls",
        json!({ "part": 0, "operations": [{ "op": "set_length", "index": 0, "length": 4 }] }),
    );
    for k in kinds {
        assert!(r.to_string().contains(k), "{k}: {r}");
        assert_eq!(told(&mut s, &id, k).len(), 1, "{k}");
    }
    assert_eq!(s.store.load(&id).unwrap().towers.len(), 1);
}

/// SEQ-16: the outline from another corner, and the other way round.
#[test]
fn set_outline_keeps_the_walls_by_their_corners() {
    let mut s = server();
    let id = house(&mut s);
    let ridge = |s: &mut Server| {
        let r = s.call_tool("calc", &json!({ "id": id })).unwrap();
        r["total"]["ridge_height_m"].as_f64().unwrap()
    };
    let was = ridge(&mut s);
    let c = s.store.load(&id).unwrap().parts[0].outline();
    let p = |i: usize| json!([c[i].x, c[i].y]);
    for order in [[1, 2, 3, 0], [0, 3, 2, 1], [2, 1, 0, 3]] {
        let points: Vec<Value> = order.iter().map(|&i| p(i)).collect();
        ok(
            &mut s,
            &id,
            "set_outline",
            json!({ "part": 0, "points": points }),
        );
        assert_eq!(ridge(&mut s), was, "{order:?}");
    }
}

/// SEQ-17: the window on the dormer's own roof goes with it and is named; the
/// one on the house stays.
#[test]
fn deleting_a_dormer_deletes_what_lies_on_it() {
    let mut s = server();
    let id = house(&mut s);
    ok(
        &mut s,
        &id,
        "add_dormer",
        json!({ "kind": "gable", "start": [3, 0.5], "width": 4, "wall_height": 1.5 }),
    );
    for (x, y) in [(1.0, 2.0), (3.6, 1.2)] {
        ok(
            &mut s,
            &id,
            "add_object",
            json!({ "kind": "window", "x": x, "y": y, "width": 0.4, "height": 0.4 }),
        );
    }
    let before = s.store.load(&id).unwrap();
    let r = ok(
        &mut s,
        &id,
        "delete_items",
        json!({ "items": [{ "kind": "dormer", "index": 0 }] }),
    );
    assert_eq!(r["removed_with_dormers"]["windows"], json!([1]), "{r}");
    let after = s.store.load(&id).unwrap();
    assert!(after.dormers.is_empty());
    assert_eq!(after.windows, before.windows[..1]);
    // One step back brings all of it.
    ok(&mut s, &id, "revert_last_change", json!({}));
    assert_eq!(s.store.load(&id).unwrap().windows, before.windows);
}

/// OBJ-13: a copy of a dormer is a dormer more on the flat roof; a move is
/// not, and the building goes with its own.
#[test]
fn a_dormer_is_not_copied_on_a_flat_roof() {
    let mut s = server();
    let id = house(&mut s);
    ok(&mut s, &id, "add_dormer", dormer());
    ok(
        &mut s,
        &id,
        "set_roof_options",
        json!({ "flat_roof": true }),
    );
    let by = |copies: u32| json!({ "items": [{ "kind": "dormer", "index": 0 }], "op": "move", "dx": 3, "dy": 0, "copies": copies });
    refused(&mut s, &id, "transform_items", by(1), "flat_roof_dormer");
    ok(&mut s, &id, "transform_items", by(0));
    ok(
        &mut s,
        &id,
        "transform_part",
        json!({ "part": 0, "op": "move", "dx": 20, "dy": 0, "copies": 1 }),
    );
    assert_eq!(s.store.load(&id).unwrap().dormers.len(), 2);
    assert_eq!(told(&mut s, &id, "flat_roof_dormer").len(), 2);
}

/// SEQ-08: the finding's three steps up the slope, the last onto the ridge.
#[test]
fn a_window_moved_onto_the_ridge_is_told() {
    let mut s = server();
    let id = house(&mut s);
    ok(
        &mut s,
        &id,
        "add_object",
        json!({ "kind": "window", "x": 3, "y": 1, "width": 0.8, "height": 1.4 }),
    );
    let step =
        json!({ "items": [{ "kind": "window", "index": 0 }], "op": "move", "dx": 0, "dy": 1 });
    let mut last = Value::Null;
    for _ in 0..3 {
        last = ok(&mut s, &id, "transform_items", step.clone());
    }
    assert!(last.to_string().contains("window_past_face"), "{last}");
    let w = told(&mut s, &id, "window_past_face");
    assert_eq!((w.len(), &w[0]["item"]), (1, &json!(0)), "{w:?}");
    // On the ridge it lies on no face: the list has no row for it and gives
    // the area calc gives. Half a metre lower it is booked whole.
    assert_eq!(w[0]["code"], "no_face", "{w:?}");
    let on_ridge = w[0]["message"].as_str().unwrap().to_string();
    assert!(
        on_ridge.contains("export_list has no row for it"),
        "{on_ridge}"
    );
    assert!(!on_ridge.contains("smaller area"), "{on_ridge}");
    let down =
        json!({ "items": [{ "kind": "window", "index": 0 }], "op": "move", "dx": 0, "dy": -0.5 });
    ok(&mut s, &id, "transform_items", down);
    let w = told(&mut s, &id, "window_past_face");
    assert_eq!((w.len(), w[0].get("code")), (1, None), "{w:?}");
    let over = w[0]["message"].as_str().unwrap();
    assert!(
        over.contains("export_list gives a smaller area than calc"),
        "{over}"
    );
}

#[test]
fn the_tools_tell_what_is_odd_on_flat_roofs_towers_and_hand_drawn_items() {
    let mut s = server();
    let id = house(&mut s);
    ok(&mut s, &id, "add_dormer", dormer());
    let saved = ok(
        &mut s,
        &id,
        "set_manual",
        json!({
            "lines": [
                { "a": [0, 4, 0], "b": [10, 4, 30], "code": "F" },
                { "a": [0, 2, 3], "b": [1, 2, 3], "code": "T", "length": 150 },
                { "a": [0, 1, -5], "b": [1, 1, -5], "code": "K" }
            ],
            "faces": [{ "points": [[0, 0], [200, 0], [200, 200], [0, 200]], "pitch_deg": 80 }]
        }),
    );
    // The answer of the write tells it as well as calc does.
    let text = saved.to_string();
    for (kind, key) in [
        ("line_not_level", "line"),
        ("line_typed_length", "line"),
        ("line_below_ground", "line"),
        ("unusual_face_size", "face"),
        ("unusual_face_pitch", "face"),
    ] {
        assert!(text.contains(kind), "{kind}: {text}");
        let w = told(&mut s, &id, kind);
        assert_eq!(w.len(), 1, "{kind}");
        assert!(w[0][key].is_u64(), "{kind}: {}", w[0]);
        assert!(w[0]["message"].as_str().unwrap().starts_with("note: "));
    }
    ok(
        &mut s,
        &id,
        "set_manual",
        json!({ "lines": [], "faces": [] }),
    );
    ok(
        &mut s,
        &id,
        "add_part",
        json!({ "part": { "points": [[5, 2], [15, 2], [15, 6], [5, 6]], "defaults": { "pitch_deg": 35, "eave_height": 3, "overhang": 0.5 } } }),
    );
    ok(
        &mut s,
        &id,
        "set_roof_options",
        json!({ "flat_roof": true }),
    );
    let twice = told(&mut s, &id, "overlapping_faces");
    assert_eq!(twice.len(), 1, "{twice:?}");
    let r = s.call_tool("calc", &json!({ "id": id })).unwrap();
    assert_eq!(r["objects"]["dormers"]["on_roof"], 0, "{}", r["objects"]);
    ok(
        &mut s,
        &id,
        "update_edges",
        json!({ "part": 0, "changes": [{ "index": 2, "material": 4 }] }),
    );
    let one = told(&mut s, &id, "merged_materials");
    assert_eq!(one[0]["code"], "flat_roof", "{one:?}");
    assert_eq!(one[0]["edges"], json!([0, 2]));
}

/// SEQ-03, SEQ-04: the last building goes and what stays is counted in the
/// answer; with a building left, or nothing left, there is no such word.
#[test]
fn deleting_the_last_building_says_what_stays() {
    let mut s = server();
    let part = json!({ "items": [{ "kind": "part", "index": 0 }] });
    let id = house(&mut s);
    let r = ok(&mut s, &id, "delete_items", part.clone());
    assert!(r["stays_without_building"].is_null(), "{r}");
    let id = house(&mut s);
    let face = json!({ "points": [[14, 0], [18, 0], [18, 4], [14, 4]], "pitch_deg": 20 });
    ok(&mut s, &id, "set_manual", json!({ "faces": [face] }));
    let r = ok(&mut s, &id, "delete_items", part);
    assert_eq!(
        r["stays_without_building"],
        json!({ "manual_lines": 0, "manual_faces": 1, "towers": 0 }),
        "{r}"
    );
    assert!(told(&mut s, &id, "manual_without_building").is_empty());
}

/// GEO-012: the write whose pitch takes the roof away from a line laid on it
/// says so, and the next one does not again.
#[test]
fn a_line_the_pitch_moved_away_from_is_told() {
    let mut s = server();
    let id = house(&mut s);
    let line = json!({ "a": [2, 0], "b": [5, 3], "code": "K" });
    let r = ok(&mut s, &id, "set_manual", json!({ "lines": [line] }));
    assert!(r["lines_off_roof"].is_null(), "{r}");
    let to = |deg: u32| json!({ "part": 0, "changes": [{ "indices": [0, 2], "pitch_deg": deg }] });
    let r = ok(&mut s, &id, "update_edges", to(20));
    let off = r["lines_off_roof"].as_array().unwrap();
    assert_eq!(off.len(), 1, "{r}");
    assert_eq!(
        (&off[0]["line"], &off[0]["kind"]),
        (&json!(0), &json!("line_off_roof"))
    );
    assert!(off[0]["message"].as_str().unwrap().starts_with("note: "));
    let r = ok(&mut s, &id, "update_edges", to(25));
    assert!(r["lines_off_roof"].is_null(), "{r}");
    // Back to the pitch it was drawn at, it lies on the roof again.
    let r = ok(&mut s, &id, "update_edges", to(35));
    assert!(r["lines_off_roof"].is_null(), "{r}");
}

/// SPEC-06 and NEW2-SPECIAL-01 as an AI draws them, with `[x, y]` ends.
#[test]
fn a_line_given_in_plan_along_a_tower_or_an_abutment_is_told() {
    let mut s = server();
    let id = house(&mut s);
    ok(
        &mut s,
        &id,
        "set_tower",
        json!({ "preset": "pyramid", "center": [5, 4], "width": 2, "base_height": 7, "overhang": 0.3 }),
    );
    let line = json!({ "a": [3.7, 2.7], "b": [6.3, 2.7], "code": "T" });
    let r = ok(&mut s, &id, "set_manual", json!({ "lines": [line] }));
    assert!(r.to_string().contains("doubled_line"), "{r}");
    let w = told(&mut s, &id, "doubled_line");
    assert!(
        (w[0]["value"].as_f64().unwrap() - 2.6).abs() < 0.01,
        "{w:?}"
    );
}

/// R2-UI-01, -02 and -03 over MCP: on the foot of a tower without overhang an
/// abutment is laid on the foot; the ridge drawn over is told after another
/// pitch too, in the write and in `calc`; the tower that goes names its line.
#[test]
fn a_line_is_told_after_the_roof_or_the_tower_under_it_went() {
    let mut s = server();
    let id = house(&mut s);
    let tower = json!({ "preset": "pyramid", "center": [5, 4], "width": 2, "base_height": 8 });
    ok(&mut s, &id, "set_tower", tower);
    let lines = json!([
        { "a": [4, 3], "b": [6, 3], "code": "WV" },
        { "a": [4, 3], "b": [6, 3], "code": "T" },
        { "a": [0, 4], "b": [3, 4], "code": "F" },
    ]);
    ok(&mut s, &id, "set_manual", json!({ "lines": lines }));
    let stored = s.store.load(&id).unwrap().manual_lines;
    assert!(stored[0].a[2] < 6.0, "{stored:?}");
    assert_eq!(stored[1].a[2], 8.0);
    assert_eq!(told(&mut s, &id, "doubled_line").len(), 3);
    let steeper = json!({ "part": 0, "changes": [{ "indices": [0, 2], "pitch_deg": 38 }] });
    let r = ok(&mut s, &id, "update_edges", steeper);
    assert!(r.to_string().contains("doubled_line"), "{r}");
    assert_eq!(told(&mut s, &id, "doubled_line").len(), 3);
    let part = json!({ "items": [{ "kind": "tower", "index": 0 }] });
    let r = ok(&mut s, &id, "delete_items", part);
    let off = r["lines_off_roof"].as_array().unwrap();
    assert_eq!(off.len(), 1, "{r}");
    assert_eq!(off[0]["line"], 1);
}

/// R2-UI-09: a strip along the eave that runs past the corner of the house is
/// stored as it is given.
#[test]
fn a_strip_past_the_end_of_the_eave_keeps_its_area() {
    let mut s = server();
    let id = house(&mut s);
    let points = [[2.0, -0.74], [30.0, -0.74], [30.0, -0.5], [2.0, -0.5]];
    let face = json!({ "points": points, "pitch_deg": 0 });
    let r = ok(&mut s, &id, "set_manual", json!({ "faces": [face] }));
    assert!(r["faces_on_roof"].is_null(), "{r}");
    let stored = s.store.load(&id).unwrap().manual_faces[0].clone();
    assert_eq!(stored.points.len(), 4);
    assert!((stored.area() - 28.0 * 0.24).abs() < 1e-9);
}

/// NEW2-SPECIAL-02: the answer of the delete names the line the dormer's roof
/// carried.
#[test]
fn deleting_a_dormer_names_the_lines_drawn_on_it() {
    let mut s = server();
    let id = house(&mut s);
    ok(&mut s, &id, "add_dormer", dormer());
    let d = s.store.load(&id).unwrap().dormers[0].clone();
    let (a, b) = (d.edges[0].start, d.end);
    let x = (a.x + b.x) / 2.0;
    let line = json!({ "a": [x, a.y + 0.1], "b": [x, a.y + 0.6], "code": "F" });
    ok(&mut s, &id, "set_manual", json!({ "lines": [line] }));
    let part = json!({ "items": [{ "kind": "dormer", "index": 0 }] });
    let r = ok(&mut s, &id, "delete_items", part);
    assert_eq!(r["lines_off_roof"][0]["line"], 0, "{r}");
    assert_eq!(s.store.load(&id).unwrap().manual_lines.len(), 1);
}

/// R2-WALL-01: an L house with two gables given 5 m further on, turned by a
/// right angle, enlarged: the roof of the house, nothing new and nothing lost.
#[test]
fn set_outline_moves_a_house_with_its_roofs() {
    let mut s = server();
    let l = [
        [0.0, 0.0],
        [12.0, 0.0],
        [12.0, 5.0],
        [5.0, 5.0],
        [5.0, 12.0],
        [0.0, 12.0],
    ];
    let gables = json!([{}, { "gable": true }, {}, {}, { "gable": true }, {}]);
    let make = |s: &mut Server, points: &[[f64; 2]]| {
        let r = s
            .call_tool(
                "create_project",
                &json!({ "name": "L", "summary": "x", "parts": [{ "points": points, "edges": gables,
                    "defaults": { "pitch_deg": 35, "eave_height": 3, "overhang": 0.5 } }] }),
            )
            .unwrap();
        r["id"].as_str().unwrap().to_string()
    };
    let figures = |s: &mut Server, id: &str| {
        let r = s.call_tool("calc", &json!({ "id": id })).unwrap();
        let t = &r["total"];
        json!([
            t["roof_area_m2"],
            t["ridge_height_m"],
            t["lines_by_dacad_code_m"]
        ])
    };
    let big = l.map(|[x, y]| [1.5 * x, 1.5 * y]);
    let built = make(&mut s, &big);
    let grown = figures(&mut s, &built);
    let id = make(&mut s, &l);
    let was = figures(&mut s, &id);
    for (points, want) in [
        (l.map(|[x, y]| [x + 5.0, y + 5.0]), &was),
        (l.map(|[x, y]| [-y, x]), &was),
        (l.map(|[x, y]| [-x, -y]), &was),
        (l, &was),
        (big, &grown),
    ] {
        let r = ok(&mut s, &id, "set_outline", json!({ "points": points }));
        assert!(r.get("new_walls").is_none(), "{r}");
        assert_eq!(&figures(&mut s, &id), want, "{points:?}");
    }
}

/// R2-WALL-06: the same corners change nothing, a stored direction change
/// included.
#[test]
fn set_outline_with_the_same_corners_changes_nothing() {
    let mut s = server();
    let id = house(&mut s);
    let c = s.store.load(&id).unwrap().parts[0].outline();
    // Stored with one: no tool makes it (`INP-007`).
    let mut was = s.store.load(&id).unwrap();
    let mut wall = was.parts[0].edges[0].clone();
    wall.direction_rad = Some(f64::to_radians(315.0));
    was.parts[0].edges.insert(0, wall);
    s.store.save(Some(id.clone()), &was).unwrap();
    let points: Vec<Value> = c.iter().map(|p| json!([p.x, p.y])).collect();
    let _ = s.call_tool(
        "set_outline",
        &json!({ "id": id, "summary": "x", "points": points }),
    );
    assert_eq!(s.store.load(&id).unwrap().parts, was.parts);
}

/// GAP-MATH-002: the walls of a bay get the eave of the house, not the gable
/// that was stored last, and the answer names them.
#[test]
fn set_outline_gives_a_new_wall_an_eave_and_names_it() {
    let mut s = server();
    let id = house(&mut s);
    let last = s.store.load(&id).unwrap().parts[0].edges[3].clone();
    assert!(last.is_gable());
    let bay = json!([
        [0, 0],
        [3, 0],
        [3, -2],
        [6, -2],
        [6, 0],
        [10, 0],
        [10, 8],
        [0, 8]
    ]);
    let r = ok(&mut s, &id, "set_outline", json!({ "points": bay }));
    // The longer piece of the front wall (6 to 10) is the old one.
    assert_eq!(r["new_walls"], json!([0, 1, 2, 3]), "{r}");
    let e = s.store.load(&id).unwrap().parts[0].edges.clone();
    for new in &e[..4] {
        assert_eq!((new.pitch_deg, new.overhang), (35.0, 0.5));
    }
    assert!(e[5].is_gable() && e[7].is_gable());
    // `defaults` say otherwise.
    let id = house(&mut s);
    let r = ok(
        &mut s,
        &id,
        "set_outline",
        json!({ "points": bay, "defaults": { "pitch_deg": 20 } }),
    );
    assert_eq!(r["new_walls"], json!([0, 1, 2, 3]), "{r}");
    let e = s.store.load(&id).unwrap().parts[0].edges.clone();
    assert_eq!((e[0].pitch_deg, e[4].pitch_deg), (20.0, 35.0));
}

/// R2-WALL-03: a turret on any corner of the house moves, rises and is
/// deleted with it.
#[test]
fn a_corner_turret_goes_with_its_house() {
    let mut s = server();
    for k in 0..4 {
        let id = house(&mut s);
        let c = s.store.load(&id).unwrap().parts[0].edges[k].start;
        ok(
            &mut s,
            &id,
            "set_tower",
            json!({ "preset": "pyramid", "center": [c.x, c.y], "width": 3, "base_height": 4.5 }),
        );
        ok(
            &mut s,
            &id,
            "transform_part",
            json!({ "part": 0, "op": "move", "dx": 30, "dy": 0 }),
        );
        ok(
            &mut s,
            &id,
            "set_part_height",
            json!({ "part": 0, "height": 6 }),
        );
        let t = s.store.load(&id).unwrap().towers[0].clone();
        assert_eq!((t.center.x, t.base_height), (c.x + 30.0, 7.5), "corner {k}");
        let r = ok(
            &mut s,
            &id,
            "delete_items",
            json!({ "items": [{ "kind": "part", "index": 0 }] }),
        );
        assert_eq!(r["removed_with_parts"]["towers"], json!([0]), "{r}");
    }
}

/// R3-UI-01: a house copied with the lines on its eaves has the figures of two
/// such houses; the lines are laid on the eaves by `set_manual` itself.
#[test]
fn a_copied_house_takes_the_lines_on_its_eaves() {
    let mut s = server();
    let id = house(&mut s);
    let lines = json!([
        { "code": "WV", "a": [2, -0.5], "b": [8, -0.5] },
        { "code": "WV", "a": [2, 8.5], "b": [8, 8.5] }
    ]);
    ok(&mut s, &id, "set_manual", json!({ "lines": lines }));
    let counted = |s: &mut Server| {
        let r = s.call_tool("calc", &json!({ "id": id })).unwrap();
        r["total"]["lines_by_dacad_code_m"]["WV"].as_f64().unwrap()
    };
    assert_eq!(counted(&mut s), 12.0);
    let copy = json!({ "part": 0, "op": "move", "dx": 30, "copies": 1 });
    let r = ok(&mut s, &id, "transform_part", copy);
    assert!(r["lines_off_roof"].is_null(), "{r}");
    assert_eq!(counted(&mut s), 24.0);
}

/// The Z house of OUTLINE-01: north-south walls gables, past (6,12)-(6,8) the
/// roof goes on; a corner inside its south wall.
const Z_HOUSE: [[f64; 2]; 9] = [
    [0.0, 0.0],
    [4.0, 0.0],
    [8.0, 0.0],
    [8.0, 4.0],
    [14.0, 4.0],
    [14.0, 12.0],
    [6.0, 12.0],
    [6.0, 8.0],
    [0.0, 8.0],
];

fn z_house(s: &mut Server) -> String {
    let gable = json!({ "gable": true });
    let on = json!({ "gable": true, "roof_continues": true });
    let edges = json!([{}, {}, gable, {}, gable, {}, on, {}, gable]);
    let r = s
        .call_tool(
            "create_project",
            &json!({ "name": "Z", "summary": "x", "parts": [{ "points": Z_HOUSE, "edges": edges,
                "defaults": { "pitch_deg": 40, "eave_height": 3, "overhang": 0.5 } }] }),
        )
        .unwrap();
    r["id"].as_str().unwrap().to_string()
}

/// The corners of the Z house moved by `by`, without (4,0) where `dropped`.
fn z_points(by: [f64; 2], dropped: bool) -> Value {
    let points: Vec<_> = (Z_HOUSE.iter())
        .filter(|&&p| !(dropped && p == [4.0, 0.0]))
        .map(|p| [p[0] + by[0], p[1] + by[1]])
        .collect();
    json!(points)
}

/// OUTLINE-01: an outline moved by (5,2) that leaves a corner out gives every
/// wall the roof that it has where only the corner is left out. The roof goes
/// on past the same wall, and nothing is told of it or as a new wall.
#[test]
fn set_outline_moves_a_house_and_drops_a_corner_with_its_roofs() {
    let mut s = server();
    let (here, gone) = (z_house(&mut s), z_house(&mut s));
    for (id, by) in [(&here, [0.0, 0.0]), (&gone, [5.0, 2.0])] {
        let r = ok(
            &mut s,
            id,
            "set_outline",
            json!({ "points": z_points(by, true) }),
        );
        assert!(r.get("new_walls").is_none(), "{by:?}: {r}");
        let changes = r["changes"].as_array().unwrap();
        assert!(
            changes.iter().all(|c| c["field"] != "roof_continues"),
            "{by:?}: {r}"
        );
        // 4.5 m in plan from the eave up to the ridge at 40 degrees.
        let left_out = &r["quantities"]["uncounted_lines_m"]["total"];
        assert_eq!(left_out, 5.87, "{by:?}: m uncounted");
    }
    let mut want = s.store.load(&here).unwrap().parts[0].clone();
    for e in &mut want.edges {
        e.start.x += 5.0;
        e.start.y += 2.0;
    }
    assert_eq!(s.store.load(&gone).unwrap().parts[0], want);
}

/// A roof window is where a plain move by `set_outline` leaves it, also when
/// the same call leaves a corner out.
#[test]
fn set_outline_that_drops_a_corner_treats_a_window_as_a_plain_move() {
    let mut s = server();
    let windows = [false, true].map(|dropped| {
        let id = z_house(&mut s);
        // On the south plane of the west wing, before and after the move.
        ok(
            &mut s,
            &id,
            "add_object",
            json!({ "kind": "window", "x": 6.5, "y": 3, "width": 0.6, "height": 0.8 }),
        );
        let points = z_points([5.0, 2.0], dropped);
        ok(&mut s, &id, "set_outline", json!({ "points": points }));
        s.store.load(&id).unwrap().windows
    });
    assert_eq!(windows[0].len(), 1);
    assert_eq!(windows[1], windows[0]);
}
