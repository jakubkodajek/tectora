//! Regression tests of the hunt 2026-12-31-whole-mcp, package P10: what the
//! nine other packages left over.

use serde_json::{Value, json};
use tectora_core::settings::Settings;

use super::SETTINGS_FILE;
use super::check::{attach, pdf, roof_plan, roof_plan_sheet};
use super::session::{
    ai_write, answers, answers_unresolved, call, check_file, check_id, checked_job, cleanup,
    get_check, refused, report, server, start,
};
use crate::Server;

/// A gable of 12 x 10 m, 40 degrees.
fn house(s: &mut Server) -> String {
    let r = call(
        s,
        "create_standard_roof",
        json!({ "name": "House", "type": "gable", "length": 12, "width": 10, "pitch_deg": 40,
                "eave_height": 3, "overhang": 0.5, "summary": "start" }),
    );
    r["id"].as_str().unwrap().to_string()
}

/// The refusal of a call, which leaves the job and its history as they were.
#[track_caller]
fn nothing_saved(s: &mut Server, id: &str, tool: &str, mut args: Value) -> String {
    args["id"] = json!(id);
    args["summary"] = json!("x");
    let before = s.store.load(id).unwrap();
    let log = s.store.activity(id).unwrap().len();
    let e = refused(s, tool, args);
    assert_eq!(s.store.load(id).unwrap(), before, "{tool} saved: {e}");
    assert_eq!(s.store.activity(id).unwrap().len(), log, "{tool}: {e}");
    e
}

fn saved(s: &mut Server, id: &str, tool: &str, mut args: Value) -> Value {
    args["id"] = json!(id);
    args["summary"] = json!("x");
    call(s, tool, args)
}

fn described(name: &str) -> String {
    let tools = crate::tools::tools();
    let t = (tools.as_array().unwrap().iter()).find(|t| t["name"] == name);
    t.unwrap()["description"].as_str().unwrap().to_string()
}

/// RES-15: a detail of 5000 characters was kept with 1200 of them without a
/// word.
#[test]
fn report_finding_names_the_texts_it_cut() {
    let mut s = server();
    let id = checked_job(&mut s);
    let c = check_id(&start(&mut s, &id));
    let finding = |detail: usize, about: usize| {
        json!({ "check_id": c, "summary": "x", "severity": "note", "checklist": "overhang",
                "detail": "d".repeat(detail), "about": "a".repeat(about) })
    };
    let r = call(&mut s, "report_finding", finding(20, 20));
    assert!(r.get("cut").is_none(), "{r:#}");
    let r = call(&mut s, "report_finding", finding(5000, 500));
    let cut = r["cut"].as_array().unwrap();
    assert_eq!(cut.len(), 2, "{r:#}");
    for (entry, field, given) in [(&cut[0], "detail", 5000), (&cut[1], "about", 500)] {
        assert_eq!(entry["field"], field, "{r:#}");
        assert_eq!(entry["given"], given, "{r:#}");
        let kept = r["finding"][field].as_str().unwrap().chars().count();
        assert_eq!(entry["kept"], kept, "{r:#}");
        assert!(kept < given, "{r:#}");
    }
    assert!(described("report_finding").contains("`cut` lists the texts"));
    cleanup(&s);
}

#[test]
fn finish_check_names_the_notes_it_cut() {
    let mut s = server();
    let id = checked_job(&mut s);
    let st = start(&mut s, &id);
    let mut a = answers(&st, &[]);
    a["checklist"][1]["note"] = json!("n".repeat(30_000));
    let item = a["checklist"][1]["item"].as_str().unwrap().to_string();
    let r = call(&mut s, "finish_check", a);
    let cut = r["cut"].as_array().unwrap();
    assert_eq!(cut.len(), 1, "{r:#}");
    assert_eq!(cut[0]["field"], format!("checklist.{item}.note"));
    assert_eq!(cut[0]["given"], 30_000);
    assert!(cut[0]["kept"].as_u64().unwrap() < 30_000);
    let st = start(&mut s, &id);
    let r = call(&mut s, "finish_check", answers(&st, &[]));
    assert!(r.get("cut").is_none(), "{r:#}");
    assert!(described("finish_check").contains("`cut` lists the texts"));
    cleanup(&s);
}

/// RES-15, the evidence: its title, text and note were cut without a word.
#[test]
fn set_evidence_names_the_texts_it_cut() {
    let mut s = server();
    let id = checked_job(&mut s);
    attach(&mut s, &id, "plan.pdf", &pdf(&roof_plan(4.0)));
    let evidence = |n: usize| {
        let mut sheet = roof_plan_sheet("plan.pdf", 100.0);
        sheet["title"] = json!("t".repeat(n));
        json!({ "id": id, "summary": "Values read",
            "sheets": [roof_plan_sheet("roofplan.pdf", 100.0), sheet],
            "readings": [{ "kind": "roof_area", "value": 100, "text": "x".repeat(n),
                           "note": "n".repeat(n) }] })
    };
    let r = call(&mut s, "set_evidence", evidence(50));
    assert!(r.get("cut").is_none(), "{r:#}");
    let r = call(&mut s, "set_evidence", evidence(5000));
    let ev = s.store.load(&id).unwrap().evidence.unwrap();
    let expected: Vec<Value> = [
        ("sheets[1].title", &ev.sheets[1].title),
        ("readings[0].text", &ev.readings[0].text),
        ("readings[0].note", &ev.readings[0].note),
    ]
    .into_iter()
    .map(|(f, t)| json!({ "field": f, "kept": t.chars().count(), "given": 5000 }))
    .collect();
    assert_eq!(r["cut"], json!(expected), "{r:#}");
    assert!(described("set_evidence").contains("`cut` lists the texts"));
    cleanup(&s);
}

