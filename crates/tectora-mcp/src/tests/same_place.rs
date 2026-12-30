//! `INP-005` over MCP: no tool puts one roof object on another.

use serde_json::{Value, json};

use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, Project, RoofPart, RoofWindow};

use super::session::server;
use crate::Server;

/// The 12 x 8 m gable house, 40 degrees, no overhang, with a chimney from
/// (4, 1) to (5, 2).
fn job(s: &mut Server) -> String {
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "Gable", "type": "gable", "length": 12, "width": 8, "pitch_deg": 40, "eave_height": 3, "overhang": 0, "summary": "start" }),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    s.call_tool(
        "set_openings",
        &json!({ "id": id, "summary": "chimney", "chimneys": [{ "x": 4, "y": 1, "width": 1, "depth": 1, "height": 9 }] }),
    )
    .unwrap();
    id
}

fn tower(id: &str, x: f64, y: f64) -> Value {
    json!({ "id": id, "summary": "tower", "center": [x, y], "width": 1, "base_height": 12,
        "tiers": [{ "rise": 2, "top_width": 0 }] })
}

/// Added, moved, placed as a list or set beside: the same refusal naming
/// both objects, and the job in the library as it was.
#[test]
fn placing_an_object_on_another_is_refused_and_saves_nothing() {
    let mut s = server();
    let id = job(&mut s);
    s.call_tool(
        "add_object",
        &json!({ "id": id, "kind": "window", "x": 8, "y": 1, "summary": "window" }),
    )
    .unwrap();
    s.call_tool("set_tower", &tower(&id, 2.0, 6.0)).unwrap();
    let before = s.store.load(&id).unwrap();
    let on = |it: &str| format!("objects_overlap: {it} would lie on chimney 0");
    let calls = [
        (
            "add_object",
            json!({ "id": id, "kind": "window", "x": 4.5, "y": 1.5, "summary": "x" }),
            on("roof window 1"),
        ),
        (
            "add_object",
            json!({ "id": id, "kind": "roof_opening", "x": 4.5, "y": 1.5, "summary": "x" }),
            on("roof opening 0"),
        ),
        (
            "add_object",
            json!({ "id": id, "kind": "chimney", "x": 4.5, "y": 1.5, "summary": "x" }),
            on("chimney 1"),
        ),
        (
            "transform_items",
            json!({ "id": id, "op": "move", "dx": -3.5, "dy": 0, "summary": "x",
                "items": [{ "kind": "window", "index": 0 }] }),
            on("roof window 0"),
        ),
        (
            "add_dormer",
            json!({ "id": id, "kind": "gable", "start": [4.5, 0.8], "width": 2.0, "summary": "x" }),
            on("dormer 0"),
        ),
        (
            "set_tower",
            tower(&id, 2.5, 6.0),
            "objects_overlap: tower 1 would lie on tower 0".into(),
        ),
    ];
    for (tool, args, want) in calls {
        let e = s.call_tool(tool, &args).unwrap_err();
        assert!(e.starts_with(&want), "{tool}: {e}");
        assert_eq!(s.store.load(&id).unwrap(), before, "{tool} saved");
    }
    // Beside it, wall to wall, it is stored.
    s.call_tool(
        "set_openings",
        &json!({ "id": id, "summary": "beside", "windows": [{ "x": 5, "y": 1, "width": 1, "height": 1 }] }),
    )
    .unwrap();
}

/// Two towers alone are judged too (a job without any other object skips the
/// object rules).
#[test]
fn a_tower_in_a_tower_is_refused_in_a_job_with_nothing_else() {
    let mut s = server();
    let id = job(&mut s);
    s.call_tool(
        "delete_items",
        &json!({ "id": id, "summary": "x", "items": [{ "kind": "chimney", "index": 0 }] }),
    )
    .unwrap();
    s.call_tool("set_tower", &tower(&id, 2.0, 6.0)).unwrap();
    let e = s.call_tool("set_tower", &tower(&id, 2.9, 6.0)).unwrap_err();
    assert!(e.starts_with("objects_overlap: tower 1"), "{e}");
}

