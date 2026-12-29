//! `INP-007`, `MODEL-021` over MCP: no write brings a wall without length
//! into a building, whether it says a direction or not, and no wall with a
//! length says one after an edit (owner decision 2026-12-29; hunt
//! 2026-12-29-ban-point-walls, BAN-02 and BAN-03).

use serde_json::{Value, json};
use tectora_core::model::{EdgeDef, Project};

use super::session::server;
use crate::Server;

const RULE: &str = "zero_length_wall";

/// The 10 x 8 m hip house of 35 degrees, stored after `change`: written
/// straight to the library, as a job of an older version.
fn house(s: &mut Server, change: impl FnOnce(&mut Vec<EdgeDef>)) -> String {
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "Hip", "type": "hip", "length": 10, "width": 8, "pitch_deg": 35, "eave_height": 3, "overhang": 0.5, "summary": "start" }),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    let mut p = s.store.load(&id).unwrap();
    change(&mut p.parts[0].edges);
    s.store.save(Some(id.clone()), &p).unwrap();
    id
}

/// A direction change at the start of wall `i` of the house, halfway between
/// the wall before and this one and drawn `gap` m long.
fn mark(walls: &mut Vec<EdgeDef>, i: usize, gap: f64) {
    let mut wall = walls[i].clone();
    let along = 90f64.to_radians() * i as f64;
    let say = (90.0 * i as f64 + 315.0).rem_euclid(360.0).to_radians();
    wall.direction_rad = Some(say);
    walls[i].start.x += gap * along.cos();
    walls[i].start.y += gap * along.sin();
    walls.insert(i, wall);
}

fn length(walls: &[EdgeDef], i: usize) -> f64 {
    walls[i].start.distance(walls[(i + 1) % walls.len()].start)
}

/// A call with a `summary` that is refused and saves nothing.
fn refused(s: &mut Server, id: Option<&str>, tool: &str, mut args: Value) -> String {
    let stored = |s: &Server| {
        id.map(|id| {
            (
                s.store.load(id).unwrap(),
                s.store.activity(id).unwrap().len(),
            )
        })
    };
    let (before, jobs) = (stored(s), s.store.list().len());
    if let Some(id) = id {
        args["id"] = json!(id);
    }
    args["summary"] = json!("x");
    let e = match s.call_tool(tool, &args) {
        Ok(r) => panic!("{tool} {args} was saved: {}", r["roof_trouble"]),
        Err(e) => e,
    };
    assert_eq!(stored(s), before, "{tool} {args}");
    assert_eq!(s.store.list().len(), jobs, "{tool}: no job made");
    e
}

/// BAN-02: every tool that takes corners, with a corner given twice and two
/// corners nearer than 1 cm; 1 cm apart they are two corners.
#[test]
fn no_tool_saves_a_building_with_a_wall_without_length() {
    let mut s = server();
    for (d, refuse) in [
        (0.0, true),
        (1e-9, true),
        (0.005, true),
        (0.0099, true),
        (0.0101, false),
    ] {
        // Wall 0 is `d` m long, or with `insert_point` wall 0 of the house.
        let points = json!([[0, 0], [d, 0], [10, 0], [10, 8], [0, 8]]);
        let outline = json!({ "part": 0, "points": points });
        let part = json!({ "part": { "points": points, "defaults": { "pitch_deg": 35 } } });
        let insert =
            json!({ "operations": [{ "op": "insert_point", "after": 0, "x": d, "y": 0 }] });
        let new = json!({ "name": "New", "parts": [{ "points": points }] });
        for (tool, args, at) in [
            ("create_project", new, "part 0, edge 0"),
            ("add_part", part, "part 1, edge 0"),
            ("set_outline", outline, "part 0, edge 0"),
            ("edit_walls", insert, "part 0, edge 0"),
        ] {
            let id = (tool != "create_project").then(|| house(&mut s, |_| ()));
            if refuse {
                let e = refused(&mut s, id.as_deref(), tool, args);
                assert!(e.starts_with(&format!("{RULE}: {at}: ")), "{tool} {d}: {e}");
                assert_eq!(crate::protocol::error_code(&e), RULE);
                continue;
            }
            let mut args = args;
            args["summary"] = json!("x");
            if let Some(id) = id {
                args["id"] = json!(id);
            }
            let r = s
                .call_tool(tool, &args)
                .unwrap_or_else(|e| panic!("{tool} {d}: {e}"));
            assert!(r.get("roof_trouble").is_none(), "{tool} {d}: {r}");
        }
    }
}

