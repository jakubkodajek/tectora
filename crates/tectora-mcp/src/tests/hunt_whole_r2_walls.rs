//! Round 2 of hunt 2026-12-31-whole-mcp, package walls.

use std::path::PathBuf;

use serde_json::{Value, json};
use tectora_core::settings::Settings;
use tectora_core::store::Store;

use super::SETTINGS_FILE;
use super::session::server;
use crate::Server;

const GIVEN: &str = "Nothing changed: the job already has these values, so nothing was saved.";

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

/// A 12 x 8 m gable house: walls 0 and 2 are eaves, 1 and 3 gables.
fn house(s: &mut Server) -> String {
    let r = ok(
        s,
        "create_standard_roof",
        json!({ "name": "House", "type": "gable", "length": 12, "width": 8, "pitch_deg": 40,
            "eave_height": 3, "overhang": 0.5, "summary": "x" }),
    );
    text(&r, "id").to_string()
}

fn edges(id: &str, changes: Value) -> Value {
    json!({ "id": id, "changes": changes, "summary": "x" })
}

fn rect(x: f64) -> Value {
    json!([[x, 0], [x + 10.0, 0], [x + 10.0, 8], [x, 8]])
}

/// The caller holds `SETTINGS_FILE`.
fn sandbox(tag: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let base = std::env::temp_dir().join(format!(
        "tectora-mcp-r2w-{tag}-{}-{}-{n}",
        tectora_core::store::now_ms(),
        std::process::id()
    ));
    unsafe { std::env::set_var("TECTORA_CONFIG_DIR", base.join("cfg")) };
    set_jobs_dir(&base.join("lib"));
    base
}

fn set_jobs_dir(d: &std::path::Path) {
    let dir = d.to_string_lossy().to_string();
    Settings::update(|s| s.patched(&json!({ "projects_dir": dir }))).unwrap();
}

/// ERR-06: the pitch sent with `gable: true` is named, not dropped.
#[test]
fn a_pitch_sent_for_a_gable_is_named_as_not_used() {
    let mut s = server();
    let id = house(&mut s);
    let pitch = json!(["changes[0].pitch_deg"]);
    // A gable already: nothing changes. Its value is not judged (PAR-010).
    for deg in [30, 95] {
        let r = ok(
            &mut s,
            "update_edges",
            edges(
                &id,
                json!([{ "index": 1, "gable": true, "pitch_deg": deg }]),
            ),
        );
        assert_eq!((&r["saved"], &r["not_used"]), (&json!(false), &pitch));
        let note = text(&r, "note");
        assert!(
            note.starts_with("Nothing changed: `changes[0].pitch_deg` is not used by a gable"),
            "{note}"
        );
    }
    // Every wall, of which no one is an eave.
    let second =
        json!([{ "index": 0, "overhang": 0.6 }, { "index": 2, "gable": true, "pitch_deg": 30 }]);
    let r = ok(&mut s, "update_edges", edges(&id, second));
    assert_eq!(r["saved"], true);
    assert_eq!(r["not_used"], json!(["changes[1].pitch_deg"]));
    assert!(
        text(&r, "note").contains("Not used: `changes[1].pitch_deg` is not used by a gable."),
        "{r}"
    );
    ok(
        &mut s,
        "update_edges",
        edges(&id, json!([{ "index": 0, "gable": true }])),
    );
    let all = edges(&id, json!([{ "all": true, "pitch_deg": 33 }]));
    let r = ok(&mut s, "update_edges", all.clone());
    assert_eq!((&r["saved"], &r["not_used"]), (&json!(false), &pitch));
    // With one eave among them the pitch is used.
    ok(
        &mut s,
        "update_edges",
        edges(&id, json!([{ "index": 0, "gable": false }])),
    );
    let r = ok(&mut s, "update_edges", all);
    assert_eq!((&r["saved"], &r["not_used"]), (&json!(true), &Value::Null));
}

