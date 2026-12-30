//! `INP-007`, `MODEL-021` over MCP: a wall without length that says a
//! direction is forbidden in a building since 2026-12-29 (owner decision). No
//! tool makes or turns one, no write brings one in; a job stored with one is
//! read, told and edited, and can lose it.

use serde_json::{Value, json};
use tectora_core::model::Project;

use super::session::server;
use crate::tools::tools;
use crate::{GUIDE, Server};

const RULE: &str = "direction_change";

/// The 10 x 8 m hip house of 35 degrees; with `at` stored with a direction
/// change at the start of that wall, straight in the library.
fn house(s: &mut Server, at: Option<usize>) -> String {
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "Hip", "type": "hip", "length": 10, "width": 8, "pitch_deg": 35, "eave_height": 3, "overhang": 0.5, "summary": "start" }),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    if let Some(i) = at {
        let mut p = s.store.load(&id).unwrap();
        put(&mut p, 0, i);
        s.store.save(Some(id.clone()), &p).unwrap();
    }
    id
}

/// A direction change at the start of wall `i` of a rectangle, halfway
/// between the wall before and this one.
fn put(p: &mut Project, part: usize, i: usize) {
    let walls = &mut p.parts[part].edges;
    let mut wall = walls[i].clone();
    wall.direction_rad = Some((90.0 * i as f64 + 315.0).rem_euclid(360.0).to_radians());
    walls.insert(i, wall);
}

fn count(s: &Server, id: &str) -> usize {
    let p = s.store.load(id).unwrap();
    let walls = p.parts.iter().flat_map(|p| &p.edges);
    walls.filter(|e| e.direction_rad.is_some()).count()
}

fn call(s: &mut Server, tool: &str, mut args: Value) -> Value {
    args["summary"] = json!("x");
    s.call_tool(tool, &args)
        .unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
}

/// The refusal of a call that leaves the job as it was.
fn refused(s: &mut Server, id: &str, tool: &str, mut args: Value) -> String {
    args["id"] = json!(id);
    args["summary"] = json!("x");
    let before = s.store.load(id).unwrap();
    let e = s.call_tool(tool, &args).expect_err(tool);
    assert_eq!(s.store.load(id).unwrap(), before, "{tool} {args}");
    e
}

/// Every key of every object of a schema.
fn keys(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(o) => {
            out.extend(o.keys().cloned());
            o.values().for_each(|v| keys(v, out));
        }
        Value::Array(a) => a.iter().for_each(|v| keys(v, out)),
        _ => {}
    }
}

/// The operation and the parameter that made and turned one are refused by
/// their names, on a job with one and without.
#[test]
fn no_tool_makes_or_turns_a_direction_change() {
    let mut s = server();
    for at in [None, Some(1)] {
        let id = house(&mut s, at);
        let insert = json!({ "operations": [{ "op": "insert_direction_change", "index": 0 }] });
        let e = refused(&mut s, &id, "edit_walls", insert);
        assert!(e.contains("\"insert_direction_change\""), "{e}");
        assert!(e.contains("must be one of move_point"), "{e}");
        let turn = json!({ "changes": [{ "index": 1, "direction_deg": 90 }] });
        let e = refused(&mut s, &id, "update_edges", turn);
        assert!(e.starts_with("unknown argument"), "{e}");
        assert!(e.contains("direction_deg"), "{e}");
    }
}

