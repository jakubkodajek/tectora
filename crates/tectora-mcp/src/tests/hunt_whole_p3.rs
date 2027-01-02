//! Regression tests of the hunt 2026-12-31-whole-mcp, package P3: the tools
//! of the objects on the roof (`tools/objects.rs`).

use serde_json::{Value, json};
use tectora_core::Project;
use tectora_core::edit::dormers::{DORMER_KINDS, check_params, default_params};
use tectora_core::edit::transform::ItemKind;
use tectora_core::geom::Point2;

use super::session::server;
use crate::Server;
use crate::tools::objects::dormer_args_not_used;
use crate::tools::tools;

/// The 12 x 8 m gable house, 40 degrees, eave 3 m, overhang 0.5 m.
fn house(s: &mut Server) -> String {
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "House", "type": "gable", "length": 12, "width": 8, "pitch_deg": 40,
                "eave_height": 3, "overhang": 0.5, "summary": "start" }),
        )
        .unwrap();
    r["id"].as_str().unwrap().to_string()
}

fn call(s: &mut Server, id: &str, tool: &str, args: &Value) -> Result<Value, String> {
    let mut args = args.clone();
    args["id"] = json!(id);
    args["summary"] = json!("x");
    s.call_tool(tool, &args)
}

fn ok(s: &mut Server, id: &str, tool: &str, args: &Value) -> Value {
    call(s, id, tool, args).unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
}

fn job(s: &Server, id: &str) -> Project {
    s.store.load(id).unwrap()
}

/// The refusal of `args`, with nothing saved and no word of a reader's own.
fn refused(s: &mut Server, id: &str, tool: &str, args: &Value) -> String {
    let (before, log) = (job(s, id), s.store.activity(id).unwrap().len());
    let e = match call(s, id, tool, args) {
        Ok(r) => panic!("{tool} took {args}: {r}"),
        Err(e) => e,
    };
    assert_eq!(job(s, id), before, "{tool} saved {args}");
    assert_eq!(s.store.activity(id).unwrap().len(), log, "{tool} {args}");
    for word in ["usize", "u32", "f64", "invalid", "RoofOpening", "Chimney "] {
        assert!(!e.contains(word), "`{word}` in: {e}");
    }
    assert!(e.len() < 500, "too long: {e}");
    e
}

