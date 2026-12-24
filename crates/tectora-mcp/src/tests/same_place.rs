//! `INP-005` over MCP: no tool puts one roof object on another.

use serde_json::{Value, json};

use super::session::server;
use crate::Server;

/// The 12 x 8 m gable house, 40 degrees, no overhang, with a chimney from
/// (4, 1) to (5, 2).
fn job(s: &mut Server) -> String {
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "Gable", "type": "gable", "length": 12, "width": 8, "pitch_deg": 40, "eave_height": 3, "overhang": 0, "summary": "start" }),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    s.call_tool(
        "set_openings",
        &json!({ "id": id, "summary": "chimney", "chimneys": [{ "x": 4, "y": 1, "width": 1, "depth": 1, "height": 9 }] }),
    )
    .unwrap();
    id
}

fn tower(id: &str, x: f64, y: f64) -> Value {
    json!({ "id": id, "summary": "tower", "center": [x, y], "width": 1, "base_height": 12,
        "tiers": [{ "rise": 2, "top_width": 0 }] })
}

/// Added, moved, placed as a list or set beside: the same refusal naming
/// both objects, and the job in the library as it was.
#[test]
fn placing_an_object_on_another_is_refused_and_saves_nothing() {
    let mut s = server();
    let id = job(&mut s);
    s.call_tool(
        "add_object",
        &json!({ "id": id, "kind": "window", "x": 8, "y": 1, "summary": "window" }),
    )
    .unwrap();
    s.call_tool("set_tower", &tower(&id, 2.0, 6.0)).unwrap();
    let before = s.store.load(&id).unwrap();
    let on = |it: &str| format!("objects_overlap: {it} would lie on chimney 0");
    let calls = [
        (
            "add_object",
            json!({ "id": id, "kind": "window", "x": 4.5, "y": 1.5, "summary": "x" }),
            on("roof window 1"),
        ),
        (
            "add_object",
            json!({ "id": id, "kind": "roof_opening", "x": 4.5, "y": 1.5, "summary": "x" }),
            on("roof opening 0"),
        ),
        (
            "add_object",
            json!({ "id": id, "kind": "chimney", "x": 4.5, "y": 1.5, "summary": "x" }),
            on("chimney 1"),
        ),
        (
            "transform_items",
            json!({ "id": id, "op": "move", "dx": -3.5, "dy": 0, "summary": "x",
                "items": [{ "kind": "window", "index": 0 }] }),
            on("roof window 0"),
        ),
        (
            "add_dormer",
            json!({ "id": id, "kind": "gable", "start": [4.5, 0.8], "width": 2.0, "summary": "x" }),
            on("dormer 0"),
        ),
        (
            "set_tower",
            tower(&id, 2.5, 6.0),
            "objects_overlap: tower 1 would lie on tower 0".into(),
        ),
    ];
    for (tool, args, want) in calls {
        let e = s.call_tool(tool, &args).unwrap_err();
        assert!(e.starts_with(&want), "{tool}: {e}");
        assert_eq!(s.store.load(&id).unwrap(), before, "{tool} saved");
    }
    // Beside it, wall to wall, it is stored.
    s.call_tool(
        "set_openings",
        &json!({ "id": id, "summary": "beside", "windows": [{ "x": 5, "y": 1, "width": 1, "height": 1 }] }),
    )
    .unwrap();
}

/// Two towers alone are judged too (a job without any other object skips the
/// object rules).
#[test]
fn a_tower_in_a_tower_is_refused_in_a_job_with_nothing_else() {
    let mut s = server();
    let id = job(&mut s);
    s.call_tool(
        "delete_items",
        &json!({ "id": id, "summary": "x", "items": [{ "kind": "chimney", "index": 0 }] }),
    )
    .unwrap();
    s.call_tool("set_tower", &tower(&id, 2.0, 6.0)).unwrap();
    let e = s.call_tool("set_tower", &tower(&id, 2.9, 6.0)).unwrap_err();
    assert!(e.starts_with("objects_overlap: tower 1"), "{e}");
}