/// A job saved with an overlap: calculated with both named, its stored
/// result kept, and put right by moving one of the two.
#[test]
fn a_saved_overlap_is_named_by_calc_and_can_be_moved_apart() {
    let mut s = server();
    let id = job(&mut s);
    s.call_tool("store_result", &json!({ "id": id, "summary": "offer" }))
        .unwrap();
    let mut p = s.store.load(&id).unwrap();
    let stored = p.result_snapshot.clone();
    assert!(stored.is_some());
    p.windows.push(tectora_core::model::RoofWindow {
        x: 4.5,
        y: 1.2,
        width: 1.0,
        height: 1.0,
    });
    s.store.save(Some(id.clone()), &p).unwrap();

    let r = s.call_tool("calc", &json!({ "id": id })).unwrap();
    assert!(r["parts"][0].get("error").is_none(), "{r}");
    let w = &r["parts"][0]["warnings"][0];
    assert_eq!(w["kind"], "objects_overlap", "{r}");
    assert_eq!(
        w["objects"],
        json!([{ "kind": "window", "index": 0 }, { "kind": "chimney", "index": 0 }])
    );
    let text = w["message"].as_str().unwrap();
    assert!(
        text.starts_with("roof window 0 lies on chimney 0 (0-based)"),
        "{text}"
    );

    let shift = |dx: f64| {
        json!({ "id": id, "op": "move", "dx": dx, "dy": 0, "summary": "apart",
            "items": [{ "kind": "window", "index": 0 }] })
    };
    let e = s.call_tool("transform_items", &shift(-0.2)).unwrap_err();
    assert!(e.starts_with("objects_overlap: roof window 0"), "{e}");
    s.call_tool(
        "update_job",
        &json!({ "id": id, "number": "7", "summary": "number" }),
    )
    .unwrap();
    assert_eq!(s.store.load(&id).unwrap().result_snapshot, stored);
    s.call_tool("transform_items", &shift(3.0)).unwrap();
    let r = s.call_tool("calc", &json!({ "id": id })).unwrap();
    assert!(r["parts"][0].get("warnings").is_none(), "{r}");
}

/// The chimney the AI deleted does not come back onto the window the user put
/// there since.
#[test]
fn a_revert_onto_what_the_user_placed_is_refused() {
    let mut s = server();
    let id = job(&mut s);
    s.call_tool(
        "delete_items",
        &json!({ "id": id, "summary": "x", "items": [{ "kind": "chimney", "index": 0 }] }),
    )
    .unwrap();
    let gone = s.store.load(&id).unwrap();
    let mut p = gone.clone();
    p.windows.push(tectora_core::model::RoofWindow {
        x: 4.2,
        y: 1.2,
        width: 0.5,
        height: 0.5,
    });
    tectora_core::commands::check_write(Some(&gone), &p).unwrap();
    s.store.save_checked(&id, &p, &gone).unwrap();
    let ts = s.store.activity(&id).unwrap().last().unwrap().ts_ms;
    for (tool, args) in [
        ("revert_last_change", json!({ "id": id, "summary": "back" })),
        (
            "revert_to",
            json!({ "id": id, "ts_ms": ts, "summary": "back" }),
        ),
    ] {
        let e = s.call_tool(tool, &args).unwrap_err();
        assert!(
            e.starts_with("objects_overlap: chimney 0 would lie on roof window 0"),
            "{tool}: {e}"
        );
        assert!(e.ends_with("nothing was reverted"), "{tool}: {e}");
        assert_eq!(s.store.load(&id).unwrap(), p, "{tool} saved");
    }
}

/// A window with its middle on a dormer and its corner on the house is on both
/// and refused; one wholly on the dormer is taken.
#[test]
fn a_window_partly_on_a_dormer_is_refused() {
    let mut s = server();
    let id = job(&mut s);
    s.call_tool(
        "add_dormer",
        &json!({ "id": id, "kind": "gable", "start": [7, 1], "width": 2.0, "pitch_deg": 45,
            "eave_height": 4, "overhang": 0, "summary": "dormer" }),
    )
    .unwrap();
    let mut add = |x: f64| {
        s.call_tool(
            "add_object",
            &json!({ "id": id, "kind": "window", "x": x, "y": 1.05, "width": 0.6, "height": 0.5,
                "summary": "window" }),
        )
    };
    let e = add(6.9).unwrap_err();
    assert!(
        e.starts_with("objects_overlap: roof window 0 would lie on dormer 0"),
        "{e}"
    );
    add(7.4).unwrap();
}

