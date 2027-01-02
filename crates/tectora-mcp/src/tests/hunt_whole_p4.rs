//! Regression tests of the hunt 2026-12-31-whole-mcp, package P4: the
//! drawing, check, result and revert tools.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tectora_core::settings::Settings;

use super::SETTINGS_FILE;
use super::check::{ORIGIN, attach, hip_job, pdf, roof_plan, roof_plan_sheet};
use super::session::{
    answers, answers_unresolved, call, check_id, checked_job, cleanup, get_check, refused, report,
    server, start,
};
use crate::Server;

/// `segs` as a PDF in the jobs folder; its path.
fn sheet(s: &Server, name: &str, segs: &[([f64; 2], [f64; 2])]) -> String {
    write(s, name, &pdf(segs))
}

fn write(s: &Server, name: &str, bytes: &[u8]) -> String {
    let path = s.store.dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path.display().to_string()
}

/// `args` with the drawing's path.
fn on(path: &str, mut args: Value) -> Value {
    args["path"] = json!(path);
    args
}

fn len(v: &Value) -> usize {
    v.as_array().unwrap_or_else(|| panic!("a list: {v}")).len()
}

/// The published description of tool `name`, its arguments' included.
fn described(name: &str) -> String {
    let tools = crate::tools::tools();
    let t = (tools.as_array().unwrap().iter()).find(|t| t["name"] == name);
    t.unwrap_or_else(|| panic!("{name}")).to_string()
}

/// No word of the reader's own types.
#[track_caller]
fn in_words(e: &str) {
    for word in [
        "usize",
        "u32",
        "u64",
        "expected",
        "invalid",
        "missing field",
    ] {
        assert!(!e.contains(word), "a reader's own words: {e}");
    }
}

/// A dimension of 100 mm on the sheet with its two marks.
fn dimension() -> Vec<([f64; 2], [f64; 2])> {
    vec![
        ([40.0, 50.0], [140.0, 50.0]),
        ([40.0, 48.0], [40.0, 52.0]),
        ([140.0, 48.0], [140.0, 52.0]),
    ]
}

/// ERR-01 (PAR-009): `resolved` left out or null was read as false, and the
/// check ended with an open finding: the last fix round was used up.
#[test]
fn a_recheck_without_resolved_is_refused_and_uses_no_fix_round() {
    let mut s = server();
    let id = checked_job(&mut s);
    let st = start(&mut s, &id);
    report(&mut s, &check_id(&st), "overhang");
    call(
        &mut s,
        "finish_check",
        answers_unresolved(&st, &["overhang"]),
    );
    let used = get_check(&mut s, &id)["cycle"].clone();
    let st = start(&mut s, &id);
    for given in [None, Some(Value::Null)] {
        let mut a = answers(&st, &[]);
        let r = a["rechecked"][0].as_object_mut().unwrap();
        r.remove("resolved");
        r.extend(given.map(|v| ("resolved".to_string(), v)));
        // An unfinished checklist is told first, as before.
        let mut unfinished = a.clone();
        unfinished["checklist"].as_array_mut().unwrap().pop();
        let e = refused(&mut s, "finish_check", unfinished);
        assert!(e.starts_with("checklist_incomplete:"), "{e}");
        let e = refused(&mut s, "finish_check", a);
        assert!(e.contains("missing argument `resolved`"), "{e}");
        assert!(e.starts_with("check_arguments:"), "{e}");
        let g = get_check(&mut s, &id);
        assert_eq!(g["state"], "open", "{g:#}");
        assert_eq!(g["cycle"], used, "{g:#}");
        assert!(g["findings"][0]["recheck"].is_null(), "{g:#}");
    }
    cleanup(&s);
}

/// The other required values of a finished check, by the same rule.
#[test]
fn a_dimension_without_its_sheet_length_is_refused_by_name() {
    let mut s = server();
    let id = checked_job(&mut s);
    let st = start(&mut s, &id);
    let mut a = answers(&st, &[]);
    let scale = (a["checklist"].as_array_mut().unwrap().iter_mut())
        .find(|i| i["item"] == "scale")
        .unwrap();
    scale["dimensions"][1]
        .as_object_mut()
        .unwrap()
        .remove("sheet_mm");
    let e = refused(&mut s, "finish_check", a);
    assert!(e.contains("missing argument `sheet_mm`"), "{e}");
    assert_eq!(get_check(&mut s, &id)["state"], "open");
    cleanup(&s);
}

