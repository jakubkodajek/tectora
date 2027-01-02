//! What `parity.rs` cannot see (hunt 2026-12-31-whole-mcp, TEST-08): a path
//! that `docs/ui-mcp-parity.json` names is there, but its value is null or an
//! empty list, so an AI client reads nothing where the user sees a fact. Every
//! path is asked of one job that holds something of every kind.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};

use tectora_core::checksession::DecisionKind;
use tectora_core::store::now_ms;

use super::SETTINGS_FILE;
use super::session::server;
use crate::Server;

fn call(s: &mut Server, tool: &str, mut args: Value) -> Value {
    args["summary"] = json!("s");
    s.call_tool(tool, &args)
        .unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
}

/// The job: a house 16 x 8 m with a half-hip on a clad gable, a gable where
/// the roof goes on and a pitch break, two chimneys, two roof windows, two
/// openings, two dormers, a tower, a hand-drawn face and line, a stored
/// result of an offer, readings and a finished check with one finding; an
/// L-shaped house beside it (walls 0 and 2 look the same way); a roof window
/// beside every roof, as only a file can have it; a damaged file in the library.
fn busy_job(s: &mut Server) -> String {
    let job = json!({ "number": "P-8", "customer": "Parity", "address": "Here 1" });
    let args = json!({ "name": "Values", "type": "gable", "length": 16, "width": 8,
                       "pitch_deg": 40, "eave_height": 3, "overhang": 0.5,
                       "notes": "parity values", "job": job });
    let r = call(s, "create_standard_roof", args);
    let id = r["id"].as_str().unwrap().to_string();
    // The user has seen the start, so the review lists what follows.
    let ts = s.store.activity_items(&id).unwrap()[0].ts_ms;
    s.store.mark_reviewed(&id, ts).unwrap();
    let mut write = |tool: &str, mut args: Value| {
        args["id"] = json!(id);
        call(s, tool, args)
    };
    for (kind, x, y) in [
        ("chimney", 6.0, 5.0),
        ("chimney", 8.0, 6.0),
        ("window", 9.0, 1.0),
        ("window", 11.0, 1.0),
        ("roof_opening", 2.0, 0.5),
        ("roof_opening", 2.0, 2.0),
    ] {
        write("add_object", json!({ "kind": kind, "x": x, "y": y }));
    }
    let wing = json!([[40, 0], [46, 0], [46, 2], [52, 2], [52, 8], [40, 8]]);
    let values = json!({ "pitch_deg": 40, "eave_height": 3, "overhang": 0.5 });
    let part = json!({ "name": "L", "points": wing, "defaults": values });
    write("add_part", json!({ "part": part }));
    // The first one rises over the ridge, 6.78 m high with its overhang.
    for (x, eave) in [(4.0, 6.5), (12.0, 5.0)] {
        let dormer = json!({ "kind": "gable", "start": [x, 6.5], "angle_deg": 180,
                             "width": 1.6, "eave_height": eave });
        write("add_dormer", dormer);
    }
    let tower =
        json!({ "center": [14, 2.5], "width": 1.2, "base_height": 8.5, "preset": "pyramid" });
    write("set_tower", tower);
    let face = json!({ "points": [[24, 0], [28, 0], [28, 3], [24, 3]], "pitch_deg": 30,
                       "label": "porch" });
    let line = json!({ "a": [24, 0, 0], "b": [28, 0, 0], "code": "T" });
    write("set_manual", json!({ "faces": [face], "lines": [line] }));
    // The half-hip starts above the ridge: an input notice.
    let changes = json!([
        { "index": 1, "clad": true, "half_hip": { "height": 9.5, "pitch_deg": 50 } },
        { "index": 2, "breaks": [{ "height": 5.8, "pitch_deg": 30 }] },
        { "index": 3, "roof_continues": true },
    ]);
    write("update_edges", json!({ "changes": changes }));
    write("update_job", json!({ "status": "offer" }));
    write("store_result", json!({}));
    recalculated_by_the_app(s, &id);
    let mut write = |tool: &str, mut args: Value| {
        args["id"] = json!(id);
        call(s, tool, args)
    };
    // After the offer, and not seen by the user yet.
    write(
        "update_edges",
        json!({ "changes": [{ "index": 0, "overhang": 0.6 }] }),
    );
    let reading = json!({ "kind": "pitch", "value": 40, "part": 0, "wall": 0, "unsure": true });
    let sheet = json!({ "file": "plan.pdf", "role": "plan" });
    write(
        "set_evidence",
        json!({ "sheets": [sheet], "readings": [reading] }),
    );
    finished_check(s, &id);
    // The user's answer to the finding, given in the app.
    let yes = Some(DecisionKind::Confirmed);
    s.store.decide_finding(&id, 1, yes).unwrap();
    let mut p = s.store.load(&id).unwrap();
    let mut beside = p.windows[0].clone();
    beside.x += 100.0;
    p.windows.push(beside);
    s.store.save(Some(id.clone()), &p).unwrap();
    std::fs::write(s.store.dir.join("damaged.tectora"), "{").unwrap();
    id
}

