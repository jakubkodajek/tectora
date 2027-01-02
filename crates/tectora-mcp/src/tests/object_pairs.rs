//! `INP-005` and `INP-006` over MCP where two buildings meet and beside a
//! stored fault: a refusal saves nothing.

use serde_json::{Value, json};

use super::session::server;
use crate::Server;

/// The 14 x 9 m gable house, 42 degrees, no overhang.
fn house(s: &mut Server) -> String {
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "House", "type": "gable", "length": 14, "width": 9, "pitch_deg": 42, "eave_height": 3, "overhang": 0, "summary": "start" }),
        )
        .unwrap();
    r["id"].as_str().unwrap().to_string()
}

fn taken(s: &mut Server, tool: &str, args: &Value) {
    s.call_tool(tool, args)
        .unwrap_or_else(|e| panic!("{tool}: {e}"));
}

/// Refused with `start`, the job in the library as it was.
fn refused(s: &mut Server, tool: &str, args: &Value, start: &str) {
    let id = args["id"].as_str().unwrap();
    let before = s.store.load(id).unwrap();
    let e = s.call_tool(tool, args).unwrap_err();
    assert!(e.starts_with(start), "{tool}: {e}");
    assert_eq!(s.store.load(id).unwrap(), before, "{tool} saved");
}

/// PAIR-01: a wing 1.34 m from the dormer's start, whose own house's outline
/// is 1.6 m away.
#[test]
fn an_object_half_in_a_dormer_beside_a_wing_is_refused_and_saves_nothing() {
    let mut s = server();
    let id = house(&mut s);
    taken(
        &mut s,
        "add_shape_part",
        &json!({ "id": id, "shape": "gable", "length": 4, "width": 6, "at": [2.8, -5], "pitch_deg": 35, "eave_height": 2.6, "overhang": 0, "summary": "wing" }),
    );
    taken(
        &mut s,
        "add_object",
        &json!({ "id": id, "kind": "chimney", "x": 11.5, "y": 1.9, "width": 0.5, "depth": 0.5, "summary": "x" }),
    );
    let dormer =
        json!({ "id": id, "kind": "gable", "start": [8, 1.6], "width": 2, "summary": "x" });
    taken(&mut s, "add_dormer", &dormer);
    let on = |what: &str| format!("objects_overlap: {what} would lie on dormer 0");
    let half_in = |corner: [f64; 2]| {
        let [x, y] = corner;
        json!([[x, y], [x + 0.5, y], [x + 0.5, y + 0.5], [x, y + 0.5]])
    };
    let chimney = json!([{ "corners": half_in([7.75, 1.9]), "height": 9 }]);
    for (tool, args, want) in [
        (
            "add_object",
            json!({ "id": id, "kind": "window", "x": 7.75, "y": 1.9, "width": 0.5, "height": 0.6, "summary": "x" }),
            on("roof window 0"),
        ),
        (
            "add_object",
            json!({ "id": id, "kind": "roof_opening", "x": 7.6, "y": 1.9, "rotation_deg": 0, "summary": "x" }),
            on("roof opening 0"),
        ),
        (
            "transform_items",
            json!({ "id": id, "op": "move", "dx": -3.75, "dy": 0, "items": [{ "kind": "chimney", "index": 0 }], "summary": "x" }),
            on("chimney 0"),
        ),
        (
            "set_openings",
            json!({ "id": id, "chimneys": chimney, "summary": "x" }),
            on("chimney 0"),
        ),
    ] {
        refused(&mut s, tool, &args, &want);
    }
}

/// A chimney 0.8 m square from `(x, 1)`.
fn chimney(x: f64) -> Value {
    json!({ "x": x, "y": 1, "width": 0.8, "depth": 0.8, "height": 9 })
}

