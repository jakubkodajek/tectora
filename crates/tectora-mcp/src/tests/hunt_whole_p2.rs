//! Regression tests of the hunt 2026-12-31-whole-mcp, package P2.

use std::path::PathBuf;

use serde_json::{Value, json};
use tectora_core::Project;
use tectora_core::settings::Settings;
use tectora_core::store::Store;

use super::SETTINGS_FILE;
use super::session::server;
use crate::Server;

fn ok(s: &mut Server, tool: &str, args: Value) -> Value {
    s.call_tool(tool, &args)
        .unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
}

fn err(s: &mut Server, tool: &str, args: Value) -> String {
    match s.call_tool(tool, &args) {
        Ok(v) => panic!("{tool} took {args}: {v}"),
        Err(e) => e,
    }
}

/// `base` with the keys of `more` over it.
fn with(base: &Value, more: Value) -> Value {
    let mut out = base.clone();
    for (k, v) in more.as_object().unwrap() {
        out[k] = v.clone();
    }
    out
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

fn not_used(v: &Value) -> Vec<String> {
    (v["not_used"].as_array().into_iter().flatten())
        .map(|k| k.as_str().unwrap().to_string())
        .collect()
}

/// A job of an L and a rectangle beside it, all eaves.
fn job(s: &mut Server) -> String {
    let d = json!({ "pitch_deg": 35, "eave_height": 3, "overhang": 0.5 });
    let r = ok(
        s,
        "create_project",
        json!({ "name": "Job", "summary": "x", "parts": [
            { "points": [[0, 0], [10, 0], [10, 5], [6, 5], [6, 8], [0, 8]], "defaults": d },
            { "points": [[30, 0], [42, 0], [42, 9], [30, 9]],
                "defaults": { "pitch_deg": 38, "eave_height": 2.8, "overhang": 0.4 } },
        ] }),
    );
    text(&r, "id").to_string()
}

fn schema_of(tool: &str) -> Value {
    (crate::tools::tools().as_array().unwrap().iter())
        .find(|t| t["name"] == tool)
        .unwrap()["inputSchema"]
        .clone()
}

fn description_of(tool: &str) -> String {
    (crate::tools::tools().as_array().unwrap().iter())
        .find(|t| t["name"] == tool)
        .map(|t| text(t, "description").to_string())
        .unwrap()
}

fn keys(props: &Value, but: &[&str]) -> Vec<String> {
    (props.as_object().unwrap().keys())
        .filter(|k| !but.contains(&k.as_str()))
        .cloned()
        .collect()
}

/// What a call comes to: the job it leaves (or its answer) and the arguments
/// it named as not used; `None` when it was refused.
type Outcome = Option<(Value, Vec<String>)>;

/// Every argument `name` of a tool, added to (or changed in) a call that
/// works, is read, so that the outcome differs or is refused, or it is named
/// as not used and changes nothing (PAR-010).
fn read_or_named(what: &str, name: &str, base: &Outcome, more: &Outcome, path: &str) {
    let (was, _) = base.as_ref().unwrap_or_else(|| panic!("{what} is refused"));
    let Some((is, unused)) = more else { return };
    let named = unused.contains(&format!("{path}{name}"));
    assert_eq!(
        named,
        was == is,
        "{what} with `{name}`: named {unused:?}, but the outcome {}",
        if was == is { "is the same" } else { "differs" }
    );
}

/// The parts `tool` leaves in a fresh job.
fn written(tool: &str, setup: Option<&Value>, args: &Value) -> Outcome {
    let mut s = server();
    let id = job(&mut s);
    if let Some(op) = setup {
        ok(
            &mut s,
            "edit_walls",
            json!({ "id": id, "operations": [op], "summary": "x" }),
        );
    }
    let r = s.call_tool(tool, &with(args, json!({ "id": id, "summary": "x" })));
    let p = s.store.load(&id).unwrap();
    let _ = std::fs::remove_dir_all(&s.store.dir);
    r.ok().map(|r| (json!(p.parts), not_used(&r)))
}

/// WALLS-04 / ERR-06: every shape with every argument.
#[test]
fn every_argument_of_a_shape_is_read_or_named_as_not_used() {
    let rect = json!({ "length": 12, "width": 8 });
    let other = json!({ "part": 1, "length": 9, "width": 7, "sides": 5, "side": 4,
        "rotation_deg": 20, "at": [50, 50], "pitch_deg": 40, "eave_height": 4, "overhang": 0.8,
        "name": "Wing", "replace_part": 1 });
    let values = json!({ "pitch_deg": 30, "eave_height": 3, "overhang": 0.5 });
    let names = keys(
        &schema_of("add_shape_part")["properties"],
        &["id", "summary", "shape"],
    );
    for (shape, base) in [
        ("gable", rect.clone()),
        ("shed", rect.clone()),
        ("hip", rect.clone()),
        ("half_hip", rect),
        ("pyramid", json!({ "length": 12 })),
        ("regular_polygon", json!({ "sides": 6, "side": 3 })),
    ] {
        let base = with(&with(&base, values.clone()), json!({ "shape": shape }));
        let was = written("add_shape_part", None, &base);
        assert_eq!(was.as_ref().unwrap().1, Vec::<String>::new(), "{shape}");
        for name in &names {
            assert!(!other[name].is_null(), "no value for {name}");
            let is = written(
                "add_shape_part",
                None,
                &with(&base, json!({ name: other[name] })),
            );
            read_or_named(shape, name, &was, &is, "");
        }
    }
}

/// WALLS-04: every operation of `transform_part` with every argument.
#[test]
fn every_argument_of_a_transform_is_read_or_named_as_not_used() {
    let other = json!({ "part": 1, "dx": 5, "dy": 6, "centre": [1, 2], "deg": 45, "copies": 1 });
    let names = keys(
        &schema_of("transform_part")["properties"],
        &["id", "summary", "op"],
    );
    for base in [
        json!({ "op": "move", "dx": -70, "dy": 1 }),
        json!({ "op": "rotate", "deg": 180 }),
        json!({ "op": "mirror", "deg": 90, "centre": [-5, 0] }),
    ] {
        let was = written("transform_part", None, &base);
        for name in &names {
            assert!(!other[name].is_null(), "no value for {name}");
            let is = written(
                "transform_part",
                None,
                &with(&base, json!({ name: other[name] })),
            );
            read_or_named(&base["op"].to_string(), name, &was, &is, "");
        }
    }
    // Only an argument it does not use: nothing changed, and not because the
    // job already is turned.
    let mut s = server();
    let id = job(&mut s);
    let r = ok(
        &mut s,
        "transform_part",
        json!({ "id": id, "op": "move", "deg": 30, "summary": "x" }),
    );
    assert_eq!(r["saved"], false);
    assert!(
        text(&r, "note").starts_with("Nothing changed: `deg` is not used by `move`"),
        "{r}"
    );
}

/// WALLS-04: every operation of `edit_walls` with every argument.
#[test]
fn every_argument_of_a_wall_operation_is_read_or_named_as_not_used() {
    let bent = json!({ "op": "bend_wall", "index": 0, "bulge": 1.5, "segments": 8 });
    let round = json!({ "op": "round_corner", "index": 0, "radius": 1.5, "segments": 6 });
    let other = json!({ "index": 9, "after": 2, "x": 1.5, "y": -0.5, "radius": 1, "bulge": 1,
        "segments": 5, "length": 7, "distance": 0.7, "name": "Wing" });
    let schema = schema_of("edit_walls");
    let item = &schema["properties"]["operations"]["items"]["properties"];
    let names = keys(item, &["op"]);
    let bases = [
        (
            None,
            json!({ "op": "move_point", "index": 1, "x": 11, "y": 0 }),
        ),
        (
            None,
            json!({ "op": "insert_point", "after": 0, "x": 5, "y": -1 }),
        ),
        (None, json!({ "op": "delete_point", "index": 3 })),
        (
            None,
            json!({ "op": "set_length", "index": 0, "length": 11 }),
        ),
        (
            None,
            json!({ "op": "shift_wall", "index": 0, "distance": 1 }),
        ),
        (None, round.clone()),
        (None, bent.clone()),
        (Some(&bent), json!({ "op": "straighten_arc", "index": 1 })),
        (
            Some(&bent),
            json!({ "op": "reshape_arc", "index": 1, "bulge": 2, "segments": 8 }),
        ),
        (
            Some(&round),
            json!({ "op": "change_corner_radius", "index": 1, "radius": 2, "segments": 6 }),
        ),
        (None, json!({ "op": "rename", "name": "Main house" })),
    ];
    let ops = item["op"]["enum"].as_array().unwrap();
    assert_eq!(bases.len(), ops.len());
    for (setup, op) in bases {
        assert!(ops.contains(&op["op"]));
        let run = |op: Value| written("edit_walls", setup, &json!({ "operations": [op] }));
        let was = run(op.clone());
        for name in &names {
            assert!(!other[name].is_null(), "no value for {name}");
            let is = run(with(&op, json!({ name: other[name] })));
            read_or_named(&op["op"].to_string(), name, &was, &is, "operations[0].");
        }
    }
}

/// ERR-06: every tool of `roof_helper` with every argument.
#[test]
fn every_argument_of_a_helper_is_read_or_named_as_not_used() {
    let mut s = server();
    let id = job(&mut s);
    let other = json!({ "part": 1, "target": "overhang", "width": 6, "rafter": 9, "ridge": 6.5,
        "width_includes_overhang": true, "steps": [{ "field": "ridge", "value": 7 }],
        "point": [5, 2, 5], "point_index": 4, "walls": [4], "neighbour": "prev", "hip": 7.6,
        "by": "eaves", "first": 5.4, "second": 6.1, "thickness": 0.3, "eave": "vertical",
        "mode": "length", "value": 11, "segments": 5, "eave_height": 3.4, "overhang": 0.8,
        "apply": true });
    let schema = schema_of("roof_helper");
    let names = keys(&schema["properties"], &["id", "summary", "tool", "edge"]);
    let bases = [
        json!({ "tool": "context" }),
        json!({ "tool": "triangle", "width": 5, "ridge": 6 }),
        json!({ "tool": "parallel", "target": "pitch", "width_includes_overhang": true,
            "steps": [{ "field": "width_a", "value": 3.5 }] }),
        json!({ "tool": "parallel", "target": "pitch", "width_includes_overhang": false,
            "steps": [{ "field": "width_a", "value": 3.5 }] }),
        json!({ "tool": "point", "target": "pitch" }),
        json!({ "tool": "point", "target": "pitch", "point": [5, 3, 5] }),
        json!({ "tool": "point", "target": "pitch", "point_index": 0 }),
        json!({ "tool": "merge", "target": "eave", "edge": 4 }),
        json!({ "tool": "hip", "hip": 7.5, "first": 5.5, "second": 6 }),
        json!({ "tool": "build_up", "thickness": 0.2 }),
        json!({ "tool": "round_roof" }),
        json!({ "tool": "round_roof", "mode": "radius", "value": 9 }),
    ];
    let first = s.store.load(&id).unwrap();
    let mut run = |args: &Value| -> Outcome {
        let r = s.call_tool(
            "roof_helper",
            &with(
                &with(&json!({ "edge": 0 }), args.clone()),
                json!({ "id": id, "summary": "x" }),
            ),
        );
        let after = s.store.load(&id).unwrap();
        if after != first {
            s.store.save(Some(id.clone()), &first).unwrap();
        }
        let mut v = r.ok()?;
        let unused = not_used(&v);
        let o = v.as_object_mut().unwrap();
        o.remove("not_used");
        o.remove("note");
        Some((v, unused))
    };
    for base in &bases {
        let was = run(base);
        for name in &names {
            assert!(!other[name].is_null(), "no value for {name}");
            let mut value = other[name].clone();
            if base[name] == value {
                value = json!(false);
            }
            // The list of the whole job's roof points differs by neither of
            // these two, nor the pitches of a hip on a square corner by the
            // building; they are read and judged all the same.
            let listing = base["tool"] == "point" && base["point"] == base["point_index"];
            match name.as_str() {
                "part" if listing || base["tool"] == "hip" => value = json!(9),
                "target" if listing => value = json!("nowhere"),
                _ => {}
            }
            let is = run(&with(base, json!({ name: value })));
            read_or_named(&base.to_string(), name, &was, &is, "");
        }
    }
    // A preview that names one still says how to save.
    let args = json!({ "id": id, "edge": 0, "tool": "triangle", "width": 5, "ridge": 6, "hip": 3 });
    let r = ok(&mut s, "roof_helper", args);
    assert_eq!(r["saved"], false);
    assert!(
        text(&r, "note").contains("call again with apply: true"),
        "{r}"
    );
    assert!(
        text(&r, "note").contains("`hip` is not used by `triangle`"),
        "{r}"
    );
}

/// ERR-02 / WALLS-05 / WALLS-10: `width` is never made up, and a pyramid
/// neither reads nor judges it.
#[test]
fn a_standard_roof_needs_its_width_and_a_pyramid_does_not_read_it() {
    let mut s = server();
    let id = job(&mut s);
    let parts = s.store.load(&id).unwrap().parts.len();
    let new = |kind: &str| json!({ "name": "New", "type": kind, "length": 15, "pitch_deg": 35, "summary": "x" });
    let shape = |kind: &str| json!({ "id": id, "shape": kind, "length": 15, "summary": "x" });
    for kind in ["gable", "shed", "hip", "half_hip"] {
        for null in [json!({}), json!({ "width": null })] {
            let e = err(
                &mut s,
                "create_standard_roof",
                with(&new(kind), null.clone()),
            );
            assert_eq!(e, "missing argument `width`", "{kind}");
            let e = err(&mut s, "add_shape_part", with(&shape(kind), null));
            assert_eq!(e, "missing argument `width`", "{kind}");
        }
    }
    assert_eq!(s.store.load(&id).unwrap().parts.len(), parts);
    let r = ok(&mut s, "list_projects", json!({}));
    assert_eq!(r["projects"].as_array().unwrap().len(), 1, "{r}");
    for width in [json!(-1), json!(0), json!(20000), json!(4)] {
        for (tool, args) in [
            ("create_standard_roof", new("pyramid")),
            ("add_shape_part", shape("pyramid")),
        ] {
            let r = ok(&mut s, tool, with(&args, json!({ "width": width })));
            assert_eq!(not_used(&r), ["width"], "{tool}");
            assert!(
                text(&r, "note").contains("`width` is not used by `pyramid`"),
                "{r}"
            );
            let walls = r["parts"].as_array().unwrap().last().unwrap()["edges"].clone();
            assert!(
                walls
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|e| e["length"] == 15.0),
                "{walls}"
            );
        }
    }
    let e = err(
        &mut s,
        "create_standard_roof",
        with(&new("pyramid"), json!({ "length": 0 })),
    );
    assert_eq!(e, "length must be positive");
    // The schema says the same.
    let schema = schema_of("create_standard_roof");
    assert!(
        !schema["required"]
            .as_array()
            .unwrap()
            .contains(&json!("width"))
    );
    for tool in ["create_standard_roof", "add_shape_part"] {
        let d = schema_of(tool)["properties"]["width"]["description"].to_string();
        assert!(
            d.contains("required for every") && d.contains("pyramid"),
            "{d}"
        );
    }
}

