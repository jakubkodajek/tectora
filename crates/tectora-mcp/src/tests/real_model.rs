//! `PROD-011`, `PROD-012`, `PAR-006`: the server itself leads a client to
//! model a roof as buildings, and says at once when it entered hand-drawn
//! faces instead (bug report of 2026-12-30).

use serde_json::{Value, json};
use tectora_core::Project;

use super::session::server;
use crate::protocol::failure_line;
use crate::tools::tools;
use crate::{GUIDE, Server};

fn ok(s: &mut Server, id: &str, tool: &str, mut args: Value) -> Value {
    args["id"] = json!(id);
    args["summary"] = json!("x");
    s.call_tool(tool, &args)
        .unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
}

/// A job without a building.
fn empty(s: &Server) -> String {
    let p = Project::from_json(r#"{ "name": "Faces only", "parts": [] }"#).unwrap();
    s.store.save(None, &p).unwrap()
}

fn of_kind(answer: &Value, kind: &str) -> Vec<Value> {
    (answer["warnings"].as_array().into_iter().flatten())
        .filter(|w| w["kind"] == kind)
        .cloned()
        .collect()
}

fn calc(s: &mut Server, id: &str) -> Value {
    s.call_tool("calc", &json!({ "id": id })).unwrap()
}

fn has(what: &str, text: &str, needles: &[&str]) {
    for n in needles {
        assert!(text.contains(n), "{what} does not say `{n}`: {text}");
    }
}

fn metal_and_tiles() -> Value {
    json!([
        { "points": [[0, 0], [6, 0], [6, 4], [0, 4]], "pitch_deg": 35 },
        { "points": [[0, 4], [6, 4], [6, 7], [0, 7]], "pitch_deg": 10, "material": 2 }
    ])
}

fn description(tool: &str) -> String {
    let all = tools();
    let t = (all.as_array().unwrap().iter()).find(|t| t["name"] == tool);
    t.unwrap()["description"].as_str().unwrap().to_string()
}

fn guide(args: Value) -> String {
    let answer = server().call_tool("tectora_guide", &args);
    let answer = answer.unwrap_or_else(|e| panic!("tectora_guide {args}: {e}"));
    answer.as_str().expect("a text").to_string()
}

/// The section `topic` of `guide.md` without its marker, line breaks as
/// spaces.
fn section(topic: &str) -> String {
    let marker = format!("<!-- guide: topic={topic} ");
    let at = GUIDE
        .find(&marker)
        .unwrap_or_else(|| panic!("guide.md has no section `{topic}`"));
    let body = &GUIDE[at + GUIDE[at..].find("-->").unwrap() + 3..];
    flat(&body[..body.find("<!-- guide:").unwrap_or(body.len())])
}

fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Criterion 5: in the very answer of the call that made the job.
#[test]
fn set_manual_on_a_job_without_a_building_says_manual_only_in_its_answer() {
    let mut s = server();
    let id = empty(&s);
    let faces =
        json!({ "faces": [{ "points": [[0, 0], [10, 0], [10, 8], [0, 8]], "pitch_deg": 35 }] });
    let saved = ok(&mut s, &id, "set_manual", faces);
    let told = of_kind(&saved, "manual_only");
    assert_eq!(told.len(), 1, "{:#}", saved["warnings"]);
    assert_eq!(
        (&told[0]["value"], &told[0]["face"]),
        (&json!(1.0), &json!(0))
    );
    assert!(told[0]["part"].is_null(), "{}", told[0]);
    let message = told[0]["message"].as_str().unwrap();
    assert!(message.starts_with("note: "), "{message}");
    has(
        "manual_only",
        message,
        &["create_project", "face_to_part", "3D"],
    );
    assert_eq!(of_kind(&calc(&mut s, &id), "manual_only"), told);

    // The way out it names works.
    let args = json!({ "index": 0, "pitch_deg": 35, "eave_height": 3, "overhang": 0 });
    let built = ok(&mut s, &id, "face_to_part", args);
    assert_eq!(of_kind(&built, "manual_only"), [] as [Value; 0]);
    let r = calc(&mut s, &id);
    assert_eq!(of_kind(&r, "manual_only"), [] as [Value; 0]);
    assert_eq!(r["parts"].as_array().unwrap().len(), 1, "{r:#}");
}

/// Review BUG-2: a tower beside the face has a roof, heights and lines of its
/// own, so the notice speaks of the hand-drawn faces alone.
#[test]
fn manual_only_says_nothing_false_about_a_job_with_a_tower() {
    let mut s = server();
    let id = empty(&s);
    let tower = json!({ "center": [2, 2], "width": 3, "base_height": 5, "preset": "pyramid" });
    ok(&mut s, &id, "set_tower", tower);
    let faces = json!({ "faces": [{ "points": [[20, 0], [26, 0], [26, 4]], "pitch_deg": 30 }] });
    let saved = ok(&mut s, &id, "set_manual", faces);
    // The tower's eave is in the totals.
    let r = calc(&mut s, &id);
    assert!(r["total"]["lines_by_dacad_code_m"]["T"].as_f64().unwrap() > 1.0);
    let told = of_kind(&saved, "manual_only");
    assert_eq!(told.len(), 1, "{:#}", saved["warnings"]);
    let message = told[0]["message"].as_str().unwrap();
    has(
        "manual_only",
        message,
        &["create_project", "face_to_part", "3D"],
    );
    for claim in [
        "line totals are only",
        "no roof is calculated",
        "there is no 3D model",
    ] {
        assert!(!message.contains(claim), "`{claim}`: {message}");
    }
}

/// Criterion 6.
#[test]
fn set_manual_names_the_lines_that_count_with_another_covering_than_their_face() {
    let mut s = server();
    let id = empty(&s);
    let around = |material: Option<u8>| {
        let mut lines = json!([
            { "a": [0, 0, 0], "b": [6, 0, 0], "code": "T" },
            { "a": [0, 7, 0], "b": [6, 7, 0], "code": "T" },
            { "a": [0, 4, 0], "b": [0, 7, 0], "code": "OL" }
        ]);
        if let Some(m) = material {
            lines[1]["material"] = json!(m);
            lines[2]["material"] = json!(m);
        }
        json!({ "lines": lines, "faces": metal_and_tiles() })
    };
    let saved = ok(&mut s, &id, "set_manual", around(None));
    let told = of_kind(&saved, "manual_line_material");
    assert_eq!(told.len(), 1, "{:#}", saved["warnings"]);
    let w = &told[0];
    assert_eq!(w["lines"], json!([1, 2]), "{w}");
    assert_eq!(w["face"], 1, "{w}");
    assert_eq!(w["materials"], json!([1, 2]), "{w}");
    let message = w["message"].as_str().unwrap();
    assert!(message.starts_with("note: "), "{message}");
    has(
        "manual_line_material",
        message,
        &["1, 2", "face 1", "material 1", "material 2", "`material`"],
    );
    assert_eq!(of_kind(&calc(&mut s, &id), "manual_line_material"), told);
    // Sent again as it asks, the notice is gone.
    let saved = ok(&mut s, &id, "set_manual", around(Some(2)));
    assert_eq!(of_kind(&saved, "manual_line_material"), [] as [Value; 0]);
}

/// The refusal of the overlay of job `id`.
fn overlay_refused(s: &Server, id: &str) -> String {
    let args = json!({ "id": id, "scale": 100, "origin": [50, 200] });
    match s.roof_overlay(&args) {
        Ok(_) => panic!("an overlay without a roof"),
        Err(e) => e,
    }
}

/// Criterion 7: the log gets the reason, the client what to do.
#[test]
fn an_overlay_on_a_job_without_a_calculated_roof_is_refused_with_a_code() {
    let mut s = server();
    let id = empty(&s);
    for faces in [json!([]), metal_and_tiles()] {
        ok(&mut s, &id, "set_manual", json!({ "faces": faces }));
        let e = overlay_refused(&s, &id);
        assert!(e.starts_with("no_roof_to_draw:"), "{e}");
        has(
            "the refusal",
            &e,
            &["create_project", "face_to_part", "hand-drawn faces"],
        );
        assert!(!e.contains(&id), "the job's id: {e}");
        assert_eq!(
            failure_line("view_drawing", &e),
            "tool view_drawing failed: no_roof_to_draw"
        );
    }
    has("view_drawing", &tools().to_string(), &["no_roof_to_draw"]);
    // With a building it is drawn.
    let args = json!({ "index": 0, "pitch_deg": 35, "eave_height": 3, "overhang": 0 });
    ok(&mut s, &id, "face_to_part", args);
    let args = json!({ "id": id, "scale": 100, "origin": [50, 200] });
    assert!(s.roof_overlay(&args).is_ok());
}

/// The refusal is for a job with nothing to draw: a building the calculation
/// gives no roof (all gables) shows its walls and says why.
#[test]
fn a_building_without_a_roof_still_shows_its_walls_in_the_overlay() {
    let s = server();
    let mut p = Project::from_json(r#"{ "name": "Gables", "parts": [] }"#).unwrap();
    p.parts.push(tectora_core::examples::standard_roof(
        tectora_core::examples::StandardRoof::Gable,
        10.0,
        8.0,
        35.0,
        3.0,
        0.0,
    ));
    for e in &mut p.parts[0].edges {
        e.pitch_deg = 90.0;
    }
    let id = s.store.save(None, &p).unwrap();
    let args = json!({ "id": id, "scale": 100, "origin": [50, 200] });
    let Ok((_, _, summary)) = s.roof_overlay(&args) else {
        panic!("the walls are drawn");
    };
    assert_eq!(summary["faces"], 0, "{summary}");
    assert_eq!(summary["lines"], 4, "{summary}");
    assert_eq!(summary["calc_errors"].as_array().unwrap().len(), 1);
}

/// Review BUG-3: a stored part without walls is a building of the job, so the
/// refusal does not say there is none.
#[test]
fn the_overlay_of_a_building_without_walls_is_refused_for_what_it_lacks() {
    let s = server();
    let part = r#"{ "name": "No walls", "parts": [{ "name": "A", "edges": [] }] }"#;
    std::fs::write(s.store.dir.join("no-walls.tectora"), part).unwrap();
    assert_eq!(s.store.load("no-walls").unwrap().parts.len(), 1);
    let e = overlay_refused(&s, "no-walls");
    assert!(e.starts_with("no_roof_to_draw:"), "{e}");
    has("the refusal", &e, &["no calculated roof", "wall"]);
    assert!(!e.contains("no building"), "{e}");
}

/// Criterion 8.
#[test]
fn the_initialize_instructions_say_a_roof_is_modelled_as_buildings() {
    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} });
    let answer = server().handle(&request).unwrap();
    let text = answer["result"]["instructions"].as_str().unwrap();
    has(
        "initialize",
        text,
        &[
            "tectora_guide",
            "start_check",
            "modelled as buildings",
            "roof faces",
            "set_manual",
            "no 3D model",
        ],
    );
}

