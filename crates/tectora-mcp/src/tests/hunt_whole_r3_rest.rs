//! Round 3 of hunt 2026-12-31-whole-mcp, package rest: what the verifiers of
//! rounds 2 and 3 left.

use serde_json::{Value, json};

use super::SETTINGS_FILE;
use super::session::{answers, check_id, checked_job, cleanup, server, start};
use crate::Server;

fn ok(s: &mut Server, tool: &str, args: Value) -> Value {
    s.call_tool(tool, &args)
        .unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
}

/// `args` with the job `id` and a summary.
fn of(id: &str, args: &Value) -> Value {
    let mut a = args.clone();
    a["id"] = json!(id);
    a["summary"] = json!("x");
    a
}

/// The refusal of `args` for the job `id`, which stays as it was.
fn refused(s: &mut Server, id: &str, tool: &str, args: &Value) -> String {
    let before = s.store.load(id).unwrap();
    let e = match s.call_tool(tool, &of(id, args)) {
        Ok(v) => panic!("{tool} took {args}: {v}"),
        Err(e) => e,
    };
    assert_eq!(s.store.load(id).unwrap(), before, "{tool} saved {args}");
    e
}

fn rect(w: f64, d: f64) -> Value {
    json!([[0, 0], [w, 0], [w, d], [0, d]])
}

fn described(name: &str) -> String {
    let tools = crate::tools::tools();
    let t = (tools.as_array().unwrap().iter()).find(|t| t["name"] == name);
    t.unwrap()["description"].as_str().unwrap().to_string()
}

fn all() -> Value {
    json!({ "pitch_deg": 40, "eave_height": 3, "overhang": 0.5, "material": 1 })
}

/// A 12 x 8 m gable house, its eaves (walls 0 and 2) at 3 m and 40 degrees.
fn house(s: &mut Server) -> String {
    let g = json!({ "gable": true });
    let part = json!({ "points": rect(12.0, 8.0), "defaults": all(), "edges": [{}, g, {}, g] });
    let args = json!({ "name": "House", "parts": [part], "summary": "x" });
    ok(s, "create_project", args)["id"]
        .as_str()
        .unwrap()
        .to_string()
}

/// WALLS-11, R2-F5, ERR-17: one bound, one code and the place, at any size
/// and by every way a wall gets its values.
#[test]
fn a_wall_value_too_large_names_its_real_bound_its_code_and_its_place() {
    let mut s = server();
    let id = house(&mut s);
    let breaks = |h: f64| json!({ "breaks": [{ "height": h, "pitch_deg": 20 }] });
    let hip = |h: f64| json!({ "gable": true, "half_hip": { "height": h, "pitch_deg": 50 } });
    for v in [1001.0, 100_001.0, 2e6] {
        for (code, what, bad) in [
            ("eave_range", "at most 1000 m", json!({ "eave_height": v })),
            ("overhang_range", "at most 20 m", json!({ "overhang": v })),
            ("break_range", "at most 1000 m", breaks(v)),
            ("half_hip_range", "at most 1000 m", hip(v)),
        ] {
            let mut change = bad.clone();
            change["index"] = json!(1);
            if code != "half_hip_range" {
                change["index"] = json!(0);
            }
            let changes = json!({ "changes": [{ "index": 2, "pitch_deg": 30 }, change] });
            let part = json!({ "points": rect(5.0, 4.0), "edges": [{}, bad, {}, {}] });
            let wall =
                json!({ "points": [[0, 0], [12, 0], [12, 8], [6, 11], [0, 8]], "defaults": bad });
            for (tool, args, place) in [
                ("update_edges", changes, "`changes[1]`"),
                ("add_part", json!({ "part": part }), "edge 1"),
                ("set_outline", wall, "defaults"),
                (
                    "create_project",
                    json!({ "name": "N", "parts": [part] }),
                    "part 0",
                ),
            ] {
                let e = if tool == "create_project" {
                    let mut args = args;
                    args["summary"] = json!("x");
                    s.call_tool(tool, &args).unwrap_err()
                } else {
                    refused(&mut s, &id, tool, &args)
                };
                assert!(e.starts_with(&format!("{code}: ")), "{tool} {v}: {e}");
                assert!(e.contains(what) && e.contains(place), "{tool} {v}: {e}");
            }
        }
    }
    assert_eq!(s.store.list().len(), 1);
}

