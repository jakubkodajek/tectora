//! Round 3 of hunt 2026-12-31-whole-mcp, package tools.

use serde_json::{Value, json};
use tectora_core::model::PitchBreak;
use tectora_core::store::{IoKind, StoreError};

use super::SETTINGS_FILE;
use super::session::server;
use crate::Server;
use crate::present::coded;

fn ok(s: &mut Server, tool: &str, args: Value) -> Value {
    s.call_tool(tool, &args)
        .unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
}

/// The refusal of `args`, with nothing saved to job `id`.
fn refused(s: &mut Server, id: &str, tool: &str, args: Value) -> String {
    let before = s.store.load(id).unwrap();
    let e = match s.call_tool(tool, &args) {
        Ok(v) => panic!("{tool} took {args}: {v}"),
        Err(e) => e,
    };
    assert_eq!(s.store.load(id).unwrap(), before, "{tool} saved {args}");
    e
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

fn rect(w: f64, d: f64) -> Value {
    json!([[0, 0], [w, 0], [w, d], [0, d]])
}

fn ell() -> Value {
    json!([[0, 0], [12, 0], [12, 6], [6, 6], [6, 12], [0, 12]])
}

fn create(s: &mut Server, parts: Value) -> Value {
    ok(
        s,
        "create_project",
        json!({ "name": "Job", "parts": parts, "summary": "x" }),
    )
}

fn id_of(v: &Value) -> String {
    text(v, "id").to_string()
}

/// A 12 x 8 m gable house at 40 degrees: walls 0 and 2 are eaves at `eave`.
fn house(s: &mut Server, eave: f64) -> String {
    let g = json!({ "gable": true });
    let d = json!({ "pitch_deg": 40, "eave_height": eave, "overhang": 0.5, "material": 1 });
    let parts = json!([{ "points": rect(12.0, 8.0), "defaults": d, "edges": [{}, g, {}, g] }]);
    id_of(&create(s, parts))
}

fn tool(name: &str) -> Value {
    let all = crate::tools::tools();
    let found = all.as_array().unwrap().iter().find(|t| t["name"] == name);
    found.unwrap().clone()
}

/// WALL-R1-07: a building stored without walls is told in words on every
/// tool that takes a wall, and nothing is saved.
#[test]
fn a_wall_of_a_building_without_walls_is_refused_in_words() {
    let mut s = server();
    let id = house(&mut s, 3.0);
    let mut p = s.store.load(&id).unwrap();
    p.parts[0].edges.clear();
    s.store.save(Some(id.clone()), &p).unwrap();
    let ops = [
        json!({ "op": "move_point", "index": 0, "x": 1, "y": 1 }),
        json!({ "op": "insert_point", "after": 0, "x": 1, "y": 1 }),
        json!({ "op": "delete_point", "index": 0 }),
        json!({ "op": "set_length", "index": 0, "length": 3 }),
        json!({ "op": "shift_wall", "index": 0, "distance": 1 }),
        json!({ "op": "round_corner", "index": 0, "radius": 1 }),
        json!({ "op": "bend_wall", "index": 0, "bulge": 1 }),
        json!({ "op": "straighten_arc", "index": 0 }),
        json!({ "op": "reshape_arc", "index": 0, "bulge": 1 }),
        json!({ "op": "change_corner_radius", "index": 0, "radius": 1 }),
    ];
    let mut said = Vec::new();
    for op in ops {
        let args = json!({ "id": id, "operations": [op], "summary": "x" });
        said.push(refused(&mut s, &id, "edit_walls", args));
    }
    for t in ["context", "triangle", "merge", "round_roof"] {
        let args = json!({ "id": id, "edge": 0, "tool": t });
        said.push(refused(&mut s, &id, "roof_helper", args));
    }
    for c in [json!({ "all": true }), json!({ "index": 0 })] {
        let args = json!({ "id": id, "changes": [c], "summary": "x" });
        said.push(refused(&mut s, &id, "update_edges", args));
    }
    for e in said {
        assert!(
            e.ends_with("the part has no walls; give it an outline with set_outline first"),
            "{e}"
        );
    }
    for (op, why) in [
        ("move", "too_few_edges"),
        ("rotate", "a copy needs a turn"),
        ("mirror", "too_few_edges"),
    ] {
        let args = json!({ "id": id, "op": op, "deg": 30, "dx": 1, "copies": 1, "summary": "x" });
        let e = refused(&mut s, &id, "transform_part", args);
        assert!(e.contains(why), "{op}: {e}");
    }
    let args = json!({ "id": id, "part": 0, "height": 5, "summary": "x" });
    let e = refused(&mut s, &id, "set_part_height", args);
    assert!(e.contains("has no walls"), "{e}");
}

/// R3-TOOLS-02 (PAR-010): the pitch for every wall is that of a wall taken
/// out of `defaults.gable: true`, never the settings'.
#[test]
fn a_default_pitch_beside_default_gables_is_that_of_the_eaves() {
    let mut s = server();
    let d = json!({ "gable": true, "pitch_deg": 25, "eave_height": 3, "overhang": 0.5 });
    let e = json!({ "gable": false });
    let part = json!({ "points": rect(12.0, 8.0), "defaults": d, "edges": [e, {}, e, {}] });
    let made = create(&mut s, json!([part]));
    let id = id_of(&made);
    let added = ok(
        &mut s,
        "add_part",
        json!({ "id": id, "summary": "x", "part": { "points": [[20, 0], [32, 0], [32, 8], [20, 8]],
            "defaults": d, "edges": [e, {}, { "gable": false, "pitch_deg": 30 }, {}] } }),
    );
    let p = s.store.load(&id).unwrap();
    for (part, want) in p.parts.iter().zip([[25.0, 25.0], [25.0, 30.0]]) {
        let got = [part.edges[0].pitch_deg, part.edges[2].pitch_deg];
        assert_eq!(got, want);
        assert!(part.edges[1].is_gable() && part.edges[3].is_gable());
    }
    for answer in [made, added] {
        assert!(answer.get("not_used").is_none(), "{answer}");
    }
    // With no eave at all it is not used, and so not judged.
    let all = json!({ "gable": true, "pitch_deg": 95 });
    let made = create(
        &mut s,
        json!([{ "points": rect(5.0, 4.0), "defaults": all }]),
    );
    assert_eq!(made["not_used"], json!(["parts[0].defaults.pitch_deg"]));
}

/// A pitch no eave can have is refused where an eave takes it.
#[test]
fn a_bad_default_pitch_is_refused_where_an_eave_takes_it() {
    let mut s = server();
    let args = json!({ "name": "Job", "summary": "x", "parts": [{ "points": rect(12.0, 8.0),
        "defaults": { "gable": true, "pitch_deg": 95 },
        "edges": [{ "gable": false }, {}, { "gable": false, "pitch_deg": 30 }, {}] }] });
    let e = s.call_tool("create_project", &args).unwrap_err();
    assert!(e.contains("defaults") && e.contains("95"), "{e}");
    assert_eq!(s.store.list().len(), 0);
}

/// R3-TOOLS-03: `roof_helper` without `apply` foretells every refusal of the
/// save, with its code.
#[test]
fn a_helper_says_what_apply_would_refuse() {
    let mut s = server();
    let d = json!({ "pitch_deg": 40, "eave_height": 3, "overhang": 0.5 });
    let l = id_of(&create(&mut s, json!([{ "points": ell(), "defaults": d }])));
    let high = house(&mut s, 999.0);
    for (id, call, code) in [
        (
            &l,
            json!({ "edge": 1, "tool": "merge", "target": "position" }),
            "zero_length_wall",
        ),
        (
            &high,
            json!({ "edge": 0, "tool": "round_roof" }),
            "break_range",
        ),
    ] {
        let mut args = call;
        args["id"] = json!(id);
        let dry = ok(&mut s, "roof_helper", args.clone());
        let note = text(&dry, "note");
        let said = format!("Not saved: apply would be refused, {code}: ");
        assert!(note.starts_with(&said), "{note}");
        assert!(!note.contains("call again"), "{note}");
        args["apply"] = json!(true);
        args["summary"] = json!("x");
        let e = refused(&mut s, id, "roof_helper", args);
        assert!(e.starts_with(code), "{e}");
    }
    // One that would be saved still asks for `apply`.
    let id = house(&mut s, 3.0);
    let args = json!({ "id": id, "edge": 0, "tool": "round_roof" });
    let dry = ok(&mut s, "roof_helper", args);
    assert_eq!(
        text(&dry, "note"),
        "Not saved; call again with apply: true to save."
    );
}

/// The turn of the chimney added at (x, y) with the sides `w` and `d`.
fn turn_of(s: &mut Server, id: &str, (x, y): (f64, f64), (w, d): (f64, f64)) -> f64 {
    let args = json!({ "id": id, "kind": "chimney", "x": x, "y": y, "width": w, "depth": d, "summary": "x" });
    let out = ok(s, "add_object", args);
    let i = out["added"]["index"].as_u64().unwrap() as usize;
    let p = s.store.load(id).unwrap();
    let c = &p.chimneys[i].corners;
    let turn = (c[1].y - c[0].y).atan2(c[1].x - c[0].x).to_degrees();
    let args = json!({ "id": id, "items": [{ "kind": "chimney", "index": i }], "summary": "x" });
    ok(s, "delete_items", args);
    turn.round()
}

/// R3-TOOLS-07: beside a hip an object is turned along the eave of its own
/// face, never the neighbour's. The hip of this roof is the line x = y.
#[test]
fn an_object_beside_a_hip_is_turned_along_its_own_face() {
    let mut s = server();
    let d = json!({ "pitch_deg": 40, "eave_height": 3, "overhang": 0.5 });
    let id = id_of(&create(&mut s, json!([{ "points": ell(), "defaults": d }])));
    // The corner on the left wall's face, 3 mm to 28 cm beside the hip. Turned
    // along either wall the box reaches over the hip, so the corner decides.
    for off in [0.003, 0.02, 0.05, 0.2] {
        let at = (2.0 - off, 2.0 + off);
        assert_eq!(turn_of(&mut s, &id, at, (0.3, 0.3)), -90.0, "left, {off}");
        let at = (2.0 + off, 2.0 - off);
        // The same on the bottom wall's: its box goes up over the hip.
        assert_eq!(turn_of(&mut s, &id, at, (0.3, 0.3)), 0.0, "bottom, {off}");
    }
}

/// R3-TOOLS-07: a wide box whose middle lies on the face beside its corner's,
/// turned along either, is turned along that face.
#[test]
fn an_object_with_its_middle_on_the_next_face_is_turned_along_that() {
    let mut s = server();
    let d = json!({ "pitch_deg": 40, "eave_height": 3, "overhang": 0.5 });
    let id = id_of(&create(&mut s, json!([{ "points": ell(), "defaults": d }])));
    let (left, far) = ((1.95, 2.05), (1.0, 3.0));
    assert_eq!(turn_of(&mut s, &id, left, (1.2, 0.4)), 0.0);
    assert_eq!(turn_of(&mut s, &id, far, (1.2, 0.4)), -90.0);
}

/// R3-TOOLS-07: beside a ridge the box lies over it however it is turned, so
/// the corner's face counts.
#[test]
fn an_object_beside_the_ridge_is_turned_along_the_face_of_its_corner() {
    let mut s = server();
    let id = house(&mut s, 3.0);
    // The ridge is at y = 4.
    for (y, turn) in [(3.0, 0.0), (3.98, 0.0), (4.02, 180.0), (5.0, 180.0)] {
        let got = turn_of(&mut s, &id, (5.0, y), (0.5, 0.5)).abs();
        assert_eq!(got, turn, "{y}");
    }
}

/// R3-TOOLS-08 (PAR-010): an argument only some calls of a helper read is
/// named, with what leaves it unread.
#[test]
fn a_helper_says_why_an_argument_is_not_used() {
    let mut s = server();
    let id = house(&mut s, 3.0);
    for (call, unused, by) in [
        (
            json!({ "tool": "triangle", "rafter": 6, "ridge": 6.5, "width_includes_overhang": true }),
            "width_includes_overhang",
            "not used by `triangle` without a `width`.",
        ),
        (
            json!({ "tool": "round_roof", "mode": "default", "value": 3 }),
            "value",
            "not used by `round_roof` in mode `default`.",
        ),
        (
            json!({ "tool": "round_roof", "value": 3 }),
            "value",
            "not used by `round_roof` in mode `default`.",
        ),
        (
            json!({ "tool": "point", "target": "pitch", "point": [6, 4, 7], "point_index": 1 }),
            "point_index",
            "not used by `point` with a `point` given.",
        ),
        (
            json!({ "tool": "parallel", "target": "pitch", "width_includes_overhang": true,
                "steps": [{ "field": "ridge", "value": 7 }] }),
            "width_includes_overhang",
            "not used by `parallel` without a step `width_a` or `width_b`.",
        ),
    ] {
        let mut args = call;
        args["id"] = json!(id);
        args["edge"] = json!(0);
        let out = ok(&mut s, "roof_helper", args.clone());
        assert_eq!(out["not_used"], json!([unused]), "{args}");
        assert!(text(&out, "note").ends_with(by), "{out}");
    }
    let read = json!({ "id": id, "edge": 0, "tool": "triangle", "width": 4, "ridge": 6.5,
        "width_includes_overhang": true });
    let out = ok(&mut s, "roof_helper", read);
    assert!(out.get("not_used").is_none(), "{out}");
}

/// R3-TOOLS-09: the same figures stored again and taken back are no other ones.
#[test]
fn a_revert_of_an_equal_stored_result_does_not_call_the_figures_other_ones() {
    let mut s = server();
    let id = house(&mut s, 3.0);
    let store = json!({ "id": id, "summary": "x" });
    ok(&mut s, "store_result", store.clone());
    std::thread::sleep(std::time::Duration::from_millis(5));
    let again = ok(&mut s, "store_result", store.clone());
    assert_eq!(again["saved"], true);
    let out = ok(&mut s, "revert_last_change", store.clone());
    assert_eq!(out["reverted"], true);
    assert!(out.get("job_state").is_none(), "{out}");
    assert!(!text(&out, "note").contains("figures"), "{out}");
    // Figures of another roof are still told.
    let steeper =
        json!({ "id": id, "changes": [{ "all": true, "pitch_deg": 45 }], "summary": "x" });
    ok(&mut s, "update_edges", steeper);
    ok(&mut s, "store_result", store.clone());
    let out = ok(&mut s, "revert_last_change", store);
    assert!(
        text(&out, "note").contains("figures are other ones"),
        "{out}"
    );
}

/// N-03 (PAR-009): the roof values nobody gave are named, with a sentence; a
/// roof with every value given says nothing.
#[test]
fn a_new_building_names_the_roof_values_nobody_gave() {
    let _one = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = server();
    let preset = tectora_core::settings::Settings::load().roof_defaults;
    let bare = create(&mut s, json!([{ "points": rect(12.0, 8.0) }]));
    let all = json!({ "pitch_deg": preset.pitch_deg, "eave_height": preset.eave_height,
        "overhang": preset.overhang, "material": 1 });
    assert_eq!(bare["defaults_used"], all);
    let note = text(&bare, "note");
    assert!(
        note.contains("not from the drawing; set them before quoting a figure"),
        "{note}"
    );
    let id = id_of(&bare);
    // Per wall: one wall without a value is enough.
    let some = json!({ "pitch_deg": 30, "overhang": 0.4, "material": 2 });
    let e = json!({ "eave_height": 4 });
    let part = json!({ "points": [[20, 0], [25, 0], [25, 5], [20, 5]], "defaults": some,
        "edges": [e, e, {}, e] });
    let out = ok(
        &mut s,
        "add_part",
        json!({ "id": id, "part": part, "summary": "x" }),
    );
    assert_eq!(
        out["defaults_used"],
        json!({ "eave_height": preset.eave_height })
    );
    // Gables have no pitch to give.
    let g = json!({ "gable": true, "eave_height": 3, "overhang": 0, "material": 1 });
    let t = json!({ "gable": false, "pitch_deg": 30 });
    let part = json!({ "points": [[30, 0], [35, 0], [35, 5], [30, 5]], "defaults": g,
        "edges": [t, {}, t, {}] });
    let out = ok(
        &mut s,
        "add_part",
        json!({ "id": id, "part": part, "summary": "x" }),
    );
    assert!(out.get("defaults_used").is_none(), "{out}");
    assert!(!text(&out, "note").contains("defaults_used"), "{out}");
}

/// N-03: an outline names them only where no wall of the building gave the
/// value.
#[test]
fn an_outline_names_the_roof_values_no_wall_gave() {
    let _one = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = server();
    let id = house(&mut s, 3.0);
    let outline = |id: &str, points: Value| json!({ "id": id, "points": points, "summary": "x" });
    // New walls take the eave of the building, which is no default.
    let out = ok(&mut s, "set_outline", outline(&id, ell()));
    assert!(out.get("new_walls").is_some(), "{out}");
    assert!(out.get("defaults_used").is_none(), "{out}");
    let mut p = s.store.load(&id).unwrap();
    p.parts[0].edges.clear();
    s.store.save(Some(id.clone()), &p).unwrap();
    let mut args = outline(&id, rect(12.0, 8.0));
    args["defaults"] = json!({ "pitch_deg": 30, "overhang": 0.4, "material": 1 });
    let out = ok(&mut s, "set_outline", args);
    let keys: Vec<&String> = out["defaults_used"].as_object().unwrap().keys().collect();
    assert_eq!(keys, ["eave_height"], "{out}");
}

/// N-08: a building height left under an eave raised alone is told by the
/// write and by `get_project`, and nothing is refused.
#[test]
fn a_building_height_under_its_highest_eave_is_told() {
    let mut s = server();
    let id = house(&mut s, 3.0);
    let eave =
        json!({ "id": id, "changes": [{ "all": true, "eave_height": 4.5 }], "summary": "x" });
    let out = ok(&mut s, "update_edges", eave);
    let read = ok(&mut s, "get_project", json!({ "id": id }));
    for v in [&out, &read] {
        let low = &v["building_height_below_eave"][0];
        assert_eq!(
            (&low["part"], &low["building_height"], &low["highest_eave"]),
            (&json!(0), &json!(3.0), &json!(4.5)),
            "{v}"
        );
        assert!(text(low, "message").contains("No roof figure depends on it"));
    }
    // The way the message names puts it right.
    let height = json!({ "id": id, "part": 0, "height": 5, "summary": "x" });
    ok(&mut s, "set_part_height", height);
    let eave = json!({ "id": id, "part": 0, "eave_height": 4.5, "summary": "x" });
    let out = ok(&mut s, "set_part_height", eave);
    assert!(out.get("building_height_below_eave").is_none(), "{out}");
    let part = &s.store.load(&id).unwrap().parts[0];
    assert_eq!((part.height, part.edges[0].eave_height), (Some(5.0), 4.5));
}

/// J-1: every store error over MCP begins with its code, once.
#[test]
fn every_store_error_begins_with_its_code() {
    let id = || "novak".to_string();
    let detail = || "why".to_string();
    let io = |kind| StoreError::Io {
        id: Some(id()),
        kind,
        detail: detail(),
    };
    for (e, code) in [
        (StoreError::InvalidId(id()), "invalid_id"),
        (StoreError::NotFound(id()), "not_found"),
        (io(IoKind::Other), "io"),
        (io(IoKind::Foreign), "foreign_entry"),
        (io(IoKind::PermissionDenied), "permission_denied"),
        (io(IoKind::DiskFull), "disk_full"),
        (
            StoreError::TooLarge {
                id: id(),
                detail: detail(),
            },
            "too_large",
        ),
        (
            StoreError::Unreadable {
                id: id(),
                detail: detail(),
            },
            "unreadable",
        ),
        (StoreError::Busy(id()), "busy"),
        (
            StoreError::ObjectsOverlap {
                id: id(),
                detail: "objects_overlap: two".into(),
            },
            "objects_overlap",
        ),
    ] {
        let said = coded(e);
        assert!(said.starts_with(&format!("{code}: ")), "{said}");
        assert_eq!(said.matches(code).count(), 1, "{said}");
    }
}

/// J-1: a write, a new job and a copy refused by the library's folder say so
/// with the code the guide tells clients to act on.
#[test]
fn a_write_the_library_folder_blocks_begins_with_foreign_entry() {
    let mut s = server();
    let id = house(&mut s, 3.0);
    // Folders with a file where the locks of the job and of new jobs go.
    for lock in [format!("{id}.lock"), ".new.lock".into()] {
        let at = s.store.activity_dir().join(lock);
        let _ = std::fs::remove_file(&at);
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join("x"), "x").unwrap();
    }
    for (tool, args) in [
        (
            "update_job",
            json!({ "id": id, "name": "Other", "summary": "x" }),
        ),
        (
            "create_project",
            json!({ "name": "Other", "parts": [], "summary": "x" }),
        ),
        (
            "duplicate_project",
            json!({ "id": id, "name": "Other", "summary": "x" }),
        ),
        ("delete_project", json!({ "id": id, "summary": "x" })),
    ] {
        let e = refused(&mut s, &id, tool, args);
        assert!(e.starts_with("foreign_entry: "), "{tool}: {e}");
    }
}