/// The job stored with `chimneys` as no tool would.
fn stored_with(s: &mut Server, chimneys: &[f64]) -> String {
    let id = house(s);
    let mut p = s.store.load(&id).unwrap();
    let at = |x: f64, y: f64| tectora_core::geom::Point2::new(x, y);
    p.chimneys = (chimneys.iter())
        .map(|&x| tectora_core::model::Chimney {
            corners: vec![at(x, 1.0), at(x + 0.8, 1.0), at(x + 0.8, 1.8), at(x, 1.8)],
            height: 9.0,
        })
        .collect();
    s.store.save(Some(id.clone()), &p).unwrap();
    id
}

/// PAIR-03: chimney 0 goes and the pair 1 and 2 comes apart in one call.
#[test]
fn a_deletion_lets_a_stored_pair_come_apart_and_go_no_deeper() {
    let mut s = server();
    let id = stored_with(&mut s, &[11.0, 3.0, 3.3]);
    let with = |z: f64| json!({ "id": id, "chimneys": [chimney(3.0), chimney(z)], "summary": "x" });
    refused(
        &mut s,
        "set_openings",
        &with(3.2),
        "objects_overlap: chimney",
    );
    taken(&mut s, "set_openings", &with(3.5));
}

/// PAIR-02: nudged on by 1.9 cm a dormer stops at the verge, x = 14.
#[test]
fn a_dormer_nudged_past_the_verge_is_stopped_and_not_saved() {
    let mut s = server();
    let id = house(&mut s);
    let dormer =
        json!({ "id": id, "kind": "gable", "start": [11.99, 1.6], "width": 2, "summary": "x" });
    taken(&mut s, "add_dormer", &dormer);
    let nudge = json!({ "id": id, "op": "move", "dx": 0.019, "dy": 0, "items": [{ "kind": "dormer", "index": 0 }], "summary": "x" });
    taken(&mut s, "transform_items", &nudge);
    refused(
        &mut s,
        "transform_items",
        &nudge,
        "object_off_roof: dormer 0",
    );
}

/// PAIR-05: a chimney stored 0.4 m past the verge.
#[test]
fn a_chimney_past_the_verge_comes_nearer_and_goes_no_further() {
    let mut s = server();
    let id = stored_with(&mut s, &[13.6]);
    let by = |dx: f64| json!({ "id": id, "op": "move", "dx": dx, "dy": 0, "items": [{ "kind": "chimney", "index": 0 }], "summary": "x" });
    refused(
        &mut s,
        "transform_items",
        &by(0.1),
        "object_off_roof: chimney 0",
    );
    taken(&mut s, "transform_items", &by(-0.2));
    // What it gained it keeps.
    refused(
        &mut s,
        "transform_items",
        &by(0.2),
        "object_off_roof: chimney 0",
    );
    taken(&mut s, "transform_items", &by(-0.2));
}

/// PAIR-04: a chimney stored beside the roof excuses no second one there.
#[test]
fn a_copy_of_a_chimney_stored_off_the_roof_is_refused_and_not_saved() {
    let mut s = server();
    let id = stored_with(&mut s, &[16.0]);
    let two = json!({ "id": id, "chimneys": [chimney(16.0), chimney(16.0)], "summary": "x" });
    refused(&mut s, "set_openings", &two, "object_off_roof: chimney 1");
    let and_one = json!({ "id": id, "chimneys": [chimney(16.0), chimney(3.0)], "summary": "x" });
    taken(&mut s, "set_openings", &and_one);
}

/// PAIR-05, reopened: made smaller a chimney 0.4 m past the verge at 14 is not
/// put a metre beside the house, in either tool.
#[test]
fn a_chimney_past_the_verge_is_not_made_smaller_and_put_off_the_roof() {
    let mut s = server();
    let id = stored_with(&mut s, &[13.6]);
    let off = "object_off_roof: chimney 0";
    let smaller = json!({ "id": id, "kind": "chimney", "index": 0, "x": 15, "width": 0.5, "depth": 0.5, "summary": "x" });
    refused(&mut s, "update_opening", &smaller, off);
    let list = json!([{ "x": 15, "y": 1, "width": 0.5, "depth": 0.5, "height": 9 }]);
    let set = json!({ "id": id, "chimneys": list, "summary": "x" });
    refused(&mut s, "set_openings", &set, off);
}

