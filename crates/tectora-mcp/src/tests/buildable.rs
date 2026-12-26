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

fn walls(id: &str, operations: Value) -> Value {
    json!({ "id": id, "summary": "x", "operations": operations })
}

/// `call` is refused with a text that starts with `code:`, and the job and
/// its log stay as they were.
fn refused(s: &mut Server, id: &str, tool: &str, args: &Value, code: &str) {
    let (before, log) = (s.store.load(id).unwrap(), s.store.activity(id).len());
    let e = s.call_tool(tool, args).expect_err(code);
    assert!(e.starts_with(&format!("{code}: ")), "{tool} {args}: {e}");
    assert_eq!(crate::protocol::error_code(&e), code);
    assert_eq!(s.store.load(id).unwrap(), before, "{code}");
    assert_eq!(s.store.activity(id).len(), log, "{code}");
}

#[test]
fn an_outline_no_building_has_is_refused_and_saves_nothing() {
    let mut s = server();
    let id = house(&mut s);
    let bow_tie = json!([[0, 0], [10, 0], [0, 8], [10, 8]]);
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