/// A job saved with an overlap: calculated with both named, its stored
/// result kept, and put right by moving one of the two.
#[test]
fn a_saved_overlap_is_named_by_calc_and_can_be_moved_apart() {
    let mut s = server();
    let id = job(&mut s);
    s.call_tool("store_result", &json!({ "id": id, "summary": "offer" }))
        .unwrap();
    let mut p = s.store.load(&id).unwrap();
    let stored = p.result_snapshot.clone();
    assert!(stored.is_some());
    p.windows.push(tectora_core::model::RoofWindow {
        x: 4.5,
        y: 1.2,
        width: 1.0,
        height: 1.0,
    });
    s.store.save(Some(id.clone()), &p).unwrap();

    let r = s.call_tool("calc", &json!({ "id": id })).unwrap();
    assert!(r["parts"][0].get("error").is_none(), "{r}");
    let w = &r["parts"][0]["warnings"][0];
    assert_eq!(w["kind"], "objects_overlap", "{r}");
    assert_eq!(
        w["objects"],
        json!([{ "kind": "window", "index": 0 }, { "kind": "chimney", "index": 0 }])
    );
    let text = w["message"].as_str().unwrap();
    assert!(
        text.starts_with("roof window 0 lies on chimney 0 (0-based)"),
        "{text}"
    );

    let shift = |dx: f64| {
        json!({ "id": id, "op": "move", "dx": dx, "dy": 0, "summary": "apart",
            "items": [{ "kind": "window", "index": 0 }] })
    };
    let e = s.call_tool("transform_items", &shift(-0.2)).unwrap_err();
    assert!(e.starts_with("objects_overlap: roof window 0"), "{e}");
    s.call_tool(
        "update_job",
        &json!({ "id": id, "number": "7", "summary": "number" }),
    )
    .unwrap();
    assert_eq!(s.store.load(&id).unwrap().result_snapshot, stored);
    s.call_tool("transform_items", &shift(3.0)).unwrap();
    let r = s.call_tool("calc", &json!({ "id": id })).unwrap();
    assert!(r["parts"][0].get("warnings").is_none(), "{r}");
}

/// The chimney the AI deleted does not come back onto the window the user put
/// there since.
#[test]
fn a_revert_onto_what_the_user_placed_is_refused() {
    let mut s = server();
    let id = job(&mut s);
    s.call_tool(
        "delete_items",
        &json!({ "id": id, "summary": "x", "items": [{ "kind": "chimney", "index": 0 }] }),
    )
    .unwrap();
    let gone = s.store.load(&id).unwrap();
    let mut p = gone.clone();
    p.windows.push(tectora_core::model::RoofWindow {
        x: 4.2,
        y: 1.2,
        width: 0.5,
        height: 0.5,
    });
    tectora_core::commands::check_write(Some(&gone), &p).unwrap();
    s.store.save_checked(&id, &p, &gone).unwrap();
    let ts = s.store.activity(&id).last().unwrap().ts_ms;
    for (tool, args) in [
        ("revert_last_change", json!({ "id": id, "summary": "back" })),
        (
            "revert_to",
            json!({ "id": id, "ts_ms": ts, "summary": "back" }),
        ),
    ] {
        let e = s.call_tool(tool, &args).unwrap_err();
        assert!(
            e.starts_with("objects_overlap: chimney 0 would lie on roof window 0"),
            "{tool}: {e}"
        );
        assert!(e.ends_with("nothing was reverted"), "{tool}: {e}");
        assert_eq!(s.store.load(&id).unwrap(), p, "{tool} saved");
    }
}

// The tests of this file once more with every calculation of their thread
// by Tectora's own core (`calc::with_engine`); see `by_the_own_core!`.
by_the_own_core!(
    placing_an_object_on_another_is_refused_and_saves_nothing,
    a_tower_in_a_tower_is_refused_in_a_job_with_nothing_else,
    a_saved_overlap_is_named_by_calc_and_can_be_moved_apart,
    a_revert_onto_what_the_user_placed_is_refused,
);
