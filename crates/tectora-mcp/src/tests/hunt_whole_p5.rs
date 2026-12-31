//! Hunt `2026-12-31-whole-mcp`, package P5: the sentences of `guide.md` and
//! of the two end-user skills that a client followed into a wrong result,
//! and the parity list's tool for "Replace the selected building".
//!
//! Each test names its finding, asserts that the false sentence is gone and
//! that the answer of the `tectora_guide` call a client makes at that point
//! carries the right one.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tectora_core::store::{Store, now_ms};

use crate::tools::tools;
use crate::{GUIDE, Server};

fn server() -> Server {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tectora-mcp-hunt-p5-{}-{}-{n}",
        now_ms(),
        std::process::id()
    ));
    Server::new(Store::new(dir).unwrap())
}

/// `text` without line breaks and emphasis.
fn flat(text: &str) -> String {
    text.replace("**", "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn guide(args: Value) -> String {
    let mut s = server();
    let v = s
        .call_tool("tectora_guide", &args)
        .unwrap_or_else(|e| panic!("tectora_guide {args}: {e}"));
    let _ = std::fs::remove_dir_all(&s.store.dir);
    flat(v.as_str().expect("a text"))
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn skill(name: &str) -> String {
    let path = root()
        .join("integrations/skills")
        .join(name)
        .join("SKILL.md");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn says(what: &str, text: &str, needles: &[&str]) {
    for n in needles {
        assert!(text.contains(n), "{what} does not say `{n}`:\n{text}");
    }
}

/// `gone` is in no part of the guide and in neither skill.
fn nowhere(gone: &str) {
    for (what, text) in [
        ("guide.md", flat(GUIDE)),
        ("tectora-roof", flat(&skill("tectora-roof"))),
        ("tectora-roof-check", flat(&skill("tectora-roof-check"))),
    ] {
        assert!(!text.contains(gone), "{what} still says `{gone}`");
    }
}

/// A job in a new library; its id.
fn job(s: &mut Server, parts: Value) -> String {
    let r = s
        .call_tool(
            "create_project",
            &json!({ "name": "P5", "parts": parts, "summary": "s" }),
        )
        .unwrap();
    r["id"].as_str().unwrap().to_string()
}

fn call(s: &mut Server, id: &str, tool: &str, mut args: Value) -> Value {
    args["id"] = json!(id);
    s.call_tool(tool, &args)
        .unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
}

// ---------------------------------------------------- the common rules

/// RES-12 / ERR-15: most refusals are sentences without a code.
#[test]
fn the_common_rules_do_not_promise_a_code_for_every_refusal() {
    nowhere("its text starts with a code");
    nowhere("Every refusal of `set_tower` and of an arc ends with its code");
    for args in [
        json!({}),
        json!({ "role": "builder" }),
        json!({ "role": "checker" }),
    ] {
        says(
            &args.to_string(),
            &guide(args),
            &[
                "A refused call saves nothing; its text is a sentence that says what is wrong and what to do.",
                "Some carry a code as well: one lower-case word before the first colon (`check_open: …`) or in parentheses at the end (`(tower_limit)`).",
            ],
        );
    }
}

/// R-NULL, R-INT, R-REQUIRED, R-NOT-USED (PAR-007 to PAR-010).
#[test]
fn the_common_rules_say_how_arguments_are_read() {
    says(
        "the index",
        &guide(json!({})),
        &[
            "`null` for an optional argument means left out, except where the tool says that null clears the value (such as `half_hip` and `breaks`).",
            "A whole number may be written `1.0`; a fraction is refused where a whole number is expected.",
            "A missing required argument is refused, never replaced by a default.",
            "Read `not_used` in an answer: it names the arguments the chosen shape or kind does not use; they changed nothing.",
        ],
    );
}

// ---------------------------------------------------------- the topics

/// RES-11: a tower's lowest eave is in `calc_breakdown`, not in `calc`.
#[test]
fn the_towers_topic_names_the_tool_that_gives_the_eave() {
    nowhere("`calc`'s first tier gives the lowest eave");
    says(
        "towers",
        &guide(json!({ "topic": "towers" })),
        &[
            "the first tier in `calc_breakdown` gives the lowest eave as `bottom_height` and the eave's plan length as `bottom_perimeter`",
        ],
    );
    let mut s = server();
    let square = json!([{ "points": [[0, 0], [12, 0], [12, 8], [0, 8]] }]);
    let id = job(&mut s, square);
    let tower = json!({ "center": [4, 4], "width": 2, "base_height": 12, "preset": "cone",
                        "overhang": 0.3, "summary": "s" });
    call(&mut s, &id, "set_tower", tower);
    let b = call(&mut s, &id, "calc_breakdown", json!({}));
    let _ = std::fs::remove_dir_all(&s.store.dir);
    let tier = &b["towers"][0]["tiers"][0];
    assert!(tier["bottom_height"].as_f64().unwrap() < 12.0, "{tier}");
    assert!(tier["bottom_perimeter"].as_f64().unwrap() > 0.0, "{tier}");
}

/// SES-03: an offer's result is not replaced when the job leaves the draft
/// again.
#[test]
fn the_stored_result_topic_says_that_an_earlier_result_is_kept() {
    says(
        "stored-result",
        &guide(json!({ "topic": "stored-result" })),
        &[
            "unless the job has one already: a job set back to draft and offered again keeps the result of the earlier offer, and `store_result` is what replaces it",
        ],
    );
}

/// NAIVE-04 and NAIVE-15: one outline for wings of one pitch and one eave
/// height; overhangs the sheet gives are modelled.
#[test]
fn an_l_shaped_hip_roof_is_one_outline_in_step_2_the_roof_plan_topic_and_the_skill() {
    nowhere("one part per wing with its own ridge height");
    nowhere("One part per wing or ridge");
    says(
        "step 2",
        &guide(json!({ "role": "builder", "step": 2 })),
        &[
            "Wings with one pitch and one eave height (an L- or T-shaped hip roof) are ONE outline, even if the ridges differ in height; separate parts only for another eave height, or another pitch per wing.",
        ],
    );
    says(
        "roof-plan",
        &guide(json!({ "topic": "roof-plan" })),
        &[
            "Wings with one pitch and one eave height are ONE outline, even if the ridges differ in height; a part of its own only for another eave height or pitch.",
            "If the sheet gives the overhangs (a dimension or a note), walls = roof edge minus the overhang.",
        ],
    );
    says(
        "SKILL.md",
        &flat(&skill("tectora-roof")),
        &["wings with one pitch and one eave height are one outline"],
    );
}

/// NAIVE-04: the figures behind the sentence. The L-shaped hip roof by hand:
/// 157 m² of plan at 35°, eaves round 14 x 13 m; two butted parts count
/// 1 m of eave more and a level valley between them.
#[test]
fn an_l_shaped_hip_roof_drawn_as_two_parts_gives_other_lines() {
    let mut s = server();
    let d = json!({ "pitch_deg": 35, "eave_height": 3, "overhang": 0.5 });
    let one = json!([{ "points": [[0, 0], [12, 0], [12, 8], [7, 8], [7, 13], [0, 13]],
                       "defaults": d }]);
    let two = json!([
        { "points": [[0, 0], [12, 0], [12, 8], [0, 8]], "defaults": d },
        { "points": [[0, 8], [7, 8], [7, 13], [0, 13]], "defaults": d }
    ]);
    let id = job(&mut s, one);
    let one = call(&mut s, &id, "calc", json!({}))["total"].clone();
    let id = job(&mut s, two);
    let two = call(&mut s, &id, "calc", json!({}))["total"].clone();
    let _ = std::fs::remove_dir_all(&s.store.dir);
    let area = 157.0 / 35f64.to_radians().cos();
    assert!((one["roof_area_m2"].as_f64().unwrap() - area).abs() < 0.01);
    let line = |t: &Value, c: &str| t["lines_by_dacad_code_m"][c].as_f64().unwrap_or(0.0);
    assert!((line(&one, "T") - 54.0).abs() < 0.01, "{one}");
    assert_eq!(line(&one, "S"), 0.0, "{one}");
    assert!((line(&two, "T") - 55.0).abs() < 0.01, "{two}");
    assert!(line(&two, "S") > 6.9, "{two}");
}

/// NAIVE-19: `trace_outline` moves every wall by one distance.
#[test]
fn steps_1_and_2_say_what_to_do_with_unequal_overhangs() {
    for step in [1, 2] {
        says(
            &format!("step {step}"),
            &guide(json!({ "step": step })),
            &[
                "`offset_m` is one distance for all walls: with unequal overhangs subtract them by hand and shift `origin_sheet_mm` by the same overhangs",
            ],
        );
    }
}

// ----------------------------------------------------------- the steps

/// NAIVE-06: `height` moves the roof, so it comes before the eaves.
#[test]
fn step_3_sets_the_wall_top_before_the_eaves() {
    nowhere("`eave_height` on it; the wall top from the sections as `height`");
    says(
        "step 3",
        &guide(json!({ "role": "builder", "step": 3 })),
        &[
            "first `height` (the wall top; it moves the eaves too), then the eaves (`eave_height` for all its walls, `update_edges` for single ones); leave `height` out when the drawing gives no wall top: no roof figure depends on it",
        ],
    );
    says(
        "SKILL.md",
        &flat(&skill("tectora-roof")),
        &["set it before the eaves, because it moves them too"],
    );

    // The order the sentence gives ends at the eave that was read; the other
    // one does not.
    let mut s = server();
    let wing = json!([{ "points": [[0, 0], [12, 0], [12, 8], [0, 8]],
                        "defaults": { "pitch_deg": 35, "eave_height": 3, "overhang": 0.5 } }]);
    let id = job(&mut s, wing);
    let height = |h: f64| json!({ "part": 0, "height": h, "summary": "s" });
    let eave = json!({ "part": 0, "eave_height": 2.5, "summary": "s" });
    let read = |s: &mut Server| {
        call(s, &id, "get_project", json!({}))["parts"][0]["edges"][0]["eave_height"]
            .as_f64()
            .unwrap()
    };
    call(&mut s, &id, "set_part_height", height(3.35));
    call(&mut s, &id, "set_part_height", eave);
    assert_eq!(read(&mut s), 2.5);
    call(&mut s, &id, "set_part_height", height(3.5));
    let moved = read(&mut s);
    let _ = std::fs::remove_dir_all(&s.store.dir);
    assert!((moved - 2.65).abs() < 1e-9, "{moved}");
}

/// NAIVE-17: the covering is a step of the builder and an item of the
/// checker.
#[test]
fn the_covering_is_in_step_3_the_checkers_brief_and_the_skill() {
    says(
        "step 3",
        &guide(json!({ "role": "builder", "step": 3 })),
        &["`material` (1 tiles, 2 sheet metal, …; ask if neither the drawing nor the user says)"],
    );
    says(
        "the checker's brief",
        &guide(json!({ "role": "checker" })),
        &["the covering (`material`) against what the drawing says"],
    );
    says(
        "SKILL.md",
        &flat(&skill("tectora-roof")),
        &["the covering as `material`"],
    );
}

/// NAIVE-09: the single object and where its point lies.
#[test]
fn step_5_names_add_object_and_says_that_the_point_is_a_corner() {
    let says_it = "`x`, `y` of a chimney or opening is a corner, not its centre";
    says(
        "step 5",
        &guide(json!({ "role": "builder", "step": 5 })),
        &["`set_openings`", "`add_object`", says_it],
    );
    says("SKILL.md", &flat(&skill("tectora-roof")), &[says_it]);

    let mut s = server();
    let house = json!([{ "points": [[0, 0], [12, 0], [12, 8], [0, 8]] }]);
    let id = job(&mut s, house);
    let chimney = json!({ "kind": "chimney", "x": 3, "y": 2, "summary": "s" });
    call(&mut s, &id, "add_object", chimney);
    let p = call(&mut s, &id, "get_project", json!({}));
    let _ = std::fs::remove_dir_all(&s.store.dir);
    assert_eq!(
        p["chimneys"][0]["corners"][0],
        json!({ "x": 3.0, "y": 2.0 })
    );
}

/// NAIVE-02, NAIVE-03, NAIVE-07: a floor plan instead of a roof plan, and
/// what no check compares.
#[test]
fn steps_2_and_6_cover_a_job_with_only_a_floor_plan_and_a_section() {
    says(
        "step 2",
        &guide(json!({ "role": "builder", "step": 2 })),
        &["With only a floor plan and a section, take the walls from the floor plan"],
    );
    let step = guide(json!({ "role": "builder", "step": 6 }));
    says(
        "step 6",
        &step,
        &[
            "With only a floor plan and a section, register the floor plan as `plan`, never as `roof_plan`: the check then ends `incomplete`, because ridges, hips and valleys cannot be compared with a drawing; tell the user exactly that.",
            "A floor plan draws no ridges, hips or valleys, so a `roof_line_on_drawing` or `roof_lines_on_drawing` warning against one is no fault.",
            "No check compares a chimney's size and position: compare them by eye with the drawing and put them into the notes.",
        ],
    );
    says(
        "SKILL.md",
        &flat(&skill("tectora-roof")),
        &["With only a floor plan and a section, its sheet is a `plan`, never a `roof_plan`"],
    );
}

/// RES-10: `drawing_dimensions` measures; it does not read.
#[test]
fn the_checkers_brief_has_the_written_value_read_on_the_sheet() {
    nowhere("`drawing_dimensions` gives the written value");
    says(
        "the checker's brief",
        &guide(json!({ "topic": "checker" })),
        &[
            "read the written value yourself on the sheet; `drawing_dimensions` gives only the drawn length, `sheet_mm`",
        ],
    );
}

// ------------------------------------------------ names that must exist

/// TEST-07: `replace_part` is an argument of `add_shape_part`.
#[test]
fn the_parity_list_names_the_tool_that_replaces_a_building() {
    let text = std::fs::read_to_string(root().join("docs/ui-mcp-parity.json")).unwrap();
    let list: Value = serde_json::from_str(&text).unwrap();
    let named = list["tauri_commands"]["replace_part"]["mcp"].clone();
    assert_eq!(named, json!(["add_shape_part"]));
    let all = tools();
    let tool = (all.as_array().unwrap().iter())
        .find(|t| t["name"] == "add_shape_part")
        .unwrap();
    assert!(tool["inputSchema"]["properties"]["replace_part"].is_object());
}

/// The property names and enum values of a schema.
fn schema_words(v: &Value, out: &mut BTreeSet<String>) {
    match v {
        Value::Object(m) => {
            if let Some(Value::Object(p)) = m.get("properties") {
                out.extend(p.keys().cloned());
            }
            if let Some(Value::Array(e)) = m.get("enum") {
                out.extend(e.iter().filter_map(|x| x.as_str().map(String::from)));
            }
            m.values().for_each(|x| schema_words(x, out));
        }
        Value::Array(a) => a.iter().for_each(|x| schema_words(x, out)),
        _ => {}
    }
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
}

/// Every word of the crates' own code, comments and tests left out: the
/// codes, notices and answer fields come from here.
fn code_words(dir: &Path, out: &mut BTreeSet<String>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "tests" {
                code_words(&path, out);
            }
        } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            for line in text.lines().filter(|l| !l.trim_start().starts_with("//")) {
                out.extend(words(line).map(String::from));
            }
        }
    }
}

