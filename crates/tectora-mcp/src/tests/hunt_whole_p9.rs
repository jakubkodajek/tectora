//! Hunt 2026-12-31-whole-mcp, package P9, through the MCP tools: a refusal
//! of the core's edit helpers saves nothing, and its answers are true.

use serde_json::{Value, json};

use super::session::server;
use crate::Server;

/// 12 x 10 m, 40 degrees, eave 3 m, overhang 0.5 m.
fn house(s: &mut Server, kind: &str) -> String {
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "House", "type": kind, "length": 12, "width": 10, "pitch_deg": 40, "eave_height": 3, "overhang": 0.5, "summary": "start" }),
        )
        .unwrap();
    r["id"].as_str().unwrap().to_string()
}

fn call(s: &mut Server, id: &str, tool: &str, mut args: Value) -> Result<Value, String> {
    args["id"] = json!(id);
    if !matches!(tool, "check_roof" | "get_check") {
        args["summary"] = json!("x");
    }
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

#[test]
fn roof_helper_merges_only_the_walls_its_context_offers() {
    let mut s = server();
    let id = house(&mut s, "hip");
    let c = call(
        &mut s,
        &id,
        "roof_helper",
        json!({ "edge": 0, "tool": "context" }),
    )
    .unwrap();
    assert_eq!(c["mates"], json!([]));
    for target in ["position", "eave", "overhang"] {
        for wall in [1, 2] {
            let e = refused(
                &mut s,
                &id,
                "roof_helper",
                json!({ "edge": 0, "tool": "merge", "target": target, "walls": [wall], "apply": true }),
            );
            assert!(e.contains(&format!("wall {wall}")), "{e}");
        }
    }
}

#[test]
fn roof_helper_gives_a_gable_no_meeting() {
    let mut s = server();
    let id = house(&mut s, "gable");
    let c = call(
        &mut s,
        &id,
        "roof_helper",
        json!({ "edge": 1, "tool": "context" }),
    )
    .unwrap();
    assert_eq!(c["current"], Value::Null);
    let e = refused(
        &mut s,
        &id,
        "roof_helper",
        json!({ "edge": 1, "tool": "parallel", "target": "pitch", "steps": [] }),
    );
    assert!(e.contains("gable") && e.contains("no roof plane"), "{e}");
}

#[test]
fn place_item_takes_a_distance_of_0_at_a_hip_and_get_project_shows_it() {
    let mut s = server();
    for kind in ["window", "chimney"] {
        let id = house(&mut s, "hip");
        call(
            &mut s,
            &id,
            "add_object",
            json!({ "kind": kind, "x": 5, "y": 1, "width": 0.6, "depth": 0.6, "height": if kind == "window" { 0.6 } else { 7.0 } }),
        )
        .unwrap();
        for side in ["from_left", "from_right"] {
            let mut args = json!({ "kind": kind, "index": 0 });
            args[side] = json!(0);
            let r = call(&mut s, &id, "place_item", args).unwrap();
            assert_eq!(r["placement"]["edge"], 0, "{kind} {side}: {r}");
            let at = r["placement"][side].as_f64().unwrap();
            assert!((0.0..=1e-3).contains(&at), "{kind} {side}: {at}");
            // The saved job reads the same.
            let p = s.store.load(&id).unwrap();
            let it = tectora_core::edit::transform::ItemRef {
                kind: serde_json::from_value(json!(kind)).unwrap(),
                index: 0,
            };
            let pl = tectora_core::edit::position::placement(&p, it).unwrap();
            assert_eq!(serde_json::to_value(&pl).unwrap()["edge"], 0);
        }
        let e = refused(
            &mut s,
            &id,
            "place_item",
            json!({ "kind": kind, "index": 0, "from_left": -0.1 }),
        );
        assert!(e.contains("out of range"), "{e}");
    }
}

#[test]
fn a_side_of_49_mm_is_refused_by_every_tool() {
    let mut s = server();
    let bare = house(&mut s, "gable");
    let id = house(&mut s, "gable");
    call(
        &mut s,
        &id,
        "add_object",
        json!({ "kind": "chimney", "x": 3, "y": 1, "width": 0.05, "depth": 0.6, "height": 7 }),
    )
    .unwrap();
    for w in [0.048, 0.049] {
        for (tool, args) in [
            (
                "add_object",
                json!({ "kind": "chimney", "x": 8, "y": 1, "width": w, "depth": 0.6, "height": 7 }),
            ),
            (
                "add_object",
                json!({ "kind": "roof_opening", "x": 8, "y": 1, "width": 0.6, "depth": w }),
            ),
            (
                "update_opening",
                json!({ "kind": "chimney", "index": 0, "width": w }),
            ),
        ] {
            let e = refused(&mut s, &id, tool, args);
            assert!(e.contains("0.05"), "{tool} {w}: {e}");
        }
        let args =
            json!({ "chimneys": [{ "x": 8, "y": 1, "width": w, "depth": 0.6, "height": 7 }] });
        let e = refused(&mut s, &bare, "set_openings", args);
        assert!(e.contains("object_too_small"), "{w}: {e}");
    }
}

#[test]
fn round_roof_says_the_least_radius() {
    let mut s = server();
    let id = house(&mut s, "gable");
    let e = refused(
        &mut s,
        &id,
        "roof_helper",
        json!({ "edge": 0, "tool": "round_roof", "mode": "radius", "value": 5, "apply": true }),
    );
    assert!(e.contains("5.5 m") && e.contains("`value`"), "{e}");
}

#[test]
fn finish_check_refuses_an_item_answered_twice_and_stays_open() {
    let mut s = server();
    let id = house(&mut s, "gable");
    let started = call(&mut s, &id, "start_check", json!({})).unwrap();
    let check = started["check_id"].as_str().unwrap().to_string();
    let list: Vec<Value> = tectora_core::checksession::checklist_codes()
        .iter()
        .map(|c| {
            let mut a = json!({ "item": c, "result": "ok", "note": "looked" });
            if *c == "counts" {
                a["counted"] = json!({ "dormers": 0, "windows": 0, "chimneys": 0 });
            }
            a
        })
        .collect();
    let mut twice = list.clone();
    twice.push(json!({ "item": "counts", "result": "cannot_check", "note": "no plan" }));
    let args = |l: &[Value]| json!({ "check_id": check, "summary": "done", "checklist": l });
    let e = s.call_tool("finish_check", &args(&twice)).unwrap_err();
    assert!(
        e.starts_with("checklist_mismatch") && e.contains("`counts`"),
        "{e}"
    );
    let c = call(&mut s, &id, "get_check", json!({})).unwrap();
    assert_eq!(c["state"], "open", "{c}");
    assert!(s.call_tool("finish_check", &args(&list)).is_ok());
}

#[test]
fn check_roof_names_the_blank_job_fields() {
    let mut s = server();
    let id = house(&mut s, "gable");
    let mut p = s.store.load(&id).unwrap();
    p.job.customer = "Novak".into();
    p.evidence = Some(
        serde_json::from_value(json!({ "sheets": [{ "file": "a.pdf", "role": "roof_plan" }] }))
            .unwrap(),
    );
    s.store
        .save_as(
            Some(id.clone()),
            &p,
            tectora_core::store::USER_ACTOR,
            "job data",
        )
        .unwrap();
    let r = call(&mut s, &id, "check_roof", json!({})).unwrap();
    let item = r["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["code"] == "job_data_missing")
        .expect("told");
    assert_eq!(item["detail"], "number, address", "{item}");
}

#[test]
fn a_height_set_with_four_decimals_agrees_with_its_eaves_in_get_project() {
    let mut s = server();
    let id = house(&mut s, "gable");
    let set = json!({ "part": 0, "height": 3.1235 });
    call(&mut s, &id, "set_part_height", set.clone()).unwrap();
    let r = s.call_tool("get_project", &json!({ "id": id })).unwrap();
    let part = &r["parts"][0];
    let height = part["building_height"]
        .as_f64()
        .unwrap_or_else(|| panic!("{r:#}"));
    for e in part["edges"].as_array().unwrap() {
        assert_eq!(e["eave_height"].as_f64(), Some(height), "{e}");
    }
    let e = refused(&mut s, &id, "set_part_height", set);
    assert!(e.contains("already is"), "{e}");
}