/// PAIR-07: made narrower a dormer stored 0.5 m past the verge at 14 is not put
/// 3 m beside the house, and one wholly beside it is not moved further out.
#[test]
fn a_dormer_past_the_verge_is_not_made_narrower_and_put_off_the_roof() {
    let mut s = server();
    let id = house(&mut s);
    let dormer =
        json!({ "id": id, "kind": "gable", "start": [12, 1.6], "width": 2, "summary": "x" });
    taken(&mut s, "add_dormer", &dormer);
    // Stored further out as no tool would.
    let stored = |s: &mut Server, by: f64| {
        let mut p = s.store.load(&id).unwrap();
        let d = &mut p.dormers[0];
        d.edges.iter_mut().for_each(|e| e.start.x += by);
        d.end.x += by;
        s.store.save(Some(id.clone()), &p).unwrap();
    };
    stored(&mut s, 0.5);
    let off = "object_off_roof: dormer 0";
    let to = |x: f64, w: f64| json!({ "id": id, "index": 0, "start": [x, 1.6], "width": w, "summary": "x" });
    refused(&mut s, "update_dormer", &to(17.0, 0.5), off);
    refused(&mut s, "update_dormer", &to(13.0, 1.5), off);
    taken(&mut s, "update_dormer", &to(12.5, 1.8));
    stored(&mut s, 4.0);
    refused(&mut s, "update_dormer", &to(19.5, 1.8), off);
    taken(&mut s, "update_dormer", &to(12.0, 1.8));
}

/// R2A-02: turned to look back over the house a dormer whose front passes the
/// verge at 14 is refused as the straight one is.
#[test]
fn a_turned_dormer_past_the_verge_is_refused_and_not_saved() {
    let mut s = server();
    let id = house(&mut s);
    let off = "object_off_roof: dormer 0";
    let at = |x: f64, deg: f64| json!({ "id": id, "kind": "gable", "start": [x, 1.6], "width": 1.6, "angle_deg": deg, "summary": "x" });
    for deg in [0, 2, 3, 5, 20, 40] {
        refused(&mut s, "add_dormer", &at(12.9, f64::from(deg)), off);
    }
    taken(&mut s, "add_dormer", &at(8.0, 20.0));
    let by = |dx: f64| json!({ "id": id, "op": "move", "dx": dx, "dy": 0, "items": [{ "kind": "dormer", "index": 0 }], "summary": "x" });
    refused(&mut s, "transform_items", &by(4.9), off);
    for deg in [2, 5, 40] {
        taken(
            &mut s,
            "update_dormer",
            &json!({ "id": id, "index": 0, "angle_deg": deg, "summary": "x" }),
        );
    }
}