/// `replace_part: null` is left out (PAR-007): the new roof does not land on
/// the first building.
#[test]
fn a_null_replace_part_places_the_shape_beside_the_others() {
    let mut s = server();
    let id = job(&mut s);
    let r = ok(
        &mut s,
        "add_shape_part",
        json!({ "id": id, "shape": "gable", "length": 6, "width": 5, "replace_part": null, "summary": "x" }),
    );
    assert_eq!(r["parts"][2]["edges"][0]["from"], json!([44.0, 0.0]), "{r}");
}

/// WALLS-07: a corner on a half-hip gable with a pitch break.
#[test]
fn a_corner_on_a_half_hip_gable_with_a_break_leaves_a_plain_gable_behind_it() {
    let mut s = server();
    for (x, y) in [(10.0, 3.0), (10.5, 4.0)] {
        let r = ok(
            &mut s,
            "create_standard_roof",
            json!({ "name": "H", "type": "gable", "length": 10, "width": 8, "pitch_deg": 45,
                "eave_height": 3, "overhang": 0.5, "summary": "x" }),
        );
        let id = text(&r, "id").to_string();
        ok(
            &mut s,
            "update_edges",
            json!({ "id": id, "summary": "x", "changes": [{ "index": 1, "material": 3,
                "half_hip": { "height": 4.5, "pitch_deg": 60 },
                "breaks": [{ "height": 5, "pitch_deg": 30 }] }] }),
        );
        let was = s.store.load(&id).unwrap().parts[0].edges[1].clone();
        assert_eq!(was.breaks.len(), 1);
        ok(
            &mut s,
            "edit_walls",
            json!({ "id": id, "summary": "x",
                "operations": [{ "op": "insert_point", "after": 1, "x": x, "y": y }] }),
        );
        let edges = s.store.load(&id).unwrap().parts[0].edges.clone();
        assert_eq!(edges.len(), 5);
        assert_eq!(edges[1], was, "the wall up to the corner keeps everything");
        let new = &edges[2];
        assert!(new.is_gable() && new.half_hip.is_none() && new.breaks.is_empty());
        assert_eq!((new.material, new.overhang), (was.material, was.overhang));
    }
    // An eave's breaks stay on both walls.
    let id = job(&mut s);
    ok(
        &mut s,
        "update_edges",
        json!({ "id": id, "summary": "x", "changes": [{ "index": 0, "breaks": [{ "height": 4, "pitch_deg": 20 }] }] }),
    );
    ok(
        &mut s,
        "edit_walls",
        json!({ "id": id, "summary": "x", "operations": [{ "op": "insert_point", "after": 0, "x": 5, "y": 0 }] }),
    );
    let edges = s.store.load(&id).unwrap().parts[0].edges.clone();
    assert_eq!((edges[0].breaks.len(), edges[1].breaks.len()), (1, 1));
    let d = description_of("edit_walls");
    assert!(!d.contains("new corner on wall `after`, which keeps its roof definition"));
    assert!(d.contains("becomes a gable without half-hip and pitch breaks"));
}