/// Moving, turning, copying, placing and a new start of a dormer take the
/// chimney and the window on its own roof along; the reply lists them.
#[test]
fn a_dormer_takes_the_objects_on_its_own_roof_along() {
    let mut s = server();
    let id = job(&mut s);
    // The front from (7, 1) to (9, 1), the ridge back to y = 2.38.
    s.call_tool(
        "add_dormer",
        &json!({ "id": id, "kind": "gable", "start": [7, 1], "width": 2.0, "pitch_deg": 45,
            "eave_height": 4, "overhang": 0, "summary": "dormer" }),
    )
    .unwrap();
    s.call_tool(
        "set_openings",
        &json!({ "id": id, "summary": "on the dormer", "chimneys": [
            { "x": 4, "y": 1, "width": 1, "depth": 1, "height": 9 },
            { "x": 7.4, "y": 1.1, "width": 0.4, "depth": 0.4, "height": 9 }],
            "windows": [{ "x": 8.1, "y": 1.6, "width": 0.3, "height": 0.3 }] }),
    )
    .unwrap();
    let was = s.store.load(&id).unwrap();
    let it = json!([{ "kind": "dormer", "index": 0 }]);
    let own = json!([{ "kind": "chimney", "index": 1 }, { "kind": "window", "index": 0 }]);
    let at = |s: &Server| {
        let p = s.store.load(&id).unwrap();
        assert_eq!(p.chimneys[0], was.chimneys[0]);
        let from = |d: f64| (d * 1e3).round() / 1e3;
        let x = p.dormers[0].edges[0].start.x;
        (
            from(p.chimneys[1].corners[0].x - x),
            from(p.windows[0].x - x),
            x,
        )
    };

    let r = s
        .call_tool(
            "transform_items",
            &json!({ "id": id, "op": "move", "dx": 0.5, "items": it, "summary": "move" }),
        )
        .unwrap();
    assert_eq!(r["carried"], own);
    assert_eq!(at(&s), (0.4, 1.1, 7.5));

    let r = s
        .call_tool(
            "update_dormer",
            &json!({ "id": id, "index": 0, "start": [8.0, 1.0], "summary": "start" }),
        )
        .unwrap();
    assert_eq!(r["carried"], own);
    assert_eq!(at(&s), (0.4, 1.1, 8.0));

    let place = |kind: &str, by: Value| {
        let mut args = json!({ "id": id, "kind": kind, "index": 0, "summary": "place" });
        args.as_object_mut()
            .unwrap()
            .extend(by.as_object().unwrap().clone());
        args
    };
    let r = s
        .call_tool("place_item", &place("dormer", json!({ "from_left": 7.0 })))
        .unwrap();
    assert_eq!(r["carried"], own);
    assert_eq!(at(&s), (0.4, 1.1, 7.0));

    let r = s
        .call_tool(
            "transform_items",
            &json!({ "id": id, "op": "rotate", "deg": 180, "centre": [6, 4], "copies": 1,
                "items": it, "summary": "copy to the back" }),
        )
        .unwrap();
    assert_eq!(
        r["carried"],
        json!([{ "kind": "chimney", "index": 2 }, { "kind": "window", "index": 1 }])
    );
    let r = s
        .call_tool(
            "transform_items",
            &json!({ "id": id, "op": "rotate", "deg": 5, "items": it, "summary": "turn" }),
        )
        .unwrap();
    assert_eq!(r["carried"], own);
    // An edit that carries nothing does not speak of it.
    let r = s
        .call_tool("place_item", &place("chimney", json!({ "from_left": 4.2 })))
        .unwrap();
    assert!(r.get("carried").is_none() && r.get("placement").is_some());
    s.call_tool("place_item", &place("chimney", json!({ "from_left": 4.0 })))
        .unwrap();
    let r = s
        .call_tool(
            "transform_items",
            &json!({ "id": id, "op": "move", "dx": -0.5, "summary": "chimney",
                "items": [{ "kind": "chimney", "index": 0 }] }),
        )
        .unwrap();
    assert!(r.get("carried").is_none());
}

