//! `INP-007` over MCP: no tool introduces what cannot be a roof, and a write
//! that is refused saves nothing.

use serde_json::{Value, json};

use super::session::server;
use crate::Server;

/// The 10 x 8 m hip house of 35 degrees, eaves at 3 m, 0.5 m of overhang.
fn house(s: &mut Server) -> String {
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "Hip", "type": "hip", "length": 10, "width": 8, "pitch_deg": 35, "eave_height": 3, "overhang": 0.5, "summary": "start" }),
        )
        .unwrap();
    r["id"].as_str().unwrap().to_string()
}

/// The house stored with a direction change at the start of wall `i`, halfway
/// between the wall before and this one: written straight to the library, as
/// no tool makes one (owner decision 2026-12-29).
fn stored(s: &mut Server, i: usize) -> String {
    let id = house(s);
    let mut p = s.store.load(&id).unwrap();
    let mut wall = p.parts[0].edges[i].clone();
    wall.direction_rad = Some((90.0 * i as f64 + 315.0).rem_euclid(360.0).to_radians());
    p.parts[0].edges.insert(i, wall);
    s.store.save(Some(id.clone()), &p).unwrap();
    id
}

fn walls(id: &str, operations: Value) -> Value {
    json!({ "id": id, "summary": "x", "operations": operations })
}

/// `call` is refused with a text that starts with `code:`, and the job and
/// its log stay as they were.
fn refused(s: &mut Server, id: &str, tool: &str, args: &Value, code: &str) {
    let (before, log) = (
        s.store.load(id).unwrap(),
        s.store.activity(id).unwrap().len(),
    );
    let e = s.call_tool(tool, args).expect_err(code);
    assert!(e.starts_with(&format!("{code}: ")), "{tool} {args}: {e}");
    assert_eq!(crate::protocol::error_code(&e), code);
    assert_eq!(s.store.load(id).unwrap(), before, "{code}");
    assert_eq!(s.store.activity(id).unwrap().len(), log, "{code}");
}

#[test]
fn an_outline_no_building_has_is_refused_and_saves_nothing() {
    let mut s = server();
    let id = house(&mut s);
    let bow_tie = json!([[0, 0], [10, 0], [0, 8], [10, 8]]);
    // A corner of the notch on the middle of the wall across from it.
    let notch = json!([[0, 0], [12, 0], [12, 8], [8, 8], [6, 0], [4, 8], [0, 8]]);
    let needle = json!([
        { "op": "insert_point", "after": 0, "x": 5, "y": 0 },
        { "op": "insert_point", "after": 1, "x": 5.01, "y": -40 },
        { "op": "insert_point", "after": 2, "x": 5.02, "y": 0 }
    ]);
    let shift = |d: f64| json!([{ "op": "shift_wall", "index": 0, "distance": d }]);
    for (tool, args, code) in [
        (
            "set_outline",
            json!({ "id": id, "part": 0, "points": bow_tie, "summary": "x" }),
            "walls_cross",
        ),
        (
            "add_part",
            json!({ "id": id, "part": { "points": bow_tie }, "summary": "x" }),
            "walls_cross",
        ),
        (
            "set_outline",
            json!({ "id": id, "part": 0, "points": notch, "summary": "x" }),
            "walls_touch",
        ),
        (
            "add_part",
            json!({ "id": id, "part": { "points": notch }, "summary": "x" }),
            "walls_touch",
        ),
        ("edit_walls", walls(&id, needle), "outline_too_thin"),
        ("edit_walls", walls(&id, shift(-8.0)), "outline_too_thin"),
        ("edit_walls", walls(&id, shift(-9.0)), "wall_past_opposite"),
        ("edit_walls", walls(&id, shift(-20.0)), "wall_past_opposite"),
        (
            "add_part",
            json!({ "id": id, "part": { "points": [[30, 0], [40, 0], [40, 0.02], [30, 0.02]] }, "summary": "x" }),
            "outline_too_thin",
        ),
    ] {
        refused(&mut s, &id, tool, &args, code);
    }
    let jobs = s.store.list().len();
    let e = s
        .call_tool(
            "create_project",
            &json!({ "name": "Bow", "parts": [{ "points": bow_tie }], "summary": "x" }),
        )
        .unwrap_err();
    assert!(e.starts_with("walls_cross: part 0"), "{e}");
    assert_eq!(s.store.list().len(), jobs, "no job made");
    // A list of operations is judged at its end.
    let there_and_back = json!([
        { "op": "shift_wall", "index": 0, "distance": -9 },
        { "op": "shift_wall", "index": 0, "distance": -10 }
    ]);
    s.call_tool("edit_walls", &walls(&id, there_and_back))
        .unwrap();
}