/// PAR-008 in the check tools: 1.0 is 1, a negative number is named.
#[test]
fn check_tools_read_whole_numbers_alike() {
    let mut s = server();
    let id = checked_job(&mut s);
    let st = start(&mut s, &id);
    let c = check_id(&st);
    let finding = |wall: Value, page: Value| {
        json!({ "check_id": c, "summary": "x", "severity": "note", "checklist": "overhang",
            "target": { "part": 0.0, "wall": wall }, "drawing": { "file": "roofplan.pdf", "page": page } })
    };
    let r = call(&mut s, "report_finding", finding(json!(1.0), json!(0.0)));
    assert_eq!(r["finding"]["target"]["wall"], 1, "{r:#}");
    let e = refused(&mut s, "report_finding", finding(json!(-1), json!(0)));
    assert!(e.starts_with("finding_target:"), "{e}");
    assert!(e.contains("`target.wall`") && e.contains("not -1"), "{e}");
    let e = refused(&mut s, "report_finding", finding(json!(1), json!(-2)));
    assert!(e.starts_with("out_of_range:"), "{e}");
    assert!(e.contains("`drawing.page`") && e.contains("not -2"), "{e}");
    let mut a = answers(&st, &[]);
    for i in a["checklist"].as_array_mut().unwrap() {
        if i["item"] == "counts" {
            i["counted"] = json!({ "dormers": 0.0, "windows": 0.0, "chimneys": 0.0 });
        }
    }
    a["readings"][0]["id"] = json!(a["readings"][0]["id"].as_f64().unwrap());
    let f = call(&mut s, "finish_check", a);
    assert_eq!(f["result"], "passed", "{f:#}");
    cleanup(&s);
}

/// ERR-05 (PAR-008): 2.0 and -1 were replaced by the default.
#[test]
fn drawing_lines_takes_the_limits_as_given() {
    let mut s = server();
    let segs: Vec<_> = (0..7)
        .map(|i| {
            (
                [20.0, 20.0 + 10.0 * i as f64],
                [120.0, 20.0 + 10.0 * i as f64],
            )
        })
        .collect();
    let path = sheet(&s, "seven.pdf", &segs);
    let args = |more: Value| {
        let mut a = on(&path, json!({ "region": [0, 0, 210, 297] }));
        a.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        a
    };
    for (limit, n) in [
        (json!(3), 3),
        (json!(2.0), 2),
        (json!(0), 0),
        (json!(0.0), 0),
        (json!(null), 7),
        (json!(1e6), 7),
    ] {
        let r = call(&mut s, "drawing_lines", args(json!({ "limit": limit })));
        assert_eq!(len(&r["lines"]), n, "limit {limit}: {r}");
    }
    for key in ["limit", "text_limit"] {
        let e = refused(&mut s, "drawing_lines", args(json!({ key: -1 })));
        assert_eq!(e, format!("`{key}` must be a whole number from 0, not -1"));
        let e = refused(&mut s, "drawing_lines", args(json!({ key: 2.5 })));
        assert!(e.contains("must be a whole number, not 2.5"), "{e}");
    }
    let d = described("drawing_lines");
    assert!(d.contains("0 = no lines, texts only"), "{d}");
    assert!(d.contains("0 = no texts, lines only"), "{d}");
    cleanup(&s);
}

/// ERR-07: 60 mm was taken as 20 without a word.
#[test]
fn a_snap_radius_out_of_its_range_is_refused_with_the_limit() {
    let mut s = server();
    let path = sheet(&s, "plan.pdf", &roof_plan(4.0));
    let points = json!([[45, 115], [155, 115], [155, 205], [45, 205]]);
    for (tool, mut args) in [
        ("trace_outline", on(&path, json!({ "points": points }))),
        (
            "measure_drawing",
            on(&path, json!({ "from": [45, 115], "to": [155, 115] })),
        ),
    ] {
        for ok in [json!(0), json!(20), json!(null)] {
            args["snap_mm"] = ok;
            call(&mut s, tool, args.clone());
        }
        for bad in [json!(60), json!(20.5), json!(-1)] {
            args["snap_mm"] = bad.clone();
            let e = refused(&mut s, tool, args.clone());
            assert!(e.contains("from 0 (no snapping) to 20 mm"), "{tool}: {e}");
            assert!(e.contains(&format!("not {bad}")), "{tool}: {e}");
        }
        assert!(described(tool).contains("0 (no snapping) to 20"), "{tool}");
    }
    cleanup(&s);
}

/// RES-19 / PAR-008 in the arguments the drawing tools read themselves.
#[test]
fn drawing_tools_take_a_whole_number_written_with_a_point() {
    let mut s = server();
    let path = sheet(&s, "plan.pdf", &roof_plan(4.0));
    let v = on(
        &path,
        json!({ "page": 0.0, "max_px": 400.0, "rotate": 90.0 }),
    );
    call(&mut s, "view_drawing", v);
    let e = refused(&mut s, "drawing_info", on(&path, json!({ "page": -1 })));
    assert_eq!(e, "`page` must be a whole number from 0, not -1");
    let e = refused(&mut s, "view_drawing", on(&path, json!({ "max_px": -5 })));
    assert_eq!(e, "`max_px` must be a whole number from 0, not -5");
    cleanup(&s);
}

