//! Round 2 of hunt 2026-12-31-whole-mcp, package check.

use serde_json::{Value, json};

use super::check::{attach, hip_job, pdf, roof_plan, roof_plan_sheet};
use super::session::{
    answers, call, check_id, checked_job, cleanup, get_check, refused, server, start,
};
use crate::Server;

/// The reading of [`checked_job`] and its value.
const READING_ID: u64 = 7;
const READING_VALUE: f64 = 3.0;

fn described(name: &str) -> String {
    let tools = crate::tools::tools();
    let t = (tools.as_array().unwrap().iter()).find(|t| t["name"] == name);
    t.unwrap()["description"].as_str().unwrap().to_string()
}

fn record(s: &mut Server, id: &str, sheets: Value, readings: Value) -> Value {
    let args =
        json!({ "id": id, "summary": "Values read", "sheets": sheets, "readings": readings });
    call(s, "set_evidence", args)
}

/// The refusal of `set_evidence`, with nothing saved.
#[track_caller]
fn evidence_refused(s: &mut Server, id: &str, sheets: Value, readings: Value) -> String {
    let before = s.store.load(id).unwrap();
    let args =
        json!({ "id": id, "summary": "Values read", "sheets": sheets, "readings": readings });
    let e = refused(s, "set_evidence", args);
    assert_eq!(s.store.load(id).unwrap(), before, "saved: {e}");
    assert!(e.chars().count() < 250, "{e}");
    e
}

fn sheet_with(key: &str, v: Value) -> Value {
    let mut s = json!({ "file": "a.pdf", "role": "plan" });
    s[key] = v;
    json!([s])
}

/// Two readings, the second with `key`: its place is 1.
fn reading_with(key: &str, v: Value) -> Value {
    let good = json!({ "kind": "pitch", "value": 40, "part": 0, "wall": 0 });
    let mut bad = good.clone();
    bad[key] = v;
    json!([good, bad])
}

/// WALLS-11: a sheet point with a null in it answered "invalid type: null,
/// expected f64".
#[test]
fn a_sheet_point_that_is_not_two_numbers_is_refused_in_words() {
    let mut s = server();
    let id = hip_job(&mut s);
    for bad in [json!([null, 1]), json!([1, null]), json!([null, null])] {
        for (sheets, readings, place) in [
            (
                sheet_with("origin_sheet_mm", bad.clone()),
                json!([]),
                "`sheets[0].origin_sheet_mm`",
            ),
            (
                json!([]),
                reading_with("at_sheet_mm", bad.clone()),
                "`readings[1].at_sheet_mm`",
            ),
        ] {
            let e = evidence_refused(&mut s, &id, sheets, readings);
            assert!(
                e.starts_with(&format!("{place} must be [x, y]: two numbers")),
                "{e}"
            );
            assert!(e.ends_with("(out_of_range)"), "{e}");
            assert!(!e.contains("f64") && !e.contains("invalid type"), "{e}");
        }
    }
    cleanup(&s);
}

/// WALLS-11: a value of 1e308 was printed with its 309 digits.
#[test]
fn a_huge_number_in_the_evidence_is_told_in_a_few_characters() {
    let mut s = server();
    let id = hip_job(&mut s);
    for (sheets, readings) in [
        (json!([]), reading_with("value", json!(1e308))),
        (json!([]), reading_with("pitch_deg", json!(-1e308))),
        (
            json!([]),
            reading_with("at_sheet_mm", json!([1e308, 1e308])),
        ),
        (sheet_with("scale", json!(1e308)), json!([])),
        (sheet_with("scale", json!(1e-300)), json!([])),
        (sheet_with("origin_sheet_mm", json!([1, 1e308])), json!([])),
    ] {
        let e = evidence_refused(&mut s, &id, sheets, readings);
        assert!(e.contains("1e308") || e.contains("1e-300"), "{e}");
        assert!(e.ends_with("(out_of_range)"), "{e}");
    }
    cleanup(&s);
}