/// R2A-04: a dormer stored with a corner under the wing, and a chimney of 40 m,
/// excuse no other one in any tool; a copy of the chimney is taken.
#[test]
fn a_stored_faulty_object_excuses_no_other_one_in_any_tool() {
    let mut s = server();
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "House", "type": "gable", "length": 12, "width": 8, "pitch_deg": 40, "eave_height": 3, "overhang": 0, "summary": "start" }),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    for start in [[0.2, 1.0], [8.8, 1.0]] {
        taken(
            &mut s,
            "add_dormer",
            &json!({ "id": id, "kind": "gable", "start": start, "width": 2, "wall_height": 0.1, "summary": "x" }),
        );
    }
    // A wing across the house with dormer 0 under it, and a chimney no roof
    // has, stored as no tool would.
    let mut p = s.store.load(&id).unwrap();
    let wall = |x, y, pitch| {
        tectora_core::edit::plain_edge(tectora_core::geom::Point2::new(x, y), pitch, 3.0, 0.0)
    };
    p.parts.push(tectora_core::model::RoofPart::new(
        "Wing",
        vec![
            wall(3.0, -5.0, 90.0),
            wall(8.0, -5.0, 40.0),
            wall(8.0, 4.0, 90.0),
            wall(3.0, 4.0, 40.0),
        ],
    ));
    let d = &mut p.dormers[0];
    d.edges.iter_mut().for_each(|e| e.start.x += 2.7);
    d.end.x += 2.7;
    d.host_wall = None;
    let at = |x: f64, y: f64| tectora_core::geom::Point2::new(x, y);
    p.chimneys = [(1.0, 40.0), (10.0, 9.0)]
        .map(|(x, height)| tectora_core::model::Chimney {
            corners: vec![at(x, 5.0), at(x + 0.6, 5.0), at(x + 0.6, 5.6), at(x, 5.6)],
            height,
        })
        .to_vec();
    s.store.save(Some(id.clone()), &p).unwrap();

    let moved = json!({ "id": id, "op": "move", "dx": -6.05, "dy": 0.02, "items": [{ "kind": "dormer", "index": 1 }], "summary": "x" });
    refused(&mut s, "transform_items", &moved, "dormer_below_roof");
    let start = json!({ "id": id, "index": 1, "start": [2.75, 1.02], "summary": "x" });
    refused(&mut s, "update_dormer", &start, "dormer_below_roof");
    let higher = json!({ "id": id, "kind": "chimney", "index": 1, "height": 40, "summary": "x" });
    refused(&mut s, "update_opening", &higher, "chimney_height");
    // The app's save to the same file.
    let stored = s.store.load(&id).unwrap();
    let mut under = stored.clone();
    let d = &mut under.dormers[1];
    for p in d.edges.iter_mut().map(|e| &mut e.start).chain([&mut d.end]) {
        p.x -= 6.05;
        p.y += 0.02;
    }
    d.host_wall = None;
    let mut high = stored.clone();
    high.chimneys[1].height = 40.0;
    for (after, code) in [(under, "dormer_below_roof"), (high, "chimney_height")] {
        let save = tectora_core::jobcommands::save_project_checked;
        let e = save(&s.store, &id, &after, &stored, None, None).unwrap_err();
        assert!(e.detail.starts_with(code), "{}", e.detail);
        assert_eq!(s.store.load(&id).unwrap(), stored);
    }
    let copy = json!({ "id": id, "op": "move", "dx": 0, "dy": 1.2, "copies": 1, "items": [{ "kind": "chimney", "index": 0 }], "summary": "x" });
    taken(&mut s, "transform_items", &copy);
    assert_eq!(s.store.load(&id).unwrap().chimneys.len(), 3);
}