/// Makes `dir` the drawings inbox of the settings in `base`; the caller holds
/// [`SETTINGS_FILE`].
fn set_inbox(base: &Path, dir: &Path) {
    unsafe { std::env::set_var("TECTORA_CONFIG_DIR", base.join("cfg")) };
    Settings::update_over_damaged(base, |s| {
        s.patched(&json!({ "projects_dir": base.join("lib").to_string_lossy(),
            "drawings_dir": dir.to_string_lossy() }))
    })
    .unwrap();
}

fn list_inbox() -> Value {
    crate::tools::drawings::list_drawings().unwrap()
}

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tectora-mcp-p4-{tag}-{}-{}",
        tectora_core::store::now_ms(),
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A file with a modified time `age` seconds ago.
fn aged(path: &Path, age: u64) {
    let f = std::fs::File::create(path).unwrap();
    let t = std::time::SystemTime::now() - std::time::Duration::from_secs(age);
    f.set_modified(t).unwrap();
}

fn names(r: &Value) -> Vec<&str> {
    (r["files"].as_array().unwrap().iter())
        .map(|f| f["name"].as_str().unwrap())
        .collect()
}

/// ERR-11 / RES-06: a list that is empty, cut or not complete says so.
#[test]
fn a_missing_unreadable_or_empty_inbox_is_told() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = temp("inbox-none");
    let inbox = base.join("inbox");
    let says = |r: &Value, what: &str| {
        assert_eq!(r["files"], json!([]), "{r}");
        assert_eq!(r["inbox"], what, "{r}");
        let note = r["note"].as_str().unwrap();
        assert!(note.contains(&inbox.display().to_string()), "{note}");
        assert!(!note.contains("os error"), "{note}");
    };
    // The settings make the folder; it is gone later.
    set_inbox(&base, &inbox);
    std::fs::remove_dir(&inbox).unwrap();
    says(&list_inbox(), "missing");
    std::fs::write(&inbox, b"a file").unwrap();
    says(&list_inbox(), "unreadable");
    std::fs::remove_file(&inbox).unwrap();
    std::fs::create_dir(&inbox).unwrap();
    let r = list_inbox();
    says(&r, "empty");
    assert!(
        r["note"]
            .as_str()
            .unwrap()
            .contains("put the PDF drawings into")
    );
    std::fs::write(inbox.join("a.pdf"), b"x").unwrap();
    let r = list_inbox();
    assert_eq!(names(&r), ["a.pdf"]);
    for key in ["note", "inbox", "truncated", "skipped_deeper"] {
        assert!(r.get(key).is_none(), "nothing to tell: {r}");
    }
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_cut_list_of_drawings_keeps_the_newest_and_says_so() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = temp("inbox-many");
    let inbox = base.join("inbox");
    // 8 folders of 301 files: more than the walk used to read, the newest
    // file of each folder among them.
    for f in 0..8 {
        let dir = inbox.join(format!("f{f}"));
        std::fs::create_dir_all(&dir).unwrap();
        aged(&dir.join(format!("new{f}.pdf")), 10 + f);
        for i in 0..300 {
            aged(&dir.join(format!("old{i}.pdf")), 100_000 + i);
        }
    }
    set_inbox(&base, &inbox);
    let r = list_inbox();
    let got = names(&r);
    assert_eq!(got.len(), 500);
    let newest: Vec<String> = (0..8).map(|f| format!("new{f}.pdf")).collect();
    assert_eq!(got[..8], newest, "the newest first");
    assert_eq!(r["truncated"], true);
    assert_eq!(r["limit"], 500);
    assert_eq!(r["total"], 8 * 301);
    let note = r["note"].as_str().unwrap();
    assert!(note.contains("500 newest of 2408"), "{note}");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn folders_too_deep_in_the_inbox_are_told() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = temp("inbox-deep");
    let inbox = base.join("inbox");
    std::fs::create_dir_all(inbox.join("a/b/c/d")).unwrap();
    std::fs::write(inbox.join("a/b/c/three.pdf"), b"x").unwrap();
    std::fs::write(inbox.join("a/b/c/d/four.pdf"), b"x").unwrap();
    set_inbox(&base, &inbox);
    let r = list_inbox();
    assert_eq!(names(&r), ["three.pdf"]);
    assert_eq!(r["skipped_deeper"], 1, "{r}");
    let note = r["note"].as_str().unwrap();
    assert!(note.contains("more than 3 levels below"), "{note}");
    let d = described("list_drawings");
    assert!(d.contains("up to 3 folders below"), "{d}");
    // The walk has an end, and says when it did not see everything.
    let mut walk = crate::tools::drawings::Inbox::new(2);
    walk.collect(&inbox, 0).unwrap();
    assert!(walk.full && walk.files.is_empty());
    let _ = std::fs::remove_dir_all(&base);
}

