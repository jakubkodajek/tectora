//! What the tools answer about a job's status, its figures and what `calc`
//! would say (`DATA-006`, `PAR-004`).

use serde_json::{Value, json};

use super::session::server;
use crate::Server;

fn house(s: &mut Server) -> String {
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "House", "type": "gable", "length": 10, "width": 8, "pitch_deg": 40, "eave_height": 3, "overhang": 0.5, "summary": "start" }),
        )
        .unwrap();
    r["id"].as_str().unwrap().to_string()
}

fn call(s: &mut Server, tool: &str, id: &str, args: Value) -> Result<Value, String> {
    let mut a = args;
    a["id"] = json!(id);
    if !matches!(tool, "calc" | "export_list" | "get_history") {
        a["summary"] = json!("x");
    }
    s.call_tool(tool, &a)
}

/// Every step past the draft asks for a whole roof, also from an offer whose
/// roof was cleared or broken since; a refused step saves nothing.
#[test]
fn a_job_goes_past_the_draft_only_with_a_whole_roof() {
    let mut s = server();
    let cut = |p: &mut tectora_core::Project| {
        p.windows.push(tectora_core::model::RoofWindow {
            x: 5.0,
            y: 1.0,
            width: 30.0,
            height: 30.0,
        })
    };
    let crossed = |p: &mut tectora_core::Project| p.parts[0].edges.swap(1, 2);
    let cleared = |p: &mut tectora_core::Project| p.parts.clear();
    type Break = fn(&mut tectora_core::Project);
    let breaks: [(Break, &str); 3] = [
        (cut, "cut_exceeds_face"),
        (crossed, "cannot be calculated"),
        (cleared, "no building"),
    ];
    for (broken, says) in breaks {
        for offered in [false, true] {
            let id = house(&mut s);
            if offered {
                call(&mut s, "update_job", &id, json!({ "status": "offer" })).unwrap();
            }
            let mut p = s.store.load(&id).unwrap();
            broken(&mut p);
            s.store.save(Some(id.clone()), &p).unwrap();
            for status in ["ordered", "done"] {
                let e = call(&mut s, "update_job", &id, json!({ "status": status })).unwrap_err();
                assert!(e.contains(says), "{status}: {e}");
            }
            assert!(call(&mut s, "store_result", &id, json!({})).is_err());
            assert!(call(&mut s, "export_list", &id, json!({})).is_err());
            assert_eq!(s.store.load(&id).unwrap(), p, "{says}: saved");
            // Other data and the way back to a draft stay free.
            call(&mut s, "update_job", &id, json!({ "notes": "n" })).unwrap();
            if offered {
                call(&mut s, "update_job", &id, json!({ "status": "draft" })).unwrap();
            }
        }
    }
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

#[test]
fn a_write_answers_with_the_notices_and_warnings_of_calc() {
    let mut s = server();
    let id = house(&mut s);
    let r = call(
        &mut s,
        "update_edges",
        &id,
        json!({ "changes": [{ "all": true, "overhang": 19 }] }),
    )
    .unwrap();
    let c = call(&mut s, "calc", &id, json!({})).unwrap();
    assert_eq!(r["input_notices"][0]["kind"], "unusual_overhang", "{r}");
    assert_eq!(r["input_notices"], c["input_notices"]);
    let back = call(&mut s, "revert_last_change", &id, json!({})).unwrap();
    assert!(back.get("input_notices").is_none(), "{back}");

    // Faces drawn twice in a job without a building: no part to name.
    let r = s
        .call_tool(
            "create_project",
            &json!({ "name": "Faces", "parts": [], "summary": "x" }),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    let face = json!({ "points": [[0, 0], [10, 0], [10, 4], [0, 4]], "pitch_deg": 40 });
    let r = call(
        &mut s,
        "set_manual",
        &id,
        json!({ "faces": [face, face, face] }),
    )
    .unwrap();
    let c = call(&mut s, "calc", &id, json!({})).unwrap();
    assert_eq!(r["warnings"][0]["kind"], "manual_faces_overlap", "{r}");
    assert_eq!(r["warnings"], c["warnings"]);
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

#[test]
fn a_revert_says_what_became_of_the_offer() {
    let mut s = server();
    let id = house(&mut s);
    let flat = json!({ "changes": [{ "all": true, "pitch_deg": 20 }] });
    // The user orders the job after the AI's change: the roof goes back,
    // the order and its figures stay.
    call(&mut s, "update_edges", &id, flat.clone()).unwrap();
    let mut p = s.store.load(&id).unwrap();
    p.set_status(tectora_core::model::JobStatus::Ordered);
    s.store.save(Some(id.clone()), &p).unwrap();
    let r = call(&mut s, "revert_last_change", &id, json!({})).unwrap();
    let note = r["note"].as_str().unwrap_or_default();
    assert!(note.contains("`ordered`") && note.contains("differ"), "{r}");
    assert_eq!(r["stored_result"]["status"], "ordered");
    assert!(r.get("job_state").is_none(), "{r}");

    // A revert over the offer itself makes the job a draft again.
    let id = house(&mut s);
    call(&mut s, "update_job", &id, json!({ "status": "offer" })).unwrap();
    let h = call(&mut s, "get_history", &id, json!({})).unwrap();
    call(&mut s, "update_edges", &id, flat).unwrap();
    let r = call(&mut s, "revert_to", &id, json!({ "ts_ms": h[0]["ts_ms"] })).unwrap();
    assert_eq!(
        r["job_state"]["status"],
        json!({ "before": "offer", "after": "draft" }),
        "{r}"
    );
    assert!(r["job_state"]["stored_area_m2"]["after"].is_null(), "{r}");
    assert!(
        r["note"].as_str().unwrap().contains("figures are gone"),
        "{r}"
    );
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

#[test]
fn an_unfinished_job_is_handed_over_with_a_word() {
    let mut s = server();
    let id = house(&mut s);
    let r = call(&mut s, "export_job", &id, json!({})).unwrap();
    assert_eq!(
        (&r["status"], &r["roof_state"]),
        (&json!("draft"), &json!("complete"))
    );
    assert!(r.get("note").is_none(), "{r}");
    call(&mut s, "clear_roof", &id, json!({})).unwrap();
    let r = call(&mut s, "export_job", &id, json!({})).unwrap();
    assert_eq!(r["roof_state"], "no_building", "{r}");
    assert!(r["note"].as_str().unwrap().contains("unfinished"), "{r}");
    assert!(std::path::Path::new(r["path"].as_str().unwrap()).exists());
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

/// A status set here onto a job whose roof the app cleared or broke while the
/// change was made: judged on the job as merged, and nothing is saved.
#[test]
fn a_status_merged_onto_a_broken_roof_is_refused() {
    let mut s = server();
    let clear: fn(&mut tectora_core::Project) = |p| p.parts.clear();
    let cross: fn(&mut tectora_core::Project) = |p| p.parts[0].edges.swap(1, 2);
    for (change, says) in [(clear, "no_building"), (cross, "cannot be calculated")] {
        let id = house(&mut s);
        let base = s.store.load(&id).unwrap();
        let mut ours = base.clone();
        ours.job.status = tectora_core::model::JobStatus::Ordered;
        let mut theirs = base.clone();
        change(&mut theirs);
        s.store.save(Some(id.clone()), &theirs).unwrap();
        let e = s.save_onto_current(&id, &base, &ours, "x").unwrap_err();
        assert!(e.contains(says) && e.contains("nothing was saved"), "{e}");
        assert_eq!(s.store.load(&id).unwrap(), theirs);
    }
    let _ = std::fs::remove_dir_all(&s.store.dir);
}
