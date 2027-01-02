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

/// What the calculation leaves out is no roof (`DATA-006`, CLI-02, READY-01):
/// `calc` says so, and neither an offer, a stored result nor a price list comes
/// of it, alone or beside a roof.
#[test]
fn what_is_left_out_gives_no_offer_and_no_list() {
    let mut s = server();
    let tower = |width: f64| {
        json!({ "center": { "x": 30, "y": 4 }, "shape": "rectangle", "width": width,
            "base_height": 5, "tiers": [{ "rise": 2, "top_width": 0 }] })
    };
    let face = |points: Value, pitch: f64| json!({ "points": points, "pitch_deg": pitch });
    let two = json!([{ "x": 0, "y": 20 }, { "x": 5, "y": 20 }]);
    let three = json!([{ "x": 0, "y": 20 }, { "x": 5, "y": 20 }, { "x": 5, "y": 24 }]);
    let house = {
        let id = house(&mut s);
        serde_json::to_value(&s.store.load(&id).unwrap().parts).unwrap()
    };
    let crossed = {
        let mut parts = house.clone();
        parts[0]["edges"].as_array_mut().unwrap().swap(1, 2);
        parts
    };
    let index = "ManualFace index 0 is left out";
    let cases = [
        (
            json!([]),
            json!([]),
            json!([tower(0.0)]),
            "none",
            "no building",
        ),
        (json!([]), json!([]), json!([tower(2.0)]), "complete", ""),
        (crossed.clone(), json!([]), json!([]), "none", "calculated"),
        (
            crossed,
            json!([]),
            json!([tower(0.0)]),
            "none",
            "calculated",
        ),
        (
            json!([]),
            json!([face(two.clone(), 30.0)]),
            json!([]),
            "no_building",
            "no building",
        ),
        (house, json!([face(two, 30.0)]), json!([]), "partial", index),
        (
            json!([]),
            json!([face(three, 90.0)]),
            json!([]),
            "partial",
            "face_pitch",
        ),
    ];
    for (parts, faces, towers, state, says) in cases {
        let job = json!({ "name": "Job", "parts": parts, "manual_faces": faces, "towers": towers });
        let p = tectora_core::Project::from_json(&job.to_string()).unwrap();
        let id = s.store.save(None, &p).unwrap();
        let c = call(&mut s, "calc", &id, json!({})).unwrap();
        assert_eq!(c["roof_state"], state, "{job}: {c}");
        let routes = [
            ("export_list", json!({})),
            ("store_result", json!({})),
            ("update_job", json!({ "status": "offer" })),
        ];
        for (tool, args) in routes {
            let before = s.store.load(&id).unwrap();
            match call(&mut s, tool, &id, args) {
                Ok(_) => assert!(says.is_empty(), "{tool} took {job}"),
                // The refused list words what is left out in its own way.
                Err(e) if says == "calculated" && tool == "export_list" => {
                    assert!(e.contains("left out"), "{tool}: {e}")
                }
                Err(e) => {
                    assert!(!says.is_empty() && e.contains(says), "{tool} {job}: {e}");
                    assert_eq!(s.store.load(&id).unwrap(), before, "{tool}");
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

/// OBJ-MATH-02: `get_project` gives a chimney on a dormer the pitch and the
/// slope area of the dormer's roof (0.09 / cos 45), not the house's under it.
#[test]
fn a_chimney_on_a_dormer_has_the_dormers_pitch_and_slope_area() {
    let mut s = server();
    let id = house(&mut s);
    call(
        &mut s,
        "add_dormer",
        &id,
        json!({ "kind": "gable", "start": [3, 1], "width": 4, "pitch_deg": 45, "eave_height": 5.5, "overhang": 0 }),
    )
    .unwrap();
    let mut p = s.store.load(&id).unwrap();
    for x in [1.0, 3.6] {
        let at = |dx: f64, dy: f64| json!({ "x": x + dx, "y": 1.8 + dy });
        let corners = [at(0.0, 0.0), at(0.3, 0.0), at(0.3, 0.3), at(0.0, 0.3)];
        let c = json!({ "corners": corners, "height": 9 });
        p.chimneys.push(serde_json::from_value(c).unwrap());
    }
    s.store.save(Some(id.clone()), &p).unwrap();
    let got = s.call_tool("get_project", &json!({ "id": id })).unwrap();
    let placed = &got["placements"]["chimneys"];
    for (i, pitch) in [(0, 40.0f64), (1, 45.0)] {
        let c = &placed[i];
        let slope = 0.09 / pitch.to_radians().cos();
        assert!(
            (c["slope_area"].as_f64().unwrap() - slope).abs() < 1e-3,
            "{c}"
        );
        assert!(
            (c["pitch_deg"].as_f64().unwrap() - pitch).abs() < 1e-6,
            "{c}"
        );
    }
    assert!(placed[0].get("on_dormer").is_none(), "{placed}");
    assert_eq!(placed[1]["on_dormer"], true, "{placed}");
    assert_eq!(placed[0]["pitch_deg"], json!(40.0), "{placed}");
    assert_eq!(placed[1]["pitch_deg"], json!(45.0), "{placed}");
    // The answer of the call that moves it says the same (REV-03).
    for (i, pitch) in [(0, 40.0), (1, 45.0)] {
        let side = placed[i]["from_left"].as_f64().unwrap() + 0.05;
        let args = json!({ "kind": "chimney", "index": i, "from_left": side });
        let at = call(&mut s, "place_item", &id, args).unwrap()["placement"].clone();
        assert_eq!(at["pitch_deg"], json!(pitch), "{at}");
        assert_eq!(
            at.get("on_dormer"),
            (i == 1).then_some(&json!(true)),
            "{at}"
        );
    }
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

/// `calc` counts an object as on the roof only where it stands on a calculated
/// face (`DEP-006`): with no building, or over one without a roof, it names it
/// as off the roof, as it names one beside a house.
#[test]
fn calc_counts_no_object_on_a_roof_that_is_not_there() {
    let mut s = server();
    let id = house(&mut s);
    for (tool, args) in [
        (
            "add_dormer",
            json!({ "kind": "gable", "start": [1.5, 1], "width": 2 }),
        ),
        (
            "add_object",
            json!({ "kind": "chimney", "x": 5, "y": 2, "width": 0.5, "depth": 0.5, "height": 9 }),
        ),
        (
            "add_object",
            json!({ "kind": "window", "x": 6.5, "y": 1.5, "width": 0.8, "height": 1.2 }),
        ),
    ] {
        call(&mut s, tool, &id, args).unwrap_or_else(|e| panic!("{tool}: {e}"));
    }
    let objects = |s: &mut Server| {
        let r = call(s, "calc", &id, json!({})).unwrap();
        let state = r["roof_state"].as_str().unwrap().to_string();
        let of = |k: &str| r["objects"][k].clone();
        (state, [of("dormers"), of("chimneys"), of("windows")])
    };
    let on = json!({ "total": 1, "on_roof": 1, "off_roof": [], "left_out": [] });
    let off = json!({ "total": 1, "on_roof": 0, "off_roof": [0], "left_out": [] });
    let whole = s.store.load(&id).unwrap();
    assert_eq!(
        objects(&mut s),
        ("complete".into(), [on.clone(), on.clone(), on])
    );
    let crossed = |p: &mut tectora_core::Project| p.parts[0].edges.swap(1, 2);
    let cleared = |p: &mut tectora_core::Project| p.parts.clear();
    type Break = fn(&mut tectora_core::Project);
    for (broken, state) in [(cleared as Break, "no_building"), (crossed, "none")] {
        let mut p = whole.clone();
        broken(&mut p);
        s.store.save(Some(id.clone()), &p).unwrap();
        assert_eq!(
            objects(&mut s),
            (state.into(), [off.clone(), off.clone(), off.clone()])
        );
    }
}
