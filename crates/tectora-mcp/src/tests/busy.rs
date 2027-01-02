//! Every write tool ends with `busy: …` while another program holds the lock it
//! needs (`DATA-002`, hunt 2026-12-31 WR-08: they gave no answer in 400 s).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::json;
use tectora_core::store::Store;

use super::session::server;

/// The library's files with their bytes, but for the lock files (Windows does
/// not let a held one be read) and the live line, which says what the AI does.
fn contents(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            out.insert(p.clone(), Vec::new());
            out.extend(contents(&p));
        } else if p.extension().is_none_or(|x| x != "lock") && !p.ends_with("live.json") {
            let bytes = std::fs::read(&p).unwrap();
            out.insert(p, bytes);
        }
    }
    out
}

fn hold(dir: &Path, name: &str) -> std::fs::File {
    let f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(".activity").join(name))
        .unwrap();
    f.try_lock().unwrap();
    f
}

#[test]
fn every_write_tool_answers_busy_while_another_program_holds_the_lock() {
    let mut s = server();
    let dir = s.store.dir.clone();
    let files = dir.join("drawings");
    std::fs::create_dir_all(&files).unwrap();
    let pdf = files.join("new.pdf");
    std::fs::write(&pdf, b"%PDF").unwrap();
    let p = tectora_core::examples::find("gable").unwrap().project();
    let id = s.store.save_as(None, &p, "user", "Made.").unwrap();
    for name in ["plan.pdf", "gone.pdf"] {
        s.store.add_attachment(&id, name, b"%PDF").unwrap();
    }
    let removed = s
        .store
        .remove_attachment(&id, "gone.pdf", "user", "Wrong")
        .unwrap();
    let old = s.store.save_as(None, &p, "user", "Made.").unwrap();
    let deleted = s.store.delete(&old, "user", "Old").unwrap();
    let bundle = files.join("job.tectorajob");
    tectora_core::bundle::export(&s.store, &id, &bundle).unwrap();
    // A check of a second job, for the tools that name a check.
    let checked = s.store.save_as(None, &p, "user", "Made.").unwrap();
    let check = s
        .call_tool("start_check", &json!({ "id": checked, "summary": "Check" }))
        .unwrap()["check_id"]
        .clone();
    s.store = Store::at(dir.clone())
        .with_write_wait(Duration::from_millis(100))
        .with_action_wait(Duration::from_millis(100));
    let held = [
        hold(&dir, &format!("{id}.lock")),
        hold(&dir, &format!("{checked}.lock")),
        hold(&dir, ".new.lock"),
    ];
    let before = contents(&dir);
    let walls = json!([[0, 0], [8, 0], [8, 6], [0, 6]]);
    let calls = [
        ("update_job", json!({ "id": id, "notes": "x" })),
        (
            "update_edges",
            json!({ "id": id, "changes": [{ "index": 0, "pitch_deg": 33 }] }),
        ),
        (
            "add_object",
            json!({ "id": id, "kind": "chimney", "x": 3, "y": 2 }),
        ),
        ("store_result", json!({ "id": id })),
        (
            "set_evidence",
            json!({ "id": id, "sheets": [], "readings": [{ "kind": "extent_x", "value": 12 }] }),
        ),
        ("attach_file", json!({ "id": id, "path": pdf })),
        ("remove_file", json!({ "id": id, "name": "plan.pdf" })),
        ("duplicate_project", json!({ "id": id, "name": "Copy" })),
        ("delete_project", json!({ "id": id })),
        ("restore_project", json!({ "entry": removed.entry })),
        ("restore_project", json!({ "entry": deleted.entry })),
        (
            "create_project",
            json!({ "name": "New", "parts": [{ "points": walls }] }),
        ),
        (
            "create_standard_roof",
            json!({ "name": "New", "type": "gable", "length": 6, "width": 5, "pitch_deg": 30 }),
        ),
        (
            "create_from_example",
            json!({ "example_id": "gable", "name": "New" }),
        ),
        ("import_job", json!({ "path": bundle })),
        ("start_check", json!({ "id": id })),
        ("cancel_check", json!({ "id": checked })),
        (
            "report_finding",
            json!({ "check_id": check, "severity": "error", "checklist": "outline", "target": {} }),
        ),
        (
            "finish_check",
            json!({ "check_id": check, "checklist": [] }),
        ),
        ("revert_last_change", json!({ "id": id })),
    ];
    let mut wrong = Vec::new();
    for (tool, mut args) in calls {
        args["summary"] = json!("Try");
        let started = Instant::now();
        let e = s.call_tool(tool, &args).unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(5), "{tool}");
        if !(e.starts_with("busy: ") && e.contains("nothing was done, try again")) {
            wrong.push(format!("{tool}: {e}"));
        }
        assert!(contents(&dir) == before, "{tool}: left something");
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    drop(held);
    let r = s.call_tool(
        "update_job",
        &json!({ "id": id, "notes": "x", "summary": "Note" }),
    );
    assert_eq!(r.unwrap()["saved"], true);
    let _ = std::fs::remove_dir_all(&dir);
}