/// WALLS-08: a null eave height freezes no building height.
#[test]
fn a_null_eave_height_leaves_the_building_height_open() {
    let mut s = server();
    let id = job(&mut s);
    ok(
        &mut s,
        "update_edges",
        json!({ "id": id, "summary": "x", "changes": [{ "index": 0, "pitch_deg": 30, "eave_height": null }] }),
    );
    let part = &s.store.load(&id).unwrap().parts[0];
    assert_eq!(part.edges[0].pitch_deg, 30.0);
    assert_eq!(part.height, None);
}

/// WALLS-09: whose definition the arc walls carry, by a call and in words.
#[test]
fn the_description_of_round_corner_names_the_gable_exception() {
    let mut s = server();
    let r = ok(
        &mut s,
        "create_standard_roof",
        json!({ "name": "H", "type": "gable", "length": 10, "width": 8, "pitch_deg": 40, "summary": "x" }),
    );
    let id = text(&r, "id");
    ok(
        &mut s,
        "edit_walls",
        json!({ "id": id, "summary": "x", "operations": [{ "op": "round_corner", "index": 2, "radius": 2 }] }),
    );
    let edges = s.store.load(id).unwrap().parts[0].edges.clone();
    assert!(edges[1].is_gable() && !edges[2].is_gable());
    let d = description_of("edit_walls");
    assert!(
        d.contains("except when that wall is a gable and wall `index`, behind the corner, is not")
    );
}

