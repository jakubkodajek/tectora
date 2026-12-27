//! `PAR-004` for every tool that writes: the list of tools is walked, so a
//! new one that puts a design into the library without the answer of
//! `calc` about its roof fails here.

use serde_json::{Value, json};
use tectora_core::store::now_ms;

use super::session::server;
use crate::Server;

/// Tools that take a `summary` but write no design: settings, a job's files,
/// the bundle (its answer has its own test), the trash, the check of a job
/// and bug reports.
const NO_DESIGN: &[&str] = &[
    "update_settings",
    "attach_file",
    "remove_file",
    "export_job",
    "delete_project",
    "start_check",
    "report_finding",
    "finish_check",
    "cancel_check",
    "create_bug_report",
    "send_bug_reports",
    "discard_bug_report",
];

/// Tools whose answer cannot carry both a warning and a notice of the odd
/// job: they start from a design of their own or take everything off.
const OWN_DESIGN: &[&str] = &[
    "create_standard_roof",
    "create_project",
    "create_from_example",
    "clear_roof",
];

fn call(s: &mut Server, tool: &str, mut args: Value) -> Value {
    if !matches!(tool, "calc" | "get_history") {
        args["summary"] = json!("x");
    }
    s.call_tool(tool, &args)
        .unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
}

fn faces() -> Value {
    let face = json!({ "points": [[20, 0], [25, 0], [25, 4], [20, 4]], "pitch_deg": 40 });
    json!([face, face, face])
}

/// A job with a notice (an eave 31 m up), a warning (a face drawn three
/// times) and one object of every kind.
fn odd_job(s: &mut Server) -> String {
    let r = call(
        s,
        "create_standard_roof",
        json!({ "name": "Odd", "type": "gable", "length": 10, "width": 8, "pitch_deg": 40, "eave_height": 31, "overhang": 0.5 }),
    );
    let id = r["id"].as_str().unwrap().to_string();
    let objects = json!({
        "id": id,
        "windows": [{ "x": 7, "y": 1, "width": 0.8, "height": 1.2 }],
        "chimneys": [{ "x": 2, "y": 5.5, "width": 0.5, "depth": 0.5 }],
        "roof_openings": [{ "corners": [[5, 5.5], [5.5, 5.5], [5.5, 6], [5, 6]] }],
    });
    call(s, "set_openings", objects);
    call(
        s,
        "add_dormer",
        json!({ "id": id, "kind": "gable", "start": [2, 1], "width": 2 }),
    );
    call(s, "set_manual", json!({ "id": id, "faces": faces() }));
    id
}