/// INP-002: a value stored over the bound stays while another one changes.
#[test]
fn a_wall_stored_over_the_bound_takes_other_changes() {
    let mut s = server();
    let id = house(&mut s);
    let mut p = s.store.load(&id).unwrap();
    p.parts[0].edges[0].overhang = 25.0;
    std::fs::write(s.store.path(&id).unwrap(), p.to_json().unwrap()).unwrap();
    let args = json!({ "changes": [{ "index": 0, "overhang": 25, "priority": 1 }] });
    ok(&mut s, "update_edges", of(&id, &args));
    assert_eq!(s.store.load(&id).unwrap().parts[0].edges[0].priority, 1);
}

/// w05-4, w09-1, OBJ-13: the range named is the one that holds.
#[test]
fn an_object_number_out_of_range_names_the_real_range() {
    let mut s = server();
    let id = house(&mut s);
    let chimney = json!({ "x": 4, "y": 1.5, "width": 0.6, "depth": 0.6, "height": 7 });
    let dormer = json!({ "kind": "gable", "start": [4, 1], "width": 2 });
    ok(&mut s, "add_dormer", of(&id, &dormer));
    let c = json!({ "kind": "chimney", "x": 9, "y": 2 });
    ok(&mut s, "add_object", of(&id, &c));
    let mut corners = rect(1.0, 1.0);
    corners[2] = json!([500_000, 1]);
    let corners = json!({ "roof_openings": [{ "corners": corners }] });
    let e = refused(&mut s, &id, "set_openings", &corners);
    assert!(e.contains("100000") && !e.contains("1000000"), "{e}");
    for (key, v, range) in [
        ("x", 1e6, "±100000 m"),
        ("y", -1e6, "±100000 m"),
        ("rotation_deg", 1e7, "degrees"),
    ] {
        let mut args = json!({ "kind": "chimney", "index": 0 });
        args[key] = json!(v);
        let e = refused(&mut s, &id, "update_opening", &args);
        assert!(e.contains(&format!("`{key}`")) && e.contains(range), "{e}");
    }
    for v in [1e300, -1e300] {
        let with = |base: &Value, key: &str| {
            let mut b = base.clone();
            b[key] = json!(v);
            b
        };
        let old = json!({ "index": 0 });
        let moved = json!({ "kind": "chimney", "index": 0 });
        let tower = json!({ "shape": "circle", "center": [5, 4], "width": 2, "base_height": 3,
                            "tiers": [{ "rise": 2, "top_width": 0 }] });
        let listed = |key: &str| json!({ "chimneys": [with(&chimney, key)] });
        for (tool, args, key, range) in [
            ("update_dormer", with(&old, "width"), "width", "0.1"),
            ("update_dormer", with(&old, "overhang"), "overhang", "3 m"),
            ("update_dormer", with(&old, "depth"), "depth", "100000 m"),
            ("update_dormer", with(&old, "pitch_deg"), "pitch_deg", "90"),
            ("set_openings", listed("x"), "x", "±100000 m"),
            ("set_openings", listed("width"), "width", "from 0.05 to"),
            ("set_openings", listed("height"), "height", "20 m above"),
            ("update_opening", with(&moved, "x"), "x", "±100000 m"),
            (
                "update_opening",
                with(&moved, "rotation_deg"),
                "rotation_deg",
                "degrees",
            ),
            (
                "set_tower",
                with(&tower, "width"),
                "width",
                "from 0.1 to 100 m",
            ),
            (
                "set_tower",
                with(&tower, "overhang"),
                "overhang",
                "from 0 to 10 m",
            ),
        ] {
            let e = refused(&mut s, &id, tool, &args);
            assert!(!e.contains("that large"), "{tool} {key} {v}: {e}");
            assert!(
                e.contains(&format!("`{key}`")) && e.contains(range),
                "{tool} {key} {v}: {e}"
            );
        }
    }
}

/// w08-1: a call without a value did not "already have these values".
#[test]
fn a_call_that_names_no_value_says_so() {
    let mut s = server();
    let id = house(&mut s);
    let c = json!({ "kind": "chimney", "x": 4, "y": 2 });
    ok(&mut s, "add_object", of(&id, &c));
    for (tool, args) in [
        ("update_edges", json!({ "changes": [] })),
        ("update_edges", json!({ "changes": [{ "index": 0 }] })),
        ("edit_walls", json!({ "operations": [] })),
        ("delete_items", json!({ "items": [] })),
        ("set_openings", json!({})),
        ("set_manual", json!({})),
        ("update_job", json!({})),
        ("set_roof_options", json!({})),
        ("transform_part", json!({ "op": "move" })),
        (
            "transform_items",
            json!({ "op": "move", "items": [{ "kind": "chimney", "index": 0 }] }),
        ),
    ] {
        match s.call_tool(tool, &of(&id, &args)) {
            Ok(r) => {
                assert_eq!(r["saved"], false, "{tool}: {r}");
                let note = r["note"].as_str().unwrap();
                assert!(note.contains("names no value to change"), "{tool}: {note}");
            }
            Err(e) => assert!(!e.contains("already"), "{tool}: {e}"),
        }
    }
    // A value given that is the stored one is another matter.
    let same = json!({ "changes": [{ "index": 0, "pitch_deg": 40 }] });
    let r = ok(&mut s, "update_edges", of(&id, &same));
    let note = r["note"].as_str().unwrap();
    assert!(!note.contains("names no value"), "{note}");
}