/// WALLS-13: no more names than a wall can use.
#[test]
fn more_than_255_material_names_are_refused_with_the_limit() {
    let mut s = server();
    let id = job(&mut s);
    let names = |n: usize| json!({ "id": id, "material_names": vec!["M"; n], "summary": "x" });
    let e = err(&mut s, "set_roof_options", names(256));
    assert_eq!(
        e,
        "`material_names`: too many material names: 256 (at most 255)"
    );
    assert!(s.store.load(&id).unwrap().material_names.is_empty());
    ok(&mut s, "set_roof_options", names(255));
    assert_eq!(s.store.load(&id).unwrap().material_names.len(), 255);
    let material =
        &schema_of("update_edges")["properties"]["changes"]["items"]["properties"]["material"];
    assert_eq!(material["maximum"], 255);
}

/// ERR-08: the last readers of whole numbers of these tools.
#[test]
fn limits_and_steps_take_a_whole_number_with_a_point_and_refuse_others_in_words() {
    let (mut s, dir) = with_outbox();
    job(&mut s);
    let second = job(&mut s);
    let r = ok(
        &mut s,
        "list_projects",
        json!({ "limit": 1.0, "status": null, "sort": null, "by_ai": null }),
    );
    assert_eq!(r["projects"].as_array().unwrap().len(), 1, "{r} {second}");
    let e = err(&mut s, "list_projects", json!({ "limit": -1 }));
    assert_eq!(e, "`limit` must be a whole number from 1, not -1");
    ok(&mut s, "list_bug_reports", json!({ "limit": 5.0 }));
    let e = err(&mut s, "list_bug_reports", json!({ "limit": 101 }));
    assert_eq!(e, "`limit` must be at most 100, not 101");
    let one = s.call_tool("tectora_guide", &json!({ "role": "builder", "step": 1 }));
    assert_eq!(
        one,
        s.call_tool("tectora_guide", &json!({ "role": "builder", "step": 1.0 }))
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// A server with an outbox of its own and no relay.
fn with_outbox() -> (Server, PathBuf) {
    let dir = temp("outbox");
    let store = Store::new(dir.join("lib")).unwrap();
    let mut s = Server::with_relay(store, &dir.join("reports"), None);
    s.client = "Claude".into();
    (s, dir)
}

fn temp(tag: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "tectora-mcp-p2-{tag}-{}-{}-{n}",
        tectora_core::store::now_ms(),
        std::process::id()
    ))
}

