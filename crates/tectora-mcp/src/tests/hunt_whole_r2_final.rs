//! Round 2 of hunt 2026-12-31-whole-mcp: what the six packages left over.

use serde_json::{Value, json};

use super::session::{answers, call, checked_job, cleanup, get_check, refused, server, start};
use crate::Server;

/// The refusal of `args`, with nothing saved to job `id`.
#[track_caller]
fn unsaved(s: &mut Server, id: &str, tool: &str, args: Value) -> String {
    let before = s.store.load(id).unwrap();
    let e = refused(s, tool, args);
    assert_eq!(s.store.load(id).unwrap(), before, "{tool} saved: {e}");
    e
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

fn described(name: &str) -> String {
    let tools = crate::tools::tools();
    let t = (tools.as_array().unwrap().iter()).find(|t| t["name"] == name);
    text(t.unwrap(), "description").to_string()
}

/// A 12 x 8 m gable house with eaves at 3 m.
fn house(s: &mut Server) -> String {
    let r = call(
        s,
        "create_standard_roof",
        json!({ "name": "House", "type": "gable", "length": 12, "width": 8, "pitch_deg": 40,
            "eave_height": 3, "overhang": 0.5, "summary": "x" }),
    );
    text(&r, "id").to_string()
}

/// R2-W4: a revert answered 0 m² for a roof that is not calculated.
#[test]
fn a_revert_says_that_the_roof_is_not_calculated_as_get_project_does() {
    let mut s = server();
    let gables =
        json!({ "points": [[0, 0], [10, 0], [10, 8], [0, 8]], "defaults": { "gable": true } });
    let args = json!({ "name": "G", "parts": [gables], "summary": "x" });
    let r = call(&mut s, "create_project", args);
    let id = text(&r, "id").to_string();
    let eaves = json!([{ "all": true, "gable": false, "pitch_deg": 30 }]);
    let args = json!({ "id": id, "changes": eaves, "summary": "x" });
    let r = call(&mut s, "update_edges", args);
    assert_eq!(r["quantities"].get("roof"), None, "{r}");
    let args = json!({ "id": id, "summary": "x" });
    let r = call(&mut s, "revert_last_change", args);
    let q = &r["quantities"];
    assert_eq!(q["roof"], "not_calculated", "{r}");
    assert!(text(q, "roof_note").starts_with("1 of 1 buildings"), "{q}");
    assert_eq!(q.get("roof_area_m2"), Some(&Value::Null));
    assert_eq!(q.get("ridge_height_m"), Some(&Value::Null));
    let read = call(&mut s, "get_project", json!({ "id": id }));
    assert_eq!(*q, read["quantities"]);
}

/// R2-W9: a huge side of a roof window names the window's range.
#[test]
fn a_huge_side_of_a_roof_window_is_told_its_range() {
    let mut s = server();
    let id = house(&mut s);
    let window = json!({ "id": id, "kind": "window", "x": 4, "y": 2, "summary": "x" });
    call(&mut s, "add_object", window.clone());
    for key in ["width", "height"] {
        let says = format!("`{key}` is out of range: 1e+300 (from 0.05 to 100 m)");
        let mut add = window.clone();
        add[key] = json!(1e300);
        let mut update = json!({ "id": id, "kind": "window", "index": 0, "summary": "x" });
        update[key] = json!(1e300);
        let mut w = json!({ "x": 4, "y": 2, "width": 0.8, "height": 1.2 });
        w[key] = json!(1e300);
        let set = json!({ "id": id, "windows": [w], "summary": "x" });
        for (tool, args) in [
            ("add_object", add),
            ("update_opening", update),
            ("set_openings", set),
        ] {
            let e = unsaved(&mut s, &id, tool, args).replace("1e300", "1e+300");
            assert!(e.contains(&says), "{tool}: {e}");
        }
    }
    // A chimney has another range and names none.
    let args =
        json!({ "id": id, "kind": "chimney", "x": 4, "y": 2, "width": 1e300, "summary": "x" });
    let e = unsaved(&mut s, &id, "add_object", args);
    assert!(!e.contains("100 m"), "{e}");
}

/// R2-T3: only a refusal of a rule carries a code.
#[test]
fn set_tower_promises_a_code_only_for_a_rule() {
    let d = described("set_tower");
    assert!(
        d.contains("a refusal of a rule ends with its code in parentheses (`tower_size`")
            && d.contains("a missing or malformed argument has none"),
        "{d}"
    );
    assert!(!d.contains("each refusal ends with its code"), "{d}");
}

/// R2-T3: a dormer running back over a valley is calculated.
#[test]
fn calc_names_a_dormer_it_really_leaves_out() {
    let d = described("calc");
    assert!(!d.contains("reaching over a valley"), "{d}");
    assert!(
        d.contains("its front stands on a ridge and faces down neither slope"),
        "{d}"
    );
}

/// R2-W10 (PAR-011): the folder of `--dir` is told like that of the settings.
#[test]
fn a_folder_of_the_command_line_that_had_to_be_made_is_told_once() {
    let base = std::env::temp_dir().join(format!("tectora-mcp-r2f-dir-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("share").join("jobs");
    let mut s = Server::in_folder(&dir).unwrap();
    assert!(dir.is_dir());
    let r = call(&mut s, "list_projects", json!({}));
    let n = text(&r, "notice");
    assert!(
        n.contains(&dir.display().to_string())
            && n.contains("did not exist and was made now")
            && n.contains("stop and ask"),
        "{r}"
    );
    let r = call(&mut s, "list_projects", json!({}));
    assert_eq!(r.get("notice"), None);
    // There already: nothing to say.
    let mut s = Server::in_folder(&dir).unwrap();
    let r = call(&mut s, "list_projects", json!({}));
    assert_eq!(r.get("notice"), None);
    let _ = std::fs::remove_dir_all(base);
}

/// R2-W1: -1 and 0 are refused with one range.
#[test]
fn a_limit_under_1_is_told_one_range() {
    let mut s = server();
    for n in [-1, 0] {
        let e = refused(&mut s, "list_projects", json!({ "limit": n }));
        assert_eq!(e, format!("`limit` must be a whole number from 1, not {n}"));
    }
    call(&mut s, "list_projects", json!({ "limit": 1.0 }));
}

/// WALLS-11: a half-hip the pitch and the width lift over 1000 m is refused
/// with those arguments, not with a place in the job.
#[test]
fn a_standard_half_hip_over_1000_m_names_the_pitch_and_the_width() {
    let mut s = server();
    let id = house(&mut s);
    let jobs = |s: &mut Server| call(s, "list_projects", json!({}))["projects"].clone();
    let before = jobs(&mut s);
    for (pitch, width) in [(89.9989, 10.0), (89.9, 10.0), (40.0, 6000.0)] {
        let roof = json!({ "length": 12, "width": width, "pitch_deg": pitch, "summary": "x" });
        let mut new = roof.clone();
        new["name"] = json!("N");
        new["type"] = json!("half_hip");
        let mut shape = roof;
        shape["id"] = json!(id);
        shape["shape"] = json!("half_hip");
        for (tool, args) in [("create_standard_roof", new), ("add_shape_part", shape)] {
            let e = unsaved(&mut s, &id, tool, args);
            assert!(
                e.contains(&format!("`pitch_deg` {pitch} with `width` {width} gives"))
                    && e.contains("half-hip")
                    && e.contains("at most 1000 m")
                    && e.ends_with("nothing was saved"),
                "{tool}: {e}"
            );
            assert!(!e.contains("parts["), "{e}");
        }
    }
    assert_eq!(jobs(&mut s), before);
    // The same sides without a half-hip, and a half-hip under the limit.
    for (kind, width) in [("gable", 2000), ("half_hip", 1000)] {
        let args = json!({ "name": "N", "type": kind, "length": 12, "width": width,
            "pitch_deg": 40, "summary": "x" });
        call(&mut s, "create_standard_roof", args);
    }
}

/// HEIGHT-01: the refusal told the typed height, not the stored one.
#[test]
fn a_height_the_building_has_is_told_as_it_is_stored() {
    let mut s = server();
    let id = house(&mut s);
    for (key, says) in [
        ("height", "part 0 already is 3.124 m high"),
        (
            "eave_height",
            "every wall of part 0 already has eave height 3.124 m",
        ),
    ] {
        let mut args = json!({ "id": id, "part": 0, "summary": "x" });
        args[key] = json!(3.1235);
        // The eaves come there with the building or before it.
        let _ = s.call_tool("set_part_height", &args);
        assert_eq!(unsaved(&mut s, &id, "set_part_height", args), says);
    }
}

/// PAR-010: `defaults` is for new walls; without one it was dropped.
#[test]
fn defaults_of_an_outline_without_a_new_wall_are_named() {
    let mut s = server();
    let id = house(&mut s);
    let set = |points: Value, defaults: Value| json!({ "id": id, "part": 0, "points": points, "defaults": defaults, "summary": "x" });
    let named = json!(["defaults"]);
    let defaults = json!({ "pitch_deg": 25, "overhang": 0.9 });
    // The corners the job has.
    let same = json!([[0, 0], [12, 0], [12, 8], [0, 8]]);
    let r = call(&mut s, "set_outline", set(same.clone(), defaults.clone()));
    assert_eq!(
        (&r["saved"], &r["not_used"]),
        (&json!(false), &named),
        "{r}"
    );
    let note = text(&r, "note");
    assert!(
        note.starts_with(
            "Nothing changed: `defaults` is not used by an outline without a new wall"
        ),
        "{note}"
    );
    // A longer house: saved, and named once, also with a gable's pitch in it.
    let longer = json!([[0, 0], [13, 0], [13, 8], [0, 8]]);
    let gable = json!({ "gable": true, "pitch_deg": 25 });
    let r = call(&mut s, "set_outline", set(longer.clone(), gable));
    assert_eq!((&r["saved"], &r["not_used"]), (&json!(true), &named), "{r}");
    assert_eq!(r.get("new_walls"), None);
    // Nothing in it: nothing to name.
    for empty in [json!({}), json!({ "pitch_deg": null }), Value::Null] {
        let r = call(&mut s, "set_outline", set(longer.clone(), empty));
        assert_eq!(r.get("not_used"), None, "{r}");
    }
    // A new wall takes them.
    let corner = json!([[0, 0], [13, 0], [13, 5], [10, 8], [0, 8]]);
    let r = call(&mut s, "set_outline", set(corner, defaults));
    assert_eq!(r.get("not_used"), None, "{r}");
    let new = r["new_walls"][0].as_u64().unwrap() as usize;
    let p = s.store.load(&id).unwrap();
    assert_eq!(p.parts[0].edges[new].pitch_deg, 25.0);
}

/// R2-W8: a full turn puts a copy on the original, as no move does.
#[test]
fn a_copy_turned_onto_the_original_is_refused() {
    let mut s = server();
    let id = house(&mut s);
    let turn = |deg: f64, copies: u32| json!({ "id": id, "op": "rotate", "deg": deg, "copies": copies, "summary": "x" });
    for deg in [0.0, 360.0, -720.0, 1e-7] {
        let e = unsaved(&mut s, &id, "transform_part", turn(deg, 1));
        assert!(
            e.starts_with("a copy needs a turn: it would lie on the original"),
            "{deg}: {e}"
        );
    }
    // A later copy comes round to the original too.
    let mut far = turn(120.0, 3);
    far["centre"] = json!([40, 0]);
    let e = unsaved(&mut s, &id, "transform_part", far.clone());
    assert!(
        e.contains("copy 3 would lie on the original") && e.contains("at most 2 copies"),
        "{e}"
    );
    far["copies"] = json!(2);
    call(&mut s, "transform_part", far);
    assert_eq!(s.store.load(&id).unwrap().parts.len(), 3);
    // Without copies a full turn changes nothing and is no error.
    call(&mut s, "transform_part", turn(360.0, 0));
}

/// A path for a bundle is refused as any argument the tool does not have, and
/// the description says where the file goes.
#[test]
fn export_job_takes_no_path() {
    let mut s = server();
    let id = house(&mut s);
    for path in [json!("/tmp/x.tectorajob"), Value::Null] {
        let args = json!({ "id": id, "path": path, "summary": "x" });
        let e = unsaved(&mut s, &id, "export_job", args);
        assert!(e.starts_with("unknown argument `path`"), "{e}");
    }
    assert!(described("export_job").contains("`exports` folder of the job library"));
}

/// A reading answered as read and as unreadable at once counted as read.
#[test]
fn finish_check_refuses_a_value_beside_cannot_read() {
    let mut s = server();
    let id = checked_job(&mut s);
    let st = start(&mut s, &id);
    let mut a = answers(&st, &[]);
    a["readings"][0]["cannot_read"] = json!(true);
    a["readings"][0]["note"] = json!("outlined text");
    let e = refused(&mut s, "finish_check", a);
    assert!(
        e.starts_with(
            "checklist_mismatch: `readings[0]`: give either `value` or `cannot_read`, not both"
        ),
        "{e}"
    );
    let g = get_check(&mut s, &id);
    assert_eq!(g["state"], "open", "{g:#}");
    // `cannot_read: false` beside the value is none.
    let mut a = answers(&st, &[]);
    a["readings"][0]["cannot_read"] = json!(false);
    let r = call(&mut s, "finish_check", a);
    assert_eq!(r["result"], "passed", "{r:#}");
    assert!(described("finish_check").contains("with either `value` or `cannot_read`, never both"));
    cleanup(&s);
}

/// `text` without line breaks.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The sentences round 2 left for the guide and the skills: each true one is
/// there and the false or misleading one it replaces is gone.
#[test]
fn the_guide_and_the_skills_say_what_round_2_found() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |p: &str| flat(&std::fs::read_to_string(root.join(p)).unwrap());
    let skill = read("integrations/skills/tectora-roof/SKILL.md");
    let check = read("integrations/skills/tectora-roof-check/SKILL.md");
    let app = read("docs/ai-integration.md");
    let guide = flat(crate::GUIDE);
    for (text, says) in [
        // Drawings.
        (
            &guide,
            "finds the dimension chains in a region from the drawn lines",
        ),
        (
            &guide,
            "`note` says how many dimension-like lines were left out",
        ),
        (
            &guide,
            "`possible_box_side: true` marks a chain that closes a box",
        ),
        (
            &guide,
            "`joined_over` names the points where it may really end",
        ),
        (
            &guide,
            "Links in the inbox are not followed (`skipped_links`)",
        ),
        (
            &skill,
            "its `note` says how many dimension-like lines it left out",
        ),
        // Walls and the library.
        (&guide, "or they switched off following the AI in the app"),
        (
            &guide,
            "`roof_area_m2` and `ridge_height_m` are null when it is `not_calculated`",
        ),
        (&guide, "the jobs folder did not exist and was made now"),
        (&skill, "the jobs folder did not exist and was made now"),
        (
            &guide,
            "A `pitch_deg` beside `gable: true` is not used and is named in `not_used`",
        ),
        // Objects.
        (
            &guide,
            "both along the eave of the roof face under the point, off the roof along the nearest eave wall",
        ),
        (&guide, "`face_overlaps_itself`"),
        (
            &guide,
            "A roof window turned without a `centre` keeps its place, so `deg` is named in `not_used`",
        ),
        (&app, "along the eave of the roof face under it"),
        // Heights and arcs.
        (&guide, "`break_range` and `half_hip_range`"),
        (&guide, "3.1235 becomes 3.124"),
        (
            &guide,
            "at most 11 `segments` a side on the default arc, 22 on a half circle",
        ),
        // The check.
        (
            &guide,
            "an item, a reading, or a finding in `rechecked`, answered more than once",
        ),
        (&guide, "A reading's own `note` and `text` are not kept"),
        (
            &guide,
            "`detail` says so when the PDF does not have the page",
        ),
        (&check, "its own note is not kept"),
    ] {
        assert!(text.contains(says), "`{says}` is missing");
    }
    for gone in [
        "every dimension chain",
        "every dimension's drawn length",
        "say in its note what the user has to decide",
        "both along the nearest eave wall",
        "with the editor's defaults, along the nearest eave wall",
    ] {
        for text in [&guide, &skill, &check, &app] {
            assert!(!text.contains(gone), "`{gone}` is still said");
        }
    }
}