/// CUT-06: turned, a typed side of 49 mm could not be told from 50 mm once
/// its corners were rounded to millimetres.
#[test]
fn a_typed_side_of_49_mm_is_refused_at_every_turn() {
    let mut s = server();
    let id = house(&mut s);
    saved(
        &mut s,
        &id,
        "add_object",
        json!({ "kind": "chimney", "x": 2, "y": 2, "width": 0.05, "depth": 0.6, "height": 9, "rotation_deg": 30 }),
    );
    saved(
        &mut s,
        &id,
        "add_object",
        json!({ "kind": "roof_opening", "x": 5, "y": 2, "width": 0.6, "depth": 0.05, "rotation_deg": 30 }),
    );
    for deg in [0.0, 30.0, 45.0, 77.0, 200.0] {
        for side in ["width", "depth"] {
            for kind in ["chimney", "roof_opening"] {
                let mut add = json!({ "kind": kind, "x": 8, "y": 2, "width": 0.6, "depth": 0.6, "rotation_deg": deg });
                add[side] = json!(0.049);
                let e = nothing_saved(&mut s, &id, "add_object", add);
                assert!(e.contains("0.05") && e.contains(side), "{deg} {e}");
                let mut edit = json!({ "kind": kind, "index": 0, "rotation_deg": deg });
                edit[side] = json!(0.049);
                let e = nothing_saved(&mut s, &id, "update_opening", edit);
                assert!(e.contains("0.05"), "{deg} {e}");
            }
            let mut c = json!({ "x": 8, "y": 2, "width": 0.6, "depth": 0.6, "height": 9, "rotation_deg": deg });
            c[side] = json!(0.049);
            let e = nothing_saved(&mut s, &id, "set_openings", json!({ "chimneys": [c] }));
            assert!(e.contains("object_too_small"), "{deg} {e}");
        }
    }
    saved(
        &mut s,
        &id,
        "update_opening",
        json!({ "kind": "chimney", "index": 0, "width": 0.05, "rotation_deg": 77 }),
    );
    cleanup(&s);
}

/// INP-007: a smaller chimney an older job holds may still be sent back in
/// `set_openings` as the rectangle it is, and only that one.
#[test]
fn a_smaller_chimney_the_job_holds_may_be_sent_back_as_a_rectangle() {
    let mut s = server();
    let id = house(&mut s);
    let mut p = s.store.load(&id).unwrap();
    let small = tectora_core::edit::probe::chimney_from_rect(3.0, 2.0, 0.03, 0.6, 30.0, 9.0);
    p.chimneys.push(small);
    let dir = s.store.path(&id).unwrap();
    std::fs::write(&dir, serde_json::to_vec(&p).unwrap()).unwrap();
    let rect = |w: f64| {
        json!({ "chimneys": [
            { "x": 3, "y": 2, "width": w, "depth": 0.6, "height": 9, "rotation_deg": 30 },
            { "x": 7, "y": 2, "width": 0.6, "depth": 0.6, "height": 9 }] })
    };
    for w in [0.0, 0.01, 0.049] {
        nothing_saved(&mut s, &id, "set_openings", rect(w));
    }
    saved(&mut s, &id, "set_openings", rect(0.03));
    assert_eq!(s.store.load(&id).unwrap().chimneys.len(), 2);
    cleanup(&s);
}

/// ERR-07 and the like: a length below 0 counted as 0.
#[test]
fn a_negative_shortest_length_is_refused_with_the_limit() {
    let mut s = server();
    let path = s.store.dir.join("plan.pdf");
    std::fs::write(&path, pdf(&roof_plan(4.0))).unwrap();
    for tool in ["drawing_lines", "drawing_dimensions"] {
        let args =
            |v: Value| json!({ "path": path, "region": [0, 0, 210, 297], "min_length_mm": v });
        let e = refused(&mut s, tool, args(json!(-3)));
        assert!(
            e.contains("`min_length_mm` must be 0 or more") && e.contains("not -3"),
            "{tool}: {e}"
        );
        for v in [json!(0), json!(2.5), Value::Null] {
            call(&mut s, tool, args(v));
        }
    }
    cleanup(&s);
}