/// REV-1: a bundle that lies in the jobs folder is imported and said so.
#[test]
fn a_bundle_lying_in_the_jobs_folder_is_told_as_imported() {
    let mut s = server();
    let id = house(&mut s);
    let out = ok(&mut s, "export_job", of(&id, &json!({})));
    let path = out["path"].as_str().unwrap().to_string();
    ok(&mut s, "delete_project", of(&id, &json!({})));
    let bundle = s.store.dir.join(format!("{id}.tectorajob"));
    std::fs::copy(path, &bundle).unwrap();
    let args = json!({ "path": bundle.to_str().unwrap(), "summary": "x" });
    let out = ok(&mut s, "import_job", args);
    assert_eq!(s.store.list().len(), 1);
    assert_eq!(out["id"], json!(id), "{out}");
    assert!(out.get("already_in_library").is_none(), "{out}");
    // The job's own file still is no import.
    let own = s.store.path(&id).unwrap();
    let args = json!({ "path": own.to_str().unwrap(), "summary": "x" });
    let out = ok(&mut s, "import_job", args);
    assert_eq!(out["already_in_library"], json!(true), "{out}");
    assert_eq!(s.store.list().len(), 1);
}

/// REV-4: the pitch for every wall that no wall took.
#[test]
fn a_default_pitch_no_wall_took_is_named() {
    let mut s = server();
    let g = json!({ "gable": true });
    let part = |edges: Value| {
        json!({ "name": "N", "summary": "x", "parts": [
            { "points": rect(12.0, 8.0), "defaults": all(), "edges": edges }] })
    };
    let not_used = json!(["parts[0].defaults.pitch_deg"]);
    let own = json!({ "pitch_deg": 30 });
    for (edges, want) in [
        (json!([g, g, g, g]), Some(&not_used)),
        (json!([own, g, own, g]), Some(&not_used)),
        (json!([{}, g, own, g]), None),
        (json!([own, own, own, own]), None),
    ] {
        let r = ok(&mut s, "create_project", part(edges.clone()));
        assert_eq!(r.get("not_used"), want, "{edges}: {r}");
    }
}

/// R3-NAIVE-03 and x1-3: every tool that makes a roof names the values that
/// are the settings'.
#[test]
fn every_tool_that_makes_a_roof_names_the_values_nobody_gave() {
    let mut s = server();
    let id = house(&mut s);
    let said = |r: &Value, keys: &[&str]| {
        let used = r["defaults_used"]
            .as_object()
            .unwrap_or_else(|| panic!("{r}"));
        let mut names: Vec<&str> = used.keys().map(String::as_str).collect();
        names.sort_unstable();
        assert_eq!(names, keys, "{r}");
        assert!(r["note"].as_str().unwrap().contains("defaults_used"), "{r}");
    };
    let every = ["eave_height", "material", "overhang", "pitch_deg"];
    let shape = json!({ "shape": "hip", "length": 5, "width": 4 });
    said(&ok(&mut s, "add_shape_part", of(&id, &shape)), &every);
    let polygon = json!({ "shape": "regular_polygon", "sides": 6, "side": 3, "pitch_deg": 30,
                          "replace_part": 1 });
    let r = ok(&mut s, "add_shape_part", of(&id, &polygon));
    said(&r, &["eave_height", "material", "overhang"]);
    let standard = |extra: Value| {
        let mut a = json!({ "name": "S", "type": "gable", "length": 12, "width": 8, "summary": "x",
                            "pitch_deg": 35 });
        for (k, v) in extra.as_object().unwrap() {
            a[k] = v.clone();
        }
        a
    };
    let r = ok(&mut s, "create_standard_roof", standard(json!({})));
    said(&r, &["eave_height", "material", "overhang"]);
    let given = standard(json!({ "eave_height": 3, "overhang": 0.5 }));
    said(&ok(&mut s, "create_standard_roof", given), &["material"]);

    // A gable made an eave: the pitch of the eave beside it, else the settings'.
    let eave = |gone: Value| json!({ "changes": [gone] });
    let gable = eave(json!({ "index": 2, "gable": true }));
    ok(&mut s, "update_edges", of(&id, &gable));
    let back = eave(json!({ "index": 2, "gable": false }));
    let r = ok(&mut s, "update_edges", of(&id, &back));
    assert!(r.get("defaults_used").is_none(), "{r}");
    let gables = eave(json!({ "all": true, "gable": true }));
    ok(&mut s, "update_edges", of(&id, &gables));
    let r = ok(
        &mut s,
        "update_edges",
        of(&id, &eave(json!({ "index": 0, "gable": false }))),
    );
    said(&r, &["pitch_deg"]);
    let p = s.store.load(&id).unwrap();
    assert_eq!(
        r["defaults_used"]["pitch_deg"],
        json!(p.parts[0].edges[0].pitch_deg)
    );
}