/// As if an older version had stored the offer's result, 2 m2 off, and the
/// app had recalculated it on opening the job.
fn recalculated_by_the_app(s: &Server, id: &str) {
    let mut p = s.store.load(id).unwrap();
    let r = p.result_snapshot.as_mut().unwrap();
    r.engine_version = "0.0.1".into();
    r.roof_area += 2.0;
    let file = s.store.dir.join(format!("{id}.tectora"));
    std::fs::write(file, p.to_json().unwrap()).unwrap();
    let origins = s.store.activity_dir().join(format!("{id}.result.json"));
    let text = std::fs::read_to_string(&origins).unwrap();
    let old = text.replace(tectora_core::snapshot::ENGINE_VERSION, "0.0.1");
    std::fs::write(&origins, old).unwrap();
    s.store.mark_reviewed(id, now_ms() + 1000).unwrap();
    s.store.refresh_entry(id).unwrap().expect("recalculated");
}

/// A check that ends with one finding on wall 0, every item answered as the
/// job has it.
fn finished_check(s: &mut Server, id: &str) {
    let st = call(s, "start_check", json!({ "id": id }));
    let check = st["check_id"].clone();
    let finding = json!({ "check_id": check, "severity": "error", "checklist": "overhang",
                          "target": { "part": 0, "wall": 0 } });
    call(s, "report_finding", finding);
    let items = [
        "scale",
        "outline",
        "eave_heights",
        "overhang",
        "roof_form",
        "counts",
        "readings",
        "roof_check",
    ];
    let answer = |item: &&str| {
        let result = if *item == "overhang" { "finding" } else { "ok" };
        let mut a = json!({ "item": item, "note": "looked at", "result": result });
        if *item == "counts" {
            let job = &st["job"];
            a["counted"] = json!({ "dormers": job["dormers"], "windows": job["windows"],
                                   "chimneys": job["chimneys"] });
        }
        a
    };
    let checklist: Vec<Value> = items.iter().map(answer).collect();
    let all = st["readings"].as_array().unwrap().iter();
    let readings: Vec<Value> = all.map(|r| json!({ "id": r["id"], "value": 40 })).collect();
    let args = json!({ "check_id": check, "checklist": checklist, "readings": readings,
                       "rechecked": [] });
    assert_eq!(call(s, "finish_check", args)["result"], "findings");
}

/// The value at `path` (keys and list indices with dots between).
fn at<'a>(mut v: &'a Value, path: &str) -> Option<&'a Value> {
    for k in path.split('.').filter(|k| !k.is_empty()) {
        v = match k.parse::<usize>() {
            Ok(i) => v.get(i)?,
            Err(_) => v.get(k)?,
        };
    }
    Some(v)
}

/// Every `checks` path of the parity list with the entries that name it.
fn paths() -> BTreeMap<String, Vec<String>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/ui-mcp-parity.json");
    let list: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for section in ["tauri_commands", "ui"] {
        for (name, e) in list[section].as_object().unwrap() {
            for c in e["checks"].as_array().into_iter().flatten() {
                let c = c.as_str().unwrap().to_string();
                out.entry(c).or_default().push(name.clone());
            }
        }
    }
    out
}

/// Catches: a fact the UI shows that the named tool answers with null, or
/// with an empty list, for a job that has it.
#[test]
fn every_parity_check_path_has_a_value_on_a_busy_job() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = server();
    let id = busy_job(&mut s);
    let mut answers: BTreeMap<String, Value> = BTreeMap::new();
    let (mut missing, mut null, mut empty) = (Vec::new(), BTreeSet::new(), BTreeSet::new());
    let paths = paths();
    for (check, names) in &paths {
        let (tool, path) = check.split_once(':').expect("tool:path");
        let answer = answers.entry(tool.to_string()).or_insert_with(|| {
            let args = match tool {
                "list_projects" | "get_settings" => json!({}),
                "roof_helper" => json!({ "id": id, "part": 1, "edge": 0, "tool": "context" }),
                _ => json!({ "id": id }),
            };
            (s.call_tool(tool, &args)).unwrap_or_else(|e| panic!("{tool}: {e}"))
        });
        match at(answer, path) {
            None => missing.push(format!("{check} ({names:?})")),
            Some(Value::Null) => {
                null.insert(check.as_str());
            }
            Some(v) => {
                let nothing = match v {
                    Value::Array(a) => a.is_empty(),
                    Value::Object(o) => o.is_empty(),
                    Value::String(t) => t.is_empty(),
                    _ => false,
                };
                if nothing {
                    empty.insert(check.as_str());
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&s.store.dir);
    assert!(
        missing.is_empty() && null.is_empty() && empty.is_empty(),
        "not in the answer: {missing:#?}\nnull: {null:#?}\nempty: {empty:#?}"
    );
    assert!(paths.len() >= 80, "only {} paths", paths.len());
}