#[test]
fn a_value_out_of_the_fields_bounds_is_refused_on_every_tool() {
    let mut s = server();
    let id = house(&mut s);
    let all = |field: &str, v: Value| {
        let mut change = json!({ "all": true });
        change[field] = v;
        json!({ "id": id, "changes": [change], "summary": "x" })
    };
    let part = |field: &str, v: f64| {
        let mut defaults = json!({});
        defaults[field] = json!(v);
        json!({ "id": id, "summary": "x",
            "part": { "points": [[30, 0], [40, 0], [40, 8], [30, 8]], "defaults": defaults } })
    };
    for (tool, args, code) in [
        ("update_edges", all("overhang", json!(50)), "overhang_range"),
        (
            "update_edges",
            all("eave_height", json!(10000)),
            "eave_range",
        ),
        ("add_part", part("overhang", 50.0), "overhang_range"),
        ("add_part", part("eave_height", 50000.0), "eave_range"),
        (
            "update_edges",
            all("material", json!(99)),
            "material_unknown",
        ),
        (
            "set_tower",
            json!({ "id": id, "center": [30, 0], "width": 2, "base_height": 99999, "summary": "x",
                "tiers": [{ "rise": 2, "top_width": 0 }] }),
            "height_range",
        ),
        (
            "set_tower",
            json!({ "id": id, "center": [30, 0], "width": 2, "base_height": 9, "summary": "x",
                "tiers": [{ "rise": 2, "top_width": 0, "material": 99 }] }),
            "material_unknown",
        ),
    ] {
        refused(&mut s, &id, tool, &args, code);
    }
    for (field, v) in [("overhang", 500), ("eave_height", 50000)] {
        let mut args = json!({ "name": "N", "type": "hip", "length": 10, "width": 8, "pitch_deg": 35, "summary": "x" });
        args[field] = json!(v);
        let e = s.call_tool("create_standard_roof", &args).unwrap_err();
        assert!(e.contains(field), "{e}");
    }
    s.call_tool("update_edges", &all("overhang", json!(20)))
        .unwrap();
}

/// Two writers each move a long wall in by 5 m of the 8 (SEQ-02): the second
/// change is judged on the job as the first one left it.
#[test]
fn a_change_merged_onto_another_writers_is_judged_again() {
    let mut s = server();
    let id = house(&mut s);
    let base = s.store.load(&id).unwrap();
    let shifted = |wall: usize| {
        let mut p = base.clone();
        assert!(tectora_core::edit::transform::offset_wall(
            &mut p.parts[0],
            wall,
            -5.0
        ));
        p
    };
    s.store
        .save_as(Some(id.clone()), &shifted(0), "app", "Front wall in")
        .unwrap();
    let stored = s.store.load(&id).unwrap();
    let e = s
        .commit(Some(&id), Some(&base), &shifted(2), "Back wall in")
        .unwrap_err();
    assert!(e.contains("changed in the app while"), "{e}");
    assert!(e.contains("wall_past_opposite: part 0, edge"), "{e}");
    assert_eq!(s.store.load(&id).unwrap(), stored);
}