/// PAR-010: `defaults` are judged where a new wall takes them.
#[test]
fn bad_defaults_of_an_outline_without_a_new_wall_are_not_judged() {
    let mut s = server();
    let id = house(&mut s);
    let args = json!({ "points": rect(12.0, 9.0), "defaults": { "eave_height": 5000 } });
    let r = ok(&mut s, "set_outline", of(&id, &args));
    assert_eq!(r["not_used"], json!(["defaults"]), "{r}");
}

/// x1-1: with a break at the eave the helpers read and set its pitch.
#[test]
fn roof_helpers_follow_a_break_at_the_eave() {
    let mut s = server();
    let mut part = json!({ "points": rect(12.0, 8.0), "defaults": all() });
    part["defaults"]["breaks"] = json!([{ "height": 3, "pitch_deg": 20 }]);
    let made = json!({ "name": "B", "parts": [part], "summary": "x" });
    let id = ok(&mut s, "create_project", made)["id"]
        .as_str()
        .unwrap()
        .to_string();
    let top =
        |s: &mut Server| ok(s, "calc", json!({ "id": id }))["total"]["ridge_height_m"].clone();
    let before = top(&mut s);
    let hip = json!({ "edge": 0, "tool": "hip", "hip": 7, "first": 5, "second": 5, "apply": true });
    ok(&mut s, "roof_helper", of(&id, &hip));
    assert_ne!(top(&mut s), before);
    let up = json!({ "edge": 2, "tool": "build_up", "thickness": 0.2, "eave": "vertical",
                     "apply": true });
    ok(&mut s, "roof_helper", of(&id, &up));
    let e = &s.store.load(&id).unwrap().parts[0].edges[2];
    let want = 3.0 + 0.2 / 20f64.to_radians().cos();
    assert!((e.eave_height - want).abs() < 2e-3, "{}", e.eave_height);
    assert!((e.breaks[0].height - want).abs() < 2e-3);
}

/// w01-1, w01-2, ERR-17: the answers of a check are refused by their place.
#[test]
fn a_bad_answer_of_a_check_is_named_by_its_place() {
    let mut s = server();
    let id = checked_job(&mut s);
    let st = start(&mut s, &id);
    let check = check_id(&st);
    let log = s.store.activity(&id).unwrap().len();
    for at in [json!([null, 1]), json!([1, null])] {
        let args = json!({ "check_id": check, "summary": "x", "severity": "error",
            "checklist": "overhang", "target": { "part": 0, "wall": 0 },
            "drawing": { "file": "roofplan.pdf", "page": 0, "at_sheet_mm": at } });
        let e = s.call_tool("report_finding", &args).unwrap_err();
        assert!(e.starts_with("out_of_range: "), "{e}");
        assert!(e.contains("must be [x, y]: two numbers"), "{e}");
    }
    let good = answers(&st, &[]);
    let finish = |s: &mut Server, change: &dyn Fn(&mut Value)| {
        let mut a = good.clone();
        change(&mut a);
        s.call_tool("finish_check", &a).unwrap_err()
    };
    let e = finish(&mut s, &|a| a["checklist"][2] = Value::Null);
    assert!(e.starts_with("checklist_incomplete: "), "{e}");
    assert!(e.contains("`checklist[2]`") && e.contains("`item`"), "{e}");
    let e = finish(&mut s, &|a| {
        a["checklist"][1].as_object_mut().unwrap().remove("item");
    });
    assert!(e.contains("`checklist[1]`"), "{e}");
    let e = finish(&mut s, &|a| {
        a["rechecked"] = json!([{ "resolved": true, "note": "n" }]);
    });
    assert!(e.starts_with("finding_unknown: "), "{e}");
    assert!(e.contains("`rechecked[0]`"), "{e}");
    let e = finish(&mut s, &|a| a["checklist"][1]["sheet"] = json!(5));
    assert!(e.starts_with("out_of_range: "), "{e}");
    assert!(e.contains("sheet` 5 is not a sheet of the evidence"), "{e}");
    assert!(e.contains("it has 1 sheet"), "{e}");
    assert_eq!(s.store.activity(&id).unwrap().len(), log);
    let done = ok(&mut s, "finish_check", good);
    assert_eq!(done["result"], "passed", "{done}");
    cleanup(&s);
}

