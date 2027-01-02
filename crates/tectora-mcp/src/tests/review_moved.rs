//! The review and the reverts over MCP when the user moved what the AI changed,
//! and when the user's Accept cannot be read (`DATA-002`, `DATA-010`; hunt
//! 2026-12-31 WR-01, WR-02, WR-03, ERRJ-07).

use serde_json::{Value, json};
use tectora_core::edit::transform::{PlanMap, delete_part, transform_part};
use tectora_core::geom::Point2;
use tectora_core::model::Project;

use super::session::server;
use crate::Server;

fn call(s: &mut Server, tool: &str, args: Value) -> Result<Value, String> {
    s.call_tool(tool, &args)
}

/// A job of the user's with `design`, then this AI's pitch on `walls` of
/// building `part`.
fn job(s: &mut Server, design: &Project, part: usize, walls: &[usize]) -> String {
    let id = s.store.save_as(None, design, "user", "Made.").unwrap();
    let args = json!({
        "id": id, "part": part, "summary": "Steeper",
        "changes": [{ "indices": walls, "pitch_deg": 60 }],
    });
    call(s, "update_edges", args).unwrap();
    id
}

/// The editor's own save.
fn user(s: &Server, id: &str, edit: impl FnOnce(&mut Project)) -> Project {
    let mut p = s.store.load(id).unwrap();
    edit(&mut p);
    s.store.save(Some(id.to_string()), &p).unwrap();
    p
}

fn hip() -> Project {
    tectora_core::examples::find("hip").unwrap().project()
}

fn pitches(p: &Project) -> Vec<f64> {
    let walls = p.parts.iter().flat_map(|p| &p.edges);
    walls.map(|e| e.pitch_deg).collect()
}

#[test]
fn a_revert_over_mcp_finds_the_wall_of_a_mirrored_building() {
    let mut s = server();
    let id = job(&mut s, &hip(), 0, &[1]);
    user(&s, &id, |p| {
        let centre = Point2::new(6.0, 4.0);
        transform_part(p, 0, PlanMap::Mirror { centre, deg: 90.0 }, 0);
    });
    let open = call(&mut s, "get_review", json!({ "id": id })).unwrap();
    assert!(open.to_string().contains("pitch_deg"), "{open}");
    call(
        &mut s,
        "revert_last_change",
        json!({ "id": id, "summary": "Back" }),
    )
    .unwrap();
    assert_eq!(pitches(&s.store.load(&id).unwrap()), [35.0; 4]);
    assert!(s.store.pending_review(&id).unwrap().is_none());
}

#[test]
fn a_revert_over_mcp_never_changes_the_copy_of_the_building_it_changed() {
    let mut design = hip();
    let mut b = design.parts[0].clone();
    b.name = "B".into();
    b.edges.iter_mut().for_each(|e| e.start.x += 30.0);
    design.parts.push(b);
    let mut s = server();
    let id = job(&mut s, &design, 1, &[0, 1, 2, 3]);
    let now = user(&s, &id, |p| {
        transform_part(p, 1, PlanMap::Move { dx: 20.0, dy: 0.0 }, 1);
        delete_part(p, 0).unwrap();
    });
    let e = call(
        &mut s,
        "revert_last_change",
        json!({ "id": id, "summary": "Back" }),
    )
    .unwrap_err();
    assert!(e.contains("parts"), "{e}");
    assert_eq!(s.store.load(&id).unwrap(), now);
    assert!(s.store.pending_review(&id).unwrap().is_some());
}

#[test]
fn a_review_over_mcp_says_that_the_accept_cannot_be_read() {
    let mut s = server();
    let id = job(&mut s, &hip(), 0, &[1]);
    let ts = s.store.activity(&id).unwrap().last().unwrap().ts_ms;
    s.store.mark_reviewed(&id, ts).unwrap();
    let file = |s: &Server, kind: &str| s.store.dir.join(format!(".activity/{id}.{kind}.json"));
    std::fs::remove_file(file(&s, "baseline")).unwrap();
    std::fs::write(file(&s, "review"), "{").unwrap();
    let now = s.store.load(&id).unwrap();
    let calls = [
        (
            "update_edges",
            json!({ "id": id, "part": 0, "summary": "More",
                    "changes": [{ "index": 0, "pitch_deg": 40 }] }),
        ),
        ("get_review", json!({ "id": id })),
        (
            "revert_to",
            json!({ "id": id, "ts_ms": ts, "summary": "Back" }),
        ),
    ];
    for (tool, args) in calls {
        let e = call(&mut s, tool, args).unwrap_err();
        assert!(e.contains(&format!("{id}.review.json")), "{tool}: {e}");
    }
    assert_eq!(s.store.load(&id).unwrap(), now);
}

/// A job of format 6 whose change waited when Tectora was updated.
#[test]
fn a_review_of_an_older_format_closes_with_the_revert_over_mcp() {
    let mut s = server();
    let text = include_str!("../../../../tests/fixtures/formats/6_from_1.0.0.tectora");
    let before: Value = serde_json::from_str(text).unwrap();
    let mut after = before.clone();
    after["parts"][0]["edges"][0]["pitch_deg"] = 50.into();
    let entry = json!({
        "ts_ms": 1_700_000_000_000_u64, "actor": "claude", "summary": "AI: 50",
        "changes": [], "before": before, "after": after,
    });
    std::fs::create_dir_all(s.store.dir.join(".activity")).unwrap();
    std::fs::write(s.store.dir.join("old.tectora"), after.to_string()).unwrap();
    std::fs::write(
        s.store.dir.join(".activity/old.jsonl"),
        format!("{entry}\n"),
    )
    .unwrap();
    assert!(s.store.pending_review("old").unwrap().is_some());
    call(
        &mut s,
        "revert_last_change",
        json!({ "id": "old", "summary": "Back" }),
    )
    .unwrap();
    assert!(s.store.pending_review("old").unwrap().is_none());
}

/// A refused revert begins with its code, as the other refusals of the
/// store do, and not with the job's id, which a client read as the code
/// (`h: no recorded change at 5`; hunt 2026-12-31 SES-15).
#[test]
fn a_refused_revert_begins_with_its_code_and_not_with_the_job() {
    let mut s = server();
    let id = job(&mut s, &hip(), 0, &[1]);
    let e = call(
        &mut s,
        "revert_to",
        json!({ "id": id, "ts_ms": 5u64, "summary": "Back" }),
    )
    .unwrap_err();
    assert!(e.starts_with("no_such_change: "), "{e}");
    assert!(e.contains(&id), "{e}");
    // The user sets the same value: the revert is a conflict.
    user(&s, &id, |p| p.parts[0].edges[1].pitch_deg = 50.0);
    let e = call(
        &mut s,
        "revert_last_change",
        json!({ "id": id, "summary": "Back" }),
    )
    .unwrap_err();
    assert!(e.starts_with("revert_conflict: "), "{e}");
    // A job nobody changed after it was made.
    let made = s.store.save_as(None, &hip(), "user", "Made.").unwrap();
    let e = call(
        &mut s,
        "revert_last_change",
        json!({ "id": made, "summary": "Back" }),
    )
    .unwrap_err();
    assert!(
        e.starts_with("revert_created: ") || e.starts_with("nothing_to_revert: "),
        "{e}"
    );
}