/// BAN-02: a job stored with one is read, told and edited, is not copied, and
/// loses it with either corner; the revert of that brings it back.
#[test]
fn a_stored_wall_without_length_is_told_edited_and_not_copied() {
    let mut s = server();
    let id = house(&mut s, |walls| walls.insert(1, walls[1].clone()));
    let mut call = |tool: &str, mut args: Value| {
        args["id"] = json!(id);
        args["summary"] = json!("x");
        (s.call_tool(tool, &args)).unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
    };
    let edit = json!({ "changes": [{ "index": 3, "overhang": 0.8 }] });
    let r = call("update_edges", edit);
    let said = &r["roof_trouble"]["problems"][0];
    assert_eq!((&said["code"], &said["edge"]), (&json!(RULE), &json!(1)));
    call("transform_part", json!({ "op": "move", "dx": 5 }));
    call("set_part_height", json!({ "part": 0, "height": 6 }));
    let copy = json!({ "op": "move", "dx": 30, "copies": 1 });
    let e = refused(&mut s, Some(&id), "transform_part", copy);
    assert!(e.starts_with(&format!("{RULE}: part 1, edge 1: ")), "{e}");
    let stored = s.store.load(&id).unwrap();
    for corner in [1, 2] {
        let delete = json!({ "id": id, "summary": "x", "operations": [{ "op": "delete_point", "index": corner }] });
        let r = s.call_tool("edit_walls", &delete).unwrap();
        assert!(r.get("roof_trouble").is_none(), "{r}");
        assert_eq!(s.store.load(&id).unwrap().parts[0].edges.len(), 4);
        s.call_tool("revert_last_change", &json!({ "id": id, "summary": "x" }))
            .unwrap();
        assert_eq!(s.store.load(&id).unwrap().parts, stored.parts, "{corner}");
    }
}

/// BAN-02, the third route: each of two writers moves one end of a wall to
/// where the other end was going to stay.
#[test]
fn a_merged_write_leaves_no_wall_without_length() {
    let mut s = server();
    let id = house(&mut s, |walls| {
        let mut middle = walls[0].clone();
        middle.start.x = 5.0;
        walls.insert(1, middle);
    });
    let base = s.store.load(&id).unwrap();
    let to_nine = |corner: usize| {
        let mut p: Project = base.clone();
        p.parts[0].edges[corner].start.x = 9.0;
        p
    };
    s.store
        .save_as(Some(id.clone()), &to_nine(2), "app", "Corner in")
        .unwrap();
    let stored = s.store.load(&id).unwrap();
    let e = (s.commit(Some(&id), Some(&base), &to_nine(1), "Corner out"))
        .map(|_| ())
        .expect_err("the two corners on one point");
    assert!(e.contains("changed in the app while"), "{e}");
    assert!(e.contains(&format!("{RULE}: part 0, edge 1: ")), "{e}");
    assert_eq!(s.store.load(&id).unwrap(), stored);
}

