//! Round 3 of hunt 2026-12-31-whole-mcp, package outb: a reading from the
//! drawing follows its wall through every edit that renumbers the walls
//! (OUTB-01, R2-JOB-02, PAR-014), and the store refusals that had no code.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use tectora_core::Project;

use super::session::{call, cleanup, refused, server};
use crate::Server;

/// `args` with the job `id` and a summary.
fn of(id: &str, args: Value) -> Value {
    let mut a = args;
    a["id"] = json!(id);
    a["summary"] = json!("x");
    a
}

fn part(x: f64, w: f64, d: f64) -> Value {
    let all = json!({ "pitch_deg": 40, "eave_height": 3, "overhang": 0.5 });
    let g = json!({ "gable": true });
    json!({ "points": [[x, 0], [x + w, 0], [x + w, d], [x, d]],
            "defaults": all, "edges": [{}, g, {}, g] })
}

fn job(s: &mut Server, parts: &[Value]) -> String {
    let args = json!({ "name": "House", "parts": parts, "summary": "x" });
    call(s, "create_project", args)["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn record(s: &mut Server, id: &str, readings: Value) {
    call(s, "set_evidence", of(id, json!({ "readings": readings })));
}

/// The 12 x 8 m house, walls 1 and 3 gables, and its readings: 1 and 2 the
/// pitch and length of wall 0, 3 the length of wall 1, 4 the overhang of wall
/// 2, 5 the whole roof's plan area.
fn house(s: &mut Server) -> String {
    let id = job(s, &[part(0.0, 12.0, 8.0)]);
    record(s, &id, of_the_house(0));
    id
}

fn of_the_house(part: usize) -> Value {
    json!([
        { "id": 1, "kind": "pitch", "value": 40, "part": part, "wall": 0 },
        { "id": 2, "kind": "wall_length", "value": 12, "part": part, "wall": 0 },
        { "id": 3, "kind": "wall_length", "value": 8, "part": part, "wall": 1 },
        { "id": 4, "kind": "overhang", "value": 0.5, "part": part, "wall": 2 },
        { "id": 5, "kind": "extent_x", "value": 12, "part": part },
    ])
}

/// What `check_roof` says of each reading, by its id.
fn verdicts(s: &mut Server, id: &str) -> BTreeMap<u64, (String, Value)> {
    let r = call(s, "check_roof", json!({ "id": id }));
    (r["items"].as_array().unwrap().iter())
        .filter(|i| i["code"] == "evidence_reading")
        .map(|i| {
            let status = i["status"].as_str().unwrap().to_string();
            (
                i["target"]["reading"].as_u64().unwrap(),
                (status, i["actual"].clone()),
            )
        })
        .collect()
}

/// Where each reading stands: its part and wall, by its id.
fn places(s: &Server, id: &str) -> BTreeMap<u32, (Option<usize>, Option<usize>)> {
    let p = s.store.load(id).unwrap();
    (p.evidence.unwrap().readings.iter())
        .map(|r| (r.id, (r.part, r.wall)))
        .collect()
}

/// Runs `tool` and holds the readings against those before: each that is left
/// has the verdict it had, and the answer names the dropped (with the reason)
/// and the moved ones and no other. Returns the answer.
fn follows(s: &mut Server, id: &str, tool: &str, args: Value, dropped: &[(u32, &str)]) -> Value {
    let (was, at) = (verdicts(s, id), places(s, id));
    let r = call(s, tool, of(id, args));
    assert_eq!(r["saved"], true, "{r}");
    let (is, now) = (verdicts(s, id), places(s, id));
    for (reading, said) in &was {
        let reading = u32::try_from(*reading).unwrap();
        let gone = dropped.iter().any(|d| d.0 == reading);
        assert_eq!(now.contains_key(&reading), !gone, "{tool}: {reading}: {r}");
        let after = is.get(&u64::from(reading));
        assert_eq!(after, Some(said).filter(|_| !gone), "{tool}: {reading}");
    }
    let place = |(part, wall): (Option<usize>, Option<usize>)| match wall {
        Some(w) => json!({ "part": part, "wall": w }),
        None => json!({ "part": part }),
    };
    let moved: Vec<Value> = (at.iter())
        .filter(|(id, was)| now.get(id).is_some_and(|is| is != *was))
        .map(|(id, was)| json!({ "id": id, "from": place(*was), "to": place(now[id]) }))
        .collect();
    let gone: Vec<Value> = (dropped.iter())
        .map(|(id, why)| json!({ "id": id, "reason": why }))
        .collect();
    let told = |v: Vec<Value>| (!v.is_empty()).then(|| json!(v));
    assert_eq!(r.get("readings_moved"), told(moved).as_ref(), "{tool}: {r}");
    assert_eq!(
        r.get("readings_dropped"),
        told(gone).as_ref(),
        "{tool}: {r}"
    );
    r
}

const GONE: &str = "its wall is gone";
const CUT: &str = "its wall was cut";
const DELETED: &str = "its building was deleted";
const REPLACED: &str = "its building was replaced";

/// OUTB-01, the first form: the same corners from another one are the same
/// building, so nothing is saved and every reading stays.
#[test]
fn the_same_corners_from_another_start_leave_the_readings() {
    let mut s = server();
    let id = house(&mut s);
    let (was, job) = (verdicts(&mut s, &id), s.store.load(&id).unwrap());
    assert!(was.values().all(|v| v.0 == "ok"), "{was:?}");
    for points in [
        json!([[12, 0], [12, 8], [0, 8], [0, 0]]),
        json!([[0, 0], [0, 8], [12, 8], [12, 0]]),
    ] {
        let r = call(&mut s, "set_outline", of(&id, json!({ "points": points })));
        assert_eq!(r["saved"], false, "{r}");
        assert!(r.get("readings_moved").is_none(), "{r}");
        assert!(r.get("readings_dropped").is_none(), "{r}");
        assert_eq!(s.store.load(&id).unwrap(), job);
        assert_eq!(verdicts(&mut s, &id), was);
    }
    cleanup(&s);
}

/// OUTB-01, the second form: a corner put into wall 0 by a new outline.
#[test]
fn a_corner_put_into_a_wall_by_a_new_outline_takes_the_readings_along() {
    for points in [
        json!([[0, 0], [6, 0], [12, 0], [12, 8], [0, 8]]),
        // The longer piece is the second one.
        json!([[0, 0], [4, 0], [12, 0], [12, 8], [0, 8]]),
        // From another corner, clockwise, and with a corner off the line.
        json!([[12, 8], [0, 8], [0, 0], [5, 0], [12, 0]]),
        json!([[0, 0], [0, 8], [12, 8], [12, 0], [5, 0]]),
        json!([[0, 0], [5, -0.5], [12, 0], [12, 8], [0, 8]]),
        // A recess.
        json!([
            [0, 0],
            [4, 0],
            [4, 1],
            [5, 1],
            [5, 0],
            [12, 0],
            [12, 8],
            [0, 8]
        ]),
    ] {
        let mut s = server();
        let id = house(&mut s);
        let args = json!({ "points": points });
        follows(&mut s, &id, "set_outline", args, &[(2, CUT)]);
        cleanup(&s);
    }
}

/// OUTB-01, the third form, and the other operations that change how many
/// walls there are.
#[test]
fn an_edit_of_the_walls_takes_the_readings_along() {
    let op = |op: Value| json!({ "operations": [op] });
    for (args, dropped) in [
        (
            op(json!({ "op": "insert_point", "after": 0, "x": 6, "y": 0 })),
            &[(2, CUT)][..],
        ),
        // Wall 1 goes with its first corner; wall 0 is the one before it.
        (
            json!({ "operations": [
                { "op": "insert_point", "after": 2, "x": 6, "y": 8 },
                { "op": "insert_point", "after": 1, "x": 12, "y": 4 },
                { "op": "delete_point", "index": 2 },
            ] }),
            &[],
        ),
        (
            op(json!({ "op": "bend_wall", "index": 0, "bulge": 1 })),
            &[(2, CUT)],
        ),
    ] {
        let mut s = server();
        let id = house(&mut s);
        follows(&mut s, &id, "edit_walls", args, dropped);
        cleanup(&s);
    }
}

/// A corner deleted takes the wall behind it with it.
#[test]
fn a_reading_of_a_wall_that_goes_is_dropped_and_told() {
    let mut s = server();
    let id = job(&mut s, &[part(0.0, 12.0, 8.0)]);
    let corner = json!({ "op": "insert_point", "after": 0, "x": 5, "y": 0 });
    let args = json!({ "operations": [corner] });
    call(&mut s, "edit_walls", of(&id, args));
    let readings = json!([
        { "id": 1, "kind": "pitch", "value": 40, "part": 0, "wall": 0 },
        { "id": 2, "kind": "wall_length", "value": 7, "part": 0, "wall": 1 },
        { "id": 3, "kind": "wall_length", "value": 8, "part": 0, "wall": 2 },
    ]);
    record(&mut s, &id, readings);
    for args in [
        json!({ "op": "delete_point", "index": 1 }),
        // The same by a corner dropped on the next one.
        json!({ "op": "move_point", "index": 1, "x": 12, "y": 0 }),
    ] {
        let was = s.store.load(&id).unwrap();
        let args = json!({ "operations": [args] });
        follows(&mut s, &id, "edit_walls", args, &[(2, GONE)]);
        // And the revert brings it back, where it was.
        call(
            &mut s,
            "revert_last_change",
            json!({ "id": id, "summary": "x" }),
        );
        let back: Project = s.store.load(&id).unwrap();
        assert_eq!((back.parts, back.evidence), (was.parts, was.evidence));
    }
    cleanup(&s);
}

/// A rounded corner and back: the walls behind the arc have other numbers.
#[test]
fn the_walls_behind_an_arc_keep_their_readings() {
    let mut s = server();
    let id = job(&mut s, &[part(0.0, 12.0, 8.0)]);
    let pitch = |id: usize, wall: usize| json!({ "id": id, "kind": "overhang", "value": 0.5, "part": 0, "wall": wall });
    record(
        &mut s,
        &id,
        json!([pitch(1, 0), pitch(2, 1), pitch(3, 2), pitch(4, 3)]),
    );
    let at = places(&s, &id);
    for op in [
        json!({ "op": "round_corner", "index": 1, "radius": 2, "segments": 4 }),
        json!({ "op": "change_corner_radius", "index": 2, "radius": 1, "segments": 6 }),
        json!({ "op": "straighten_arc", "index": 3 }),
        json!({ "op": "bend_wall", "index": 1, "bulge": 1, "segments": 5 }),
        json!({ "op": "reshape_arc", "index": 2, "bulge": 2, "segments": 7 }),
        json!({ "op": "straighten_arc", "index": 1 }),
    ] {
        let args = json!({ "operations": [op] });
        follows(&mut s, &id, "edit_walls", args, &[]);
    }
    assert_eq!(places(&s, &id), at, "back where they were");
    cleanup(&s);
}

/// R2-JOB-02: with a building before it deleted, a reading stays with its own.
#[test]
fn a_deleted_building_takes_only_its_own_readings() {
    let mut s = server();
    let id = job(
        &mut s,
        &[
            part(20.0, 5.0, 4.0),
            part(0.0, 12.0, 8.0),
            part(40.0, 6.0, 5.0),
        ],
    );
    let mut readings = of_the_house(1);
    let all = readings.as_array_mut().unwrap();
    for (i, p) in [(6, 0), (7, 2)] {
        all.push(
            json!({ "id": i, "kind": "wall_length", "value": 4 + p / 2, "part": p, "wall": 1 }),
        );
    }
    all.push(json!({ "id": 8, "kind": "ridge_height", "value": 5, "part": 0 }));
    record(&mut s, &id, readings);
    let args = json!({ "items": [{ "kind": "part", "index": 0 }] });
    follows(
        &mut s,
        &id,
        "delete_items",
        args,
        &[(6, DELETED), (8, DELETED)],
    );
    assert_eq!(places(&s, &id)[&1], (Some(0), Some(0)));
    assert_eq!(places(&s, &id)[&7], (Some(1), Some(1)));
    cleanup(&s);
}

/// A mirror image has its walls the other way round; a copy has no readings.
#[test]
fn a_mirrored_building_keeps_its_readings_and_a_copy_gets_none() {
    let mut s = server();
    let id = house(&mut s);
    let r = follows(
        &mut s,
        &id,
        "transform_part",
        json!({ "op": "mirror", "deg": 90 }),
        &[],
    );
    assert_eq!(
        r["readings_moved"][0],
        json!({ "id": 1, "from": { "part": 0, "wall": 0 }, "to": { "part": 0, "wall": 3 } })
    );
    for args in [
        json!({ "op": "mirror", "deg": 90, "centre": [30, 0], "copies": 1 }),
        json!({ "op": "move", "dy": 20, "copies": 1 }),
        json!({ "op": "rotate", "deg": 180 }),
    ] {
        let r = follows(&mut s, &id, "transform_part", args, &[]);
        assert!(r.get("readings_moved").is_none(), "{r}");
    }
    assert_eq!(places(&s, &id).len(), 5);
    cleanup(&s);
}

/// A building replaced by another shape has other walls; what was read for
/// the building as a whole stays. Cleared, nothing of a building is left.
#[test]
fn readings_of_a_replaced_or_cleared_building_are_dropped() {
    let mut s = server();
    let id = house(&mut s);
    let shape = json!({ "shape": "hip", "length": 12, "width": 9, "replace_part": 0 });
    let walls = [(1, REPLACED), (2, REPLACED), (3, REPLACED), (4, REPLACED)];
    follows(&mut s, &id, "add_shape_part", shape, &walls);
    let more = json!([
        { "id": 5, "kind": "extent_x", "value": 12, "part": 0 },
        { "id": 6, "kind": "roof_area", "value": 100 },
    ]);
    record(&mut s, &id, more);
    let r = call(&mut s, "clear_roof", of(&id, json!({})));
    assert_eq!(
        r["readings_dropped"],
        json!([{ "id": 5, "reason": DELETED }])
    );
    assert_eq!(places(&s, &id), BTreeMap::from([(6, (None, None))]));
    cleanup(&s);
}

/// A length that is not the wall's own is told as before: only a wall cut in
/// two loses it, and not where the piece has the length that was read.
#[test]
fn a_length_is_dropped_only_when_no_wall_has_it() {
    let mut s = server();
    let id = job(&mut s, &[part(0.0, 12.0, 8.0)]);
    let length = |id: usize, v: f64| json!({ "id": id, "kind": "wall_length", "value": v, "part": 0, "wall": 0 });
    record(&mut s, &id, json!([length(1, 5.0), length(2, 12.0)]));
    // Made longer: the reading is still the wall's, and check_roof tells it.
    let op = json!({ "operations": [{ "op": "set_length", "index": 0, "length": 13 }] });
    let r = call(&mut s, "edit_walls", of(&id, op));
    assert!(r.get("readings_dropped").is_none(), "{r}");
    assert_eq!(verdicts(&mut s, &id)[&2].0, "warning");
    let op = json!({ "operations": [{ "op": "insert_point", "after": 0, "x": 5, "y": 0 }] });
    let r = call(&mut s, "edit_walls", of(&id, op));
    assert_eq!(r["readings_dropped"], json!([{ "id": 2, "reason": CUT }]));
    assert_eq!(verdicts(&mut s, &id)[&1], ("ok".into(), json!(5.0)));
    cleanup(&s);
}

/// A refused edit changes no reading.
#[test]
fn a_refused_edit_leaves_the_readings() {
    let mut s = server();
    let id = house(&mut s);
    let was = s.store.load(&id).unwrap();
    for (tool, args) in [
        (
            "edit_walls",
            json!({ "operations": [
                { "op": "insert_point", "after": 0, "x": 6, "y": 0 },
                { "op": "insert_point", "after": 9, "x": 6, "y": 0 },
            ] }),
        ),
        (
            "edit_walls",
            json!({ "operations": [{ "op": "insert_point", "after": 0, "x": 6, "y": 9 }] }),
        ),
        (
            "set_outline",
            json!({ "points": [[0, 0], [12, 8], [12, 0], [0, 8]] }),
        ),
        (
            "delete_items",
            json!({ "items": [{ "kind": "part", "index": 0 }, { "kind": "part", "index": 1 }] }),
        ),
    ] {
        refused(&mut s, tool, of(&id, args));
        assert_eq!(s.store.load(&id).unwrap(), was, "{tool}");
    }
    cleanup(&s);
}

/// The lists are cut, with how many there are, so an answer stays small.
#[test]
fn long_lists_of_readings_are_cut() {
    let mut s = server();
    let id = job(&mut s, &[part(0.0, 12.0, 8.0)]);
    let readings: Vec<Value> = (1..=30)
        .map(|i| json!({ "id": i, "kind": "overhang", "value": 0.5, "part": 0, "wall": 2 }))
        .collect();
    record(&mut s, &id, json!(readings));
    let op = json!({ "operations": [{ "op": "insert_point", "after": 0, "x": 6, "y": 0 }] });
    let r = call(&mut s, "edit_walls", of(&id, op));
    assert_eq!(r["readings_moved"].as_array().unwrap().len(), 20, "{r}");
    assert_eq!(r["readings_moved_total"], 30);
    let args = json!({ "items": [{ "kind": "part", "index": 0 }] });
    let r = call(&mut s, "delete_items", of(&id, args));
    assert_eq!(r["readings_dropped"].as_array().unwrap().len(), 20, "{r}");
    assert_eq!(r["readings_dropped_total"], 30);
    cleanup(&s);
}

/// The guide and the skill say that readings follow their walls.
#[test]
fn the_guide_and_the_skill_say_that_readings_follow_their_walls() {
    let skill = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../integrations/skills/tectora-roof/SKILL.md");
    let guide = include_str!("../guide.md").to_string();
    for text in [guide, std::fs::read_to_string(skill).unwrap()] {
        for key in ["`readings_moved`", "`readings_dropped`"] {
            assert!(text.contains(key), "{key}");
        }
    }
}

// ----------------------------------------------------- the store's refusals

/// PAR-004: the two refusals of a job that cannot be read, and of one deleted
/// while it was changed, begin with the store's code.
#[test]
fn a_job_that_cannot_be_read_is_refused_with_its_code_first() {
    let mut s = server();
    let id = house(&mut s);
    for (job, text, code) in [
        ("damaged", "{ \"name\": ", "unreadable"),
        (
            "newer",
            r#"{"schema_version": 999, "name": "x", "parts": []}"#,
            "newer_format",
        ),
    ] {
        std::fs::write(s.store.dir.join(format!("{job}.tectora")), text).unwrap();
        let e = refused(&mut s, "get_project", json!({ "id": job }));
        assert!(e.starts_with(&format!("{code}: ")), "{e}");
        assert!(e.contains("cannot be opened") && e.contains(job), "{e}");
    }
    let e = refused(&mut s, "get_project", json!({ "id": "nope" }));
    assert!(e.starts_with("not_found: no design with id `nope`"), "{e}");
    let e = refused(&mut s, "get_project", json!({ "id": "../x" }));
    assert!(e.starts_with("invalid_id: no design with id"), "{e}");
    let (_, before) = s.load(&json!({ "id": id })).unwrap();
    let mut next = before.clone();
    next.notes = "note".into();
    s.store
        .delete(&id, tectora_core::store::USER_ACTOR, "Deleted")
        .unwrap();
    let e = s.save_onto_current(&id, &before, &next, "x").unwrap_err();
    assert!(e.starts_with("not_found: no design with id"), "{e}");
    cleanup(&s);
}

/// An entry of the trash whose job file is a folder is listed, so it is not
/// called missing.
#[test]
fn a_trash_entry_with_a_folder_for_its_job_is_told_as_that() {
    let mut s = server();
    let id = house(&mut s);
    let gone = call(&mut s, "delete_project", of(&id, json!({})));
    let entry = gone["trash"]["entry"].as_str().unwrap().to_string();
    let file = (s.store.trash_dir().join(&entry)).join(format!("{id}.tectora"));
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    let listed = call(&mut s, "list_deleted", json!({}));
    assert_eq!(listed[0]["entry"], entry.as_str(), "{listed}");
    let args = json!({ "entry": entry, "summary": "x" });
    let e = refused(&mut s, "restore_project", args);
    assert!(e.starts_with("foreign_entry: "), "{e}");
    assert!(
        e.contains("folder") && e.contains(&format!("{id}.tectora")),
        "{e}"
    );
    assert!(e.contains("nothing was restored"), "{e}");
    assert!(file.is_dir() && !s.store.exists(&id));
    cleanup(&s);
}