/// ERR-12: `start_check` said `attached: false` beside its own
/// `files_unreadable`.
#[test]
fn start_check_says_that_the_files_cannot_be_listed() {
    let mut s = server();
    let id = checked_job(&mut s);
    let files = s.store.dir.join(".files").join(&id);
    std::fs::remove_dir_all(&files).unwrap();
    std::fs::write(&files, b"not a folder").unwrap();
    let st = start(&mut s, &id);
    assert!(st["sheets"][0]["attached"].is_null(), "{st:#}");
    let note = st["files_note"].as_str().unwrap();
    assert!(note.contains("could not be listed"), "{note}");
    cleanup(&s);
    let mut s = server();
    let id = checked_job(&mut s);
    let st = start(&mut s, &id);
    assert_eq!(st["sheets"][0]["attached"], true, "{st:#}");
    assert!(st.get("files_note").is_none(), "{st:#}");
    cleanup(&s);
}

/// ERR-18 / RES-21: two sources in one call are refused as two.
#[test]
fn a_path_together_with_an_attached_file_is_refused() {
    let mut s = server();
    let id = hip_job(&mut s);
    attach(&mut s, &id, "roofplan.pdf", &pdf(&roof_plan(4.0)));
    let path = sheet(&s, "plan.pdf", &roof_plan(4.0));
    for more in [
        json!({ "id": id }),
        json!({ "id": id, "file": "roofplan.pdf" }),
        json!({ "file": "roofplan.pdf" }),
    ] {
        let e = refused(&mut s, "drawing_info", on(&path, more));
        assert_eq!(e, "give either `path`, or `id` with `file`, not both");
    }
    // Null is left out.
    let nulls = json!({ "id": null, "file": null });
    call(&mut s, "drawing_info", on(&path, nulls));
    let given = json!({ "file": "roofplan.pdf", "path": path, "scale": 100, "origin": ORIGIN });
    let e = refused(&mut s, "check_roof", json!({ "id": id, "sheet": given }));
    assert!(e.contains("not both") && !e.contains("needs"), "{e}");
    let e = refused(
        &mut s,
        "check_roof",
        json!({ "id": id, "sheet": { "file": "roofplan.pdf", "origin": ORIGIN } }),
    );
    assert!(e.contains("missing argument `scale`"), "{e}");
    cleanup(&s);
}

fn evidence(id: &str, sheets: Value, readings: Value) -> Value {
    json!({ "id": id, "summary": "Values read", "sheets": sheets, "readings": readings })
}

/// The refusal of `set_evidence`, with nothing saved.
fn evidence_refused(s: &mut Server, id: &str, args: Value) -> String {
    let before = s.store.load(id).unwrap();
    let e = refused(s, "set_evidence", args);
    assert_eq!(s.store.load(id).unwrap(), before, "saved: {e}");
    in_words(&e);
    e
}

/// ERR-18: page 5 of a drawing with one page was recorded without a word.
#[test]
fn set_evidence_refuses_a_page_the_attached_pdf_does_not_have() {
    let mut s = server();
    let id = hip_job(&mut s);
    attach(&mut s, &id, "roofplan.pdf", &pdf(&roof_plan(4.0)));
    attach(&mut s, &id, "broken.pdf", b"no drawing");
    let on_page = |file: &str, page: u32| {
        let mut sheet = roof_plan_sheet(file, 100.0);
        sheet["page"] = json!(page);
        sheet
    };
    let sheets = json!([on_page("roofplan.pdf", 0), on_page("roofplan.pdf", 5)]);
    let e = evidence_refused(&mut s, &id, evidence(&id, sheets, json!([])));
    assert!(e.contains("`sheets[1]`: page 5 does not exist"), "{e}");
    assert!(e.contains("has 1 page, counted from 0"), "{e}");
    assert!(e.ends_with("(out_of_range)"), "{e}");
    // One that cannot be opened is check_roof's to tell.
    let sheets = json!([
        on_page("roofplan.pdf", 0),
        on_page("broken.pdf", 5),
        on_page("no.pdf", 5)
    ]);
    let r = call(&mut s, "set_evidence", evidence(&id, sheets, json!([])));
    assert_eq!(r["evidence"]["sheets"], 3, "{r:#}");
    cleanup(&s);
}