/// ERR-06: also for the walls of a new building and the defaults.
#[test]
fn a_pitch_for_a_gable_of_a_new_building_is_named_by_its_place() {
    let mut s = server();
    let part = |x: f64| {
        json!({ "points": rect(x), "defaults": { "pitch_deg": 35 },
            "edges": [{}, { "gable": true, "pitch_deg": 30 }, {}, { "gable": true }] })
    };
    let r = ok(
        &mut s,
        "create_project",
        json!({ "name": "N", "parts": [part(0.0), part(20.0)], "summary": "x" }),
    );
    assert_eq!(r["saved"], true);
    assert_eq!(
        r["not_used"],
        json!(["parts[0].edges[1].pitch_deg", "parts[1].edges[1].pitch_deg"])
    );
    let id = text(&r, "id").to_string();
    let r = ok(
        &mut s,
        "add_part",
        json!({ "id": id, "part": part(40.0), "summary": "x" }),
    );
    assert_eq!(r["not_used"], json!(["part.edges[1].pitch_deg"]));
    let defaults = json!({ "gable": true, "pitch_deg": 95 });
    let eaves =
        json!([{ "gable": false, "pitch_deg": 35 }, {}, { "gable": false, "pitch_deg": 35 }, {}]);
    let r = ok(
        &mut s,
        "add_part",
        json!({ "id": id, "summary": "x",
            "part": { "points": rect(60.0), "defaults": defaults, "edges": eaves } }),
    );
    assert_eq!(r["not_used"], json!(["part.defaults.pitch_deg"]));
    let r = ok(
        &mut s,
        "set_outline",
        json!({ "id": id, "part": 0, "defaults": defaults, "summary": "x",
            "points": [[0, 0], [10, 0], [10, 8], [5, 11], [0, 8]] }),
    );
    assert_eq!(r["not_used"], json!(["defaults.pitch_deg"]), "{r}");
}

/// ERR-17: which of the changes is refused.
#[test]
fn a_refused_change_of_walls_is_named_by_its_place() {
    let mut s = server();
    let id = house(&mut s);
    for (bad, says) in [
        (
            json!({ "index": -1, "overhang": 1 }),
            "`changes[1]`: `index` must be an edge number from 0, not -1",
        ),
        (
            json!({ "overhang": 1 }),
            "`changes[1]`: missing argument `index` (or `indices`, or `all: true`)",
        ),
        (
            json!({ "index": 9, "overhang": 1 }),
            "`changes[1]`: edge 9 does not exist (the part has 4 edges, 0..3)",
        ),
        (
            json!({ "index": 0, "pitch_deg": 1 }),
            "`changes[1]`: edge 0: pitch_deg 1 must be at least 2 and below 90",
        ),
    ] {
        let changes = json!([{ "index": 0, "overhang": 0.7 }, bad]);
        assert_eq!(
            refused(&mut s, &id, "update_edges", edges(&id, changes)),
            says
        );
    }
}

/// SES-05: `arguments: null` is a call without arguments, in every tool.
#[test]
fn null_arguments_are_no_arguments() {
    // `get_settings` answers with the settings file's path, which other
    // tests move.
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = server();
    house(&mut s);
    let call = |s: &mut Server, name: &str, args: Value| {
        s.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": name, "arguments": args } }))
            .unwrap()["result"]
            .clone()
    };
    for t in crate::tools::tools().as_array().unwrap() {
        let name = text(t, "name");
        // These answer with what this computer has, or send.
        if matches!(name, "send_bug_reports" | "list_bug_reports") {
            continue;
        }
        let was = call(&mut s, name, json!({}));
        assert_eq!(call(&mut s, name, Value::Null), was, "{name}");
    }
    let r = s.call_tool("list_projects", &Value::Null).unwrap();
    assert_eq!(r["projects"].as_array().unwrap().len(), 1);
}

/// R2-W1: a limit of 0 is refused with the real range.
#[test]
fn a_limit_of_0_is_refused_with_the_real_range() {
    let e = server()
        .call_tool("list_projects", &json!({ "limit": 0 }))
        .unwrap_err();
    assert_eq!(e, "`limit` must be a whole number from 1, not 0");
}

