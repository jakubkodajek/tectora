//! `DATA-002` over MCP: of two AIs that move the corners of one building or the
//! place of one object at once, the second is refused (hunt 2026-12-31 OUTB-02:
//! houses of 12 x 2 and 2 x 8 m were stored as one of 2 x 2 m).

use serde_json::{Value, json};
use tectora_core::store::Store;

use super::session::server;
use crate::Server;

fn call(s: &mut Server, tool: &str, id: &str, args: &Value) {
    let mut args = args.clone();
    args["id"] = id.into();
    args["summary"] = "x".into();
    s.call_tool(tool, &args)
        .unwrap_or_else(|e| panic!("{tool}: {e}"));
}

/// Two servers on one library read one design; the first saves its tool call,
/// then the second the job its own made of what it had read. Whether that was
/// saved, after the checks every case shares.
fn at_once(tool: [&str; 2], args: [Value; 2], place: &str) -> Result<(), String> {
    let mut a = server();
    let mut b = Server::new(Store::new(a.store.dir.clone()).unwrap());
    let mut design = tectora_core::examples::find("gable").unwrap().project();
    design.windows.push(tectora_core::model::RoofWindow {
        x: 2.0,
        y: 1.0,
        width: 0.8,
        height: 1.2,
    });
    let id = a.store.save_as(None, &design, "user", "Made.").unwrap();
    let twin = a.store.save_as(None, &design, "user", "Made.").unwrap();
    let read = b.store.load(&id).unwrap();
    call(&mut b, tool[1], &twin, &args[1]);
    let mine = b.store.load(&twin).unwrap();
    call(&mut a, tool[0], &id, &args[0]);
    let first = a.store.load(&id).unwrap();
    let entries = a.store.activity(&id).unwrap().len();
    let saved = b.commit(Some(&id), Some(&read), &mine, "x");
    let now = a.store.load(&id).unwrap();
    let out = saved.map(|_| ());
    if let Err(e) = &out {
        assert!(e.starts_with("edit_conflict: "), "{e}");
        assert!(e.contains(place) && e.contains("nothing was saved"), "{e}");
        assert_eq!(crate::protocol::error_code(e), "edit_conflict");
        assert_eq!(now, first);
        assert_eq!(a.store.activity(&id).unwrap().len(), entries);
        // As it says: loaded again, the change is saved.
        call(&mut b, tool[1], &id, &args[1]);
        assert_ne!(b.store.load(&id).unwrap(), first);
    }
    let _ = std::fs::remove_dir_all(&a.store.dir);
    out
}

fn rect(w: f64, d: f64) -> Value {
    json!({ "points": [[0, 0], [w, 0], [w, d], [0, d]] })
}

fn corner(index: usize, x: f64, y: f64) -> Value {
    json!({ "operations": [{ "op": "move_point", "index": index, "x": x, "y": y }] })
}

#[test]
fn the_second_of_two_outlines_given_at_once_is_refused() {
    let args = [rect(12., 2.), rect(2., 8.)];
    at_once(["set_outline"; 2], args, "parts[0].edges[2].start").unwrap_err();
}

#[test]
fn the_second_of_two_moves_of_corners_at_once_is_refused() {
    let args = [corner(2, 14., 8.), corner(2, 12., 10.)];
    at_once(["edit_walls"; 2], args, "parts[0].edges[2].start").unwrap_err();
    let args = [corner(1, 14., 0.), corner(3, 0., 10.)];
    at_once(["edit_walls"; 2], args, "parts[0].edges[3].start").unwrap_err();
}

#[test]
fn the_second_of_two_places_of_a_window_at_once_is_refused() {
    let to = |x: f64, y: f64| json!({ "kind": "window", "index": 0, "x": x, "y": y });
    at_once(
        ["update_opening"; 2],
        [to(3., 1.), to(2., 2.)],
        "windows[0].x",
    )
    .unwrap_err();
}

#[test]
fn a_pitch_set_while_another_ai_moves_a_corner_is_saved_with_it() {
    let pitch = json!({ "changes": [{ "index": 0, "pitch_deg": 30 }] });
    at_once(
        ["edit_walls", "update_edges"],
        [corner(2, 14., 8.), pitch],
        "",
    )
    .unwrap();
}