/// SEQ-01 over MCP: the revert that would turn the house over.
#[test]
fn a_revert_that_would_turn_the_house_over_is_refused() {
    let mut s = server();
    let id = house(&mut s);
    let shift = |index: usize, distance: f64| {
        walls(
            &id,
            json!([{ "op": "shift_wall", "index": index, "distance": distance }]),
        )
    };
    s.call_tool("edit_walls", &shift(2, 8.0)).unwrap();
    let before = s.store.load(&id).unwrap();
    let mut mine = before.clone();
    assert!(tectora_core::edit::transform::offset_wall(
        &mut mine.parts[0],
        0,
        -10.0
    ));
    s.store.save_checked(&id, &mine, &before).unwrap();
    let e = s
        .call_tool("revert_last_change", &json!({ "id": id, "summary": "x" }))
        .unwrap_err();
    assert!(e.contains("wall_past_opposite"), "{e}");
    assert_eq!(s.store.load(&id).unwrap(), mine);
}

/// A steep pitch is told by the write and by `calc`, not refused.
#[test]
fn a_steep_pitch_is_told() {
    let mut s = server();
    let id = house(&mut s);
    for (pitch, kind) in [(70.0, "steep_pitch"), (85.0, "unusual_pitch")] {
        let w = s.call_tool(
            "update_edges",
            &json!({ "id": id, "changes": [{ "index": 0, "pitch_deg": pitch }], "summary": "x" }),
        )
        .unwrap();
        let r = s.call_tool("calc", &json!({ "id": id })).unwrap();
        assert_eq!(w["input_notices"], r["input_notices"], "the write says it");
        assert_eq!(
            r["input_notices"],
            json!([{ "kind": kind, "part": 0, "edge": 0, "value": pitch }])
        );
    }
}