/// RES-18: a negative page or index in the evidence is named with its code.
#[test]
fn set_evidence_names_a_bad_whole_number_and_a_missing_value() {
    let mut s = server();
    let id = hip_job(&mut s);
    let page = |p: Value| json!([{ "file": "a.pdf", "page": p, "role": "plan" }]);
    let reading = |k: &str, v: Value| {
        let mut r = json!({ "kind": "pitch", "value": 40, "part": 0, "wall": 0 });
        r[k] = v;
        json!([r])
    };
    for (sheets, readings, says, code) in [
        (
            page(json!(-3)),
            json!([]),
            "`sheets[0]`: `page` must be a whole number from 0, not -3",
            "out_of_range",
        ),
        (
            json!([]),
            reading("sheet", json!(-1)),
            "`readings[0]`: `sheet` must be a whole number from 0, not -1",
            "evidence_sheet",
        ),
        (
            json!([]),
            reading("wall", json!(-1)),
            "`wall` must be a whole number from 0, not -1",
            "evidence_target",
        ),
        (
            json!([]),
            reading("id", json!(1e12)),
            "`id` must be at most",
            "out_of_range",
        ),
    ] {
        let e = evidence_refused(&mut s, &id, evidence(&id, sheets, readings));
        assert!(e.contains(says), "{e}");
        assert!(e.ends_with(&format!("({code})")), "{e}");
    }
    let e = evidence_refused(
        &mut s,
        &id,
        evidence(&id, json!([]), reading("value", json!(null))),
    );
    assert_eq!(e, "`readings[0]`: missing argument `value`");
    let e = evidence_refused(&mut s, &id, evidence(&id, json!([]), json!(null)));
    assert_eq!(e, "missing argument `readings`");
    // 1.0 is 1 and null is left out.
    let sheets =
        json!([{ "file": "a.pdf", "page": 1.0, "role": "plan", "title": null, "scale": null }]);
    let r = call(
        &mut s,
        "set_evidence",
        evidence(&id, sheets, reading("wall", json!(1.0))),
    );
    assert_eq!(r["evidence"]["readings"], 1, "{r:#}");
    let ev = s.store.load(&id).unwrap().evidence.unwrap();
    assert_eq!((ev.sheets[0].page, ev.readings[0].wall), (1, Some(1)));
    cleanup(&s);
}

/// SES-05: a `ts_ms` as some clients send it.
#[test]
fn a_revert_takes_a_time_written_with_a_point() {
    for tool in ["revert_to", "revert_last_change"] {
        let mut s = server();
        let id = hip_job(&mut s);
        let edit = json!({ "id": id, "name": "B", "summary": "renamed" });
        call(&mut s, "update_job", edit);
        let h = call(&mut s, "get_history", json!({ "id": id }));
        let ts = h[0]["ts_ms"].as_u64().unwrap();
        let args = |ts: Value| json!({ "id": id, "ts_ms": ts, "summary": "back" });
        let e = refused(&mut s, tool, args(json!(-1)));
        assert_eq!(e, "`ts_ms` must be a whole number from 0, not -1", "{tool}");
        let r = call(&mut s, tool, args(json!(ts as f64)));
        assert_eq!(r["reverted"], true, "{tool}: {r:#}");
        assert_eq!(s.store.load(&id).unwrap().name, "Valba", "{tool}");
        cleanup(&s);
    }
    let mut s = server();
    let id = hip_job(&mut s);
    let e = refused(&mut s, "revert_to", json!({ "id": id, "summary": "x" }));
    assert_eq!(e, "missing argument `ts_ms`");
    cleanup(&s);
}

/// SES-08: a revert that does nothing says so.
#[test]
fn reverting_an_undone_change_again_says_that_nothing_was_done() {
    let mut s = server();
    let id = hip_job(&mut s);
    let edit = json!({ "id": id, "name": "B", "summary": "renamed" });
    call(&mut s, "update_job", edit);
    let history = |s: &mut Server| call(s, "get_history", json!({ "id": id }));
    let ts = history(&mut s)[0]["ts_ms"].clone();
    let args = json!({ "id": id, "ts_ms": ts, "summary": "back" });
    let r = call(&mut s, "revert_to", args.clone());
    assert_eq!(r["reverted"], true, "{r:#}");
    let before = history(&mut s);
    let r = call(&mut s, "revert_to", args);
    assert_eq!(r["reverted"], false, "{r:#}");
    let note = r["note"].as_str().unwrap();
    assert!(note.contains("this change is already undone"), "{note}");
    assert_eq!(history(&mut s), before);
    cleanup(&s);
}

/// RES-02: an empty list of dimensions says why and what to do.
#[test]
fn a_sheet_without_dimensions_says_what_was_looked_at() {
    let mut s = server();
    let plain = sheet(&s, "plain.pdf", &[([20.0, 30.0], [120.0, 30.0])]);
    let r = call(&mut s, "drawing_dimensions", on(&plain, json!({})));
    assert_eq!(r["chains"], json!([]));
    assert_eq!(r["searched"]["candidate_lines"], 1, "{r:#}");
    assert_eq!(r["searched"]["lines_without_marks"], 1, "{r:#}");
    let note = r["note"].as_str().unwrap();
    assert!(note.contains("No dimension was found: 1 lines"), "{note}");
    assert!(note.contains("measure_drawing"), "{note}");
    let path = sheet(&s, "dim.pdf", &dimension());
    let r = call(
        &mut s,
        "drawing_dimensions",
        on(&path, json!({ "scale": 50 })),
    );
    assert_eq!(len(&r["chains"]), 1, "{r:#}");
    assert_eq!(r["chains"][0]["dimensions"][0]["real_mm"], 5000.0, "{r:#}");
    assert!(r.get("searched").is_none(), "{r:#}");
    let long = on(&path, json!({ "min_length_mm": 150 }));
    let r = call(&mut s, "drawing_dimensions", long);
    assert_eq!(r["chains"], json!([]));
    let note = r["note"].as_str().unwrap();
    assert!(note.contains("shorter than `min_length_mm` 150"), "{note}");
    cleanup(&s);
}