/// Criterion 9: the first sentence, which a client that cuts descriptions
/// still shows.
#[test]
fn set_manual_says_first_that_it_calculates_no_roof() {
    let d = description("set_manual");
    let first = d.split(". ").next().unwrap();
    has(
        "the first sentence",
        first,
        &["calculates no roof", "no 3D model"],
    );
    has(
        "set_manual",
        &d,
        &["manual_only", "manual_line_material", "roof-plan"],
    );
}

/// Criterion 10.
#[test]
fn the_roof_plan_topic_is_in_the_index_and_named_in_steps_2_and_3_without_riding_with_them() {
    let topic = guide(json!({ "topic": "roof-plan" }));
    let n = topic.chars().count();
    assert!(n <= 2200, "{n} characters");
    has(
        "the topic",
        &flat(&topic),
        &[
            "`overhang` 0",
            "base eave height",
            "assumption",
            "`material` 2",
            "verge",
            "subtract",
            "area_by_pitch_m2",
        ],
    );
    let index = guide(json!({}));
    has("the index", &index, &["roof-plan"]);
    let n = index.chars().count();
    assert!(n <= 6000, "{n} characters");
    has(
        "the common rules",
        &section("common"),
        &[
            "modelled as buildings",
            "roof-plan",
            "set_manual",
            "no 3D model",
        ],
    );
    for step in ["step-2", "step-3"] {
        has(step, &section(step), &["roof-plan"]);
    }
    let body = section("roof-plan");
    for step in 1..=6 {
        let text = flat(&guide(json!({ "step": step })));
        assert!(!text.contains(&body), "step {step} carries the topic");
        // Nor its first rule under another heading.
        assert!(!text.contains("base eave height"), "step {step}");
    }
}

/// Criterion 11.
#[test]
fn the_calc_description_the_guide_and_the_skill_name_the_new_codes() {
    let kinds = ["`manual_only`", "`manual_line_material`"];
    let calc = description("calc");
    has("calc", &calc, &kinds);
    has("calc", &calc, &["`lines`", "`materials`"]);
    let warnings = section("warnings");
    has("the topic warnings", &warnings, &kinds);
    has("the topic warnings", &warnings, &["no_roof_to_draw"]);
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../integrations/skills/tectora-roof/SKILL.md"
    );
    let skill = std::fs::read_to_string(path).unwrap();
    has(
        "SKILL.md",
        &skill,
        &["manual_only", "manual_line_material", "roof-plan"],
    );
}