/// The arguments of `tool` for a write of the odd job `id`.
fn arguments(s: &mut Server, tool: &str, id: &str) -> Value {
    let house = json!({ "points": [[40, 0], [50, 0], [50, 8], [40, 8]], "defaults": { "eave_height": 31 } });
    let mut a = match tool {
        "create_standard_roof" => {
            json!({ "name": "N", "type": "hip", "length": 10, "width": 8, "pitch_deg": 40, "eave_height": 31 })
        }
        "create_project" => json!({ "name": "N", "parts": [house] }),
        "create_from_example" => json!({ "example_id": "gable" }),
        "update_edges" => json!({ "changes": [{ "all": true, "pitch_deg": 35 }] }),
        "set_outline" => {
            json!({ "points": [[0, 0], [11, 0], [11, 8], [0, 8]], "defaults": { "eave_height": 31 } })
        }
        "add_part" => json!({ "part": house }),
        "update_job" => json!({ "notes": "n" }),
        "set_openings" => json!({ "windows": [] }),
        "add_object" => {
            json!({ "kind": "window", "x": 8.5, "y": 1, "width": 0.5, "height": 0.5 })
        }
        "revert_last_change" => {
            call(s, "update_job", json!({ "id": id, "notes": "n" }));
            json!({})
        }
        "revert_to" => {
            call(s, "update_job", json!({ "id": id, "notes": "n" }));
            let h = call(s, "get_history", json!({ "id": id }));
            json!({ "ts_ms": h[0]["ts_ms"] })
        }
        "edit_walls" => {
            json!({ "operations": [{ "op": "insert_point", "after": 0, "x": 5, "y": 0 }] })
        }
        "transform_part" => json!({ "op": "move", "dx": 1, "dy": 0 }),
        "transform_items" => {
            json!({ "op": "move", "items": [{ "kind": "chimney", "index": 0 }], "dx": 0.2, "dy": 0 })
        }
        "place_item" => json!({ "kind": "window", "index": 0, "from_eave": 1.5 }),
        "update_opening" => json!({ "kind": "window", "index": 0, "width": 0.7 }),
        "add_shape_part" => {
            json!({ "shape": "gable", "length": 6, "width": 5, "at": [40, 0], "eave_height": 31 })
        }
        "delete_items" => json!({ "items": [{ "kind": "window", "index": 0 }] }),
        "face_to_part" => json!({ "index": 0, "eave_height": 31 }),
        "set_part_height" => json!({ "part": 0, "eave_height": 32 }),
        "set_tower" => {
            json!({ "preset": "pyramid", "center": [60, 0], "width": 3, "base_height": 5 })
        }
        "add_dormer" => json!({ "kind": "shed", "start": [5, 1], "width": 1.2 }),
        "update_dormer" => json!({ "index": 0, "width": 1.8 }),
        "set_manual" => {
            let f = faces();
            json!({ "faces": [f[0], f[1]] })
        }
        "set_roof_options" => json!({ "material_names": ["A"] }),
        "roof_helper" => {
            json!({ "tool": "triangle", "edge": 0, "width": 4, "ridge": 34, "apply": true })
        }
        "duplicate_project" => json!({ "name": "Copy" }),
        "restore_project" => {
            let r = call(s, "delete_project", json!({ "id": id }));
            return json!({ "entry": r["trash"]["entry"] });
        }
        "import_job" => {
            let r = call(s, "export_job", json!({ "id": id }));
            return json!({ "path": r["path"] });
        }
        "clear_roof" | "store_result" => json!({}),
        "set_evidence" => json!({ "readings": [{ "kind": "roof_area", "value": 100 }] }),
        "restore_offer_result" => {
            call(s, "update_job", json!({ "id": id, "status": "offer" }));
            // As if an older engine had stored the offer 2 m2 off.
            let file = s.store.dir.join(format!("{id}.tectora"));
            let mut p = s.store.load(id).unwrap();
            let r = p.result_snapshot.as_mut().unwrap();
            r.engine_version = "0.0.1".into();
            r.roof_area += 2.0;
            std::fs::write(&file, p.to_json().unwrap()).unwrap();
            let origins = s.store.activity_dir().join(format!("{id}.result.json"));
            let text = std::fs::read_to_string(&origins).unwrap();
            let old = text.replace(tectora_core::snapshot::ENGINE_VERSION, "0.0.1");
            std::fs::write(&origins, old).unwrap();
            s.store.mark_reviewed(id, now_ms() + 1000).unwrap();
            s.store.refresh_entry(id).unwrap().expect("recalculated");
            json!({})
        }
        new => panic!("{new} takes a summary: say here how it writes, or why it writes no design"),
    };
    if !matches!(
        tool,
        "create_standard_roof" | "create_project" | "create_from_example"
    ) {
        a["id"] = json!(id);
    }
    a
}

#[test]
fn every_tool_that_writes_a_design_answers_with_what_calc_says() {
    let mut s = server();
    let first = odd_job(&mut s);
    let odd = s.store.load(&first).unwrap();
    let mut walked = 0;
    for t in crate::tools::tools().as_array().unwrap() {
        let tool = t["name"].as_str().unwrap();
        if t["annotations"]["readOnlyHint"] == json!(true) || NO_DESIGN.contains(&tool) {
            continue;
        }
        walked += 1;
        let id = s.store.save_as(None, &odd, "Bot", "odd").unwrap();
        let args = arguments(&mut s, tool, &id);
        let mut r = call(&mut s, tool, args);
        // Some tools give the write's answer under `saved`.
        if r["saved"].is_object() {
            r = r["saved"].take();
        }
        assert!(r["id"].is_string(), "{tool}: no id: {r}");
        let c = call(&mut s, "calc", json!({ "id": r["id"] }));
        let mut warnings = Vec::new();
        for (i, part) in c["parts"].as_array().unwrap().iter().enumerate() {
            for w in part["warnings"].as_array().into_iter().flatten() {
                let mut w = w.clone();
                w["part"] = json!(i);
                warnings.push(w);
            }
        }
        warnings.extend(c["warnings"].as_array().into_iter().flatten().cloned());
        let said = r["warnings"].as_array().cloned().unwrap_or_default();
        assert_eq!(said, warnings, "{tool}: warnings");
        assert_eq!(r["input_notices"], c["input_notices"], "{tool}: notices");
        if !OWN_DESIGN.contains(&tool) {
            assert!(!warnings.is_empty(), "{tool}: the odd job lost its warning");
            assert!(r["input_notices"].is_array(), "{tool}: no notice: {r}");
        }
    }
    assert!(walked > 30, "only {walked} tools walked");
    let _ = std::fs::remove_dir_all(&s.store.dir);
}
