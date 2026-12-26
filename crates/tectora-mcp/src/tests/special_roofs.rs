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
    let (before, log) = (s.store.load(id).unwrap(), s.store.activity(id).len());
    let e = s.call_tool(tool, &args).expect_err(code);
    assert!(e.contains(code), "{tool} {args}: {e}");
    assert_eq!(s.store.load(id).unwrap(), before, "{code}");
    assert_eq!(s.store.activity(id).len(), log, "{code}");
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
    let on_point = json!([{ "rise": 2, "top_width": 0 }, { "rise": 2, "top_width": 3 }, { "rise": 1, "top_width": 0 }]);
    refused(&mut s, &id, "set_tower", tower(wide), "tower_tier_size");
    refused(
        &mut s,
        &id,
        "set_tower",
        tower(on_point),
        "tower_tier_on_point",
    );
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