/// CUT-01C: 2.01 cm past the south eave or the west verge a window was saved
/// with nothing deducted, past the other two refused. The house is 14 x 9 m
/// without an overhang; a window's foot is at the west on the south slope and
/// at the east on the north slope.
#[test]
fn a_window_over_2_cm_past_any_edge_is_refused_and_not_saved() {
    let mut s = server();
    let id = house(&mut s);
    let window = |[x, y]: [f64; 2]| json!({ "id": id, "kind": "window", "x": x, "y": y, "width": 0.78, "height": 1.18, "summary": "x" });
    let at: [fn(f64) -> [f64; 2]; 4] = [
        |by| [3.0, -by],
        |by| [6.0, 9.0 + by],
        |by| [-by, 2.0],
        |by| [14.0 + by, 7.0],
    ];
    for at in at {
        for by in [0.0201, 0.0205, 0.05] {
            refused(
                &mut s,
                "add_object",
                &window(at(by)),
                "object_off_roof: roof window",
            );
        }
    }
    for at in at {
        taken(&mut s, "add_object", &window(at(0.02)));
    }
}
/// R2C-01: one call deletes a sound chimney and moves the faulty one past it.
#[test]
fn a_faulty_chimney_goes_past_a_deleted_one_in_one_call() {
    let mut s = server();
    let id = house(&mut s);
    for (w, height, code) in [
        (0.04, 9.0, "object_too_small"),
        (0.6, 40.0, "chimney_height"),
    ] {
        let mut p = s.store.load(&id).unwrap();
        let at = |x: f64, y: f64| tectora_core::geom::Point2::new(x, y);
        p.chimneys = [(3.0, w, height), (6.0, 0.6, 9.0), (10.0, 0.6, 9.0)]
            .map(|(x, w, height)| tectora_core::model::Chimney {
                corners: vec![at(x, 1.0), at(x + w, 1.0), at(x + w, 1.6), at(x, 1.6)],
                height,
            })
            .to_vec();
        s.store.save(Some(id.clone()), &p).unwrap();
        let bad = |x: f64| json!({ "x": x, "y": 1, "width": w, "depth": 0.6, "height": height });
        let set = |list: Value| json!({ "id": id, "chimneys": list, "summary": "x" });
        let both = set(json!([bad(8.0), bad(10.0)]));
        refused(&mut s, "set_openings", &both, code);
        taken(&mut s, "set_openings", &set(json!([bad(12.0)])));
    }
}

/// R2C-02: a dormer stored 0.3 m before the eave, as on an overhang since taken
/// away.
#[test]
fn a_stored_dormer_before_the_eave_is_moved_along_and_not_out() {
    let mut s = server();
    let id = house(&mut s);
    let dormer = json!({ "id": id, "kind": "gable", "start": [5, 0], "width": 1.6, "angle_deg": 0, "wall_height": 1, "summary": "x" });
    taken(&mut s, "add_dormer", &dormer);
    let mut p = s.store.load(&id).unwrap();
    let d = &mut p.dormers[0];
    d.edges.iter_mut().for_each(|e| e.start.y -= 0.3);
    d.end.y -= 0.3;
    d.host_wall = None;
    s.store.save(Some(id.clone()), &p).unwrap();
    let by = |dx: f64, dy: f64, copies: u32| json!({ "id": id, "op": "move", "dx": dx, "dy": dy, "copies": copies, "items": [{ "kind": "dormer", "index": 0 }], "summary": "x" });
    let off = "object_off_roof: dormer";
    refused(&mut s, "transform_items", &by(0.0, -0.01, 0), off);
    refused(&mut s, "transform_items", &by(3.0, 0.0, 1), off);
    taken(&mut s, "transform_items", &by(0.01, 0.0, 0));
    taken(&mut s, "transform_items", &by(0.0, 0.01, 0));
    let nearer = json!({ "id": id, "index": 0, "start": [5.2, -0.1], "summary": "x" });
    taken(&mut s, "update_dormer", &nearer);
    refused(&mut s, "transform_items", &by(0.0, -0.1, 0), off);
}