/// PAR-009: a length left out was called one that is not positive.
#[test]
fn set_length_without_its_length_names_the_missing_argument() {
    let mut s = server();
    let id = house(&mut s);
    let op = |length: Option<Value>| {
        let mut op = json!({ "op": "set_length", "index": 0 });
        if let Some(l) = length {
            op["length"] = l;
        }
        json!({ "part": 0, "operations": [{ "op": "rename", "name": "B" }, op] })
    };
    for none in [None, Some(Value::Null)] {
        let e = nothing_saved(&mut s, &id, "edit_walls", op(none));
        assert_eq!(e, "operation 1: missing argument `length`");
    }
    for bad in [0, -2] {
        let e = nothing_saved(&mut s, &id, "edit_walls", op(Some(json!(bad))));
        assert_eq!(e, "operation 1: `length` must be positive");
    }
    saved(&mut s, &id, "edit_walls", op(Some(json!(11))));
    cleanup(&s);
}

/// RES-03's twin: of two answers to one finding that contradict each other
/// the last one counted without a word.
#[test]
fn finish_check_refuses_a_finding_answered_twice_and_stays_open() {
    let mut s = server();
    let id = checked_job(&mut s);
    let st = start(&mut s, &id);
    report(&mut s, &check_id(&st), "overhang");
    call(
        &mut s,
        "finish_check",
        answers_unresolved(&st, &["overhang"]),
    );
    ai_write(&mut s, &id, 41.0).unwrap();
    let st = start(&mut s, &id);
    for second in [false, true] {
        let mut a = answers(&st, &[]);
        let finding = a["rechecked"][0]["finding"].clone();
        a["rechecked"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "finding": finding, "resolved": second, "note": "looked again" }));
        let e = refused(&mut s, "finish_check", a);
        assert!(e.starts_with("checklist_mismatch:"), "{e}");
        assert!(
            e.contains(&format!(
                "`rechecked` answers finding {finding} more than once"
            )),
            "{e}"
        );
        let g = get_check(&mut s, &id);
        assert_eq!(g["state"], "open", "{g:#}");
        assert!(check_file(&s, &id)["findings"][0]["recheck"].is_null());
    }
    let r = call(&mut s, "finish_check", answers(&st, &[]));
    assert_eq!(r["result"], "passed", "{r:#}");
    cleanup(&s);
}

/// PAR-007: where a tool says that null clears a value, it does.
#[test]
fn null_clears_a_half_hip_pitch_breaks_and_the_language() {
    let mut s = server();
    let id = house(&mut s);
    let change = |c: Value| json!({ "part": 0, "changes": [c] });
    let edge = |s: &Server, i: usize| s.store.load(&id).unwrap().parts[0].edges[i].clone();
    let breaks = json!({ "index": 0, "breaks": [{ "height": 4, "pitch_deg": 20 }] });
    let half_hip = json!({ "index": 1, "half_hip": { "height": 5, "pitch_deg": 50 } });
    saved(&mut s, &id, "update_edges", change(breaks));
    saved(&mut s, &id, "update_edges", change(half_hip));
    assert_eq!(edge(&s, 0).breaks.len(), 1);
    assert!(edge(&s, 1).half_hip.is_some());
    for none in [
        json!({ "index": 0, "breaks": null }),
        json!({ "index": 1, "half_hip": null }),
    ] {
        saved(&mut s, &id, "update_edges", change(none));
    }
    assert!(edge(&s, 0).breaks.is_empty());
    assert!(edge(&s, 1).half_hip.is_none());
    cleanup(&s);

    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = server();
    unsafe { std::env::set_var("TECTORA_CONFIG_DIR", s.store.dir.join("cfg")) };
    for (given, kept) in [(json!("de"), Some("de")), (Value::Null, None)] {
        call(
            &mut s,
            "update_settings",
            json!({ "locale": given, "summary": "x" }),
        );
        assert_eq!(Settings::load().locale.as_deref(), kept);
    }
    cleanup(&s);
}

/// What the hunt's packages changed is in the guide, and what became false is
/// gone.
#[test]
fn the_guide_says_what_the_hunt_changed() {
    let guide = crate::GUIDE
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(!guide.contains("touches itself at a corner"), "set_manual");
    for says in [
        "two parts that only meet in a point and turn the same way",
        "`lines_without_code` lists them",
        "A distance of 0 puts the object at the very edge",
        "is the corner where the width starts, not its centre",
        "`roof: not_calculated` means the building under the point has no roof",
        "stored to the millimetre",
        "`shown: false` says why the user does not see it",
        "`files: null` with `files_error`",
        "Roof material numbers go from 1 to 255",
        "Merge takes only the walls `context` lists as `mates`",
        "`rafter` includes the overhang",
        "A refusal names a tier as `tiers[N]`, from 0 at the bottom",
        "`uncounted` lists the edges along gables with `roof_continues` apart",
        "`detail` names the blank fields: number, customer, address",
        "three folder levels below it and lists the 500 newest",
        "`empty`: no picture and fewer than 50 line segments",
        "`file_truncated: true` means the PDF is cut off before its end",
        "with `order_turned: true` your corners were turned round",
        "joins only pieces drawn with one pen",
        "answered more than once",
        "named in the answer's `cut`",
        "Only one folder request waits at a time",
        "`jobs_folder_missing`: the jobs folder is gone",
    ] {
        assert!(guide.contains(says), "{says}");
    }
}