/// R2-W2 (PAR-009): one wording, with the operation's place.
#[test]
fn a_missing_number_is_named_as_a_missing_argument() {
    let mut s = server();
    let id = house(&mut s);
    for (op, name) in [
        (json!({ "op": "move_point", "index": 0, "y": 1 }), "x"),
        (json!({ "op": "insert_point", "after": 0, "x": 1 }), "y"),
        (json!({ "op": "shift_wall", "index": 0 }), "distance"),
        (json!({ "op": "round_corner", "index": 0 }), "radius"),
        (json!({ "op": "bend_wall", "index": 0 }), "bulge"),
        (json!({ "op": "reshape_arc", "index": 0 }), "bulge"),
        (
            json!({ "op": "change_corner_radius", "index": 0 }),
            "radius",
        ),
    ] {
        let ops = json!([{ "op": "rename", "name": "A" }, op]);
        let args = json!({ "id": id, "operations": ops, "summary": "x" });
        let e = refused(&mut s, &id, "edit_walls", args);
        assert_eq!(e, format!("operation 1: missing argument `{name}`"));
    }
    for (tool, mut args, name) in [
        ("transform_part", json!({ "op": "rotate" }), "deg"),
        ("transform_part", json!({ "op": "mirror" }), "deg"),
        (
            "add_shape_part",
            json!({ "shape": "regular_polygon", "sides": 6 }),
            "side",
        ),
        (
            "add_shape_part",
            json!({ "shape": "gable", "width": 6 }),
            "length",
        ),
        (
            "roof_helper",
            json!({ "edge": 0, "tool": "hip", "first": 1, "second": 1 }),
            "hip",
        ),
        (
            "roof_helper",
            json!({ "edge": 0, "tool": "build_up" }),
            "thickness",
        ),
        (
            "roof_helper",
            json!({ "edge": 0, "tool": "merge" }),
            "target",
        ),
    ] {
        args["id"] = json!(id);
        args["summary"] = json!("x");
        let e = refused(&mut s, &id, tool, args);
        assert!(
            e.starts_with(&format!("missing argument `{name}`")),
            "{tool}: {e}"
        );
    }
    let args = json!({ "id": id, "op": "move", "dx": 1e10, "summary": "x" });
    let e = refused(&mut s, &id, "transform_part", args);
    assert!(e.starts_with("`dx` is out of range"), "{e}");
}

/// R2-W3: a change that selects no wall is no value the job has.
#[test]
fn a_change_that_selects_no_wall_says_so() {
    let mut s = server();
    let id = house(&mut s);
    let none =
        json!({ "indices": [], "overhang": 0.9, "eave_height": 4, "gable": true, "pitch_deg": 30 });
    let r = ok(&mut s, "update_edges", edges(&id, json!([none])));
    assert_eq!(r["saved"], false, "{r}");
    assert_eq!(
        r["note"],
        "Nothing changed: `changes[0]` selects no wall, so nothing was saved."
    );
    assert_eq!(s.store.load(&id).unwrap().parts[0].height, None);
    let r = ok(
        &mut s,
        "update_edges",
        edges(&id, json!([{ "index": 0, "overhang": 0.5 }, none])),
    );
    assert_eq!(
        r["note"],
        "Nothing changed: `changes[1]` selects no wall, and the job already has every other value given, so nothing was saved."
    );
    let r = ok(
        &mut s,
        "update_edges",
        edges(
            &id,
            json!([none, { "index": 1, "gable": true, "pitch_deg": 30 }]),
        ),
    );
    let note = text(&r, "note");
    assert!(
        note.contains("`changes[0]` selects no wall") && note.contains("`changes[1].pitch_deg` is"),
        "{note}"
    );
    let r = ok(
        &mut s,
        "update_edges",
        edges(&id, json!([none, { "index": 0, "overhang": 0.6 }])),
    );
    assert_eq!(r["saved"], true);
    assert!(
        text(&r, "note").ends_with(" `changes[0]` selects no wall."),
        "{r}"
    );
    // The values the job has are still told as such.
    let r = ok(
        &mut s,
        "update_edges",
        edges(&id, json!([{ "index": 0, "overhang": 0.6 }])),
    );
    assert_eq!(r["note"], GIVEN);
}

