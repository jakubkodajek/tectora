//! `INP-007` over MCP: a dormer in front of the eave and one with a front
//! corner under the roof are refused, and nothing is saved. The house is 12 x 8 m with 40 degrees, its eave at 3 m, without
//! overhangs.

use serde_json::{Value, json};

use super::session::server;
use crate::Server;

fn call(s: &mut Server, id: &str, tool: &str, mut args: Value) -> Result<Value, String> {
    args["id"] = json!(id);
    args["summary"] = json!("x");
    s.call_tool(tool, &args)
}

fn house(s: &mut Server) -> String {
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "House", "type": "gable", "length": 12, "width": 8, "pitch_deg": 40, "eave_height": 3, "overhang": 0, "summary": "start" }),
        )
        .unwrap();
    r["id"].as_str().unwrap().to_string()
}

/// The call is refused with `want`, and the job and its history stay.
fn refused(s: &mut Server, id: &str, want: &str, tool: &str, args: Value) {
    let before = s.store.load(id).unwrap();
    let log = s.store.activity(id).unwrap().len();
    let e = call(s, id, tool, args.clone()).unwrap_err();
    assert!(e.contains(want), "{tool} {args}: {e}");
    assert_eq!(s.store.load(id).unwrap(), before, "{tool} {args} saved");
    assert_eq!(s.store.activity(id).unwrap().len(), log, "{tool} {args}");
}

/// DORM-01.
#[test]
fn a_dormer_in_front_of_the_eave_is_refused_with_and_without_a_direction() {
    let mut s = server();
    let id = house(&mut s);
    for y in [-0.1, -0.3, -0.5, -0.6] {
        let at = json!({ "kind": "gable", "start": [5, y], "width": 2 });
        let mut along = at.clone();
        along["angle_deg"] = json!(0);
        refused(&mut s, &id, "object_off_roof", "add_dormer", along);
        refused(&mut s, &id, "object_off_roof", "add_dormer", at);
    }
}

/// R2A-01: started on the roof by the verge, and by the corner of a hip roof.
#[test]
fn a_dormer_that_runs_past_the_roof_is_refused_with_and_without_a_direction() {
    let mut s = server();
    let gable = house(&mut s);
    let hip = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "Hip", "type": "hip", "length": 12, "width": 8, "pitch_deg": 40, "eave_height": 3, "overhang": 0, "summary": "start" }),
        )
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    for (id, start, deg) in [(&gable, [11.0, 2.0], 0), (&hip, [0.5, 0.6], 270)] {
        let at = json!({ "kind": "gable", "start": start, "width": 2.2 });
        let mut along = at.clone();
        along["angle_deg"] = json!(deg);
        refused(&mut s, id, "object_off_roof", "add_dormer", along);
        refused(&mut s, id, "object_off_roof", "add_dormer", at);
    }
}

/// N-1: a wing in the same outline whose eave is 30 cm higher.
#[test]
fn a_dormer_under_a_wing_of_the_same_outline_is_refused_and_saves_nothing() {
    let mut s = server();
    let (main, wing, gable) = (
        json!({ "pitch_deg": 40 }),
        json!({ "pitch_deg": 60, "eave_height": 3.3 }),
        json!({ "gable": true }),
    );
    let part = json!({
        "name": "House",
        "points": [[0, 0], [3, 0], [3, -5], [8, -5], [8, 0], [12, 0], [12, 8], [0, 8]],
        "defaults": { "pitch_deg": 40, "eave_height": 3, "overhang": 0.5 },
        "edges": [main, wing, gable, wing, main, gable, main, gable],
    });
    let made = s
        .call_tool(
            "create_project",
            &json!({ "name": "T", "parts": [part], "summary": "start" }),
        )
        .unwrap();
    let id = made["id"].as_str().unwrap().to_string();
    let at = |x: f64| json!({ "kind": "gable", "start": [x, 0.5], "width": 2, "angle_deg": 0, "wall_height": 0 });
    refused(&mut s, &id, "dormer_below_roof", "add_dormer", at(0.99));
    call(&mut s, &id, "add_dormer", at(0.4)).unwrap();
}

/// P-1: the front wall goes up through the overhang of the wing, in one outline
/// and where the wing is a building of its own.
#[test]
fn a_dormer_up_through_a_wings_overhang_is_refused_and_saves_nothing() {
    let (main, gable) = (json!({ "pitch_deg": 40 }), json!({ "gable": true }));
    let wing = json!({ "pitch_deg": 60, "eave_height": 3.6 });
    let part = |name: &str, points: Value, edges: Value| {
        json!({
            "name": name, "points": points, "edges": edges,
            "defaults": { "pitch_deg": 40, "eave_height": 3, "overhang": 0.5 },
        })
    };
    let one = part(
        "House",
        json!([
            [0, 0],
            [3, 0],
            [3, -5],
            [8, -5],
            [8, 0],
            [12, 0],
            [12, 8],
            [0, 8]
        ]),
        json!([main, wing, gable, wing, main, gable, main, gable]),
    );
    let house = part(
        "House",
        json!([[0, 0], [12, 0], [12, 8], [0, 8]]),
        json!([main, gable, main, gable]),
    );
    let apart = part(
        "Wing",
        json!([[3, -5], [8, -5], [8, 4], [3, 4]]),
        json!([gable, wing, gable, wing]),
    );
    for parts in [json!([one]), json!([house, apart])] {
        let mut s = server();
        let job = json!({ "name": "T", "parts": parts, "summary": "start" });
        let made = s.call_tool("create_project", &job).unwrap();
        let id = made["id"].as_str().unwrap().to_string();
        let at = |x: f64| json!({ "kind": "gable", "start": [x, 0.1], "width": 2, "angle_deg": 0, "wall_height": 0.3 });
        refused(&mut s, &id, "dormer_below_roof", "add_dormer", at(0.99));
        call(&mut s, &id, "add_dormer", at(0.4)).unwrap();
    }
}

/// DORM-02: added, and moved there.
#[test]
fn a_dormer_across_a_valley_is_refused_and_saves_nothing() {
    let mut s = server();
    let id = house(&mut s);
    call(
        &mut s,
        &id,
        "add_shape_part",
        json!({ "shape": "gable", "at": [3, -5], "length": 5, "width": 9, "pitch_deg": 40, "eave_height": 3, "overhang": 0 }),
    )
    .unwrap();
    call(
        &mut s,
        &id,
        "update_edges",
        json!({ "part": 1, "changes": [{ "indices": [0, 2], "gable": true }, { "indices": [1, 3], "pitch_deg": 40 }] }),
    )
    .unwrap();
    let at = |x: f64| json!({ "kind": "gable", "start": [x, 1], "width": 2, "wall_height": 0.1, "angle_deg": 0 });
    refused(&mut s, &id, "dormer_below_roof", "add_dormer", at(2.9));
    call(&mut s, &id, "add_dormer", at(0.9)).unwrap();
    let to_the_valley =
        json!({ "items": [{ "kind": "dormer", "index": 0 }], "op": "move", "dx": 2, "dy": 0 });
    refused(
        &mut s,
        &id,
        "dormer_below_roof",
        "transform_items",
        to_the_valley,
    );
}