/// SES-04 / TEST-06: the sixth report is refused with the promised code.
#[test]
fn the_sixth_bug_report_is_refused_with_the_code_outbox_full() {
    let (mut s, dir) = with_outbox();
    let args = json!({ "description": "The ridge is missing", "summary": "x" });
    for _ in 0..5 {
        ok(&mut s, "create_bug_report", args.clone());
    }
    let e = err(&mut s, "create_bug_report", args);
    assert!(e.starts_with("outbox_full: 5 reports already wait"), "{e}");
    let _ = std::fs::remove_dir_all(dir);
}

/// ERR-13: an outbox that cannot be read is no empty one.
#[test]
fn send_bug_reports_gives_the_error_of_an_outbox_it_cannot_read() {
    let (mut s, dir) = with_outbox();
    ok(
        &mut s,
        "create_bug_report",
        json!({ "description": "Ridge", "summary": "x" }),
    );
    assert_eq!(
        ok(&mut s, "send_bug_reports", json!({ "summary": "x" }))["held"],
        1
    );
    // A file in the place of the folder, on every system alike.
    let folder = dir.join("reports").join("outbox");
    std::fs::remove_dir_all(&folder).unwrap();
    std::fs::write(&folder, b"x").unwrap();
    let listed = err(&mut s, "list_bug_reports", json!({}));
    let e = err(&mut s, "send_bug_reports", json!({ "summary": "x" }));
    assert_eq!(e, listed);
    assert!(e.starts_with("io: "), "{e}");
    let _ = std::fs::remove_dir_all(dir);
}