/// R2-W4: a write says of its figures what `get_project` says.
#[test]
fn a_write_answer_says_that_the_roof_is_not_calculated_as_get_project_does() {
    let mut s = server();
    let gables = |x: f64| json!({ "points": rect(x), "defaults": { "gable": true } });
    let r = ok(
        &mut s,
        "create_project",
        json!({ "name": "G", "parts": [gables(0.0)], "summary": "x" }),
    );
    let id = text(&r, "id").to_string();
    let read = |s: &mut Server| ok(s, "get_project", json!({ "id": id }))["quantities"].clone();
    let q = &r["quantities"];
    assert_eq!(q["roof"], "not_calculated", "{q}");
    assert!(text(q, "roof_note").starts_with("1 of 1 buildings"), "{q}");
    for key in ["roof_area_m2", "ridge_height_m"] {
        assert_eq!(q.get(key), Some(&Value::Null), "{key}");
    }
    assert_eq!(*q, read(&mut s));
    // Partly calculated: the figures of the rest, and the note.
    let r = ok(
        &mut s,
        "add_part",
        json!({ "id": id, "summary": "x",
            "part": { "points": rect(20.0), "defaults": { "pitch_deg": 35, "gable": false } } }),
    );
    let q = &r["quantities"];
    assert_eq!(q["roof"], "partial", "{q}");
    assert!(q["roof_area_m2"].as_f64().unwrap() > 80.0);
    assert!(q["ridge_height_m"].as_f64().unwrap() > 3.0);
    assert_eq!(*q, read(&mut s));
}

/// R2-W5: the file's name, no path of this computer, and what to call.
#[test]
fn removing_an_unknown_file_names_it_and_the_next_step() {
    let mut s = server();
    let id = house(&mut s);
    let args = json!({ "id": id, "name": "plan.pdf", "summary": "x" });
    let e = refused(&mut s, &id, "remove_file", args);
    assert!(
        e.starts_with("file_not_found: ") && e.contains("`plan.pdf`") && e.contains("list_files"),
        "{e}"
    );
    let dir = s.store.dir.display().to_string();
    assert!(
        !e.contains(&dir) && !e.contains("entity") && !e.contains("os error"),
        "{e}"
    );
}

/// R2-W6: no value is no setting.
#[test]
fn roof_defaults_without_a_value_name_no_setting() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = sandbox("empty");
    let mut s = Server::from_settings();
    for defaults in [json!({}), json!({ "pitch_deg": null, "overhang": null })] {
        let args = json!({ "roof_defaults": defaults, "summary": "x" });
        let r = ok(&mut s, "update_settings", args);
        assert_eq!(
            r["note"],
            "Nothing changed: the call names no setting to change."
        );
    }
    // A null beside a value leaves that one as it is.
    let was = Settings::load().roof_defaults;
    let args = json!({ "roof_defaults": { "pitch_deg": 31, "eave_height": null }, "summary": "x" });
    ok(&mut s, "update_settings", args);
    let now = Settings::load().roof_defaults;
    assert_eq!((now.pitch_deg, now.eave_height), (31.0, was.eave_height));
    let _ = std::fs::remove_dir_all(base);
}

