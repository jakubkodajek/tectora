//! Round 2 of hunt 2026-12-31-whole-mcp, package core: the same through the
//! MCP tools. A refused write saves nothing.

use serde_json::{Value, json};

use super::session::server;
use crate::Server;

/// 12 x 10 m, 40 degrees, overhang 0.5 m.
fn house(s: &mut Server, kind: &str, eave: f64) -> String {
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "House", "type": kind, "length": 12, "width": 10, "pitch_deg": 40, "eave_height": eave, "overhang": 0.5, "summary": "start" }),
        )
        .unwrap();
    r["id"].as_str().unwrap().to_string()
}

fn call(s: &mut Server, id: &str, tool: &str, mut args: Value) -> Result<Value, String> {
    args["id"] = json!(id);
    args["summary"] = json!("x");
    s.call_tool(tool, &args)
}

/// The refusal of a call, which leaves the job and its history as they were.
fn refused(s: &mut Server, id: &str, tool: &str, args: Value) -> String {
    let before = s.store.load(id).unwrap();
    let log = s.store.activity(id).unwrap().len();
    let e = call(s, id, tool, args.clone()).unwrap_err();
    assert_eq!(s.store.load(id).unwrap(), before, "{tool} {args} saved");
    assert_eq!(s.store.activity(id).unwrap().len(), log, "{tool} {args}");
    e
}

/// CUT-06.
#[test]
fn a_chimney_of_5_cm_is_saved_on_a_half_millimetre() {
    let mut s = server();
    let id = house(&mut s, "gable", 3.0);
    let at =
        json!({ "x": 3.3335, "y": 1, "width": 0.05, "depth": 0.6, "height": 7, "rotation_deg": 0 });
    call(&mut s, &id, "set_openings", json!({ "chimneys": [at] })).unwrap();
    for x in [5.3335, 6.0005, 7.1115] {
        let add = json!({ "kind": "chimney", "x": x, "y": 1, "width": 0.05, "depth": 0.6, "rotation_deg": 0 });
        call(&mut s, &id, "add_object", add.clone()).unwrap();
        for w in [0.0499, 0.049] {
            let mut small = add.clone();
            small["y"] = json!(3);
            small["width"] = json!(w);
            let e = refused(&mut s, &id, "add_object", small);
            assert!(e.contains("0.05"), "{e}");
        }
    }
    assert_eq!(s.store.load(&id).unwrap().chimneys.len(), 4);
    // One moved there or made as narrow there.
    call(
        &mut s,
        &id,
        "add_object",
        json!({ "kind": "chimney", "x": 9.0005, "y": 1, "width": 0.6, "depth": 0.6 }),
    )
    .unwrap();
    for change in [
        json!({ "width": 0.05 }),
        json!({ "x": 9.3335 }),
        json!({ "rotation_deg": 30 }),
    ] {
        let mut args = json!({ "kind": "chimney", "index": 4 });
        args.as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        call(&mut s, &id, "update_opening", args).unwrap();
    }
}

/// OBJ-05.
#[test]
fn a_window_is_placed_at_0_from_the_valley_of_an_l() {
    let mut s = server();
    let r = s
        .call_tool(
            "create_project",
            &json!({ "name": "L", "summary": "x", "parts": [{
                "points": [[0, 0], [14, 0], [14, 6], [7, 6], [7, 13], [0, 13]],
                "defaults": { "pitch_deg": 40, "eave_height": 3, "overhang": 0.5 } }] }),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    call(
        &mut s,
        &id,
        "add_object",
        json!({ "kind": "window", "x": 5.9, "y": 10.5, "width": 0.6, "height": 0.7 }),
    )
    .unwrap();
    call(
        &mut s,
        &id,
        "place_item",
        json!({ "kind": "window", "index": 0, "from_left": 0 }),
    )
    .unwrap();
}

/// HEIGHT-01.
#[test]
fn a_building_made_with_four_decimals_agrees_with_its_eaves_after_a_height() {
    let mut s = server();
    for (eave, height) in [(3.1235, 3.1239), (3.1235, 3.1234), (2.9996, 3.0)] {
        let id = house(&mut s, "gable", eave);
        call(
            &mut s,
            &id,
            "set_part_height",
            json!({ "part": 0, "height": height }),
        )
        .unwrap();
        let part = s.store.load(&id).unwrap().parts.remove(0);
        for e in &part.edges {
            assert_eq!(Some(e.eave_height), part.height, "{eave} {height}");
        }
    }
}

/// HALFHIP-01.
#[test]
fn a_height_that_lifts_a_break_or_half_hip_over_1000_m_saves_nothing() {
    let mut s = server();
    for (kind, change, code) in [
        (
            "hip",
            json!({ "index": 0, "breaks": [{ "height": 995, "pitch_deg": 20 }] }),
            "break_range",
        ),
        (
            "gable",
            json!({ "index": 1, "half_hip": { "height": 995, "pitch_deg": 60 } }),
            "half_hip_range",
        ),
    ] {
        let id = house(&mut s, kind, 3.0);
        call(
            &mut s,
            &id,
            "update_edges",
            json!({ "part": 0, "changes": [change] }),
        )
        .unwrap();
        for to in [
            json!({ "part": 0, "height": 503 }),
            json!({ "part": 0, "eave_height": 20 }),
        ] {
            let e = refused(&mut s, &id, "set_part_height", to);
            assert!(e.contains(code) && e.contains("1000 m"), "{e}");
        }
    }
}

/// R2-K1.
#[test]
fn round_roof_names_the_pitch_limit_and_a_range_it_takes() {
    let mut s = server();
    let id = house(&mut s, "gable", 3.0);
    for (args, says) in [
        (
            json!({ "mode": "ridge", "value": 3.001 }),
            "at least 3.193 m",
        ),
        (
            json!({ "mode": "length", "value": 11.001 }),
            "at least 11.009 m",
        ),
        (json!({ "segments": 30 }), "at most 11"),
    ] {
        let mut ask = json!({ "edge": 0, "tool": "round_roof", "apply": true });
        ask.as_object_mut()
            .unwrap()
            .extend(args.as_object().unwrap().clone());
        let e = refused(&mut s, &id, "roof_helper", ask);
        assert!(
            e.contains(says) && e.contains("under 2 degrees") && !e.contains("cm or mm"),
            "{e}"
        );
    }
    for args in [
        json!({ "mode": "ridge", "value": 3.193 }),
        json!({ "mode": "length", "value": 11.009 }),
        json!({ "segments": 11 }),
    ] {
        let mut ask = json!({ "edge": 0, "tool": "round_roof", "apply": true });
        ask.as_object_mut()
            .unwrap()
            .extend(args.as_object().unwrap().clone());
        call(&mut s, &id, "roof_helper", ask).unwrap();
    }
}