fn with(base: &Value, more: &Value) -> Value {
    let mut a = base.clone();
    (a.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
    a
}

fn schema_of(tool: &str) -> Value {
    let all = tools();
    let t = all.as_array().unwrap().iter().find(|t| t["name"] == tool);
    t.unwrap()["inputSchema"].clone()
}

fn description(tool: &str) -> String {
    let all = tools();
    let t = all.as_array().unwrap().iter().find(|t| t["name"] == tool);
    t.unwrap()["description"].as_str().unwrap().to_string()
}

fn unused_of(r: &Value) -> Vec<String> {
    (r["not_used"].as_array().into_iter().flatten())
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

/// PAR-010 for one kind of one tool. Every argument of the schema is sent
/// alone beside `base`, on the job as it was: one of `unused` is named in
/// `not_used` and leaves the job as the call without it does; any other one
/// changes what is saved, or is refused, and is not named.
fn walk(s: &mut Server, id: &str, tool: &str, base: &Value, args: &Value, unused: &[&str]) {
    let start = job(s, id);
    let run = |s: &mut Server, a: &Value| {
        s.store.save(Some(id.to_string()), &start).unwrap();
        let r = call(s, id, tool, a);
        let after = job(s, id);
        s.store.save(Some(id.to_string()), &start).unwrap();
        (r, after)
    };
    let (r, plain) = run(s, base);
    let r = r.unwrap_or_else(|e| panic!("{tool} {base}: {e}"));
    assert_eq!(unused_of(&r), Vec::<String>::new(), "{tool} {base}");
    let sent = args.as_object().unwrap();
    for name in schema_of(tool)["properties"].as_object().unwrap().keys() {
        if ["id", "summary"].contains(&name.as_str()) {
            continue;
        }
        let Some(v) = sent.get(name) else {
            assert!(base.get(name).is_some(), "{tool}: `{name}` is not tried");
            continue;
        };
        let a = with(base, &json!({ name: v }));
        let (r, after) = run(s, &a);
        if unused.contains(&name.as_str()) {
            let r = r.unwrap_or_else(|e| panic!("{tool} {a}: {e}"));
            assert_eq!(unused_of(&r), [name.as_str()], "{tool} {a}");
            let note = r["note"].as_str().or(r["saved"]["note"].as_str()).unwrap();
            assert!(note.contains(&format!("`{name}` is not used by")), "{note}");
            assert_eq!(after, plain, "{tool} {a}");
        } else {
            match r {
                Ok(r) => {
                    assert_eq!(unused_of(&r), Vec::<String>::new(), "{tool} {a}");
                    assert_ne!(after, plain, "{tool} {a}: dropped without a word");
                }
                Err(_) => assert_eq!(after, start, "{tool} {a}"),
            }
        }
    }
}

const PITCHES: [&str; 3] = ["pitch_deg", "front_pitch_deg", "half_hip_pitch_deg"];

/// The table of the tool is the one the core judges a dormer's pitches by.
#[test]
fn the_pitches_a_dormer_kind_uses_are_those_the_core_judges() {
    for kind in DORMER_KINDS {
        for name in PITCHES {
            let mut p = default_params(kind, Point2::new(0.0, 0.0), 0.0, 5.0);
            match name {
                "pitch_deg" => p.pitch_deg = 1.0,
                "front_pitch_deg" => p.front_pitch_deg = 1.0,
                _ => p.half_hip_pitch_deg = 1.0,
            }
            let judged = check_params(&p, None)
                .is_err_and(|(code, why)| code == "dormer_pitch" && why.starts_with(name));
            let unused = dormer_args_not_used(kind).contains(&name);
            assert_eq!(judged, !unused, "{kind:?} {name}");
        }
    }
}

/// OBJ-02, DORM-03, ERR-06: `add_dormer` and `update_dormer`, every kind.
#[test]
fn every_dormer_argument_is_read_or_named() {
    let mut s = server();
    let id = house(&mut s);
    let args = json!({
        "start": [4.2, 1.1], "width": 1.5, "angle_deg": 5, "eave_height": 4.6, "wall_height": 0.4,
        "depth": 1.7, "ridge_length": 1.9, "pitch_deg": 40, "front_pitch_deg": 12, "overhang": 0.2,
        "front_overhang": 0.2, "side_overhang": 0.2, "back_width": 0.8, "half_hip_height": 0.3,
        "half_hip_pitch_deg": 50, "segments": 4, "material": 2
    });
    for kind in DORMER_KINDS {
        let unused = dormer_args_not_used(kind);
        let mut args = args.clone();
        args["kind"] = json!(if json!(kind) == "hip" { "shed" } else { "hip" });
        let mut add = args.clone();
        add.as_object_mut().unwrap().remove("kind");
        add.as_object_mut().unwrap().remove("start");
        let base = json!({ "kind": kind, "start": [4, 1], "width": 2 });
        let start = job(&s, &id);
        walk(&mut s, &id, "add_dormer", &base, &add, unused);
        ok(&mut s, &id, "add_dormer", &base);
        // `update_dormer` without a change is an answer of its own.
        let base = json!({ "index": 0 });
        walk(&mut s, &id, "update_dormer", &base, &args, unused);
        s.store.save(Some(id.clone()), &start).unwrap();
    }
}

/// OBJ-02: the answer of a call that could only have changed something by an
/// argument the kind does not use is true, and a value it does use is saved.
#[test]
fn a_dormer_argument_of_another_kind_is_not_told_as_already_set() {
    let mut s = server();
    let id = house(&mut s);
    ok(
        &mut s,
        &id,
        "add_dormer",
        &json!({ "kind": "gable", "start": [4, 1], "width": 2 }),
    );
    let r = ok(
        &mut s,
        &id,
        "update_dormer",
        &json!({ "index": 0, "half_hip_pitch_deg": 20 }),
    );
    assert_eq!(r["saved"], false);
    let note = r["note"].as_str().unwrap();
    assert!(
        note.starts_with("Nothing changed: `half_hip_pitch_deg` is not used by a gable dormer"),
        "{note}"
    );
    assert!(!note.contains("already has these values"), "{note}");
    ok(
        &mut s,
        &id,
        "update_dormer",
        &json!({ "index": 0, "kind": "shed" }),
    );
    let both = json!({ "index": 0, "pitch_deg": 5, "width": 2.2 });
    let r = ok(&mut s, &id, "update_dormer", &both);
    assert_eq!((&r["saved"], unused_of(&r).len()), (&json!(true), 1));
    assert_eq!(r["dormer"]["width"], 2.2);
    // All three overhangs: the one for both is not used beside its two parts.
    let three = json!({ "index": 0, "overhang": 0.5, "front_overhang": 0.1, "side_overhang": 0.2 });
    let r = ok(&mut s, &id, "update_dormer", &three);
    assert_eq!(unused_of(&r), ["overhang"], "{r}");
    assert_eq!(
        (&r["dormer"]["overhang"], &r["dormer"]["side_overhang"]),
        (&json!(0.1), &json!(0.2))
    );
}

/// OBJ-02, ERR-06: `set_tower`, every shape, added and changed.
#[test]
fn every_tower_argument_is_read_or_named() {
    let mut s = server();
    let id = house(&mut s);
    let args = json!({
        "preset": "onion", "label": "A", "center": [6.2, 4], "width": 2.4, "depth": 1.5, "sides": 6,
        "corner_radius": 0.1, "rotation_deg": 20, "base_height": 9, "overhang": 0.2,
        "tiers": [{ "rise": 1.7, "top_width": 0 }], "index": 0
    });
    for (shape, unused) in [
        ("rectangle", &["sides"][..]),
        ("polygon", &["depth"]),
        ("circle", &["depth", "sides", "corner_radius"]),
    ] {
        let base = json!({ "center": [6, 4], "width": 2, "base_height": 8, "shape": shape });
        let mut add = args.clone();
        for k in ["center", "width", "base_height"] {
            add.as_object_mut().unwrap().remove(k);
        }
        let start = job(&s, &id);
        walk(&mut s, &id, "set_tower", &base, &add, unused);
        ok(&mut s, &id, "set_tower", &base);
        let mut change = args.clone();
        change["shape"] = json!(if shape == "circle" {
            "rectangle"
        } else {
            "circle"
        });
        change.as_object_mut().unwrap().remove("index");
        walk(
            &mut s,
            &id,
            "set_tower",
            &json!({ "index": 0 }),
            &change,
            unused,
        );
        s.store.save(Some(id.clone()), &start).unwrap();
    }
}

/// OBJ-02: a number of sides a square tower does not use is not stored, where
/// it made a later `shape: polygon` a refusal.
#[test]
fn sides_of_a_square_tower_are_not_kept_for_a_later_polygon() {
    let mut s = server();
    let id = house(&mut s);
    let r = ok(
        &mut s,
        &id,
        "set_tower",
        &json!({ "center": [6, 4], "width": 2, "base_height": 8, "sides": 65 }),
    );
    assert_eq!(unused_of(&r), ["sides"], "{r}");
    let said = r["saved"]["note"].as_str().unwrap();
    assert!(
        said.contains("`sides` is not used by a square or rectangular tower"),
        "{said}"
    );
    ok(
        &mut s,
        &id,
        "set_tower",
        &json!({ "index": 0, "shape": "polygon" }),
    );
    assert_eq!(job(&s, &id).towers[0].sides, 8);
}

/// CUT-05: a window's `depth` is named by `add_object`; `update_opening`
/// refuses it, as editor_tools.rs asserts ("up the slope").
#[test]
fn every_argument_of_a_placed_object_is_read_or_named() {
    let mut s = server();
    let id = house(&mut s);
    let args = json!({ "width": 0.5, "depth": 0.5, "height": 1, "rotation_deg": 10 });
    for (kind, unused) in [
        ("chimney", &[][..]),
        ("roof_opening", &[]),
        ("window", &["depth"]),
    ] {
        let mut args = args.clone();
        if kind == "chimney" {
            args["height"] = json!(7);
        }
        let base = json!({ "kind": kind, "x": 4, "y": 1.5 });
        let start = job(&s, &id);
        walk(&mut s, &id, "add_object", &base, &args, unused);
        ok(&mut s, &id, "add_object", &base);
        let more = with(&args, &json!({ "x": 4.2, "y": 1.6 }));
        let one = json!({ "kind": kind, "index": 0 });
        walk(&mut s, &id, "update_opening", &one, &more, &[]);
        let far = json!({ "from_eave": 0.9, "from_left": 2, "from_right": 2 });
        let near = json!({ "kind": kind, "index": 0, "from_eave": 1.1 });
        let mut side = far.clone();
        side.as_object_mut().unwrap().remove("from_eave");
        walk(&mut s, &id, "place_item", &near, &side, &[]);
        s.store.save(Some(id.clone()), &start).unwrap();
    }
    let r = ok(
        &mut s,
        &id,
        "add_object",
        &json!({ "kind": "window", "x": 4, "y": 1.5, "depth": -7 }),
    );
    assert_eq!(unused_of(&r), ["depth"], "{r}");
}

/// ERR-06: `transform_items`, every operation.
#[test]
fn every_transform_argument_is_read_or_named() {
    let mut s = server();
    let id = house(&mut s);
    ok(
        &mut s,
        &id,
        "add_object",
        &json!({ "kind": "chimney", "x": 4, "y": 1.5, "rotation_deg": 10 }),
    );
    let item = json!([{ "kind": "chimney", "index": 0 }]);
    let args = json!({ "dx": 1, "dy": 0.5, "deg": 30, "centre": [5, 1.5], "copies": 1, "follow_roof": false });
    let but = |keys: &[&str]| {
        let mut a = args.clone();
        for k in keys {
            a.as_object_mut().unwrap().remove(*k);
        }
        a
    };
    for (base, keys, unused) in [
        (
            json!({ "items": item, "op": "move", "dx": 0.7, "dy": 0.7 }),
            &["dx", "dy"][..],
            &["deg", "centre"][..],
        ),
        (
            json!({ "items": item, "op": "rotate", "deg": 20, "centre": [4.5, 1.5] }),
            &["deg", "centre"],
            &["dx", "dy", "follow_roof"],
        ),
        (
            json!({ "items": item, "op": "align" }),
            &[],
            &["dx", "dy", "deg", "centre", "copies", "follow_roof"],
        ),
    ] {
        let args = with(&but(keys), &json!({}));
        // A copy lands on the original unless it moves far enough.
        let base = if base["op"] == "move" {
            with(&base, &json!({ "dx": 1.5 }))
        } else {
            base
        };
        walk(&mut s, &id, "transform_items", &base, &args, unused);
    }
}

/// `set_openings` and `set_manual`: every field of an item is read, or the
/// call is refused.
#[test]
fn every_field_of_a_listed_object_is_read() {
    let mut s = server();
    let id = house(&mut s);
    let rect = json!({ "x": 4, "y": 1.5, "width": 0.6, "depth": 0.6, "height": 7 });
    let corners = json!([[7, 1], [8, 1], [8, 2], [7, 2]]);
    for (tool, list, base, args) in [
        (
            "set_openings",
            "chimneys",
            &rect,
            json!({ "rotation_deg": 10, "corners": corners }),
        ),
        (
            "set_openings",
            "chimneys",
            &json!({ "corners": corners }),
            json!({ "height": 6, "x": 1, "y": 1, "width": 1, "depth": 1, "rotation_deg": 0 }),
        ),
        (
            "set_openings",
            "windows",
            &json!({ "x": 4, "y": 1, "width": 0.8, "height": 1 }),
            json!({ "x": 5, "y": 1.2, "width": 0.9, "height": 1.1 }),
        ),
        (
            "set_openings",
            "roof_openings",
            &json!({ "corners": corners }),
            json!({ "corners": [[4, 1], [5, 1], [5, 2]] }),
        ),
        (
            "set_manual",
            "lines",
            &json!({ "a": [20, 0], "b": [22, 0] }),
            json!({ "a": [19, 0], "b": [24, 0], "code": "T", "length": 3, "label": "l", "material": 2 }),
        ),
        (
            "set_manual",
            "faces",
            &json!({ "points": [[20, 0], [22, 0], [22, 2]] }),
            json!({ "points": [[20, 0], [23, 0], [23, 2]], "pitch_deg": 20, "label": "l", "material": 2 }),
        ),
    ] {
        let start = job(&s, &id);
        ok(&mut s, &id, tool, &json!({ list: [base] }));
        let plain = job(&s, &id);
        let props = schema_of(tool)["properties"][list]["items"]["properties"].clone();
        for name in props.as_object().unwrap().keys() {
            let Some(v) = args.get(name) else {
                assert!(base.get(name).is_some(), "{list}: `{name}` is not tried");
                continue;
            };
            s.store.save(Some(id.clone()), &start).unwrap();
            let item = with(base, &json!({ name: v }));
            match call(&mut s, &id, tool, &json!({ list: [item] })) {
                Ok(_) => assert_ne!(job(&s, &id), plain, "{list} {item}: dropped"),
                Err(e) => {
                    assert!(e.contains(&format!("{list}[0]")), "{e}");
                    assert_eq!(job(&s, &id), start);
                }
            }
        }
        s.store.save(Some(id.clone()), &start).unwrap();
    }
}

/// DORM-08: null is left out: a pointed dormer's eave lies on the roof, and
/// null is no second way to set a value.
#[test]
fn null_for_a_dormer_argument_is_left_out() {
    let mut s = server();
    let id = house(&mut s);
    let start = job(&s, &id);
    for (base, null) in [
        (json!({ "kind": "pointed" }), json!({ "eave_height": null })),
        (
            json!({ "kind": "gable", "wall_height": 0.8 }),
            json!({ "eave_height": null }),
        ),
        (
            json!({ "kind": "trapezoid", "back_width": 0.8, "wall_height": 0.8 }),
            json!({ "pitch_deg": null }),
        ),
        (
            json!({ "kind": "shed" }),
            json!({ "front_pitch_deg": null, "angle_deg": null, "pitch_deg": null }),
        ),
        (
            json!({ "kind": "half_hip" }),
            json!({ "half_hip_height": null, "segments": null, "overhang": null }),
        ),
    ] {
        let base = with(&base, &json!({ "start": [4, 1], "width": 2 }));
        let mut made = Vec::new();
        for args in [base.clone(), with(&base, &null)] {
            let r = ok(&mut s, &id, "add_dormer", &args);
            assert!(r.get("not_used").is_none(), "{args}: {r}");
            made.push((job(&s, &id).dormers, r["dormer"].clone()));
            s.store.save(Some(id.clone()), &start).unwrap();
        }
        assert_eq!(made[0], made[1], "{base} {null}");
        if base["kind"] == "pointed" {
            assert_eq!(made[1].1["section"]["wall_height"], 0.0);
        }
    }
    let mut p = start.clone();
    ok(
        &mut s,
        &id,
        "add_dormer",
        &json!({ "kind": "gable", "start": [4, 1] }),
    );
    p.dormers = job(&s, &id).dormers;
    // A dormer of no standard kind needs a `kind`; null gives none.
    p.dormers[0].edges[1].pitch_deg = 90.0;
    p.dormers[0].edges[0].pitch_deg = 30.0;
    s.store.save(Some(id.clone()), &p).unwrap();
    let e = refused(
        &mut s,
        &id,
        "update_dormer",
        &json!({ "index": 0, "kind": null, "width": 2 }),
    );
    assert!(e.contains("not one of the standard kinds"), "{e}");
}

/// ERR-09: null for every optional argument of the other object tools.
#[test]
fn null_for_an_object_argument_is_left_out() {
    let mut s = server();
    let id = house(&mut s);
    let start = job(&s, &id);
    ok(
        &mut s,
        &id,
        "set_openings",
        &json!({ "windows": null, "roof_openings": null, "chimneys": [
            { "corners": null, "x": 4, "y": 1.5, "width": 0.6, "depth": 0.6, "rotation_deg": null, "height": 7 },
            { "corners": [[7, 1], [8, 1], [8, 2], [7, 2]], "x": null, "y": null, "width": null, "depth": null, "height": null }] }),
    );
    assert_eq!(job(&s, &id).chimneys.len(), 2);
    ok(
        &mut s,
        &id,
        "set_tower",
        &json!({ "center": [6, 4], "width": 2, "depth": 1.5, "base_height": 8, "index": null, "preset": null,
            "sides": null, "tiers": [{ "rise": 2, "top_width": 0, "bulge": null, "material": null, "pitch_deg": null }] }),
    );
    // Left out, not cleared: the tower keeps its depth.
    ok(
        &mut s,
        &id,
        "set_tower",
        &json!({ "index": 0, "depth": null, "label": "A", "tiers": null }),
    );
    assert_eq!(job(&s, &id).towers[0].depth, Some(1.5));
    s.store.save(Some(id.clone()), &start).unwrap();
    for args in [
        json!({ "kind": "window", "x": 4, "y": 1.5, "depth": null, "rotation_deg": null, "width": null, "height": null }),
        json!({ "kind": "roof_opening", "x": 7, "y": 1.5, "height": null, "rotation_deg": null }),
    ] {
        let r = ok(&mut s, &id, "add_object", &args);
        assert!(r.get("not_used").is_none(), "{r}");
    }
    let item = json!([{ "kind": "window", "index": 0 }]);
    let r = ok(
        &mut s,
        &id,
        "transform_items",
        &json!({ "items": item, "op": "move", "dx": 0.5, "dy": null, "deg": null, "centre": null, "copies": null, "follow_roof": null }),
    );
    assert!(r.get("not_used").is_none(), "{r}");
    ok(
        &mut s,
        &id,
        "set_manual",
        &json!({ "faces": null, "lines": [{ "a": [20, 0], "b": [22, 0], "code": "T", "length": null, "label": null, "material": null }] }),
    );
}

/// ERR-08: 1.0 is 1 in every tool, and a negative index is told in words.
#[test]
fn whole_numbers_of_the_object_tools_are_read_and_refused_in_words() {
    let mut s = server();
    let id = house(&mut s);
    ok(
        &mut s,
        &id,
        "add_dormer",
        &json!({ "kind": "round", "start": [8, 1], "segments": 4.0, "material": 2.0 }),
    );
    ok(
        &mut s,
        &id,
        "add_object",
        &json!({ "kind": "chimney", "x": 3, "y": 1.5 }),
    );
    ok(
        &mut s,
        &id,
        "set_manual",
        &json!({ "faces": [{ "points": [[20, 0], [24, 0], [24, 4], [20, 4]], "material": 2.0 }] }),
    );
    ok(
        &mut s,
        &id,
        "set_tower",
        &json!({ "center": [30, 30], "width": 2, "base_height": 8, "shape": "polygon", "sides": 6.0 }),
    );
    let chimney = |i: Value| json!({ "kind": "chimney", "index": i });
    for (tool, args) in [
        ("update_dormer", json!({ "index": 0.0, "width": 1.8 })),
        (
            "update_opening",
            with(&chimney(json!(0.0)), &json!({ "width": 0.5 })),
        ),
        (
            "place_item",
            with(&chimney(json!(0.0)), &json!({ "from_eave": 1.5 })),
        ),
        (
            "transform_items",
            json!({ "items": [chimney(json!(0.0))], "op": "move", "dx": 1.2, "copies": 1.0 }),
        ),
        ("delete_items", json!({ "items": [chimney(json!(1.0))] })),
        ("set_tower", json!({ "index": 0.0, "width": 2.2 })),
        ("face_to_part", json!({ "index": 0.0 })),
    ] {
        ok(&mut s, &id, tool, &args);
    }
    for (tool, args, says) in [
        (
            "update_dormer",
            json!({ "index": -3, "width": 1.8 }),
            "`index` must be a dormer index from 0, not -3",
        ),
        (
            "update_opening",
            with(&chimney(json!(-3)), &json!({ "width": 1 })),
            "`index` must be an object index from 0, not -3",
        ),
        (
            "place_item",
            with(&chimney(json!(-3)), &json!({ "from_eave": 1 })),
            "`index` must be an object index from 0, not -3",
        ),
        (
            "transform_items",
            json!({ "items": [chimney(json!(0)), chimney(json!(-3))], "op": "move", "dx": 1 }),
            "`items[1]`: `index` must be an object index from 0, not -3",
        ),
        (
            "delete_items",
            json!({ "items": [chimney(json!(0)), chimney(json!(-3))] }),
            "`items[1]`: `index` must be an object index from 0, not -3",
        ),
        (
            "face_to_part",
            json!({ "index": -3 }),
            "`index` must be a hand-drawn face's index from 0, not -3",
        ),
        (
            "transform_items",
            json!({ "items": [chimney(json!(0))], "op": "move", "dx": 1, "copies": -1 }),
            "`copies` must be a whole number from 0, not -1",
        ),
        (
            "update_dormer",
            json!({ "index": 0, "segments": -1 }),
            "`segments` must be a whole number from 0, not -1",
        ),
    ] {
        let e = refused(&mut s, &id, tool, &args);
        assert!(e.contains(says), "{tool} {args}: {e}");
    }
}

/// ERR-17, CUT-07, OBJ-13: a bad item of a list is named by its place, its
/// kind in plain words and its number with the bound.
#[test]
fn a_bad_object_of_a_list_is_named_by_its_place() {
    let mut s = server();
    let id = house(&mut s);
    ok(
        &mut s,
        &id,
        "add_object",
        &json!({ "kind": "roof_opening", "x": 8, "y": 1.5 }),
    );
    let good = json!({ "x": 4, "y": 1.5, "width": 0.6, "depth": 0.6, "height": 7 });
    let hole = json!({ "corners": [[5, 1], [6, 1], [6, 2]] });
    let line = json!({ "a": [20, 0], "b": [22, 0], "code": "T" });
    let face = json!({ "points": [[20, 0], [22, 0], [22, 2]] });
    let long = "x".repeat(201);
    let opening = |i: i32| json!({ "kind": "roof_opening", "index": i });
    for (tool, args, says) in [
        (
            "set_openings",
            json!({ "chimneys": [good, { "corners": [[7, 1], [8, 1]] }] }),
            "`chimneys[1]`: a chimney needs at least 3 corners",
        ),
        (
            "set_openings",
            json!({ "chimneys": [good, {}] }),
            "`chimneys[1]`: a chimney needs `corners` or `x`",
        ),
        (
            "set_openings",
            json!({ "roof_openings": [hole, {}] }),
            "`roof_openings[1]`: missing argument `corners`",
        ),
        (
            "set_openings",
            json!({ "roof_openings": [hole, { "corners": [[7, 1]] }] }),
            "`roof_openings[1]`: a roof opening needs at least 3 corners",
        ),
        (
            "set_openings",
            json!({ "windows": [{ "x": 4, "y": 1, "width": 1, "height": 1 }, { "x": 4, "y": 1, "width": 1 }] }),
            "`windows[1]`: missing argument `height`",
        ),
        (
            "set_openings",
            json!({ "chimneys": [with(&good, &json!({ "depth": 1e307 }))] }),
            "`chimneys[0]`: `depth` is out of range",
        ),
        (
            "set_openings",
            json!({ "chimneys": [with(&good, &json!({ "depth": 1e8 }))] }),
            "`chimneys[0]`: `depth` is out of range: 100000000 (from 0.05 to 100000 m",
        ),
        (
            "add_object",
            json!({ "kind": "chimney", "x": 4, "y": 1, "depth": 1e8 }),
            "`depth` is out of range",
        ),
        (
            "transform_items",
            json!({ "items": [opening(0), opening(0)], "op": "move", "dx": 1 }),
            "`items[1]`: roof_opening 0 is listed twice",
        ),
        (
            "transform_items",
            json!({ "items": [opening(0), opening(5)], "op": "align" }),
            "`items[1]`: roof_opening 5 does not exist",
        ),
        (
            "transform_items",
            json!({ "items": [opening(0), { "kind": "chimney" }], "op": "rotate", "deg": 5 }),
            "`items[1]`: missing argument `index`",
        ),
        (
            "delete_items",
            json!({ "items": [opening(0), opening(5)] }),
            "`items[1]`: roof_opening 5 does not exist",
        ),
        (
            "set_manual",
            json!({ "lines": [line, with(&line, &json!({ "label": long }))] }),
            "line 1: line label is too long (at most 200 characters)",
        ),
        (
            "set_manual",
            json!({ "faces": [face, with(&face, &json!({ "label": long }))] }),
            "face 1: face label is too long (at most 200 characters)",
        ),
        (
            "set_manual",
            json!({ "faces": [face, {}] }),
            "face 1: missing argument `points`",
        ),
        (
            "set_manual",
            json!({ "faces": [face, { "points": [[0, 0], [1, 1]] }] }),
            "face 1: a face needs at least 3 corners",
        ),
    ] {
        let e = refused(&mut s, &id, tool, &args);
        assert!(e.contains(says), "{tool} {args}: {e}");
    }
}

/// CUT-07: an absurd window side is refused with the bound, not with an area
/// of hundreds of digits.
#[test]
fn an_absurd_window_is_refused_with_the_bound() {
    let mut s = server();
    let id = house(&mut s);
    for w in [json!(1e300), json!(1e8), json!(100.5)] {
        let one = json!({ "x": 4, "y": 1, "width": w, "height": 1 });
        let add = with(&one, &json!({ "kind": "window" }));
        for (tool, args) in [
            ("set_openings", json!({ "windows": [one] })),
            ("add_object", add),
        ] {
            let e = refused(&mut s, &id, tool, &args);
            assert!(
                e.contains("out of range") || e.contains("between 0.05 and 100 m"),
                "{tool}: {e}"
            );
            assert!(e.len() < 250, "{e}");
        }
    }
    // One an older job holds is sent back with the others (INP-002).
    let mut p = job(&s, &id);
    p.windows.push(tectora_core::RoofWindow {
        x: 60.0,
        y: 60.0,
        width: 150.0,
        height: 1.0,
    });
    s.store.save(Some(id.clone()), &p).unwrap();
    ok(
        &mut s,
        &id,
        "set_openings",
        &json!({ "windows": [{ "x": 60, "y": 60, "width": 150, "height": 1 }, { "x": 4, "y": 1, "width": 1, "height": 1 }] }),
    );
}

/// OBJ-11: the count is judged before a roof is calculated for it.
#[test]
fn too_many_objects_are_refused_for_their_number() {
    let mut s = server();
    let id = house(&mut s);
    let one = json!({ "x": 4, "y": 1.5, "width": 0.6, "depth": 0.6 });
    let e = refused(
        &mut s,
        &id,
        "set_openings",
        &json!({ "chimneys": vec![one; 1500] }),
    );
    assert_eq!(e, "too many chimneys: 1500 (at most 500)");
    let hole = json!({ "corners": [[5, 1], [6, 1], [6, 2]] });
    let window = json!({ "x": 4, "y": 1, "width": 1, "height": 1 });
    let line = json!({ "a": [20, 0], "b": [22, 0] });
    for (tool, list, item, what) in [
        ("set_openings", "roof_openings", hole, "roof openings"),
        ("set_openings", "windows", window, "roof windows"),
        ("set_manual", "lines", line, "hand-drawn lines"),
        (
            "set_manual",
            "faces",
            json!({ "points": [[20, 0], [22, 0], [22, 2]] }),
            "hand-drawn faces",
        ),
    ] {
        let e = refused(&mut s, &id, tool, &json!({ list: vec![item; 501] }));
        assert_eq!(e, format!("too many {what}: 501 (at most 500)"));
    }
    let mut p = job(&s, &id);
    let made = tectora_core::edit::probe::chimney_from_rect(4.0, 1.5, 0.6, 0.6, 0.0, 7.0);
    p.chimneys = vec![made; 500];
    s.store.save(Some(id.clone()), &p).unwrap();
    let e = refused(
        &mut s,
        &id,
        "add_object",
        &json!({ "kind": "chimney", "x": 8, "y": 1.5 }),
    );
    assert_eq!(e, "too many chimneys: 501 (at most 500)");
}

/// OBJ-08: every refusal about a tier names it as the call does.
#[test]
fn a_refused_tier_is_named_as_the_argument_does() {
    let mut s = server();
    let id = house(&mut s);
    let good = json!({ "rise": 1, "top_width": 2 });
    let at = |bad: Value| json!([good, good, bad]);
    let base = json!({ "center": [6, 4], "width": 2, "base_height": 8 });
    let cases = [
        (json!({ "rise": 3 }), "missing argument `top_width`", ""),
        (
            json!({ "top_width": 0 }),
            "missing `rise` or `pitch_deg`",
            "",
        ),
        (
            json!({ "top_width": 0, "rise": 1, "pitch_deg": 40 }),
            "not both",
            "",
        ),
        (
            json!({ "top_width": 0, "pitch_deg": 120 }),
            "a pitch sets the rise",
            "(tower_tier_pitch)",
        ),
        (
            json!({ "top_width": 0, "rise": 1, "material": 0 }),
            "material number from 1",
            "",
        ),
        (
            json!({ "top_width": 0, "rise": 1, "bulge": 5 }),
            "it takes a curve of at most",
            "(tower_bulge)",
        ),
        (
            json!({ "top_width": 0, "rise": 101 }),
            "a tier rises 0 to 100 m",
            "(tower_tier_size)",
        ),
        (
            json!({ "top_width": 60, "rise": 1 }),
            "at most 20 m out",
            "(tower_tier_size)",
        ),
        (
            json!({ "top_width": 0, "rise": 0, "bulge": 0.1 }),
            "a flat tier cannot be curved",
            "(tower_flat_bulge)",
        ),
        (
            json!({ "top_width": 0, "rise": 1e7 }),
            "out of range",
            "(tower_nan)",
        ),
        (
            json!({ "top_width": 0, "rise": 1e300 }),
            "`rise` is out of range",
            "",
        ),
    ];
    for add in [true, false] {
        for (bad, says, code) in &cases {
            let args = if add {
                with(&base, &json!({ "tiers": at(bad.clone()) }))
            } else {
                json!({ "index": 0, "tiers": at(bad.clone()) })
            };
            let e = refused(&mut s, &id, "set_tower", &args);
            assert!(e.starts_with("`tiers[2]`: "), "{bad}: {e}");
            assert!(e.contains(says) && e.ends_with(code), "{bad}: {e}");
            assert!(!e.contains("tier 3") && !e.contains("tier 2"), "{e}");
        }
        if add {
            ok(&mut s, &id, "set_tower", &base);
        }
    }
    // A fault of the shaft names no tier, and one of all tiers neither.
    for (args, code) in [
        (with(&base, &json!({ "width": 1e7 })), "(tower_nan)"),
        (with(&base, &json!({ "width": 0.05 })), "(tower_size)"),
        (with(&base, &json!({ "tiers": [] })), "(tower_no_tiers)"),
        (
            with(&base, &json!({ "tiers": vec![good.clone(); 25] })),
            "(tower_tiers)",
        ),
    ] {
        let e = refused(&mut s, &id, "set_tower", &args);
        assert!(e.ends_with(code) && !e.contains("tiers["), "{e}");
    }
}

/// OBJ-08: the largest `bulge` the description gives is the one the tool
/// takes, but for the chords the arc is made of (1.5 %).
#[test]
fn the_described_limit_of_a_tiers_curve_holds() {
    let text = schema_of("set_tower")["properties"]["tiers"]["items"]["properties"]["bulge"]
        ["description"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(text.contains("c / 2 · tan(p / 2)"), "{text}");
    assert!(text.contains("c / 2 · tan((90° - p) / 2)"), "{text}");
    assert!(!description("set_tower").contains("at most half the tier's chord"));
    let mut s = server();
    let id = house(&mut s);
    for (rise, top, inward) in [
        (3.0_f64, 0.0_f64, false),
        (3.0, 0.0, true),
        (1.0, 0.0, false),
        (1.0, 0.0, true),
        (2.0, 1.5, false),
        (2.0, 5.0, false),
        (2.0, 5.0, true),
        (2.0, 3.0, false),
    ] {
        let run = (3.0 - top) / 2.0;
        let half = run.hypot(rise) / 2.0;
        let p = rise.atan2(run).to_degrees();
        let tan = |d: f64| (d / 2.0).to_radians().tan();
        let mut most = half * tan(if p > 90.0 { 180.0 - p } else { p });
        if inward && top == 0.0 {
            most = most.min(half * tan(90.0 - p));
        }
        let sign = if inward { -1.0 } else { 1.0 };
        let tower = |bulge: f64| {
            json!({ "center": [6, 4], "width": 3, "base_height": 9,
                "tiers": [{ "rise": rise, "top_width": top, "bulge": sign * bulge }] })
        };
        let at = format!("rise {rise}, to {top}, inward {inward}: {most}");
        let start = job(&s, &id);
        call(&mut s, &id, "set_tower", &tower(most * 0.999))
            .unwrap_or_else(|e| panic!("{at}: {e}"));
        let e = refused(&mut s, &id, "set_tower", &tower(most * 1.015));
        assert!(e.contains("(tower_bulge)"), "{at}: {e}");
        s.store.save(Some(id.clone()), &start).unwrap();
    }
}

/// TOW-08: a count no polygon has is refused with the rule of the sides.
#[test]
fn a_bad_number_of_tower_sides_is_refused_with_its_code() {
    let mut s = server();
    let id = house(&mut s);
    for n in [json!(-1), json!(0), json!(2), json!(65), json!(1e12)] {
        let e = refused(
            &mut s,
            &id,
            "set_tower",
            &json!({ "center": [6, 4], "width": 2, "base_height": 8, "shape": "polygon", "sides": n }),
        );
        assert!(
            e.starts_with("a polygon needs 3 to 64 sides, not ") && e.ends_with("(tower_sides)"),
            "{e}"
        );
    }
}

/// TOW-10: a preset on a tower replaces what it does in the tower dialog
/// (`usePreset`): all but the place, width, base height, label, turn and
/// overhang. A `depth` of the same call is typed after it.
#[test]
fn a_preset_replaces_what_the_tower_dialog_replaces() {
    use tectora_core::edit::towers::{TowerPreset, preset};
    use tectora_core::tower::Tower;
    let mut s = server();
    let id = house(&mut s);
    let old = json!({ "center": [6, 4], "width": 2, "depth": 6, "base_height": 9, "corner_radius": 0.1,
        "rotation_deg": 15, "label": "A", "overhang": 0.2, "tiers": [{ "rise": 1, "top_width": 0 }] });
    ok(&mut s, &id, "set_tower", &old);
    ok(
        &mut s,
        &id,
        "set_tower",
        &json!({ "index": 0, "preset": "baroque" }),
    );
    let dialog = Tower {
        label: "A".into(),
        rotation_deg: 15.0,
        overhang: 0.2,
        ..preset(TowerPreset::Baroque, Point2::new(6.0, 4.0), 2.0, 9.0)
    };
    assert_eq!(job(&s, &id).towers[0], dialog);
    let r = ok(
        &mut s,
        &id,
        "set_tower",
        &json!({ "index": 0, "preset": "baroque", "depth": 3 }),
    );
    assert_eq!(unused_of(&r), Vec::<String>::new());
    let deep = Tower {
        depth: Some(3.0),
        ..dialog.clone()
    };
    assert_eq!(job(&s, &id).towers[0], deep);
    // A cone has no depth: named.
    let r = ok(
        &mut s,
        &id,
        "set_tower",
        &json!({ "index": 0, "preset": "cone", "depth": 3 }),
    );
    assert_eq!(unused_of(&r), ["depth"]);
    assert_eq!(job(&s, &id).towers[0].depth, None);
    let text = description("set_tower");
    assert!(text.contains("`depth` (gone: a square again)"), "{text}");
}

/// OBJ-09: a line sent without `code` counts nothing, and the answer says so.
#[test]
fn a_line_without_a_code_is_told_as_a_dimension_line() {
    let mut s = server();
    let id = house(&mut s);
    let eave = json!({ "a": [20, 0], "b": [22, 0], "code": "T" });
    let bare = json!({ "a": [20, 1], "b": [22, 1] });
    let r = ok(
        &mut s,
        &id,
        "set_manual",
        &json!({ "lines": [eave, bare, with(&bare, &json!({ "a": [20, 2], "code": null }))] }),
    );
    assert_eq!(r["lines_without_code"], json!([1, 2]), "{r}");
    let note = r["note"].as_str().unwrap();
    assert!(
        note.contains("2 of the 3 lines") && note.contains("are stored as M"),
        "{note}"
    );
    assert_eq!(job(&s, &id).manual_lines[1].code, "M");
    let r = ok(&mut s, &id, "set_manual", &json!({ "lines": [eave] }));
    assert!(r.get("lines_without_code").is_none(), "{r}");
    let code = &schema_of("set_manual")["properties"]["lines"]["items"]["properties"]["code"];
    let text = code["description"].as_str().unwrap();
    for c in code["enum"].as_array().unwrap() {
        let c = c.as_str().unwrap();
        assert!(
            text.split(|x: char| !x.is_alphanumeric()).any(|w| w == c),
            "{c}: {text}"
        );
    }
    assert!(text.contains("Default M"), "{text}");
}

/// OBJ-10: both ends of a short line on one roof corner are told as such.
#[test]
fn a_line_that_snaps_to_one_roof_point_is_told_so() {
    let mut s = server();
    let id = house(&mut s);
    let line = |a: Value, b: Value| json!({ "lines": [{ "a": a, "b": b, "code": "T" }] });
    let short = line(json!([-0.6, -0.6]), json!([-0.4, -0.45]));
    let e = refused(&mut s, &id, "set_manual", &short);
    assert!(
        e.starts_with("line 0: both its ends fall onto the same roof point [-0.5, -0.5, "),
        "{e}"
    );
    assert!(e.contains("[x, y, z]") && e.contains("0.25 m"), "{e}");
    let same = line(json!([20, 0]), json!([20, 0]));
    let e = refused(&mut s, &id, "set_manual", &same);
    assert!(e.contains("line 0: its ends lie on one point"), "{e}");
    // The advice works.
    let z = line(json!([-0.6, -0.6, 2.5]), json!([-0.4, -0.45, 2.6]));
    ok(&mut s, &id, "set_manual", &z);
}

/// OBJ-06: what the description of `set_manual` says is refused is, and what
/// it says is taken is, with its area.
#[test]
fn the_faces_set_manual_refuses_are_those_it_describes() {
    let mut s = server();
    let id = house(&mut s);
    let area = |s: &mut Server| {
        let r = s.call_tool("calc", &json!({ "id": id })).unwrap();
        r["total"]["roof_area_m2"].as_f64().unwrap()
    };
    let bare = area(&mut s);
    let flat = |pts: Value| json!({ "faces": [{ "points": pts, "pitch_deg": 0 }] });
    for (what, pts) in [
        ("a bow tie", json!([[20, 0], [24, 4], [24, 0], [20, 4]])),
        (
            "with its crossing point as a corner",
            json!([[20, 0], [22, 2], [24, 4], [24, 0], [22, 2], [20, 4]]),
        ),
        (
            "folded back along an edge",
            json!([[20, 0], [24, 0], [24, 4], [20, 4], [20, 8], [20, 4]]),
        ),
        ("on one line", json!([[20, 0], [22, 0], [24, 0]])),
    ] {
        let e = refused(&mut s, &id, "set_manual", &flat(pts));
        assert!(e.contains("face 0: "), "{what}: {e}");
    }
    for (what, pts, m2) in [
        (
            "two squares corner to corner",
            json!([
                [20, 0],
                [22, 0],
                [22, 2],
                [24, 2],
                [24, 4],
                [22, 4],
                [22, 2],
                [20, 2]
            ]),
            8.0,
        ),
        (
            "a corner on another side",
            json!([[20, 0], [24, 0], [24, 3], [22, 0], [20, 3]]),
            6.0,
        ),
    ] {
        ok(&mut s, &id, "set_manual", &flat(pts));
        assert!((area(&mut s) - bare - m2).abs() < 0.011, "{what}");
    }
    let text = description("set_manual");
    assert!(!text.contains("touches itself at a corner"), "{text}");
    assert!(text.contains("two squares corner to corner"), "{text}");
}

/// OBJ-14: the description says how a pointed dormer reads back.
#[test]
fn a_pointed_dormer_reads_back_as_described() {
    let mut s = server();
    let id = house(&mut s);
    let r = ok(
        &mut s,
        &id,
        "add_dormer",
        &json!({ "kind": "pointed", "start": [4, 1] }),
    );
    assert_eq!(r["dormer"]["kind"], "gable");
    assert_eq!(r["dormer"]["section"]["wall_height"], 0.0);
    for tool in ["add_dormer", "update_dormer"] {
        let kind = &schema_of(tool)["properties"]["kind"]["description"];
        let text = kind.as_str().unwrap();
        assert!(
            text.contains("A pointed dormer is a gable dormer with a front wall of 0: it is stored and listed as `gable`"),
            "{text}"
        );
    }
}

/// NAIVE-09: `x`, `y` is the corner the box runs from, as described, at every
/// turn and for both tools.
#[test]
fn a_placed_box_runs_from_its_corner_as_described() {
    for tool in ["add_object", "set_openings"] {
        let text = if tool == "add_object" {
            description(tool)
        } else {
            let list = &schema_of(tool)["properties"]["chimneys"];
            list["description"].as_str().unwrap().to_string()
        };
        assert!(text.contains("corner"), "{tool}");
        assert!(text.contains("not the centre"), "{tool}: {text}");
        assert!(text.contains("90 degrees to the left"), "{tool}: {text}");
    }
    let mut s = server();
    let id = house(&mut s);
    let start = job(&s, &id);
    // Its width 0.8 along the turn, its depth 0.4 to the left of it.
    for (deg, x, y) in [
        (0, [3.0, 3.8], [1.5, 1.9]),
        (90, [2.6, 3.0], [1.5, 2.3]),
        (180, [2.2, 3.0], [1.1, 1.5]),
    ] {
        let one = json!({ "x": 3, "y": 1.5, "width": 0.8, "depth": 0.4, "rotation_deg": deg });
        for kind in ["chimney", "roof_opening", "list"] {
            if kind == "list" {
                ok(&mut s, &id, "set_openings", &json!({ "chimneys": [one] }));
            } else {
                let a = with(&one, &json!({ "kind": kind }));
                ok(&mut s, &id, "add_object", &a);
            }
            let p = job(&s, &id);
            let c = &p
                .chimneys
                .first()
                .or(p.roof_openings.first())
                .unwrap()
                .corners;
            let span = |v: fn(&Point2) -> f64| {
                let all = || c.iter().map(v);
                [
                    all().fold(f64::INFINITY, f64::min),
                    all().fold(f64::NEG_INFINITY, f64::max),
                ]
            };
            let near =
                |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6;
            assert!(near(span(|p| p.x), x), "{kind} {deg}: {c:?}");
            assert!(near(span(|p| p.y), y), "{kind} {deg}: {c:?}");
            assert_eq!((c[0].x, c[0].y), (3.0, 1.5), "{kind} {deg}");
            s.store.save(Some(id.clone()), &start).unwrap();
        }
    }
}

/// The words a refusal names an object by are those the arguments take.
#[test]
fn the_words_of_an_object_kind_are_the_arguments_own() {
    let kinds =
        &schema_of("transform_items")["properties"]["items"]["items"]["properties"]["kind"]["enum"];
    for k in kinds.as_array().unwrap() {
        let kind: ItemKind = serde_json::from_value(k.clone()).unwrap();
        assert_eq!(&json!(kind), k);
    }
}