/// R2-W7: the app opens nothing for the AI when the user switched that off.
#[test]
fn show_project_says_when_the_user_does_not_follow_the_ai() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = sandbox("follow");
    let mut s = Server::from_settings();
    let id = house(&mut s);
    ok(
        &mut s,
        "update_job",
        json!({ "id": id, "number": "27-014", "summary": "x" }),
    );
    let show = json!({ "id": id });
    assert_eq!(ok(&mut s, "show_project", show.clone())["shown"], true);
    Settings::update(|s| s.patched(&json!({ "follow_ai": false }))).unwrap();
    let r = ok(&mut s, "show_project", show);
    assert_eq!(r["shown"], false);
    let note = text(&r, "note");
    assert!(
        note.contains("the user has switched off following the AI in the app"),
        "{note}"
    );
    assert!(note.contains("27-014") && note.contains("House"), "{note}");
    let t = crate::tools::library::show_project_tool();
    assert!(text(&t, "description").contains("switched off following the AI"));
    let _ = std::fs::remove_dir_all(base);
}

/// R2-W8: a copy that is not moved lies on the building.
#[test]
fn a_copy_that_is_not_moved_is_refused() {
    let mut s = server();
    let id = house(&mut s);
    for way in [
        json!({}),
        json!({ "dx": 0, "dy": 0 }),
        json!({ "dy": 0.0001 }),
    ] {
        let mut args = way.clone();
        for (k, v) in [
            ("id", json!(id)),
            ("op", json!("move")),
            ("copies", json!(1)),
            ("summary", json!("x")),
        ] {
            args[k] = v;
        }
        let e = refused(&mut s, &id, "transform_part", args);
        assert_eq!(
            e, "a copy needs `dx` or `dy`: it would lie on the original; nothing was saved",
            "{way}"
        );
    }
    let args = json!({ "id": id, "op": "move", "copies": 1, "dy": 20, "summary": "x" });
    ok(&mut s, "transform_part", args);
    assert_eq!(s.store.load(&id).unwrap().parts.len(), 2);
}

/// R2-W9: a number far out of range is told the argument's own range, and
/// never a bound that is not the argument's.
#[test]
fn a_huge_number_is_told_the_real_range() {
    let mut s = server();
    let id = house(&mut s);
    let new = |key: &str| {
        let mut a = json!({ "name": "N", "type": "gable", "length": 9, "width": 7, "pitch_deg": 30, "summary": "x" });
        a[key] = json!(1e300);
        ("create_standard_roof", a)
    };
    let shape = |key: &str| {
        let mut a = json!({ "id": id, "shape": "gable", "length": 9, "width": 7, "summary": "x" });
        a[key] = json!(1e300);
        ("add_shape_part", a)
    };
    let wall = |c: Value| ("update_edges", edges(&id, json!([c])));
    let pitch = "`pitch_deg` is out of range: 1e+300 (from 2 to below 90 degrees)";
    let eave = "`eave_height` is out of range: 1e+300 (from 0 to 1000 m)";
    let overhang = "`overhang` is out of range: 1e+300 (from 0 to 20 m)";
    for ((tool, args), says) in [
        (wall(json!({ "index": 0, "pitch_deg": 1e300 })), pitch),
        (wall(json!({ "index": 0, "eave_height": 1e300 })), eave),
        (wall(json!({ "index": 0, "overhang": 1e300 })), overhang),
        (
            wall(json!({ "index": 1, "half_hip": { "height": 1e300, "pitch_deg": 40 } })),
            "`height` is out of range: 1e+300 (from 0 to 1000 m)",
        ),
        (
            wall(json!({ "index": 0, "breaks": [{ "height": 4, "pitch_deg": 1e300 }] })),
            "`pitch_deg` is out of range: 1e+300 (from 2 to 90 degrees)",
        ),
        (new("pitch_deg"), pitch),
        (new("eave_height"), eave),
        (shape("pitch_deg"), pitch),
        (shape("overhang"), overhang),
        (
            new("length"),
            "`length` is out of range: 1e+300 (from 0.1 to 10000 m)",
        ),
        (
            shape("width"),
            "`width` is out of range: 1e+300 (from 0.1 to 10000 m)",
        ),
        (
            (
                "add_shape_part",
                json!({ "id": id, "shape": "regular_polygon", "sides": 5, "side": 1e300, "summary": "x" }),
            ),
            "`side` is out of range: 1e+300 (from 0.1 to 10000 m)",
        ),
        (
            (
                "set_part_height",
                json!({ "id": id, "part": 0, "height": 1e300, "summary": "x" }),
            ),
            "`height` is out of range: 1e+300 (from 0 to 1000 m)",
        ),
    ] {
        let e = refused(&mut s, &id, tool, args).replace("1e300", "1e+300");
        assert!(e.contains(says), "{tool}: {e}");
    }
    // A reader that knows no range names none.
    let args = json!({ "id": id, "op": "move", "dx": 1e300, "summary": "x" });
    let e = refused(&mut s, &id, "transform_part", args);
    assert!(
        e.starts_with("`dx` is out of range") && !e.contains("1000000000"),
        "{e}"
    );
}