/// RES-09: the description offers only what the tool has.
#[test]
fn the_description_of_drawing_dimensions_names_what_the_tool_has() {
    let d = described("drawing_dimensions");
    assert!(!d.contains("`read`") && !d.contains("implied_scale"), "{d}");
    for word in [
        "`from`",
        "`to`",
        "`mid`",
        "`sheet_mm`",
        "`real_mm`",
        "`searched`",
    ] {
        assert!(d.contains(word), "{word}: {d}");
    }
}

/// RES-22: every drawing tool says that the file is cut off.
#[test]
fn every_drawing_tool_tells_a_file_cut_off_before_its_end() {
    let mut s = server();
    let whole = pdf(&dimension());
    let cut = whole.len() - 60;
    let path = write(&s, "cut.pdf", &whole[..cut]);
    let whole = write(&s, "whole.pdf", &whole);
    let triangle = json!([[40, 50], [140, 50], [140, 120]]);
    for (tool, args) in [
        ("drawing_lines", json!({ "region": [0, 0, 210, 297] })),
        ("drawing_dimensions", json!({})),
        (
            "measure_drawing",
            json!({ "from": [40, 50], "to": [140, 50] }),
        ),
        ("trace_outline", json!({ "points": triangle })),
    ] {
        let r = call(&mut s, tool, on(&path, args.clone()));
        assert_eq!(r["file_truncated"], true, "{tool}: {r:#}");
        let note = r["file_note"].as_str().unwrap();
        assert!(note.contains("ask the user for the whole file"), "{note}");
        let r = call(&mut s, tool, on(&whole, args));
        assert!(r.get("file_truncated").is_none(), "{tool}: {r:#}");
    }
    let r = call(&mut s, "view_drawing", on(&path, json!({})));
    assert!(r.to_string().contains("file_truncated"), "view_drawing");
    let r = call(&mut s, "drawing_info", on(&path, json!({})));
    assert_eq!(r["pages"][0]["file_truncated"], true, "{r:#}");
    assert!(described("drawing_info").contains("file_truncated"));
    cleanup(&s);
}

/// RES-05: no roof is not "off the roof".
#[test]
fn roof_at_says_that_the_building_under_a_point_has_no_roof() {
    let mut s = server();
    let gable = json!({ "gable": true });
    let args = json!({ "name": "Half", "summary": "x", "parts": [
        { "points": [[0, 0], [10, 0], [10, 8], [0, 8]] },
        { "name": "Shed", "points": [[30, 0], [36, 0], [36, 5], [30, 5]],
          "edges": [gable, gable, gable, gable] },
    ] });
    let id = call(&mut s, "create_project", args)["id"].clone();
    let points = json!([[5, 4], [33, 2], [20, 4]]);
    let r = call(&mut s, "roof_at", json!({ "id": id, "points": points }));
    let at = &r["points"];
    assert!(at[0]["roof_height"].is_number(), "{r:#}");
    assert_eq!(at[1]["roof"], "not_calculated", "{r:#}");
    assert_eq!(
        (&at[1]["part"], &at[1]["name"]),
        (&json!(1), &json!("Shed"))
    );
    let calc = call(&mut s, "calc", json!({ "id": id }));
    assert_eq!(at[1]["error"], calc["parts"][1]["error"], "calc's reason");
    assert!(at[1]["error"]["message"].is_string(), "{r:#}");
    assert!(at[2].is_null(), "{r:#}");
    assert!(described("roof_at").contains("not_calculated"));
    cleanup(&s);
}

/// RES-07: a small drawing is called `empty`; the description says it.
#[test]
fn drawing_info_describes_every_kind_of_page() {
    let mut s = server();
    let path = sheet(&s, "small.pdf", &roof_plan(4.0));
    let r = call(&mut s, "drawing_info", on(&path, json!({})));
    assert_eq!(r["pages"][0]["kind"], "empty", "{r:#}");
    let d = described("drawing_info");
    for kind in [
        "vector_with_text",
        "vector_outlined_text",
        "raster",
        "empty",
    ] {
        assert!(d.contains(&format!("`{kind}`")), "{kind}: {d}");
    }
    assert!(d.contains("fewer than 50 line segments"), "{d}");
    cleanup(&s);
}