/// ERR-12: files that cannot be listed are not "none".
#[test]
fn files_that_cannot_be_listed_are_told_by_get_project_and_list_projects() {
    let mut s = server();
    let id = job(&mut s);
    assert_eq!(
        ok(&mut s, "get_project", json!({ "id": id }))["files"],
        json!([])
    );
    assert_eq!(
        ok(&mut s, "list_projects", json!({}))["projects"][0]["files"],
        0
    );
    let files = s.store.dir.join(".files");
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join(&id), b"x").unwrap();
    let reason = err(&mut s, "list_files", json!({ "id": id }));
    let r = ok(&mut s, "get_project", json!({ "id": id }));
    assert_eq!(r["files"], Value::Null);
    assert!(text(&r, "files_error").contains(&reason), "{r}");
    assert!(text(&r, "note").contains("cannot be listed"), "{r}");
    let r = ok(&mut s, "list_projects", json!({}));
    assert_eq!(r["projects"][0]["files"], Value::Null);
    assert!(
        text(&r["projects"][0], "files_error").contains(&reason),
        "{r}"
    );
}

/// RES-04: an area that is not the whole roof's says so.
#[test]
fn get_project_says_when_its_area_is_not_of_the_whole_roof() {
    let mut s = server();
    let id = job(&mut s);
    let whole = ok(&mut s, "get_project", json!({ "id": id }));
    assert_eq!(whole["quantities"]["roof"], Value::Null, "{whole}");
    let gable = |part: usize| json!({ "id": id, "part": part, "summary": "x", "changes": [{ "all": true, "gable": true }] });
    ok(&mut s, "update_edges", gable(1));
    let q = ok(&mut s, "get_project", json!({ "id": id }))["quantities"].clone();
    assert_eq!(q["roof"], "partial");
    assert!(q["roof_area_m2"].as_f64().unwrap() > 0.0);
    let note = text(&q, "roof_note");
    assert!(
        note.starts_with("1 of 2 buildings without a roof") && note.contains("part 1"),
        "{note}"
    );
    let calc = ok(&mut s, "calc", json!({ "id": id }));
    assert_eq!(calc["roof_state"], "partial");
    assert!(
        note.contains(text(&calc["parts"][1]["error"], "message")),
        "{note}"
    );
    ok(&mut s, "update_edges", gable(0));
    let q = ok(&mut s, "get_project", json!({ "id": id }))["quantities"].clone();
    assert_eq!(
        (&q["roof"], &q["roof_area_m2"]),
        (&json!("not_calculated"), &Value::Null)
    );
    assert!(
        text(&q, "roof_note").starts_with("2 of 2 buildings without a roof"),
        "{q}"
    );
    assert_eq!(
        ok(&mut s, "calc", json!({ "id": id }))["roof_state"],
        "none"
    );
}

/// SES-03: the texts say what happens to a result stored earlier.
#[test]
fn leaving_the_draft_keeps_an_earlier_result_and_the_texts_say_so() {
    let mut s = server();
    let id = job(&mut s);
    let status = |v: &str| json!({ "id": id, "status": v, "summary": "x" });
    ok(&mut s, "update_job", status("offer"));
    let area = |s: &Server| -> f64 {
        let p: Project = s.store.load(&id).unwrap();
        p.result_snapshot.unwrap().roof_area
    };
    let offered = area(&s);
    ok(&mut s, "update_job", status("draft"));
    ok(
        &mut s,
        "update_edges",
        json!({ "id": id, "summary": "x", "changes": [{ "all": true, "pitch_deg": 50 }] }),
    );
    let r = ok(&mut s, "update_job", status("offer"));
    assert_eq!(area(&s), offered);
    assert!(
        r["stored_result"].is_object(),
        "the answer says it differs: {r}"
    );
    ok(&mut s, "store_result", json!({ "id": id, "summary": "x" }));
    assert!(area(&s) > offered + 1.0);
    let d = description_of("update_job");
    assert!(!d.contains("When the status leaves draft, the current result is stored"));
    assert!(d.contains("A result stored earlier is kept") && d.contains("call store_result"));
    let d = description_of("store_result");
    assert!(!d.contains("The result is stored by itself when the job leaves the draft status."));
    assert!(d.contains("one stored earlier is kept"));
}

/// SES-09: a restored file is named as it is now called.
#[test]
fn a_restored_file_is_named_as_it_is_now_called() {
    let mut s = server();
    let id = job(&mut s);
    s.store.add_attachment(&id, "f.png", b"old").unwrap();
    let mut removed = || {
        let r = ok(
            &mut s,
            "remove_file",
            json!({ "id": id, "name": "f.png", "summary": "x" }),
        );
        json!({ "entry": r["trash"]["entry"], "summary": "x" })
    };
    let entry = removed();
    let r = ok(&mut s, "restore_project", entry);
    assert_eq!((&r["file"], &r["note"]), (&json!("f.png"), &Value::Null));
    let r = ok(
        &mut s,
        "remove_file",
        json!({ "id": id, "name": "f.png", "summary": "x" }),
    );
    s.store.add_attachment(&id, "f.png", b"new one").unwrap();
    let entry = r["trash"]["entry"].clone();
    let r = ok(
        &mut s,
        "restore_project",
        json!({ "entry": entry, "summary": "x" }),
    );
    assert_eq!(r["file"], "f (2).png");
    assert!(text(&r, "note").contains("f (2).png"), "{r}");
}