/// Neither is offered or explained: not by the tool list, the guide or the
/// skill the user gives an AI client.
#[test]
fn neither_the_tool_list_nor_the_guide_names_the_removed_input() {
    let list = tools();
    assert!(!list.to_string().contains("insert_direction_change"));
    for t in list.as_array().unwrap() {
        let mut names = Vec::new();
        keys(&t["inputSchema"], &mut names);
        let takes = names.iter().any(|k| k == "direction_deg");
        assert!(!takes, "{} takes direction_deg", t["name"]);
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let skill = root.join("integrations/skills/tectora-roof/SKILL.md");
    let skill = std::fs::read_to_string(skill).unwrap();
    for (what, text) in [("guide.md", GUIDE), ("the skill", skill.as_str())] {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        for gone in [
            "insert_direction_change",
            "insert a direction change",
            "`direction_deg` to turn",
        ] {
            assert!(!text.contains(gone), "{what} names {gone}");
        }
    }
}

/// What the editor shows of a stored one an AI client reads (`PAR-001`).
#[test]
fn a_stored_direction_change_is_read_with_its_direction() {
    let mut s = server();
    let id = house(&mut s, Some(1));
    let p = s.call_tool("get_project", &json!({ "id": id })).unwrap();
    let walls = p["parts"][0]["edges"].as_array().unwrap();
    assert_eq!(walls.len(), 5);
    for (i, w) in walls.iter().enumerate() {
        let said = (&w["direction_change"], &w["direction_deg"]);
        let want = if i == 1 {
            (json!(true), json!(45.0))
        } else {
            (Value::Null, Value::Null)
        };
        assert_eq!(said, (&want.0, &want.1), "wall {i}");
    }
}

/// One notice for the building, by every answer that calculates the job.
#[test]
fn a_stored_direction_change_is_told_over_mcp() {
    let mut s = server();
    let plain = house(&mut s, None);
    let r = s.call_tool("calc", &json!({ "id": plain })).unwrap();
    assert!(r.get("input_notices").is_none(), "{r}");
    let id = house(&mut s, Some(1));
    let copy = call(
        &mut s,
        "duplicate_project",
        json!({ "id": id, "name": "Copy" }),
    );
    let edit = json!({ "id": id, "changes": [{ "index": 0, "overhang": 0.6 }] });
    let edit = call(&mut s, "update_edges", edit);
    for (what, r) in [
        ("calc", s.call_tool("calc", &json!({ "id": id })).unwrap()),
        (
            "get_project",
            s.call_tool("get_project", &json!({ "id": id })).unwrap(),
        ),
        ("duplicate_project", copy),
        ("update_edges", edit),
    ] {
        let all = r["input_notices"].as_array().cloned().unwrap_or_default();
        let said: Vec<_> = all
            .iter()
            .map(|n| (&n["kind"], &n["part"], &n["edge"]))
            .collect();
        let want = (json!("direction_change_stored"), json!(0), json!(1));
        assert_eq!(said, [(&want.0, &want.1, &want.2)], "{what}");
    }
}

/// A-Q2, A-Q4: every tool that moves the walls keeps a stored one; a copy of
/// its building is a new building and is refused; deleted it is gone, and
/// only the revert of that brings it back.
#[test]
fn a_stored_direction_change_is_edited_deleted_and_not_copied() {
    let mut s = server();
    for args in [
        json!({ "op": "move", "dx": 30, "copies": 1 }),
        json!({ "op": "rotate", "deg": 90, "centre": [30, 0], "copies": 2 }),
        json!({ "op": "mirror", "deg": 90, "centre": [30, 0], "copies": 1 }),
    ] {
        let id = house(&mut s, Some(1));
        let e = refused(&mut s, &id, "transform_part", args);
        assert!(e.starts_with("direction_change: part 1, edge "), "{e}");
        assert_eq!(crate::protocol::error_code(&e), RULE);
    }
    for (tool, mut args) in [
        ("transform_part", json!({ "op": "move", "dx": 5 })),
        ("transform_part", json!({ "op": "rotate", "deg": 65 })),
        ("transform_part", json!({ "op": "mirror", "deg": 20 })),
        (
            "edit_walls",
            json!({ "operations": [
                { "op": "move_point", "index": 2, "x": 11, "y": -1 },
                { "op": "shift_wall", "index": 3, "distance": 1 },
                { "op": "insert_point", "after": 3, "x": 5, "y": 9 }
            ] }),
        ),
        (
            "update_edges",
            json!({ "changes": [{ "all": true, "eave_height": 4, "overhang": 0.8 }] }),
        ),
        ("set_part_height", json!({ "part": 0, "height": 6 })),
        (
            "add_dormer",
            json!({ "kind": "gable", "start": [4, 1.5], "width": 1.5 }),
        ),
    ] {
        let id = house(&mut s, Some(1));
        let before = s.store.load(&id).unwrap();
        args["id"] = json!(id);
        call(&mut s, tool, args);
        assert_ne!(s.store.load(&id).unwrap(), before, "{tool}");
        assert_eq!(count(&s, &id), 1, "{tool}");
    }
    let id = house(&mut s, Some(1));
    let stored = s.store.load(&id).unwrap();
    let delete = json!({ "id": id, "operations": [{ "op": "delete_point", "index": 1 }] });
    call(&mut s, "edit_walls", delete);
    assert_eq!(count(&s, &id), 0);
    assert_eq!(s.store.load(&id).unwrap().parts[0].edges.len(), 4);
    let e = s
        .commit(
            Some(&id),
            Some(&s.store.load(&id).unwrap()),
            &stored,
            "Back",
        )
        .unwrap_err();
    assert!(e.starts_with("direction_change: part 0, edge 1: "), "{e}");
    call(&mut s, "revert_last_change", json!({ "id": id }));
    assert_eq!(s.store.load(&id).unwrap().parts, stored.parts);
}

/// The third route: a change merged onto another writer's. Each of the two
/// leaves the building with no more than it had, and together they would
/// leave one: this one gives the direction to another wall without length,
/// the app took it away meanwhile.
#[test]
fn a_merged_write_brings_in_no_direction_change() {
    let mut s = server();
    let id = house(&mut s, Some(3));
    let mut base = s.store.load(&id).unwrap();
    let mut wall = base.parts[0].edges[1].clone();
    wall.direction_rad = None;
    base.parts[0].edges.insert(1, wall);
    s.store.save(Some(id.clone()), &base).unwrap();
    let says = |first: Option<f64>, second: Option<f64>| {
        let mut p = base.clone();
        p.parts[0].edges[1].direction_rad = first;
        p.parts[0].edges[4].direction_rad = second;
        p
    };
    assert!(base.parts[0].edges[4].direction_rad.is_some());
    let mine = says(Some(0.8), None);
    let theirs = says(None, None);
    s.store
        .save_as(Some(id.clone()), &theirs, "app", "Taken away")
        .unwrap();
    let stored = s.store.load(&id).unwrap();
    let e = s
        .commit(Some(&id), Some(&base), &mine, "Turned")
        .unwrap_err();
    assert!(e.contains("changed in the app while"), "{e}");
    assert!(e.contains("direction_change: part 0, edge 1: "), "{e}");
    assert_eq!(s.store.load(&id).unwrap(), stored);
}

/// The page a person reads to learn what an AI client can do
/// (`docs/ai-integration.md`) promises neither: it names a direction change
/// only as a stored one (review ARCH-001, CODE-003).
#[test]
fn the_page_on_ai_clients_offers_no_direction_change() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let page = std::fs::read_to_string(root.join("docs/ai-integration.md")).unwrap();
    assert!(page.contains("`edit_walls`"), "the page lists the tools");
    let mut offers = Vec::new();
    for line in page.lines() {
        for gone in ["insert_direction_change", "direction_deg"] {
            assert!(!line.contains(gone), "the page names {gone}: {line}");
        }
        // Clause by clause: `;`, a table's cell or the end of a sentence.
        for clause in line.split(['|', ';']).flat_map(|c| c.split(". ")) {
            let said = clause.to_lowercase();
            if said.contains("direction change") && !said.contains("stored") {
                offers.push(clause.trim().to_string());
            }
        }
    }
    assert_eq!(offers, Vec::<String>::new());
}