/// R2-C3: the bounds of the number type were named, not the tool's.
#[test]
fn set_evidence_names_the_real_bounds_of_a_page_and_an_id() {
    let mut s = server();
    let id = hip_job(&mut s);
    for page in [
        json!(10_000),
        json!(4_294_967_295_u64),
        json!(4_294_967_296_u64),
        json!(1e30),
    ] {
        let e = evidence_refused(&mut s, &id, sheet_with("page", page), json!([]));
        assert!(e.contains("`page` must be at most 9999, not"), "{e}");
    }
    for low in [-1, 0] {
        let e = evidence_refused(&mut s, &id, json!([]), reading_with("id", json!(low)));
        let says = format!("`readings[1]`: `id` must be a whole number from 1, not {low}");
        assert!(e.starts_with(&says), "{e}");
    }
    for high in [json!(2_147_483_648_u64), json!(1e30)] {
        let e = evidence_refused(&mut s, &id, json!([]), reading_with("id", high));
        assert!(e.contains("`id` must be at most 2147483647, not"), "{e}");
    }
    record(
        &mut s,
        &id,
        sheet_with("page", json!(9999)),
        reading_with("id", json!(2147483647)),
    );
    cleanup(&s);
}

/// R2-C1: `cannot_read` beside a value for the same reading passed.
#[test]
fn finish_check_refuses_a_reading_answered_twice_and_stays_open() {
    let mut s = server();
    let id = checked_job(&mut s);
    let st = start(&mut s, &id);
    let value = json!({ "id": READING_ID, "value": READING_VALUE, "text": "3" });
    let other = json!({ "id": READING_ID, "value": READING_VALUE + 1.0, "text": "4" });
    let cannot = json!({ "id": READING_ID, "cannot_read": true, "note": "outlined text" });
    for twice in [
        json!([cannot, value]),
        json!([value, cannot]),
        json!([value, other]),
        json!([value, value]),
    ] {
        let mut a = answers(&st, &[]);
        a["readings"] = twice;
        let e = refused(&mut s, "finish_check", a);
        assert!(e.starts_with("checklist_mismatch:"), "{e}");
        let says = format!("`readings` answers reading {READING_ID} more than once");
        assert!(e.contains(&says), "{e}");
        let g = get_check(&mut s, &id);
        assert_eq!(g["state"], "open", "{g:#}");
        assert_eq!(g["findings_open"], 0, "{g:#}");
    }
    let r = call(&mut s, "finish_check", answers(&st, &[]));
    assert_eq!(r["result"], "passed", "{r:#}");
    assert!(described("finish_check").contains("answered more than once"));
    cleanup(&s);
}

/// R2-C2: the reason of a `cannot_read` is asked for but not stored (the
/// check file has no room for 500 of them per check), and the tool says so.
#[test]
fn finish_check_says_that_the_note_of_a_reading_is_not_kept() {
    let d = described("finish_check");
    assert!(
        d.contains("a reading's `note` and `text` are not kept"),
        "{d}"
    );
    // The place it names instead is kept and shown.
    let mut s = server();
    let id = checked_job(&mut s);
    let st = start(&mut s, &id);
    let mut a = answers(&st, &[]);
    for item in a["checklist"].as_array_mut().unwrap() {
        if item["item"] == "readings" {
            item["note"] = json!("reading 7 is outlined text");
        }
    }
    call(&mut s, "finish_check", a);
    let g = get_check(&mut s, &id);
    let kept = g["last_check"]["result"]["checklist"].as_array().unwrap();
    assert!(
        (kept.iter()).any(|i| i["item"] == "readings" && i["note"] == "reading 7 is outlined text"),
        "{g:#}"
    );
    cleanup(&s);
}

/// ERR-17: `checklist.sheet` and `readings.id` named no answer.
#[test]
fn finish_check_names_the_answer_with_a_bad_number() {
    let mut s = server();
    let id = checked_job(&mut s);
    let st = start(&mut s, &id);
    assert!(!check_id(&st).is_empty());
    let good = answers(&st, &[]);
    let at = |item: &str| {
        let list = good["checklist"].as_array().unwrap();
        list.iter().position(|a| a["item"] == item).unwrap()
    };
    let mut cases: Vec<(Value, &str)> = Vec::new();
    let mut with = |place: &'static str, change: &dyn Fn(&mut Value)| {
        let mut a = good.clone();
        change(&mut a);
        cases.push((a, place));
    };
    for bad in [json!(-1), json!(77)] {
        with("out_of_range: `checklist.outline.sheet`", &|a| {
            a["checklist"][at("outline")]["sheet"] = bad.clone();
        });
    }
    with("out_of_range: `checklist.counts.counted.windows`", &|a| {
        a["checklist"][at("counts")]["counted"]["windows"] = json!(-1);
    });
    with(
        "out_of_range: `checklist.scale.dimensions[1].sheet_mm`",
        &|a| {
            a["checklist"][at("scale")]["dimensions"][1]["sheet_mm"] = json!(1e308);
        },
    );
    for bad in [json!(-1), json!(0), json!(4_294_967_296_u64)] {
        with("readings_unanswered: `readings[1].id`", &|a| {
            let second = json!({ "id": bad, "value": 1 });
            a["readings"].as_array_mut().unwrap().push(second);
        });
    }
    with("readings_unanswered: `readings[1]`", &|a| {
        let second = json!({ "id": null, "value": 1 });
        a["readings"].as_array_mut().unwrap().push(second);
    });
    with("out_of_range: `readings[0].value`", &|a| {
        a["readings"][0]["value"] = json!(1e308);
    });
    with("finding_unknown: `rechecked[0].finding`", &|a| {
        a["rechecked"] = json!([{ "finding": -1, "resolved": false }]);
    });
    for (a, place) in cases {
        let e = refused(&mut s, "finish_check", a);
        assert!(e.starts_with(place), "{place}: {e}");
        assert!(e.contains("nothing was saved"), "{place}: {e}");
        assert!(e.chars().count() < 250, "{e}");
        assert!(!e.contains("4294967295"), "{e}");
    }
    assert_eq!(get_check(&mut s, &id)["state"], "open");
    cleanup(&s);
}