/// BAN-03: the corner of a stored direction change deleted: the direction
/// goes with it, and every wall that is left is an ordinary one.
#[test]
fn deleting_the_corner_under_a_direction_change_takes_the_direction_away() {
    for at in 0..4 {
        let mut s = server();
        let id = house(&mut s, |walls| mark(walls, at, 0.0));
        let call = |s: &mut Server, tool: &str, mut args: Value| {
            args["id"] = json!(id);
            args["summary"] = json!("x");
            s.call_tool(tool, &args)
                .unwrap_or_else(|e| panic!("corner {at}: {tool} {args}: {e}"))
        };
        let delete = json!({ "operations": [{ "op": "delete_point", "index": at + 1 }] });
        let r = call(&mut s, "edit_walls", delete);
        let walls = s.store.load(&id).unwrap().parts[0].edges.clone();
        let says: Vec<(usize, f64)> = (0..walls.len())
            .filter(|&i| walls[i].direction_rad.is_some())
            .map(|i| (i, length(&walls, i)))
            .collect();
        assert_eq!(says, [], "corner {at}: walls that say a direction");
        assert_eq!(r.get("roof_trouble"), None, "corner {at}");
        assert_eq!(r.get("input_notices"), None, "corner {at}");
        // Every wall takes a length and the pitch of all.
        for i in 0..walls.len() {
            let len = length(&walls, i) + 1.0;
            let set = json!({ "operations": [{ "op": "set_length", "index": i, "length": len }] });
            call(&mut s, "edit_walls", set);
            let got = length(&s.store.load(&id).unwrap().parts[0].edges, i);
            assert!((got - len).abs() < 2e-3, "wall {i}: {got} for {len}");
            call(&mut s, "revert_last_change", json!({}));
        }
        let all = json!({ "changes": [{ "all": true, "pitch_deg": 20 }] });
        call(&mut s, "update_edges", all);
        let p = s.store.load(&id).unwrap();
        let pitches: Vec<f64> = p.parts[0].edges.iter().map(|e| e.pitch_deg).collect();
        assert_eq!(pitches, vec![20.0; walls.len()], "corner {at}");
    }
}

/// What says a direction and is longer than a point (1 cm, `MODEL-021`)
/// after one operation on the house stored with a direction change `gap` m
/// long: every operation on every wall, at every corner.
fn long_directions(gap: f64) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut done = 0;
    let mut s = server();
    for at in 0..4 {
        let id = house(&mut s, |walls| mark(walls, at, gap));
        let start = s.store.load(&id).unwrap();
        for i in 0..5 {
            let c = start.parts[0].edges[i].start;
            for op in [
                json!({ "op": "move_point", "index": i, "x": c.x + 1.0, "y": c.y + 0.7 }),
                json!({ "op": "insert_point", "after": i, "x": 5, "y": 4 }),
                json!({ "op": "delete_point", "index": i }),
                json!({ "op": "set_length", "index": i, "length": 6 }),
                json!({ "op": "shift_wall", "index": i, "distance": 1 }),
                json!({ "op": "round_corner", "index": i, "radius": 2 }),
                json!({ "op": "bend_wall", "index": i, "bulge": 1 }),
            ] {
                s.store.save(Some(id.clone()), &start).unwrap();
                let args = json!({ "id": id, "summary": "x", "operations": [op] });
                if s.call_tool("edit_walls", &args).is_err() {
                    continue;
                }
                done += 1;
                let walls = s.store.load(&id).unwrap().parts[0].edges.clone();
                let long = (0..walls.len())
                    .find(|&k| walls[k].direction_rad.is_some() && length(&walls, k) > 0.01);
                if let Some(k) = long {
                    let m = length(&walls, k);
                    let (op, i) = (op["op"].as_str().unwrap(), i);
                    wrong.push(format!("corner {at}, {op} {i}: wall {k} is {m:.3} m long"));
                }
            }
        }
    }
    assert!(done > 60, "{done} operations went through");
    wrong
}

/// BAN-03: no operation leaves a wall with a length that says a direction.
#[test]
fn no_wall_with_a_length_says_a_direction_after_any_operation() {
    assert_eq!(long_directions(0.0), Vec::<String>::new());
}

/// The same of one stored a few millimetres long, which the calculation
/// takes as a point too (`MARKER_LEN`; points were typed to the centimetre).
#[test]
fn a_direction_change_stored_millimetres_long_gets_no_length() {
    assert_eq!(long_directions(0.004), Vec::<String>::new());
}