/// `INP-007`, issue #118: a write whose check fails inside is refused with the
/// code `internal` and saves nothing, also one merged onto another writer's;
/// a revert too. What the job held already is not measured again.
#[test]
fn a_write_whose_check_fails_is_refused_and_saves_nothing() {
    use tectora_core::edit::judging::{Fault, while_failing};
    for fault in [Fault::Shared, Fault::Roof] {
        let mut s = server();
        let id = job(&mut s);
        let before = s.store.load(&id).unwrap();
        let entries = s.store.activity(&id).unwrap().len();
        let window = json!({ "id": id, "kind": "window", "x": 4.5, "y": 1.5, "summary": "window" });
        let mut placed = before.clone();
        placed.windows.push(tectora_core::model::RoofWindow {
            x: 4.2,
            y: 1.2,
            width: 0.5,
            height: 0.5,
        });
        while_failing(fault, || {
            let e = s.commit(Some(&id), Some(&before), &placed, "window");
            let e = e.unwrap_err();
            assert!(e.starts_with("internal: "), "{fault:?}: {e}");
            s.call_tool("add_object", &window).unwrap_err();
        });
        assert_eq!(s.store.load(&id).unwrap(), before, "{fault:?}");
        assert_eq!(s.store.activity(&id).unwrap().len(), entries, "{fault:?}");

        // Merged onto a version whose chimney another writer moved: the
        // window is judged against that one.
        let mut empty = before.clone();
        empty.chimneys.clear();
        s.store
            .save_as(Some(id.clone()), &empty, "user", "No chimney")
            .unwrap();
        let mut alone = placed.clone();
        alone.chimneys.clear();
        while_failing(fault, || {
            s.store.save(Some(id.clone()), &before).unwrap();
            let e = s.save_onto_current(&id, &empty, &alone, "window");
            let e = e.unwrap_err();
            assert!(e.contains("internal: "), "{fault:?}: {e}");
            assert!(e.contains("nothing was saved"), "{fault:?}: {e}");
        });
        assert_eq!(s.store.load(&id).unwrap(), before, "{fault:?}");

        // The chimney taken out by the AI, a window put there by the user:
        // the revert.
        s.commit(Some(&id), Some(&before), &empty, "No chimney")
            .unwrap();
        s.store.save(Some(id.clone()), &alone).unwrap();
        while_failing(fault, || {
            let e = s.call_tool(
                "revert_last_change",
                &json!({ "id": id, "summary": "back" }),
            );
            let e = e.unwrap_err();
            assert!(e.starts_with("internal: "), "{fault:?}: {e}");
        });
        assert_eq!(s.store.load(&id).unwrap(), alone, "{fault:?}");

        // A job that holds the overlap saves another change.
        s.store.save(Some(id.clone()), &placed).unwrap();
        let mut noted = placed.clone();
        noted.notes = "AI".into();
        while_failing(fault, || {
            s.commit(Some(&id), Some(&placed), &noted, "note").unwrap();
        });
        assert_eq!(s.store.load(&id).unwrap(), noted, "{fault:?}");
    }
}

/// A house of 30 x 20 m with `count` round chimneys of `corners` corners, all in
/// each other as an older version saved them, and a window well away.
fn crowded(corners: usize, count: usize) -> Project {
    let wall = |(x, y)| tectora_core::edit::plain_edge(Point2::new(x, y), 35.0, 3.0, 0.5);
    let plan = [(0.0, 0.0), (30.0, 0.0), (30.0, 20.0), (0.0, 20.0)];
    let mut p = Project::new("Crowded");
    p.parts
        .push(RoofPart::new("House", plan.map(wall).to_vec()));
    for i in 0..count {
        let (k, a) = (0.01 * i as f64, 2.4 * i as f64);
        let (x, y) = (8.0 + k * a.cos().abs().max(0.3), 6.0 + 0.3 * k * a.sin());
        let at = |j: usize| {
            let a = j as f64 / corners as f64 * std::f64::consts::TAU;
            Point2::new(x + 0.35 * a.cos(), y + 0.35 * a.sin())
        };
        p.chimneys.push(Chimney {
            corners: (0..corners).map(at).collect(),
            height: 14.0,
        });
    }
    p.windows.push(window(22.0, 3.0));
    p
}

fn window(x: f64, y: f64) -> RoofWindow {
    RoofWindow {
        x,
        y,
        width: 1.0,
        height: 1.0,
    }
}

/// Review round 4 (R4-1): the stored chimneys used up the steps of the job
/// itself, and a write was then judged by no object rule.
#[test]
fn stored_overlaps_excuse_no_new_object_from_its_rules() {
    let s = server();
    for (corners, count) in [(48, 6), (48, 8), (100, 4), (200, 2)] {
        let what = format!("{count} chimneys of {corners} corners");
        let before = crowded(corners, count);
        let mut after = before.clone();
        after.parts[0].edges[0].overhang = 0.6;

        let mut on_window = after.clone();
        on_window.windows.push(window(22.2, 3.1));
        let e = s.check_written(Some(&before), &on_window).expect_err(&what);
        let said = "objects_overlap: roof window 1 would lie on roof window 0";
        assert!(e.starts_with(said), "{what}: {e}");

        after.chimneys.push(Chimney {
            corners: [(25.0, 5.0), (25.5, 5.0), (25.5, 5.5), (25.0, 5.5)]
                .map(|(x, y)| Point2::new(x, y))
                .to_vec(),
            height: 900.0,
        });
        let e = s.check_written(Some(&before), &after).expect_err(&what);
        assert!(e.contains("chimney_height"), "{what}: {e}");
    }
}

/// R4-2: all of them moved by one shift stand to each other as they stood.
#[test]
fn stored_overlaps_moved_together_are_written_with_their_rules_judged() {
    let s = server();
    let before = crowded(48, 6);
    let mut after = before.clone();
    for q in after.chimneys.iter_mut().flat_map(|c| &mut c.corners) {
        q.x += 0.25;
    }
    assert_eq!(s.check_written(Some(&before), &after), Ok(false));
}
