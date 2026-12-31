//! `INP-005` and `INP-006` over MCP where two buildings meet and beside a
//! stored fault: a refusal saves nothing.

use serde_json::{Value, json};

use super::session::server;
use crate::Server;

/// The 14 x 9 m gable house, 42 degrees, no overhang.
fn house(s: &mut Server) -> String {
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "House", "type": "gable", "length": 14, "width": 9, "pitch_deg": 42, "eave_height": 3, "overhang": 0, "summary": "start" }),
        )
        .unwrap();
    r["id"].as_str().unwrap().to_string()
}

fn taken(s: &mut Server, tool: &str, args: &Value) {
    s.call_tool(tool, args)
        .unwrap_or_else(|e| panic!("{tool}: {e}"));
}

/// Refused with `start`, the job in the library as it was.
fn refused(s: &mut Server, tool: &str, args: &Value, start: &str) {
    let id = args["id"].as_str().unwrap();
    let before = s.store.load(id).unwrap();
    let e = s.call_tool(tool, args).unwrap_err();
    assert!(e.starts_with(start), "{tool}: {e}");
    assert_eq!(s.store.load(id).unwrap(), before, "{tool} saved");
}

/// PAIR-01: a wing 1.34 m from the dormer's start, whose own house's outline
/// is 1.6 m away.
#[test]
fn an_object_half_in_a_dormer_beside_a_wing_is_refused_and_saves_nothing() {
    let mut s = server();
    let id = house(&mut s);
    taken(
        &mut s,
        "add_shape_part",
        &json!({ "id": id, "shape": "gable", "length": 4, "width": 6, "at": [2.8, -5], "pitch_deg": 35, "eave_height": 2.6, "overhang": 0, "summary": "wing" }),
    );
    taken(
        &mut s,
        "add_object",
        &json!({ "id": id, "kind": "chimney", "x": 11.5, "y": 1.9, "width": 0.5, "depth": 0.5, "summary": "x" }),
    );
    let dormer =
        json!({ "id": id, "kind": "gable", "start": [8, 1.6], "width": 2, "summary": "x" });
    taken(&mut s, "add_dormer", &dormer);
    let on = |what: &str| format!("objects_overlap: {what} would lie on dormer 0");
    let half_in = |corner: [f64; 2]| {
        let [x, y] = corner;
        json!([[x, y], [x + 0.5, y], [x + 0.5, y + 0.5], [x, y + 0.5]])
    };
    let chimney = json!([{ "corners": half_in([7.75, 1.9]), "height": 9 }]);
    for (tool, args, want) in [
        (
            "add_object",
            json!({ "id": id, "kind": "window", "x": 7.75, "y": 1.9, "width": 0.5, "height": 0.6, "summary": "x" }),
            on("roof window 0"),
        ),
        (
            "add_object",
            json!({ "id": id, "kind": "roof_opening", "x": 7.6, "y": 1.9, "rotation_deg": 0, "summary": "x" }),
            on("roof opening 0"),
        ),
        (
            "transform_items",
            json!({ "id": id, "op": "move", "dx": -3.75, "dy": 0, "items": [{ "kind": "chimney", "index": 0 }], "summary": "x" }),
            on("chimney 0"),
        ),
        (
            "set_openings",
            json!({ "id": id, "chimneys": chimney, "summary": "x" }),
            on("chimney 0"),
        ),
    ] {
        refused(&mut s, tool, &args, &want);
    }
}