/// R2-W10 (PAR-011): a jobs folder that was not there when the server opened
/// it is made, and the first answer that can says so.
#[test]
fn a_jobs_folder_made_at_the_start_is_told_in_the_first_answer() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = sandbox("made");
    let lib = base.join("lib");
    let create = json!({ "name": "N", "parts": [], "summary": "x" });
    let said = |r: &Value, dir: &std::path::Path| {
        let n = text(r, "notice");
        assert!(n.contains("did not exist and was made now"), "{r}");
        assert!(
            n.contains(&dir.display().to_string()) && n.contains("stop and ask"),
            "{n}"
        );
    };
    // Setting the folder made it; the share goes away afterwards.
    std::fs::remove_dir_all(&lib).unwrap();
    let mut s = Server::from_settings();
    assert!(lib.is_dir());
    // A list cannot carry it: it waits for the next answer.
    assert!(ok(&mut s, "list_deleted", json!({})).is_array());
    said(&ok(&mut s, "create_project", create.clone()), &lib);
    let r = ok(&mut s, "create_project", create.clone());
    assert_eq!(r.get("notice"), None);
    // There already: nothing to say.
    let mut s = Server::from_settings();
    assert_eq!(ok(&mut s, "list_projects", json!({})).get("notice"), None);
    // A refusal says it too.
    std::fs::remove_dir_all(&lib).unwrap();
    let mut s = Server::from_settings();
    let e = s
        .call_tool("get_project", &json!({ "id": "n" }))
        .unwrap_err();
    assert!(e.contains("did not exist and was made now"), "{e}");
    // The settings name another folder that does not exist.
    let other = base.join("other");
    set_jobs_dir(&other);
    std::fs::remove_dir_all(&other).unwrap();
    let r = ok(&mut s, "create_project", create);
    assert!(r["folder_changed"].is_object(), "{r}");
    said(&r, &other);
    let _ = std::fs::remove_dir_all(base);
}

/// A folder chosen with `--dir` keeps its server as it was.
#[test]
fn a_server_on_a_folder_of_its_own_gives_no_notice() {
    let base = std::env::temp_dir().join(format!("tectora-mcp-r2w-own-{}", std::process::id()));
    let mut s = Server::new(Store::new(base.clone()).unwrap());
    assert_eq!(ok(&mut s, "list_projects", json!({})).get("notice"), None);
    let _ = std::fs::remove_dir_all(base);
}

/// R2-W11: a worker that ended itself at its deadline (the server slept past
/// it) is told as the time limit, any other end as a failure.
#[test]
fn a_worker_that_reached_its_own_deadline_is_told_as_the_time_limit() {
    use crate::worker::{DEADLINE_EXIT, no_answer};
    let limit = std::time::Duration::from_secs(90);
    for (calc, what) in [
        (true, "calculating the design"),
        (false, "reading the drawing"),
    ] {
        let e = no_answer(Some(DEADLINE_EXIT), &"exit status: 75", calc, limit);
        assert!(
            e.starts_with(&format!("{what} took longer than 90 s and was stopped")),
            "{e}"
        );
        for code in [Some(1), None] {
            let e = no_answer(code, &"it", calc, limit);
            assert!(
                e.contains("needed more memory than allowed or failed (it)"),
                "{e}"
            );
        }
    }
}