/// SES-11: what was not found, and what to call next.
#[test]
fn deleting_and_restoring_the_unknown_says_what_to_call() {
    let mut s = server();
    for id in ["nope", "../x"] {
        let e = err(
            &mut s,
            "delete_project",
            json!({ "id": id, "summary": "x" }),
        );
        assert!(
            e.contains(&format!("no design with id `{id}`")) && e.contains("list_projects"),
            "{e}"
        );
    }
    let e = err(
        &mut s,
        "restore_project",
        json!({ "entry": "nope", "summary": "x" }),
    );
    assert!(
        e.contains("no entry `nope` in the trash") && e.contains("list_deleted"),
        "{e}"
    );
    let dir = s.store.dir.join("dir.tectora");
    std::fs::create_dir(&dir).unwrap();
    let e = err(
        &mut s,
        "delete_project",
        json!({ "id": "dir", "summary": "x" }),
    );
    assert!(e.contains("is not a job file") && dir.is_dir(), "{e}");
    // A file whose job is in the trash too.
    let id = job(&mut s);
    s.store.add_attachment(&id, "f.png", b"old").unwrap();
    let r = ok(
        &mut s,
        "remove_file",
        json!({ "id": id, "name": "f.png", "summary": "x" }),
    );
    ok(
        &mut s,
        "delete_project",
        json!({ "id": id, "summary": "x" }),
    );
    let entry = r["trash"]["entry"].clone();
    let e = err(
        &mut s,
        "restore_project",
        json!({ "entry": entry, "summary": "x" }),
    );
    assert!(
        e.starts_with("file_job_in_trash: ")
            && e.contains("f.png")
            && e.contains("restore the job first"),
        "{e}"
    );
}

/// ERR-16: a helper that gives the wall's own values.
#[test]
fn a_helper_applied_twice_says_that_nothing_changed() {
    let mut s = server();
    let id = job(&mut s);
    let args = json!({ "id": id, "edge": 0, "tool": "triangle", "width": 5, "ridge": 6,
        "apply": true, "summary": "x" });
    assert_eq!(ok(&mut s, "roof_helper", args.clone())["saved"], true);
    for args in [args.clone(), with(&args, json!({ "apply": false }))] {
        let r = ok(&mut s, "roof_helper", args);
        assert_eq!(
            (&r["saved"], &r["unchanged"]),
            (&json!(false), &json!(true))
        );
        assert_eq!(
            text(&r, "note"),
            "Nothing changed: the job already has these values."
        );
    }
}

/// OBJ-03: what the measures of the triangle are taken from.
#[test]
fn the_triangle_helper_says_what_its_measures_are_taken_from() {
    let mut s = server();
    let id = job(&mut s);
    ok(
        &mut s,
        "update_edges",
        json!({ "id": id, "summary": "x", "changes": [{ "all": true, "eave_height": 5 }] }),
    );
    let mut pitch = |more: Value| {
        let base = json!({ "id": id, "edge": 0, "tool": "triangle", "width": 5 });
        s.call_tool("roof_helper", &with(&base, more))
            .map(|r| r["triangle"]["pitch_deg"].as_f64().unwrap())
    };
    let near = |a: Result<f64, String>, b: f64| assert!((a.unwrap() - b).abs() < 0.01);
    near(pitch(json!({ "rafter": 6.527 })), 32.58);
    near(
        pitch(json!({ "rafter": 6.527, "width_includes_overhang": true })),
        40.0,
    );
    near(
        pitch(json!({ "ridge": 9 })),
        (4.0_f64 / 5.5).atan().to_degrees(),
    );
    let e = pitch(json!({ "ridge": 5 })).unwrap_err();
    assert!(
        e.contains("height above ±0.00") && e.contains("eave at 5 m"),
        "{e}"
    );
    assert!(e.contains("overhang of 0.5 m"), "{e}");
    let schema = schema_of("roof_helper");
    let props = schema["properties"].as_object().unwrap();
    for (name, says) in [
        ("ridge", "above ±0.00"),
        ("rafter", "the overhang is always in it"),
        ("width", "from the wall line"),
    ] {
        let d = text(&props[name], "description");
        assert!(d.contains(says), "{name}: {d}");
    }
    for (name, p) in props.iter().filter(|(k, _)| k.as_str() != "id") {
        assert!(
            !text(p, "description").is_empty(),
            "{name} has no description"
        );
    }
}