/// `clad_gable` as the enum variant serde writes it from.
fn camel(word: &str) -> String {
    word.split('_')
        .map(|p| {
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

/// TEST-12: every backticked name of the guide and the skills is a tool, an
/// argument, or a code or answer field that the code has today.
#[test]
fn every_name_the_guide_and_the_skills_quote_exists() {
    let all = tools();
    let mut known = BTreeSet::new();
    for t in all.as_array().unwrap() {
        known.insert(t["name"].as_str().unwrap().to_string());
        schema_words(&t["inputSchema"], &mut known);
    }
    for krate in std::fs::read_dir(root().join("crates")).unwrap() {
        let src = krate.unwrap().path().join("src");
        if src.is_dir() {
            code_words(&src, &mut known);
        }
    }
    // Decided for this hunt (R-NOT-USED, PAR-010) and answered by the object
    // and wall tools of its packages P2 and P3; drop this line once they are
    // merged.
    known.insert("not_used".to_string());
    let mut missing = Vec::new();
    let mut seen = 0;
    for (file, text) in [
        ("guide.md", GUIDE.to_string()),
        ("tectora-roof", skill("tectora-roof")),
        ("tectora-roof-check", skill("tectora-roof-check")),
    ] {
        for quoted in text.split('`').skip(1).step_by(2) {
            for w in words(quoted) {
                let name = w.contains('_')
                    && w.chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
                if !name {
                    continue;
                }
                seen += 1;
                if !known.contains(w) && !known.contains(&camel(w)) {
                    missing.push(format!("{file}: `{w}`"));
                }
            }
        }
    }
    assert!(seen > 500, "only {seen} names read");
    assert!(missing.is_empty(), "{missing:#?}");
    // The scan can fail: a name nobody has is not known.
    assert!(!known.contains("check_roofs") && !known.contains(&camel("check_roofs")));
}

/// TEST-12: a one-word tool name (`calc`) is one too: every name used as a
/// tool of the skills exists.
#[test]
fn the_tools_without_an_underscore_are_named_as_they_are() {
    let all = tools();
    let single: Vec<&str> = (all.as_array().unwrap().iter())
        .filter_map(|t| t["name"].as_str())
        .filter(|n| !n.contains('_'))
        .collect();
    assert_eq!(single, ["calc"]);
    assert!(skill("tectora-roof").contains("`calc`"));
    assert!(GUIDE.contains("`calc`"));
}