/// RES-08: corners given clockwise came back in one order and the edges in
/// metres in the other, so the warning named another wall.
#[test]
fn trace_outline_numbers_every_list_in_the_order_of_its_points() {
    let mut s = server();
    // 12, 8, 5, 5, 7 and 13 m at 1:100, clockwise; the third edge is not drawn.
    let corners = [
        [40.0, 40.0],
        [160.0, 40.0],
        [160.0, 120.0],
        [110.0, 120.0],
        [110.0, 170.0],
        [40.0, 170.0],
    ];
    let segs: Vec<_> = (0..6)
        .filter(|i| *i != 2)
        .map(|i| (corners[i], corners[(i + 1) % 6]))
        .collect();
    let path = sheet(&s, "l.pdf", &segs);
    let mut other_way = corners;
    other_way.reverse();
    for (points, turned) in [(corners, true), (other_way, false)] {
        for scale in [Some(100), None] {
            let args = on(&path, json!({ "points": points, "scale": scale }));
            let r = call(&mut s, "trace_outline", args);
            assert_eq!(r["points"][0], json!(points[0]), "the first corner: {r:#}");
            assert_eq!(r.get("order_turned").is_some(), turned, "{r:#}");
            let note = r["note"].as_str().unwrap_or("");
            assert_eq!(note.contains("clockwise"), turned, "{r:#}");
            let f = |v: &Value| v.as_f64().unwrap();
            let loose: Vec<usize> = (0..6).filter(|i| f(&r["edges_drawn"][*i]) < 0.5).collect();
            assert_eq!(loose.len(), 1, "{r:#}");
            let says = format!("edges {loose:?}");
            assert!(r["warning"].as_str().unwrap().contains(&says), "{r:#}");
            for i in 0..6 {
                let p = |k: usize| (f(&r["points"][k % 6][0]), f(&r["points"][k % 6][1]));
                let (a, b) = (p(i), p(i + 1));
                let drawn = (b.0 - a.0).hypot(b.1 - a.1);
                assert!((f(&r["edges_sheet_mm"][i]) - drawn).abs() < 0.01, "{r:#}");
                if scale.is_some() {
                    assert!(
                        (f(&r["edges_m"][i]) - drawn / 10.0).abs() < 0.002,
                        "{i}: {r:#}"
                    );
                }
            }
            if scale.is_some() {
                assert_eq!(f(&r["edges_m"][loose[0]]), 5.0, "{r:#}");
                assert!(f(&r["area_m2"]) > 0.0, "counter-clockwise: {r:#}");
            }
        }
    }
    cleanup(&s);
}

/// RES-16: a region beside the page is no empty answer.
#[test]
fn a_region_outside_the_page_is_refused_by_every_tool_alike() {
    let mut s = server();
    let path = sheet(&s, "plan.pdf", &roof_plan(4.0));
    for region in [json!([-300, 0, 100, 100]), json!([0, 297.5, 10, 10])] {
        let mut told: Vec<String> = Vec::new();
        for tool in ["view_drawing", "drawing_lines", "drawing_dimensions"] {
            told.push(refused(
                &mut s,
                tool,
                on(&path, json!({ "region": region })),
            ));
        }
        assert!(told[0].contains("lies outside the page"), "{told:?}");
        assert!(told[0].contains("210 x 297 mm"), "{told:?}");
        assert!(told.iter().all(|t| *t == told[0]), "{told:?}");
    }
    let part = json!({ "region": [-50, -50, 100, 100] });
    call(&mut s, "drawing_lines", on(&path, part));
    cleanup(&s);
}

/// RES-17: a scale that makes every length 0 is refused, and the
/// descriptions say what the image limits do.
#[test]
fn a_scale_that_gives_no_length_is_refused_and_the_image_limits_are_described() {
    let mut s = server();
    let path = sheet(&s, "dim.pdf", &dimension());
    let triangle = json!([[40, 50], [140, 50], [140, 120]]);
    for (tool, args) in [
        (
            "measure_drawing",
            json!({ "from": [40, 50], "to": [140, 50] }),
        ),
        ("drawing_dimensions", json!({})),
        ("trace_outline", json!({ "points": triangle })),
    ] {
        let mut args = on(&path, args);
        args["scale"] = json!(1e-9);
        let e = refused(&mut s, tool, args.clone());
        assert!(e.contains("`scale` 1e-9 is too small"), "{tool}: {e}");
        for bad in [json!(0), json!(-100)] {
            args["scale"] = bad.clone();
            let e = refused(&mut s, tool, args.clone());
            assert!(e.contains("denominator"), "{tool}: {e}");
            assert!(e.contains(&format!("not {bad}")), "{tool}: {e}");
        }
    }
    let d = described("view_drawing");
    for says in [
        "below 200 it counts as 200, above 4096 as 4096",
        "gives a longer image than `max_px`",
        "a higher one counts as 1200",
        "0 or less counts as left out",
    ] {
        assert!(d.contains(says), "{says}: {d}");
    }
    cleanup(&s);
}