/// OBJ-12: a missing `value` is not taken for 0.
#[test]
fn a_round_roof_without_its_value_names_the_missing_argument() {
    let mut s = server();
    let id = job(&mut s);
    for mode in ["radius", "ridge", "length"] {
        let args = json!({ "id": id, "edge": 0, "tool": "round_roof", "mode": mode, "apply": true, "summary": "x" });
        let before = s.store.load(&id).unwrap();
        assert_eq!(err(&mut s, "roof_helper", args), "missing argument `value`");
        assert_eq!(s.store.load(&id).unwrap(), before);
    }
}

/// A settings file of its own; the caller holds `SETTINGS_FILE`.
fn sandbox(tag: &str) -> PathBuf {
    let base = temp(tag);
    unsafe { std::env::set_var("TECTORA_CONFIG_DIR", base.join("cfg")) };
    let lib = base.join("lib").to_string_lossy().to_string();
    Settings::update(|s| s.patched(&json!({ "projects_dir": lib }))).unwrap();
    base
}

/// ERR-14 / RES-20: shown only where the app can show it.
#[test]
fn show_project_says_when_the_app_cannot_show_the_job() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = sandbox("show");
    let mut s = Server::from_settings();
    let id = job(&mut s);
    let r = ok(&mut s, "show_project", json!({ "id": id }));
    assert_eq!(r, json!({ "id": id, "shown": true }));
    // The status file cannot be written.
    let live = s.store.dir.join(".activity").join("live.json");
    std::fs::remove_file(&live).unwrap();
    std::fs::create_dir(&live).unwrap();
    let r = ok(&mut s, "show_project", json!({ "id": id }));
    assert_eq!(r["shown"], false);
    assert!(text(&r, "note").contains("could not be told"), "{r}");
    // Another folder than the app's.
    let mut s = Server::new(Store::new(base.join("other")).unwrap());
    let id = job(&mut s);
    let r = ok(&mut s, "show_project", json!({ "id": id }));
    assert_eq!(r["shown"], false);
    assert!(
        text(&r, "note").contains("not the one of the Tectora app"),
        "{r}"
    );
    let _ = std::fs::remove_dir_all(base);
}

/// ERR-25: a settings call that changes nothing says so and tells the app
/// nothing.
#[test]
fn settings_that_do_not_change_are_told_and_not_published() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = sandbox("same");
    let mut s = Server::from_settings();
    let theme = json!({ "theme": "dark", "summary": "Dark" });
    let r = ok(&mut s, "update_settings", theme.clone());
    assert!(text(&r, "note").starts_with("Applied."), "{r}");
    assert_eq!(s.store.live().unwrap().kind.as_deref(), Some("settings"));
    ok(&mut s, "list_projects", json!({}));
    for args in [
        theme,
        json!({ "summary": "Nothing" }),
        json!({ "theme": null, "follow_ai": null, "roof_defaults": null, "summary": "x" }),
    ] {
        let r = ok(&mut s, "update_settings", args);
        assert!(text(&r, "note").starts_with("Nothing changed: "), "{r}");
        assert_eq!(s.store.live().unwrap().kind.as_deref(), Some("browsing"));
    }
    assert_eq!(Settings::load().ai_changes.len(), 1);
    let _ = std::fs::remove_dir_all(base);
}

/// SES-13: every folder request that is replaced, stays or cannot take
/// effect is told.
#[test]
fn a_folder_request_that_is_replaced_or_has_no_effect_is_told() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = sandbox("folders");
    let mut s = Server::from_settings();
    let path = |n: &str| base.join(n).to_string_lossy().to_string();
    let both =
        json!({ "projects_dir": path("jobs2"), "drawings_dir": path("inbox2"), "summary": "x" });
    let note = |r: &Value| text(r, "note").to_string();
    let n = note(&ok(&mut s, "update_settings", both));
    assert!(
        n.contains("waits for the user") && !n.contains("replaced"),
        "{n}"
    );
    let n = note(&ok(
        &mut s,
        "update_settings",
        json!({ "projects_dir": path("jobs2"), "summary": "x" }),
    ));
    assert!(n.contains("replaced the earlier one"), "{n}");
    assert!(
        n.contains(&format!(
            "`drawings_dir` {} is no longer asked for",
            path("inbox2")
        )),
        "{n}"
    );
    // Null on a folder that is at its default, beside a change that applies.
    let r = ok(
        &mut s,
        "update_settings",
        json!({ "drawings_dir": null, "theme": "dark", "summary": "x" }),
    );
    let n = note(&r);
    assert!(n.contains("Applied."), "{n}");
    assert!(n.contains("`drawings_dir` already is"), "{n}");
    assert!(
        n.contains("still waits for the user") && n.contains(&path("jobs2")),
        "{n}"
    );
    assert!(r["settings"]["folder_request"].is_object(), "{r}");
    let _ = std::fs::remove_dir_all(base);
}