/// WALL-07, NEW-WALL-01, WALL-02, WALL-05, WALL-06: the reproductions of the
/// second check, each one list of operations; those with a direction change
/// on a job stored with one, as no operation makes it.
#[test]
fn corners_and_direction_changes_in_the_same_list_hide_nothing() {
    let mut s = server();
    let id = house(&mut s);
    let shift = |d: f64| json!({ "op": "shift_wall", "index": 0, "distance": d });
    // The operation that made one is refused by its name.
    let marker = json!([{ "op": "insert_direction_change", "index": 2 }, shift(-3.0)]);
    let before = s.store.load(&id).unwrap();
    let e = s
        .call_tool("edit_walls", &walls(&id, marker))
        .expect_err("no such operation");
    assert!(e.contains("\"insert_direction_change\""), "{e}");
    assert_eq!(s.store.load(&id).unwrap(), before);
    let point = |after: usize, x: f64, y: f64| json!({ "op": "insert_point", "after": after, "x": x, "y": y });
    let delete = |i: usize| json!({ "op": "delete_point", "index": i });
    let past = "wall_past_opposite";
    for (ops, code) in [
        (json!([point(2, 5.0, 8.0), shift(-9.0)]), past),
        (json!([delete(3), shift(-9.0)]), past),
        (json!([delete(2), shift(-20.0)]), past),
        (
            json!([{ "op": "move_point", "index": 2, "x": 9, "y": 9 }, delete(3), shift(-9.5)]),
            past,
        ),
    ] {
        refused(&mut s, &id, "edit_walls", &walls(&id, ops), code);
    }
    for (at, ops, code) in [
        (2, json!([shift(-9.0)]), past),
        (
            2,
            json!([
                point(0, 5.0, 0.0),
                point(1, 5.02, -40.0),
                point(2, 5.04, 0.0)
            ]),
            "outline_too_thin",
        ),
        (2, json!([shift(-7.97)]), "outline_too_thin"),
        (
            0,
            json!([{ "op": "move_point", "index": 3, "x": 5, "y": -5 }]),
            "walls_cross",
        ),
    ] {
        let id = stored(&mut s, at);
        refused(&mut s, &id, "edit_walls", &walls(&id, ops), code);
    }
    // The crossing point of a bow tie given as a corner, twice.
    let bow = json!([[0, 0], [10, 0], [5, 4], [0, 8], [10, 8], [5, 4]]);
    let outline = json!({ "id": id, "part": 0, "points": bow, "summary": "x" });
    refused(&mut s, &id, "set_outline", &outline, "walls_cross");
    // A corner less, or a wall shifted on the way, is no fault.
    for ops in [
        json!([point(2, 5.0, 8.0), shift(-3.0)]),
        json!([delete(3), shift(1.0)]),
        json!([shift(-20.0), shift(-21.0), { "op": "move_point", "index": 2, "x": 5, "y": 9 }]),
    ] {
        s.call_tool("edit_walls", &walls(&id, ops)).unwrap();
    }
    let r = s
        .call_tool(
            "create_project",
            &json!({ "name": "T", "parts": [{ "points": [[0, 0], [10, 0], [5, 8]] }], "summary": "x" }),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    for ops in [
        json!([shift(-20.0)]),
        json!([shift(-16.0)]),
        json!([shift(-9.0)]),
    ] {
        refused(&mut s, &id, "edit_walls", &walls(&id, ops), past);
    }
}

/// WALL-10, NEW-WALL-05: a half-hip without effect is told, by the write, by
/// `calc` and by a copy.
#[test]
fn an_upright_half_hip_is_told_and_a_copy_says_it_too() {
    let mut s = server();
    let r = s.call_tool(
        "create_standard_roof",
        &json!({ "name": "G", "type": "gable", "length": 10, "width": 8, "pitch_deg": 35, "eave_height": 3, "overhang": 0.5, "summary": "x" }),
    )
    .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    let w = s
        .call_tool(
            "update_edges",
            &json!({ "id": id, "summary": "x",
                "changes": [{ "index": 1, "half_hip": { "height": 4, "pitch_deg": 90 } }] }),
        )
        .unwrap();
    let told = json!([{ "kind": "unusual_pitch", "part": 0, "edge": 1, "value": 90.0 }]);
    assert_eq!(w["input_notices"], told);
    let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
    assert_eq!(c["input_notices"], told);
    let copy = s
        .call_tool(
            "duplicate_project",
            &json!({ "id": id, "name": "Copy", "summary": "x" }),
        )
        .unwrap();
    assert_eq!(copy["input_notices"], told);
    let c = s.call_tool("calc", &json!({ "id": copy["id"] })).unwrap();
    assert_eq!(copy.get("warnings"), c.get("warnings"));
}

/// NEW-WALL-02, NEW-WALL-03, NEW-WALL-04 over the tools.
#[test]
fn a_stored_violation_is_put_right_and_lends_nothing() {
    let mut s = server();
    let id = house(&mut s);
    let store = |s: &Server, f: &dyn Fn(&mut tectora_core::Project)| {
        let mut p = s.store.load(&id).unwrap();
        p.parts[0].height = None;
        p.parts[0].edges.iter_mut().for_each(|e| {
            e.eave_height = 3.0;
            e.overhang = 0.5;
        });
        f(&mut p);
        s.store.save_as(Some(id.clone()), &p, "app", "x").unwrap();
    };
    let edges = |change: Value| json!({ "id": id, "changes": [change], "summary": "x" });
    let low = |p: &mut tectora_core::Project| p.parts[0].edges[0].eave_height = -5.0;
    for (tool, args) in [
        (
            "update_edges",
            edges(json!({ "index": 0, "eave_height": 3 })),
        ),
        (
            "update_edges",
            edges(json!({ "all": true, "eave_height": 3 })),
        ),
        (
            "set_part_height",
            json!({ "id": id, "part": 0, "eave_height": 3, "summary": "x" }),
        ),
    ] {
        store(&s, &low);
        s.call_tool(tool, &args).unwrap();
        let p = s.store.load(&id).unwrap();
        assert!(p.parts[0].edges.iter().all(|e| e.eave_height == 3.0));
    }
    store(&s, &|p| p.parts[0].edges[0].overhang = 500.0);
    let args = edges(json!({ "index": 3, "overhang": 400 }));
    refused(&mut s, &id, "update_edges", &args, "overhang_range");
    s.call_tool("update_edges", &edges(json!({ "index": 0, "overhang": 1 })))
        .unwrap();

    let names = |n: Value| json!({ "id": id, "material_names": n, "summary": "x" });
    s.call_tool(
        "set_roof_options",
        &names(json!(["", "", "", "", "", "Zinc"])),
    )
    .unwrap();
    s.call_tool("update_edges", &edges(json!({ "index": 0, "material": 6 })))
        .unwrap();
    refused(
        &mut s,
        &id,
        "set_roof_options",
        &names(json!([])),
        "material_unknown",
    );
}

/// NEW-WALL-03: what the job stores is no excuse for a new building. Each
/// value typed over MCP is refused as in a sound job.
#[test]
fn a_new_building_takes_no_stored_value_for_an_excuse() {
    let mut s = server();
    let id = house(&mut s);
    let sound = s.store.load(&id).unwrap();
    for (field, v, code) in [
        ("overhang", 500, "overhang_range"),
        ("eave_height", 5000, "eave_range"),
        ("material", 99, "material_unknown"),
    ] {
        let mut p = sound.clone();
        let e = &mut p.parts[0].edges[0];
        match field {
            "overhang" => e.overhang = 500.0,
            "eave_height" => e.eave_height = 5000.0,
            _ => e.material = 99,
        }
        s.store.save_as(Some(id.clone()), &p, "app", "x").unwrap();
        let mut defaults = json!({ "pitch_deg": 35, "eave_height": 3, "overhang": 0.5 });
        defaults[field] = json!(v);
        let args = json!({ "id": id, "summary": "x",
            "part": { "points": [[30, 0], [40, 0], [40, 8], [30, 8]], "defaults": defaults } });
        refused(&mut s, &id, "add_part", &args, code);
        // The stored building copied keeps it.
        let copy = json!({ "id": id, "part": 0, "op": "move", "dx": 40, "dy": 0, "copies": 1, "summary": "x" });
        s.call_tool("transform_part", &copy).unwrap();
    }
}

/// NEW-WALL-04: a revert takes the names away under a wall that has one.
#[test]
fn a_revert_that_leaves_a_number_without_its_name_is_refused() {
    let mut s = server();
    let id = house(&mut s);
    let names = json!({ "id": id, "material_names": ["", "", "", "", "", "Zinc"], "summary": "x" });
    s.call_tool("set_roof_options", &names).unwrap();
    let before = s.store.load(&id).unwrap();
    let mut mine = before.clone();
    mine.parts[0].edges[0].material = 6;
    s.store.save_checked(&id, &mine, &before).unwrap();
    let e = s
        .call_tool("revert_last_change", &json!({ "id": id, "summary": "x" }))
        .unwrap_err();
    assert!(e.contains("material_unknown: part 0, edge 0"), "{e}");
    assert_eq!(s.store.load(&id).unwrap(), mine);
}

/// NEW2-WALL-01: the refusal names the wall that was to be shifted.
#[test]
fn a_wall_past_the_opposite_one_is_named_itself() {
    let mut s = server();
    let id = house(&mut s);
    for (i, d) in [(0, -9), (1, -11), (2, -9), (3, -11), (0, -30)] {
        let ops = json!([{ "op": "shift_wall", "index": i, "distance": d }]);
        let e = s.call_tool("edit_walls", &walls(&id, ops)).unwrap_err();
        let want = format!("wall_past_opposite: part 0, edge {i}:");
        assert!(e.starts_with(&want), "{e}");
    }
}

/// R2-WALL-02, R2-WALL-05: half of a straight wall is shifted in no pose, and
/// the refusal names the wall in line with it; a wall that ends in a rounded
/// corner takes the arc along.
#[test]
fn a_wall_is_shifted_parallel_to_itself_or_not_at_all() {
    let mut s = server();
    for deg in [0.0f64, 30.0, 45.0, 137.0] {
        let (sin, cos) = deg.to_radians().sin_cos();
        let mm = |v: f64| (v * 1000.0).round() / 1000.0;
        let at = |x: f64, y: f64| [mm(x * cos - y * sin), mm(x * sin + y * cos)];
        let points = [(0., 0.), (5., 0.), (10., 0.), (10., 8.), (0., 8.)].map(|(x, y)| at(x, y));
        let job = json!({ "name": "Turned", "summary": "x", "parts": [{ "points": points,
            "defaults": { "pitch_deg": 35, "eave_height": 3, "overhang": 0.5 } }] });
        let id = s.call_tool("create_project", &job).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let before = s.store.load(&id).unwrap();
        for d in [0.1, 2.0, -0.5] {
            let shift = json!([{ "op": "shift_wall", "index": 1, "distance": d }]);
            let e = s.call_tool("edit_walls", &walls(&id, shift)).unwrap_err();
            assert!(
                e.contains("wall 0 beside it runs in line"),
                "{deg} {d}: {e}"
            );
            assert!(e.ends_with("(shift_in_line)"), "{deg} {d}: {e}");
            assert_eq!(s.store.load(&id).unwrap(), before);
        }
    }
    let id = house(&mut s);
    let round = json!({ "op": "round_corner", "index": 0, "radius": 1 });
    s.call_tool("edit_walls", &walls(&id, json!([round.clone()])))
        .unwrap();
    // The wall after the arc starts at (1, 0).
    let wall = (s.store.load(&id).unwrap().parts[0].edges.iter())
        .position(|e| (e.start.x, e.start.y) == (1.0, 0.0))
        .unwrap();
    let area = |s: &mut Server, id: &str| {
        let r = s.call_tool("calc", &json!({ "id": id })).unwrap();
        r["total"]["roof_area_m2"].as_f64().unwrap()
    };
    let shift = json!([{ "op": "shift_wall", "index": wall, "distance": 0.5 }]);
    s.call_tool("edit_walls", &walls(&id, shift)).unwrap();
    assert!((area(&mut s, &id) - 126.97).abs() < 0.015);
    let back = json!([{ "op": "shift_wall", "index": wall, "distance": -1.0 }]);
    s.call_tool("edit_walls", &walls(&id, back)).unwrap();
    let shallow = house(&mut s);
    let first = json!({ "op": "shift_wall", "index": 0, "distance": -0.5 });
    s.call_tool("edit_walls", &walls(&shallow, json!([first, round])))
        .unwrap();
    let (a, b) = (area(&mut s, &id), area(&mut s, &shallow));
    assert!((a - b).abs() < 0.015, "{a} {b}");
}

/// MATH-004, MATH-006: a building of just 5 cm may be turned, and a house
/// 50 km out has its roof.
#[test]
fn a_building_is_turned_and_moved_wherever_it_may_stand() {
    let mut s = server();
    let thin = json!({ "name": "Thin", "summary": "x",
        "parts": [{ "points": [[0, 0], [10, 0], [10, 0.05], [0, 0.05]] }] });
    let id = s.call_tool("create_project", &thin).unwrap()["id"].clone();
    for angle in [33, 10, 45] {
        let turn = json!({ "id": id, "part": 0, "op": "rotate", "deg": angle, "summary": "x" });
        s.call_tool("transform_part", &turn).unwrap();
    }
    let id = house(&mut s);
    let calc = |s: &mut Server| s.call_tool("calc", &json!({ "id": id })).unwrap()["total"].clone();
    let near = calc(&mut s)["roof_area_m2"].as_f64().unwrap();
    for op in [
        json!({ "id": id, "part": 0, "op": "move", "dx": 50000, "dy": -50000, "summary": "x" }),
        json!({ "id": id, "part": 0, "op": "rotate", "deg": 33, "summary": "x" }),
    ] {
        s.call_tool("transform_part", &op).unwrap();
    }
    let far = calc(&mut s)["roof_area_m2"].as_f64().unwrap();
    assert!((near - far).abs() < 0.02, "{near} {far}");
}

/// The outer corner of the L example is deleted, though the closing wall runs
/// through the corner of the notch; `calc` tells that it has no roof.
#[test]
fn every_corner_of_the_l_example_can_be_deleted() {
    let mut s = server();
    for index in 0..6 {
        let args = json!({ "example_id": "l-shape", "summary": "start" });
        let made = s.call_tool("create_from_example", &args).unwrap();
        let id = made["id"].as_str().unwrap().to_string();
        let ops = json!([{ "op": "delete_point", "index": index }]);
        s.call_tool("edit_walls", &walls(&id, ops)).unwrap();
        assert_eq!(s.store.load(&id).unwrap().parts[0].edges.len(), 5);
        let calc = s.call_tool("calc", &json!({ "id": id })).unwrap();
        assert_eq!(calc.to_string().contains("not_covered"), index == 0);
    }
}

/// HUNT-005 of the review 2026-12-27: a wall stored with a fault takes every
/// other change, as in the editor (`INP-002`, `INP-007`); a new fault and a
/// worse value are refused.
#[test]
fn a_wall_with_a_stored_fault_takes_another_change() {
    use tectora_core::model::{EdgeDef, HalfHip, PitchBreak};
    fn brk(height: f64) -> PitchBreak {
        PitchBreak {
            height,
            pitch_deg: 20.0,
        }
    }
    type Fault = fn(&mut EdgeDef);
    let faults: [(&str, Fault); 6] = [
        ("break_below_eave", |e| e.breaks = vec![brk(2.0)]),
        ("break_duplicate", |e| e.breaks = vec![brk(4.0), brk(4.0)]),
        ("half_hip_below_eave", |e| {
            e.pitch_deg = 90.0;
            e.half_hip = Some(HalfHip {
                height: 2.0,
                pitch_deg: 50.0,
            });
        }),
        ("pitch_range", |e| e.pitch_deg = 0.0),
        ("eave_negative", |e| e.eave_height = -0.5),
        ("overhang_negative", |e| e.overhang = -0.5),
    ];
    let mut s = server();
    let id = house(&mut s);
    let sound = s.store.load(&id).unwrap();
    let args = |change: Value| json!({ "id": id, "changes": [change], "summary": "x" });
    for (code, fault) in faults {
        let mut stored = sound.clone();
        fault(&mut stored.parts[0].edges[0]);
        let has =
            |p: &tectora_core::Project| (p.parts[0].edges[0].problems()).any(|(c, _)| c == code);
        assert!(has(&stored), "{code}");
        let save = |s: &Server| {
            s.store
                .save_as(Some(id.clone()), &stored, "app", "x")
                .unwrap()
        };
        save(&s);
        s.call_tool("update_edges", &args(json!({ "index": 0, "material": 2 })))
            .unwrap_or_else(|e| panic!("{code}: {e}"));
        let mut want = stored.clone();
        want.parts[0].edges[0].material = 2;
        assert_eq!(s.store.load(&id).unwrap().parts, want.parts, "{code}");
        save(&s);
        s.call_tool(
            "update_edges",
            &args(json!({ "all": true, "overhang": 0.6 })),
        )
        .unwrap_or_else(|e| panic!("{code}: {e}"));
        let now = s.store.load(&id).unwrap();
        assert!(now.parts[0].edges.iter().all(|e| e.overhang == 0.6));
        assert_eq!(has(&now), code != "overhang_negative", "{code}");
        // Another fault beside the stored one is new.
        save(&s);
        let (more, new) = match code {
            "break_duplicate" => (json!([4, 4]), "break_below_eave"),
            _ => (json!([5, 5]), "break_duplicate"),
        };
        let breaks: Vec<Value> = (more.as_array().unwrap().iter())
            .map(|h| json!({ "height": h, "pitch_deg": 25 }))
            .collect();
        let mut change = json!({ "index": 0, "breaks": breaks });
        if new == "break_below_eave" {
            change["eave_height"] = json!(4.5);
        }
        let e = s.call_tool("update_edges", &args(change)).unwrap_err();
        assert!(e.contains(new), "{code}: {e}");
        assert_eq!(s.store.load(&id).unwrap(), stored, "{code}");
    }
    // The same fault made worse is refused by the check of every write.
    let mut stored = sound;
    stored.parts[0].edges[0].overhang = 30.0;
    s.store
        .save_as(Some(id.clone()), &stored, "app", "x")
        .unwrap();
    s.call_tool("update_edges", &args(json!({ "index": 0, "overhang": 25 })))
        .unwrap();
    let worse = args(json!({ "index": 0, "overhang": 40 }));
    refused(&mut s, &id, "update_edges", &worse, "overhang_range");
}