/// w01-3: an index past every sheet, building or wall names what there is.
#[test]
fn an_evidence_place_that_is_far_off_names_what_there_is() {
    let mut s = server();
    let id = house(&mut s);
    let sheet = json!({ "file": "a.pdf", "page": 0, "role": "roof_plan" });
    for (key, says, code) in [
        ("sheet", "1 sheets are given", "(evidence_sheet)"),
        ("part", "the job has 1 parts", "(evidence_target)"),
    ] {
        let mut r = json!({ "kind": "extent_x", "value": 12 });
        r[key] = json!(1e30);
        let args = json!({ "sheets": [sheet], "readings": [r] });
        let e = refused(&mut s, &id, "set_evidence", &args);
        assert!(!e.contains("1000000000 ") && e.contains(says), "{e}");
        assert!(e.contains("`readings[0]`") && e.contains(code), "{e}");
    }
}

/// The check tools' store refusals begin with their code.
#[test]
fn a_check_the_library_folder_blocks_begins_with_foreign_entry() {
    let mut s = server();
    let id = checked_job(&mut s);
    let at = s.store.activity_dir().join(format!("{id}.lock"));
    let _ = std::fs::remove_file(&at);
    std::fs::create_dir_all(&at).unwrap();
    std::fs::write(at.join("x"), "x").unwrap();
    let args = json!({ "id": id, "summary": "x" });
    let e = s.call_tool("start_check", &args).unwrap_err();
    assert!(e.starts_with("foreign_entry: "), "{e}");
    assert_eq!(e.matches("foreign_entry").count(), 1, "{e}");
    cleanup(&s);
}