/// The uncounted lines of `line_details` against `calc`'s totals of them.
#[track_caller]
fn uncounted_as_calc(s: &mut Server, id: &Value, n: usize) -> Value {
    let calc = call(s, "calc", json!({ "id": id }));
    let r = call(s, "line_details", json!({ "id": id }));
    let list = r["uncounted"].as_array().unwrap();
    assert_eq!(list.len(), n, "{r:#}");
    let mut sums = std::collections::BTreeMap::<String, f64>::new();
    let fields = |l: &Value| -> Vec<String> { l.as_object().unwrap().keys().cloned().collect() };
    for l in list {
        assert_eq!(fields(l), fields(&r["lines"][0]), "the same fields");
        assert_eq!(l["counted_length"], 0.0, "{l}");
        assert!(!r["lines"].as_array().unwrap().contains(l), "counted too");
        *sums.entry(l["code"].as_str().unwrap().into()).or_default() +=
            l["length"].as_f64().unwrap();
    }
    let codes = &calc["total"]["uncounted_lines_m"]["codes"];
    assert_eq!(codes.as_object().unwrap().len(), sums.len(), "{codes}");
    for (code, sum) in sums {
        let want = codes[&code].as_f64().unwrap();
        assert!((sum - want).abs() < 0.0051, "{code}: {sum}, calc {want}");
    }
    r
}

/// TEST-09 (PAR-001): the plan draws the edges past which the roof goes on
/// as "not counted"; `line_details` left them out.
#[test]
fn line_details_lists_the_uncounted_edges_apart() {
    let mut s = server();
    let house = |gables: [Value; 2]| {
        let [east, west] = gables;
        json!({ "name": "House", "summary": "x", "parts": [{
            "points": [[0, 0], [10, 0], [10, 8], [0, 8]],
            "defaults": { "pitch_deg": 40, "eave_height": 3, "overhang": 0 },
            "edges": [{}, east, {}, west] }] })
    };
    let ends = json!({ "gable": true });
    let goes_on = json!({ "gable": true, "roof_continues": true });
    let plain = call(
        &mut s,
        "create_project",
        house([ends.clone(), ends.clone()]),
    );
    let r = call(&mut s, "line_details", json!({ "id": plain["id"] }));
    assert!(r.get("uncounted").is_none(), "{r:#}");
    let all = len(&r["lines"]);
    let one = call(&mut s, "create_project", house([goes_on.clone(), ends]));
    let r = uncounted_as_calc(&mut s, &one["id"], 2);
    assert_eq!(len(&r["lines"]) + 2, all, "{r:#}");
    let l = &r["uncounted"][0];
    assert!((l["length"].as_f64().unwrap() - 5.2216).abs() < 1e-3, "{l}");
    assert_eq!((&l["part"], len(&l["faces"])), (&json!(0), 1), "{l}");
    // The filters hold for them too.
    let asked = json!({ "id": one["id"], "code": "OL" });
    let r = call(&mut s, "line_details", asked);
    assert_eq!(len(&r["uncounted"]), 1, "{r:#}");
    let two = call(
        &mut s,
        "create_project",
        house([goes_on.clone(), goes_on.clone()]),
    );
    uncounted_as_calc(&mut s, &two["id"], 4);
    // A shed: the wall of its top edge is a gable past which it goes on.
    let gable = json!({ "gable": true });
    let shed = json!({ "name": "Shed", "summary": "x", "parts": [{
        "points": [[0, 0], [10, 0], [10, 5], [0, 5]],
        "defaults": { "pitch_deg": 20, "eave_height": 3, "overhang": 0 },
        "edges": [{}, gable, goes_on, gable] }] });
    let shed = call(&mut s, "create_project", shed);
    let r = uncounted_as_calc(&mut s, &shed["id"], 1);
    assert_eq!(r["uncounted"][0]["code"], "P", "{r:#}");
    let d = described("line_details");
    assert!(d.contains("these lines are in no total"), "{d}");
    cleanup(&s);
}

/// RES-19 (PAR-008) in the result tools.
#[test]
fn result_tools_name_a_bad_part_index() {
    let mut s = server();
    let id = hip_job(&mut s);
    for tool in ["calc_breakdown", "line_details"] {
        call(&mut s, tool, json!({ "id": id, "part": 0.0 }));
        let e = refused(&mut s, tool, json!({ "id": id, "part": -1 }));
        assert_eq!(e, "`part` must be a part index from 0, not -1", "{tool}");
        let e = refused(&mut s, tool, json!({ "id": id, "part": 3 }));
        assert!(e.contains("`part` 3 out of range"), "{tool}: {e}");
    }
    cleanup(&s);
}

/// NAIVE-03: a floor plan draws no ridge; its warnings are no fault of the roof.
#[test]
fn check_roof_says_what_a_floor_plan_cannot_show() {
    let d = described("check_roof");
    assert!(
        d.contains("A floor plan draws no ridges, hips or valleys"),
        "{d}"
    );
    assert!(d.contains("no fault of the roof"), "{d}");
    assert!(!d.contains("Every warning is yours to resolve"), "{d}");
}