/// The items of `check_roof` that say why a drawing was not checked.
fn not_checked(v: &Value) -> Vec<Value> {
    let items = v["items"].as_array().unwrap().iter();
    items
        .filter(|i| i["code"] == "drawing_not_checked")
        .cloned()
        .collect()
}

/// R2-C4: a page recorded before its PDF was attached was never compared
/// with the pages the PDF has.
#[test]
fn check_roof_says_that_the_page_of_a_sheet_attached_later_does_not_exist() {
    let mut s = server();
    let id = hip_job(&mut s);
    let mut sheet = roof_plan_sheet("house.pdf", 100.0);
    sheet["page"] = json!(7);
    let other = roof_plan_sheet("house.pdf", 100.0);
    let r = record(&mut s, &id, json!([other, sheet]), json!([]));
    let note = r["note"].as_str().unwrap();
    assert!(note.contains("`sheets[1]`"), "{note}");
    assert!(
        note.contains("page is checked once its file is attached"),
        "{note}"
    );
    attach(&mut s, &id, "house.pdf", &pdf(&roof_plan(4.0)));
    let v = call(&mut s, "check_roof", json!({ "id": id }));
    let items = not_checked(&v);
    assert_eq!(items.len(), 1, "{v:#}");
    assert_eq!(items[0]["reason"], "sheet_unreadable", "{v:#}");
    assert_eq!(items[0]["target"]["sheet"], 1, "{v:#}");
    let says = "page 7 does not exist: `house.pdf` has 1 page, counted from 0";
    assert_eq!(items[0]["detail"], says, "{v:#}");
    // The same for a sheet given in the call.
    let mut sheet = json!({ "file": "house.pdf", "scale": 100, "origin": [50, 200], "page": 3 });
    let v = call(&mut s, "check_roof", json!({ "id": id, "sheet": sheet }));
    let detail = not_checked(&v)[0]["detail"].clone();
    assert!(detail.as_str().unwrap().starts_with("page 3 does"), "{v:#}");
    // A file that is no PDF has no page count.
    attach(&mut s, &id, "broken.pdf", b"no drawing");
    sheet["file"] = json!("broken.pdf");
    let v = call(&mut s, "check_roof", json!({ "id": id, "sheet": sheet }));
    let items = not_checked(&v);
    assert_eq!(items[0]["reason"], "sheet_unreadable", "{v:#}");
    assert!(items[0].get("detail").is_none(), "{v:#}");
    // The checker's brief has it too.
    let st = start(&mut s, &id);
    assert!(
        st["roof_check"].to_string().contains("has 1 page"),
        "{st:#}"
    );
    assert!(described("check_roof").contains("`detail` says so when the page does not exist"));
    cleanup(&s);
}

/// The note on pages is for a page that can be wrong: every PDF has page 0.
#[test]
fn a_first_page_of_a_file_not_attached_yet_gets_no_note_on_pages() {
    let mut s = server();
    let id = hip_job(&mut s);
    let r = record(
        &mut s,
        &id,
        json!([roof_plan_sheet("house.pdf", 100.0)]),
        json!([]),
    );
    let note = r["note"].as_str().unwrap();
    assert!(
        note.contains("Not attached to the job yet: house.pdf"),
        "{note}"
    );
    assert!(!note.contains("page is checked"), "{note}");
    cleanup(&s);
}