/// J-2: the list of deleted things says what `job_in_trash` is.
#[test]
fn list_deleted_describes_the_job_in_the_trash() {
    let said = tool("list_deleted")["description"].to_string();
    assert!(said.contains("`job_in_trash`"), "{said}");
}

/// J-3: the users' skill names what `files_unreadable` means.
#[test]
fn the_skill_names_files_that_cannot_be_listed() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = root.join("integrations/skills/tectora-roof/SKILL.md");
    let skill = std::fs::read_to_string(path).unwrap();
    assert!(skill.contains("`files_unreadable: true`"));
}

/// Importing a job file of the library itself adds nothing and says so.
#[test]
fn importing_a_file_of_the_library_itself_is_no_import() {
    let mut s = server();
    let id = house(&mut s, 3.0);
    let path = s.store.path(&id).unwrap();
    let args = json!({ "path": path.to_str().unwrap(), "summary": "x" });
    let out = ok(&mut s, "import_job", args);
    assert_eq!(
        (text(&out, "id"), &out["already_in_library"]),
        (&*id, &json!(true))
    );
    assert!(text(&out, "note").contains("nothing was imported"), "{out}");
    assert_eq!(s.store.list().len(), 1);
    // The same file from elsewhere is imported as before.
    let other = s.store.dir.join("drawings");
    std::fs::create_dir_all(&other).unwrap();
    let copy = other.join(path.file_name().unwrap());
    std::fs::copy(&path, &copy).unwrap();
    let args = json!({ "path": copy.to_str().unwrap(), "summary": "x" });
    let out = ok(&mut s, "import_job", args);
    assert!(out.get("already_in_library").is_none(), "{out}");
    assert_eq!(s.store.list().len(), 2);
}

/// MODEL-R1-02: a helper measures a wall whose break is at the eave, or up to
/// 5 mm below it as a job may be stored, by the break's pitch.
#[test]
fn a_helper_reads_a_break_at_the_eave_as_the_roof_does() {
    let mut s = server();
    for height in [3.0, 2.997] {
        let id = house(&mut s, 3.0);
        let mut p = s.store.load(&id).unwrap();
        for e in [0, 2] {
            p.parts[0].edges[e].breaks = vec![PitchBreak {
                height,
                pitch_deg: 20.0,
            }];
        }
        s.store.save(Some(id.clone()), &p).unwrap();
        let args = json!({ "id": id, "edge": 0, "tool": "context" });
        let met = ok(&mut s, "roof_helper", args)["current"]["h"].as_f64();
        let ridge = ok(&mut s, "calc", json!({ "id": id }))["total"]["ridge_height_m"].as_f64();
        let want = 3.0 + 4.5 * 20f64.to_radians().tan();
        assert!(
            (met.unwrap() - want).abs() < 1e-6,
            "{height}: {met:?} {want}"
        );
        assert!((ridge.unwrap() - want).abs() < 0.006, "{height}: {ridge:?}");
    }
}