/// w09-2: the first answer may be the settings'.
#[test]
fn a_jobs_folder_made_at_the_start_is_told_by_get_settings() {
    let dir = std::env::temp_dir().join(format!("tectora-mcp-r3rest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Server::new(tectora_core::store::Store::new(dir.clone()).unwrap());
    s.folder_made = Some(dir.clone());
    let r = ok(&mut s, "get_settings", json!({}));
    let n = r["notice"].as_str().unwrap_or_default();
    assert!(n.contains("did not exist and was made now"), "{r}");
    let r = ok(&mut s, "get_settings", json!({}));
    assert!(r.get("notice").is_none(), "{r}");
    let _ = std::fs::remove_dir_all(dir);
}

/// TEST-11: of two edits at once, one that moves the corners of the building
/// and one of another wall, the roof goes on past the same wall.
#[test]
fn a_merged_save_keeps_the_wall_the_roof_goes_on_past() {
    use tectora_core::edit::transform::{self, PlanMap};
    use tectora_core::model::Project;
    type Edit = fn(&mut Project);
    let theirs: [(&str, Edit, [f64; 2]); 4] = [
        ("moved", |p| shift(p, 3.0), [15.0, 0.0]),
        (
            "turned",
            |p| {
                let map = PlanMap::Rotate {
                    centre: tectora_core::geom::Point2::new(0.0, 0.0),
                    deg: 90.0,
                };
                transform::transform_part(p, 0, map, 0);
            },
            [0.0, 12.0],
        ),
        (
            "corner before it",
            |p| {
                let mut e = p.parts[0].edges[0].clone();
                e.start.x = 5.0;
                p.parts[0].edges.insert(1, e);
            },
            [12.0, 0.0],
        ),
        ("set", |p| p.parts[0].edges[1].overhang = 0.3, [12.0, 0.0]),
    ];
    fn shift(p: &mut Project, by: f64) {
        p.parts[0].edges.iter_mut().for_each(|e| e.start.x += by);
    }
    for (what, edit, at) in theirs {
        let mut s = server();
        let id = house(&mut s);
        let on = json!({ "changes": [{ "index": 1, "roof_continues": true }] });
        ok(&mut s, "update_edges", of(&id, &on));
        let loaded = s.store.load(&id).unwrap();
        let (mut their, mut ours) = (loaded.clone(), loaded.clone());
        edit(&mut their);
        s.store
            .save_as(Some(id.clone()), &their, "Codex", what)
            .unwrap();
        ours.parts[0].edges[2].pitch_deg = 33.0;
        let saved = s.save_onto_current(&id, &loaded, &ours, "x");
        // Walls that no longer pair one to one are refused, not guessed.
        let pairs = loaded.parts[0].edges.len() == their.parts[0].edges.len();
        assert_eq!(saved.is_ok(), pairs, "{what}: {saved:?}");
        let p = s.store.load(&id).unwrap();
        let edges = &p.parts[0].edges;
        let on: Vec<[f64; 2]> = (edges.iter().filter(|e| e.roof_continues))
            .map(|e| [e.start.x.round(), e.start.y.round()])
            .collect();
        assert_eq!(on, [at], "{what}");
        let changed = edges.iter().any(|e| e.pitch_deg == 33.0);
        assert_eq!(changed, pairs, "{what}");
    }
}

/// w03-3, w11-3: the guide names every key the drawing tools answer with.
#[test]
fn the_guide_names_the_keys_of_the_drawing_tools() {
    let mut s = server();
    let text = ok(&mut s, "tectora_guide", json!({ "topic": "drawing-tools" })).to_string();
    for key in [
        "possible_marks",
        "possible_pattern",
        "possible_box_side",
        "no_text",
        "lines_total",
        "lines_truncated",
        "joined_over_total",
        "/UserUnit",
        "it has no pages",
    ] {
        assert!(text.contains(key), "{key}");
    }
}

/// R2-T3, w05-2, w05-3, x1-2: descriptions that say what is done.
#[test]
fn the_descriptions_say_what_the_tools_do() {
    let d = described("set_evidence");
    assert!(
        d.contains("a missing or malformed argument has none"),
        "{d}"
    );
    let d = described("set_tower");
    assert!(
        d.contains("`height_range` for a `base_height` over 1000 m"),
        "{d}"
    );
    let d = described("add_object");
    assert!(d.contains("on a dormer: of the building's own face under the dormer"));
    assert!(d.contains("turned so, else of the corner's"));
}

/// x2-1, x2-2: a place is on the page of its sheet, for a finding too.
#[test]
fn a_place_off_its_page_or_without_its_sheet_is_refused() {
    let mut s = server();
    let id = checked_job(&mut s);
    let args = json!({ "sheets": [], "readings": [
        { "kind": "extent_x", "value": 12, "at_sheet_mm": [50, 50] }] });
    let e = refused(&mut s, &id, "set_evidence", &args);
    assert!(
        e.contains("`readings[0].at_sheet_mm`") && e.contains("give its `sheet`"),
        "{e}"
    );
    assert!(e.ends_with("(evidence_sheet)"), "{e}");
    let st = start(&mut s, &id);
    let report = |s: &mut Server, at: Value| {
        let args = json!({ "check_id": check_id(&st), "summary": "x", "severity": "note",
            "checklist": "overhang", "target": { "part": 0, "wall": 0 },
            "drawing": { "file": "roofplan.pdf", "page": 0, "at_sheet_mm": at } });
        s.call_tool("report_finding", &args)
    };
    let e = report(&mut s, json!([5000, 205])).unwrap_err();
    assert!(
        e.starts_with("out_of_range: `drawing.at_sheet_mm` [5000, 205] is outside"),
        "{e}"
    );
    assert!(e.contains("210 x 297 mm"), "{e}");
    report(&mut s, json!([100, 205])).unwrap();
    cleanup(&s);
}

/// A roof plan cut off before its first page is told as one cut off.
#[test]
fn a_roof_plan_cut_before_its_first_page_is_told_as_cut_off() {
    let mut s = server();
    let id = checked_job(&mut s);
    let path = s.store.attachment_path(&id, "roofplan.pdf").unwrap();
    std::fs::write(&path, b"%PDF-1.4\n1 0 obj\n<</Type/Cat").unwrap();
    let v = ok(&mut s, "check_roof", json!({ "id": id }));
    let items = v["items"].as_array().unwrap();
    let i = (items.iter()).find(|i| i["code"] == "drawing_not_checked");
    let why = i.unwrap()["detail"].as_str().unwrap_or_default();
    assert!(why.contains("before its first page"), "{v:#}");
    assert!(why.contains("ask the user for the whole file"), "{why}");
    cleanup(&s);
}

/// x2-3: with a settings file that cannot be read the values are not the
/// user's, and the answer that uses them says so.
#[test]
fn an_answer_that_uses_unreadable_settings_says_so() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = std::env::temp_dir().join(format!("tectora-mcp-r3rest-set-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    unsafe { std::env::set_var("TECTORA_CONFIG_DIR", &base) };
    let mut s = server();
    let make = |s: &mut Server| {
        let args = json!({ "name": "N", "parts": [{ "points": rect(5.0, 4.0) }], "summary": "x" });
        ok(s, "create_project", args)
    };
    assert!(make(&mut s).get("settings_error").is_none());
    std::fs::write(tectora_core::settings::settings_path(), "{ broken").unwrap();
    let told = ok(&mut s, "get_settings", json!({}))["effective"]["settings_error"].clone();
    assert!(told.is_string(), "{told}");
    assert_eq!(make(&mut s)["settings_error"], told);
    let listed = ok(&mut s, "list_drawings", json!({}));
    assert_eq!(listed["settings_error"], told);
    std::fs::remove_dir_all(&base).unwrap();
}

/// R3-TOOLS-05: the next checker hears of a finding's wall what `get_check`
/// says of it.
#[test]
fn the_next_check_and_get_check_agree_whether_a_wall_changed() {
    let overhang = json!({ "overhang": 0.51 });
    for change in [overhang, json!({ "material": 2 }), json!({ "priority": 1 })] {
        let mut s = server();
        let id = checked_job(&mut s);
        let st = start(&mut s, &id);
        let args = json!({ "check_id": check_id(&st), "summary": "x", "severity": "error",
            "checklist": "overhang", "target": { "part": 0, "wall": 0 } });
        ok(&mut s, "report_finding", args);
        ok(&mut s, "finish_check", answers(&st, &["overhang"]));
        let mut c = change.clone();
        c["index"] = json!(0);
        ok(&mut s, "update_edges", of(&id, &json!({ "changes": [c] })));
        let v = ok(&mut s, "get_check", json!({ "id": id }));
        let told = v["findings"][0]["target_state"].clone();
        let next = start(&mut s, &id);
        assert_eq!(told, "changed", "{change}");
        assert_eq!(
            next["earlier_findings"][0]["target_state"], told,
            "{change}"
        );
        cleanup(&s);
    }
}

/// OUTB-05: one bound for a far corner, the one that holds.
#[test]
fn a_far_corner_is_refused_with_the_bound_of_the_job_file() {
    let mut s = server();
    let id = house(&mut s);
    let far = |x: f64| json!([[x - 12.0, 0], [x, 0], [x, 8], [x - 12.0, 8]]);
    let calls = |x: f64| {
        [
            ("set_outline", json!({ "points": far(x) })),
            ("add_part", json!({ "part": { "points": far(x) } })),
            (
                "set_openings",
                json!({ "roof_openings": [{ "corners": far(x) }] }),
            ),
            (
                "add_shape_part",
                json!({ "shape": "gable", "length": 12, "width": 8, "at": [x - 12.0, 0] }),
            ),
            (
                "add_shape_part",
                json!({ "shape": "gable", "length": 12, "width": 8, "at": [x, 0],
                        "replace_part": 0 }),
            ),
        ]
    };
    for x in [100_001.0, 999_000.0, 1_000_001.0] {
        for (tool, args) in calls(x) {
            let e = refused(&mut s, &id, tool, &args);
            assert!(e.contains("at most 100000 m either way"), "{tool} {x}: {e}");
        }
    }
    // An opening is refused there for another reason: it lies off the roof.
    let e = s.call_tool("set_openings", &of(&id, &calls(100_000.0)[2].1));
    assert!(!e.is_err_and(|e| e.contains("either way")));
    for i in [0, 1, 3] {
        let (tool, args) = &calls(100_000.0)[i];
        ok(&mut s, tool, of(&id, args));
    }
}

/// REV2-3: every share went through all the lines of the page, and a plan
/// of 400,000 lines took the whole time of the worker.
#[test]
fn thousands_of_shares_of_a_page_full_of_lines_are_read_in_time() {
    let mut page = tectora_drawing::PageContent::default();
    for i in 0..400_000 {
        let (x, y) = (f64::from(i % 800) * 0.5, f64::from(i / 800) * 0.55);
        // Courses along the walls, strokes across them, and short hatching.
        let (dx, dy) = [(0.4, 0.0), (0.0, 0.4), (0.3, 0.1)][i as usize % 3];
        page.segments.push(tectora_drawing::Segment {
            a: [x, y],
            b: [x + dx, y + dy],
            width: 0.1,
            dashed: false,
        });
    }
    page.segments.push(tectora_drawing::Segment {
        a: [20.0, 250.0],
        b: [380.0, 244.0],
        width: 0.5,
        dashed: false,
    });
    let lines = crate::tools::check::PageLines::new(&page.segments);
    let asked = |i: u32| {
        let (x, y) = (f64::from(i % 90), f64::from(i % 250));
        let (a, b) = match i % 4 {
            0 => ([x, y], [x + 150.0, y]),
            1 => ([x, y], [x, y + 20.0]),
            2 => ([x + 60.0, y + 30.0], [x, y]),
            _ => ([380.0, 244.0], [20.0 + x, 250.0 - x / 60.0]),
        };
        (a, b, 0.5)
    };
    use tectora_core::roofcheck::DrawnLines;
    for i in 0..60 {
        let (a, b, tol) = asked(i * 7);
        let (fast, plain) = (lines.share(a, b, tol), page.drawn_share(a, b, tol));
        assert!((fast - plain).abs() < 1e-9, "{a:?} {b:?}: {fast} {plain}");
    }
    let start = std::time::Instant::now();
    let sum: f64 = (0..10_000)
        .map(asked)
        .map(|(a, b, t)| lines.share(a, b, t))
        .sum();
    let took = start.elapsed().as_secs_f64();
    assert!(sum > 0.0 && took < 30.0, "{took:.0} s");
}

/// REV2-4: a pitch a later change of the same call gives is not the
/// settings'.
#[test]
fn the_default_pitch_of_an_eave_is_judged_after_all_changes() {
    let mut s = server();
    let id = house(&mut s);
    let gables = json!({ "changes": [{ "all": true, "gable": true }] });
    for (changes, used) in [
        (
            json!([{ "index": 0, "gable": false }, { "index": 0, "pitch_deg": 25 }]),
            false,
        ),
        (
            json!([{ "index": 0, "gable": false }, { "index": 0, "gable": true }, { "index": 1, "gable": false, "pitch_deg": 25 }]),
            false,
        ),
        (
            json!([{ "index": 0, "pitch_deg": 25, "gable": false }, { "index": 2, "gable": false }]),
            false,
        ),
        (
            json!([{ "index": 0, "gable": false }, { "index": 1, "pitch_deg": 25, "gable": false }]),
            true,
        ),
        // The second wall has its pitch from the first one, and that from
        // the settings.
        (
            json!([{ "index": 0, "gable": false }, { "index": 2, "gable": false }, { "index": 0, "pitch_deg": 25 }]),
            true,
        ),
    ] {
        ok(&mut s, "update_edges", of(&id, &gables));
        let r = ok(
            &mut s,
            "update_edges",
            of(&id, &json!({ "changes": changes })),
        );
        let named = r["defaults_used"]["pitch_deg"].is_number();
        assert_eq!(named, used, "{changes}: {r}");
    }
}

/// REV2-5: the tangent of an upright pitch break gave an eave at 3.27e16 m.
#[test]
fn a_roof_helper_refuses_a_wall_upright_at_its_eave() {
    let mut s = server();
    let id = house(&mut s);
    let low = json!({ "changes": [{ "index": 0, "eave_height": 3,
                                   "breaks": [{ "height": 3, "pitch_deg": 90 }] }] });
    ok(&mut s, "update_edges", of(&id, &low));
    for args in [
        json!({ "tool": "build_up", "thickness": 0.2, "eave": "vertical" }),
        json!({ "tool": "build_up", "thickness": 0.2 }),
        json!({ "tool": "merge", "target": "eave" }),
        json!({ "tool": "merge", "target": "overhang" }),
        json!({ "tool": "merge", "target": "position" }),
    ] {
        let mut a = of(&id, &args);
        a["edge"] = json!(0);
        let e = s.call_tool("roof_helper", &a).unwrap_err();
        assert!(e.contains("upright at its eave"), "{args}: {e}");
    }
}

/// A building made of a hand-drawn face takes what was not given from the
/// settings, as every other new building.
#[test]
fn a_face_made_a_building_names_the_values_nobody_gave() {
    let mut s = server();
    let id = house(&mut s);
    let face =
        json!({ "faces": [{ "points": [[30, 0], [36, 0], [36, 5], [30, 5]], "pitch_deg": 0 }] });
    ok(&mut s, "set_manual", of(&id, &face));
    let args = json!({ "index": 0, "pitch_deg": 30, "overhang": 0.4 });
    let r = ok(&mut s, "face_to_part", of(&id, &args));
    let used = r["defaults_used"]
        .as_object()
        .unwrap_or_else(|| panic!("{r}"));
    let keys: Vec<&str> = used.keys().map(String::as_str).collect();
    assert_eq!(keys, ["eave_height", "material"], "{r}");
    assert!(r["note"].as_str().unwrap().contains("defaults_used"), "{r}");
}
