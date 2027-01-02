//! Round 3 of hunt 2026-12-31-whole-mcp, package check.

use serde_json::{Value, json};

use super::check::{attach, hip_job, pdf, roof_plan, roof_plan_sheet};
use super::session::{answers, call, check_id, cleanup, get_check, refused, server, start};
use crate::Server;

fn described(name: &str) -> String {
    let tools = crate::tools::tools();
    let t = (tools.as_array().unwrap().iter()).find(|t| t["name"] == name);
    t.unwrap()["description"].as_str().unwrap().to_string()
}

/// A guide topic on one line.
fn guide(topic: &str) -> String {
    let mut s = server();
    let v = call(&mut s, "tectora_guide", json!({ "topic": topic }));
    cleanup(&s);
    let text = v.as_str().map_or_else(|| v.to_string(), str::to_string);
    text.replace("\\n", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn skill(name: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = root.join("integrations/skills").join(name).join("SKILL.md");
    let text = std::fs::read_to_string(path).unwrap();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn record(s: &mut Server, id: &str, sheets: Value, readings: Value) -> Value {
    let args =
        json!({ "id": id, "summary": "Values read", "sheets": sheets, "readings": readings });
    call(s, "set_evidence", args)
}

/// The hall's sheet: the roof edge 15 x 9 m from (60, 160) mm at 1:100, its
/// ridge, and nothing else.
fn hall_plan() -> Vec<u8> {
    let (l, r, t, b, m) = (60.0, 210.0, 70.0, 160.0, 115.0);
    pdf(&[
        ([l, b], [r, b]),
        ([r, b], [r, t]),
        ([r, t], [l, t]),
        ([l, t], [l, b]),
        ([l, m], [r, m]),
    ])
}

/// The hall with walls `w` x `d`, overhangs 0.40 at the eaves and 0.30 at
/// the gables, its sheet registered with `origin` and the extents with
/// `note`.
fn hall(s: &mut Server, w: f64, d: f64, origin: [f64; 2], note: &str) -> String {
    let eave = json!({ "pitch_deg": 30, "eave_height": 4.5, "overhang": 0.4 });
    let gable = json!({ "gable": true, "eave_height": 4.5, "overhang": 0.3 });
    let part = json!({ "points": [[0, 0], [w, 0], [w, d], [0, d]],
                       "edges": [eave, gable, eave, gable] });
    let r = call(
        s,
        "create_project",
        json!({ "name": "Hall", "parts": [part], "summary": "The hall" }),
    );
    let id = r["id"].as_str().unwrap().to_string();
    attach(s, &id, "hall.pdf", &hall_plan());
    let sheet = json!({ "file": "hall.pdf", "role": "roof_plan", "scale": 100,
                        "origin_sheet_mm": origin });
    let extent = |kind: &str, value: f64, text: &str, at: [f64; 2]| {
        json!({ "kind": kind, "part": 0, "value": value, "text": text, "sheet": 0,
                "at_sheet_mm": at, "note": note })
    };
    let readings = json!([
        extent("extent_x", w, "15 000", [135.0, 170.0]),
        extent("extent_y", d, "9 000", [50.0, 115.0]),
    ]);
    record(s, &id, json!([sheet]), readings);
    id
}

const NOTE: &str = "Roof edge less the overhangs at both ends";

fn right_hall(s: &mut Server) -> String {
    hall(s, 14.4, 8.2, [63.0, 156.0], NOTE)
}

fn with_code(v: &Value, code: &str) -> Vec<Value> {
    let items = v["items"].as_array().unwrap().iter();
    items.filter(|i| i["code"] == code).cloned().collect()
}

/// N-01: 176.53 m² for 155.88 m² passed every check.
#[test]
fn a_hall_entered_at_its_roof_edge_is_warned_of() {
    let mut s = server();
    let wrong = hall(&mut s, 15.0, 9.0, [60.0, 160.0], "");
    let c = call(&mut s, "calc", json!({ "id": wrong }));
    assert!(c.to_string().contains("176.53"), "{c:#}");
    let v = call(&mut s, "check_roof", json!({ "id": wrong }));
    let told = with_code(&v, "walls_on_roof_edge");
    assert_eq!(told.len(), 1, "{v:#}");
    assert_eq!(told[0]["status"], "warning", "{v:#}");
    assert_eq!(told[0]["target"]["walls"], json!([0, 1, 2, 3]), "{v:#}");
    let why = told[0]["detail"].as_str().unwrap();
    assert!(why.contains("bigger by the overhang"), "{why}");
    // The checker gets it in the brief and get_check keeps it.
    let st = start(&mut s, &wrong);
    assert_eq!(
        with_code(&st["roof_check"], "walls_on_roof_edge"),
        told,
        "{st:#}"
    );
    for text in [described("check_roof"), guide("roof-check")] {
        assert!(text.contains("`walls_on_roof_edge`"), "{text}");
    }
    for text in [guide("step-6"), skill("tectora-roof")] {
        assert!(text.contains("walls_on_roof_edge"), "{text}");
        assert!(text.contains("overhang"), "{text}");
    }
    cleanup(&s);
}

#[test]
fn the_right_hall_and_the_hip_get_no_warning_of_the_roof_edge() {
    let mut s = server();
    let id = right_hall(&mut s);
    let c = call(&mut s, "calc", json!({ "id": id }));
    assert!(c.to_string().contains("155.88"), "{c:#}");
    let v = call(&mut s, "check_roof", json!({ "id": id }));
    for i in v["items"].as_array().unwrap() {
        if ["drawing", "evidence"].contains(&i["group"].as_str().unwrap()) {
            assert_eq!(i["status"], "ok", "{i:#}");
        }
    }
    let hip = hip_job(&mut s);
    attach(&mut s, &hip, "house.pdf", &pdf(&roof_plan(4.0)));
    record(
        &mut s,
        &hip,
        json!([roof_plan_sheet("house.pdf", 100.0)]),
        json!([]),
    );
    let v = call(&mut s, "check_roof", json!({ "id": hip }));
    assert!(with_code(&v, "walls_on_roof_edge").is_empty(), "{v:#}");
    cleanup(&s);
}

/// N-02: the brief gave a position and no word of what the job's value is.
#[test]
fn the_checker_learns_what_each_reading_measures_and_never_its_value() {
    let mut s = server();
    let id = right_hall(&mut s);
    let st = start(&mut s, &id);
    let readings = st["readings"].as_array().unwrap();
    assert_eq!(readings.len(), 2, "{st:#}");
    for (r, axis) in readings.iter().zip(["along x", "along y"]) {
        let measures = r["measures"].as_str().unwrap();
        for says in [axis, "on the wall lines", "without the overhangs"] {
            assert!(measures.contains(says), "{says}: {measures}");
        }
        assert_eq!(r["note"], NOTE, "{r:#}");
        assert!(r.get("value").is_none() && r.get("text").is_none(), "{r:#}");
    }
    let brief = st["brief"].as_str().unwrap().split_whitespace();
    let brief = brief.collect::<Vec<_>>().join(" ");
    let says = "`extent_x`/`extent_y` are the wall line; where the sheet's dimension measures the roof edge, take off the overhangs before you pass it, and say so in `text`";
    assert!(brief.contains(says), "{brief}");
    let says = "where the sheet's dimension measures the roof edge, take off the overhangs before you pass it, and say so in `text`";
    assert!(skill("tectora-roof-check").contains(says));
    assert!(described("start_check").contains("what each one `measures`"));
    cleanup(&s);
}

/// The checker passes 15 and 9 as printed, and the finding says why not to
/// make the walls 15 x 9 m.
#[test]
fn a_roof_edge_passed_for_the_wall_line_does_not_send_the_builder_out() {
    let mut s = server();
    let id = right_hall(&mut s);
    let st = start(&mut s, &id);
    let mut a = answers(&st, &[]);
    a["readings"] = json!([
        { "id": st["readings"][0]["id"], "value": 15, "text": "15 000" },
        { "id": st["readings"][1]["id"], "value": 9, "text": "9 000" },
    ]);
    let f = call(&mut s, "finish_check", a);
    let derived = f["derived"].as_array().unwrap();
    assert_eq!(derived.len(), 2, "{f:#}");
    for d in derived {
        let text = d["summary"].as_str().unwrap();
        assert!(text.starts_with("reading_mismatch:"), "{text}");
        assert!(text.contains("exactly the overhangs"), "{text}");
        assert!(text.contains("Do not move the walls"), "{text}");
    }
    cleanup(&s);
}

/// N-04: the eave height is measured at the roof edge, and every text says
/// so: the hall's ridge is 4.5 + 4.5 x tan 30° over the roof edge.
#[test]
fn the_guide_says_everywhere_that_the_eave_height_is_at_the_roof_edge() {
    let mut s = server();
    let id = right_hall(&mut s);
    let c = call(&mut s, "calc", json!({ "id": id }));
    let top = 4.5 + 4.5 * 30f64.to_radians().tan();
    let shown = format!("{:.1}", top);
    assert!(
        c["total"]["heights_m"].to_string().contains(&shown),
        "{c:#}"
    );
    cleanup(&s);
    let model = guide("model");
    assert!(
        model.contains("measured at the outer (overhang) line"),
        "{model}"
    );
    let heights = guide("drawing-roof");
    assert!(
        heights.contains("the height of the roof plane at the roof edge: the outer line, past the overhang, not at the wall line"),
        "{heights}"
    );
    assert!(!heights.contains("roof plane at the outline"), "{heights}");
    assert!(!heights.contains("at the outline you model"), "{heights}");
    assert!(
        guide("checker").contains("the run from the roof edge, where the eave height is measured")
    );
}

/// R3-TOOLS-04: a place the kind does not read was stored without a word.
#[test]
fn every_place_of_a_reading_is_read_or_named_as_not_used() {
    let mut s = server();
    let id = hip_job(&mut s);
    // kind, value, what it reads of part, wall and pitch_deg.
    let kinds: [(&str, f64, &[&str]); 10] = [
        ("roof_area", 129.2, &["part"]),
        ("plan_area", 99.0, &["part"]),
        ("area_by_pitch", 129.2, &["pitch_deg"]),
        ("ridge_height", 6.78, &["part"]),
        ("eave_height", 3.0, &["part", "wall"]),
        ("pitch", 40.0, &["part", "wall"]),
        ("overhang", 0.5, &["part", "wall"]),
        ("wall_length", 10.0, &["part", "wall"]),
        ("extent_x", 10.0, &["part"]),
        ("extent_y", 8.0, &["part"]),
    ];
    let readings: Vec<Value> = (kinds.iter())
        .map(|(k, v, _)| json!({ "kind": k, "value": v, "part": 0, "wall": 0, "pitch_deg": 40 }))
        .collect();
    let r = record(&mut s, &id, json!([]), json!(readings));
    let want: Vec<String> = (kinds.iter().enumerate())
        .flat_map(|(i, (_, _, read))| {
            (["part", "wall", "pitch_deg"].iter())
                .filter(|p| !read.contains(p))
                .map(move |p| format!("readings[{i}].{p}"))
        })
        .collect();
    let mut told: Vec<String> = serde_json::from_value(r["not_used"].clone()).unwrap();
    told.sort();
    let mut want = want;
    want.sort();
    assert_eq!(told, want, "{r:#}");
    assert!(r["note"].as_str().unwrap().contains("Not used:"), "{r:#}");
    let stored = s.store.load(&id).unwrap().evidence.unwrap().readings;
    for (got, (kind, _, read)) in stored.iter().zip(&kinds) {
        let has = [
            ("part", got.part.is_some()),
            ("wall", got.wall.is_some()),
            ("pitch_deg", got.pitch_deg.is_some()),
        ];
        for (place, there) in has {
            assert_eq!(there, read.contains(&place), "{kind}: {place}");
        }
    }
    // Nothing unused: no word of it.
    let good = json!([{ "kind": "roof_area", "value": 129.2, "part": 0 }]);
    let r = record(&mut s, &id, json!([]), good);
    assert!(r.get("not_used").is_none(), "{r:#}");
    assert!(described("set_evidence").contains("`not_used`"));
    cleanup(&s);
}

/// R3-TOOLS-04: the area of one building compared with both.
#[test]
fn check_roof_compares_an_area_with_the_building_it_names() {
    let mut s = server();
    let id = hip_job(&mut s);
    let part = json!({ "points": [[30, 0], [36, 0], [36, 5], [30, 5]],
                       "defaults": { "pitch_deg": 30, "eave_height": 3, "overhang": 0.5 } });
    let add = json!({ "id": id, "part": part, "summary": "A garage" });
    call(&mut s, "add_part", add);
    // 7 x 6 m at the roof edge.
    let area = 42.0 / 30f64.to_radians().cos();
    record(
        &mut s,
        &id,
        json!([]),
        json!([{ "kind": "roof_area", "value": area, "part": 1 },
               { "kind": "plan_area", "value": 42, "part": 1 }]),
    );
    let v = call(&mut s, "check_roof", json!({ "id": id }));
    let items = with_code(&v, "evidence_reading");
    assert_eq!(items.len(), 2, "{v:#}");
    for i in items {
        assert_eq!(i["status"], "ok", "{i:#}");
        assert_eq!(i["target"]["part"], 1, "{i:#}");
    }
    cleanup(&s);
}

/// R3-TOOLS-05: a builder who fixed "wall 1 lacks its covering" read that
/// nothing was changed, and so did the next checker.
#[test]
fn a_fix_of_any_value_of_a_wall_changes_its_findings_target() {
    let mut s = server();
    let id = right_hall(&mut s);
    let st = start(&mut s, &id);
    let c = check_id(&st);
    for wall in [0, 1] {
        call(
            &mut s,
            "report_finding",
            json!({ "check_id": c, "summary": "The covering differs", "severity": "error",
                    "checklist": "roof_form", "target": { "part": 0, "wall": wall } }),
        );
    }
    let mut a = answers(&st, &["roof_form"]);
    a["readings"] = json!([{ "id": st["readings"][0]["id"], "value": 14.4 },
                           { "id": st["readings"][1]["id"], "value": 8.2 }]);
    call(&mut s, "finish_check", a);
    let states = |v: &Value, list: &str| -> Vec<String> {
        (v[list].as_array().unwrap().iter())
            .map(|f| f["target_state"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        states(&get_check(&mut s, &id), "findings"),
        ["same", "same"]
    );
    call(
        &mut s,
        "update_edges",
        json!({ "id": id, "summary": "Gable in sheet metal",
                "changes": [{ "index": 1, "material": 2 }] }),
    );
    let want = ["same", "changed"];
    assert_eq!(states(&get_check(&mut s, &id), "findings"), want);
    let st = start(&mut s, &id);
    assert_eq!(states(&st, "earlier_findings"), want, "{st:#}");
    cleanup(&s);
}

/// R3-DRAW-12: the roof was blamed for lines lost with the end of the file.
#[test]
fn a_roof_plan_cut_off_before_its_end_is_told_and_not_measured() {
    let mut s = server();
    let id = hip_job(&mut s);
    let whole = pdf(&roof_plan(4.0));
    attach(&mut s, &id, "cut.pdf", &whole[..whole.len() - 60]);
    // No page of a cut file is called missing either.
    let mut later = roof_plan_sheet("cut.pdf", 100.0);
    later["page"] = json!(1);
    record(
        &mut s,
        &id,
        json!([roof_plan_sheet("cut.pdf", 100.0), later]),
        json!([]),
    );
    let given = json!({ "file": "cut.pdf", "scale": 100, "origin": [50, 200] });
    for (args, n) in [
        (json!({ "id": id }), 2),
        (json!({ "id": id, "sheet": given }), 1),
    ] {
        let v = call(&mut s, "check_roof", args);
        let items = v["items"].as_array().unwrap();
        let drawing: Vec<&Value> = items.iter().filter(|i| i["group"] == "drawing").collect();
        assert_eq!(drawing.len(), n, "{v:#}");
        for i in drawing {
            assert_eq!(i["code"], "drawing_not_checked", "{v:#}");
            assert_eq!(i["status"], "cannot_check", "{v:#}");
            assert_eq!(i["reason"], "file_truncated", "{v:#}");
            let why = i["detail"].as_str().unwrap();
            assert!(why.contains("`cut.pdf` is cut off"), "{why}");
            assert!(why.contains("ask the user for the whole file"), "{why}");
        }
    }
    for text in [described("check_roof"), guide("roof-check")] {
        assert!(text.contains("file_truncated"), "{text}");
    }
    cleanup(&s);
}

/// R3-DRAW-18: a reading 5 m beside its sheet was saved without a word.
#[test]
fn a_reading_outside_its_sheet_is_refused() {
    let mut s = server();
    let id = hip_job(&mut s);
    attach(&mut s, &id, "house.pdf", &pdf(&roof_plan(4.0)));
    let sheets = json!([{ "file": "later.pdf", "role": "section" },
                        roof_plan_sheet("house.pdf", 100.0)]);
    let at = |sheet: u32, p: Value| json!([{ "kind": "extent_x", "value": 10, "sheet": sheet, "at_sheet_mm": p }]);
    // The page is 210 x 297 mm.
    for (p, shown) in [
        (json!([5000, 205]), "[5000, 205]"),
        (json!([-20, 100]), "[-20, 100]"),
        (json!([100, 300]), "[100, 300]"),
    ] {
        let before = s.store.load(&id).unwrap();
        let args =
            json!({ "id": id, "summary": "Read", "sheets": sheets, "readings": at(1, p.clone()) });
        let e = refused(&mut s, "set_evidence", args);
        assert!(
            e.starts_with(&format!("`readings[0].at_sheet_mm` {shown} is outside")),
            "{e}"
        );
        assert!(e.contains("`house.pdf` is 210 x 297 mm"), "{e}");
        assert!(e.ends_with("(out_of_range)"), "{e}");
        assert_eq!(s.store.load(&id).unwrap(), before, "saved: {e}");
        // The page of a file that is not attached is not known.
        record(&mut s, &id, sheets.clone(), at(0, p));
    }
    for p in [json!([0, 0]), json!([210, 297]), json!([100, 205])] {
        record(&mut s, &id, sheets.clone(), at(1, p));
    }
    assert!(described("set_evidence").contains("an `at_sheet_mm` outside that page"));
    cleanup(&s);
}