/// R3-TOOLS-06: a window with its foot just below the ridge of a roof of 50
/// and 25 degrees is listed on the face `calc` takes it off; a distance past
/// the ridge is refused with the largest one and saves nothing, and a smaller
/// one brings the window down.
#[test]
fn a_window_over_the_ridge_is_placed_on_the_face_of_its_foot() {
    let mut s = server();
    let wall = |x: f64, y: f64| json!([x, y]);
    let r = s
        .call_tool(
            "create_project",
            &json!({ "name": "A", "summary": "x", "parts": [{
                "points": [wall(0.0, 0.0), wall(12.0, 0.0), wall(12.0, 8.0), wall(0.0, 8.0)],
                "defaults": { "pitch_deg": 50, "eave_height": 3, "overhang": 0.5 },
                "edges": [{}, { "gable": true }, { "pitch_deg": 25 }, { "gable": true }],
            }] }),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    let window = json!({ "id": id, "kind": "window", "x": 3, "y": 1.831, "width": 0.78, "height": 1.18, "summary": "x" });
    taken(&mut s, "add_object", &window);
    let listed = |s: &mut Server| {
        let got = s.call_tool("get_project", &json!({ "id": id })).unwrap();
        let at = &got["placements"]["windows"][0];
        assert_eq!((&at["edge"], &at["pitch_deg"]), (&json!(0), &json!(50.0)));
        at["from_eave"].as_f64().unwrap()
    };
    // 2.331 m in plan from the edge of the overhang.
    let here = 2.331 / 50f64.to_radians().cos();
    assert!((listed(&mut s) - here).abs() < 1e-3);
    let to = |from_eave: f64| json!({ "id": id, "kind": "window", "index": 0, "from_eave": from_eave, "summary": "x" });
    refused(
        &mut s,
        "place_item",
        &to(6.0),
        "the object would leave its roof face (from the eave); give a smaller distance, at most 3.626 m",
    );
    taken(&mut s, "place_item", &to(2.0));
    assert!((listed(&mut s) - 2.0).abs() < 1e-3);
}

/// R2C-02, D-1: a dormer stored 0.3 m before the eave at the verge of a house
/// turned 33 degrees is put no further out by either tool.
#[test]
fn a_dormer_before_the_eave_at_the_verge_of_a_turned_house_is_not_moved_out() {
    use tectora_core::geom::Point2;
    let mut s = server();
    let id = house(&mut s);
    let dormer = json!({ "id": id, "kind": "gable", "start": [5, 0], "width": 1.6, "angle_deg": 0, "wall_height": 1, "summary": "x" });
    taken(&mut s, "add_dormer", &dormer);
    let (sin, cos) = 33f64.to_radians().sin_cos();
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    // An end on the line of the verge at 0 or at 14, or a hair beside it.
    for off in [0.0, -0.001, 0.001, 12.4, 12.401, 12.399] {
        let turned = |x: f64, y: f64| Point2::new(mm(x * cos - y * sin), mm(x * sin + y * cos));
        let mut p = s.store.load(&id).unwrap();
        let walls = [(0.0, 0.0), (14.0, 0.0), (14.0, 9.0), (0.0, 9.0)];
        for (e, (x, y)) in p.parts[0].edges.iter_mut().zip(walls) {
            e.start = turned(x, y);
        }
        let d = &mut p.dormers[0];
        let (a, b) = (turned(off, -0.3), turned(1.6 + off, -0.3));
        for (e, at) in d.edges.iter_mut().zip([a, a, b]) {
            e.start = at;
        }
        for (e, deg) in [(0, 33.0 - 90.0), (2, 33.0 + 90.0)] {
            d.edges[e].direction_rad = Some(f64::to_radians(deg));
        }
        d.end = b;
        d.host_wall = None;
        s.store.save(Some(id.clone()), &p).unwrap();
        let why = "object_off_roof: dormer 0";
        for out in [0.1, 1.0, 4.0] {
            let (dx, dy) = (mm(out * sin), mm(-out * cos));
            let item = json!([{ "kind": "dormer", "index": 0 }]);
            let by = json!({ "id": id, "op": "move", "dx": dx, "dy": dy, "items": item, "summary": "x" });
            refused(&mut s, "transform_items", &by, why);
            let to = json!({ "id": id, "index": 0, "start": [mm(a.x + dx), mm(a.y + dy)], "summary": "x" });
            refused(&mut s, "update_dormer", &to, why);
        }
        let nearer = json!({ "id": id, "op": "move", "dx": mm(-0.1 * sin), "dy": mm(0.1 * cos), "items": [{ "kind": "dormer", "index": 0 }], "summary": "x" });
        taken(&mut s, "transform_items", &nearer);
    }
}
