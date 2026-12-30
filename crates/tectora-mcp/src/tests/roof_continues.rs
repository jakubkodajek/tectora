//! `PROD-013` over MCP: a gable past which the roof goes on is entered with
//! `roof_continues`, its verge is in no total and is given apart, and the
//! flag is refused where it does not belong.
//!
//! The house is 10 x 8 m at 40 degrees without overhang: each of its four
//! verges is `4 / cos 40` = 5.22 m.

use serde_json::{Value, json};
use tectora_core::Project;

use super::session::server;
use crate::Server;

const CODE: &str = "roof_continues_not_plain_gable";

fn call(s: &mut Server, tool: &str, mut args: Value) -> Value {
    args["summary"] = json!("x");
    s.call_tool(tool, &args)
        .unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
}

/// The house as `create_project` takes it, with more values for its east
/// gable (wall 1).
fn house(name: &str, east: Value) -> Value {
    let mut gable = json!({ "gable": true });
    let more = east.as_object().unwrap().clone();
    gable.as_object_mut().unwrap().extend(more);
    json!({
        "name": name,
        "points": [[0, 0], [10, 0], [10, 8], [0, 8]],
        "defaults": { "pitch_deg": 40, "eave_height": 3, "overhang": 0 },
        "edges": [{}, gable, {}, { "gable": true }],
    })
}

fn create(s: &mut Server, part: Value) -> String {
    let r = call(
        s,
        "create_project",
        json!({ "name": "House", "parts": [part] }),
    );
    r["id"].as_str().unwrap().to_string()
}

fn change(s: &mut Server, id: &str, change: Value) -> Result<Value, String> {
    let args = json!({ "id": id, "summary": "x", "changes": [change] });
    s.call_tool("update_edges", &args)
        .map_err(|e| e.to_string())
}

/// `roof_continues` of wall `wall` of building `part`, as `get_project`
/// gives it: true, or nothing.
fn flag(s: &mut Server, id: &str, part: usize, wall: usize) -> Value {
    let p = s.call_tool("get_project", &json!({ "id": id })).unwrap();
    p["parts"][part]["edges"][wall]["roof_continues"].clone()
}

fn file(s: &Server, id: &str) -> Project {
    s.store.load(id).unwrap()
}

/// The quantities with one gable's verges left out of every row.
#[track_caller]
fn one_gable_left_out(q: &Value) {
    for code in ["OL", "OR"] {
        assert_eq!(q["lines_by_dacad_code_m"][code], 5.22, "{q:#}");
        assert_eq!(q["uncounted_lines_m"]["codes"][code], 5.22, "{q:#}");
    }
    assert!(q["line_groups_m"]["O"].as_f64().unwrap() < 10.46, "{q:#}");
    let total = q["uncounted_lines_m"]["total"].as_f64();
    assert!((total.expect("a total") - 10.44).abs() < 0.011, "{q:#}");
    assert_eq!(q["roof_area_m2"], 104.43, "{q:#}");
}

#[test]
fn update_edges_sets_it_and_answers_with_the_uncounted_lines() {
    let mut s = server();
    let id = create(&mut s, house("a", json!({})));
    let before = s.call_tool("calc", &json!({ "id": id })).unwrap();
    assert!(before["total"].get("uncounted_lines_m").is_none());
    assert_eq!(flag(&mut s, &id, 0, 1), Value::Null);

    let args = json!({ "index": 1, "gable": true, "roof_continues": true });
    let r = change(&mut s, &id, args).unwrap();
    one_gable_left_out(&r["quantities"]);
    assert_eq!(flag(&mut s, &id, 0, 1), true);
    assert_eq!(flag(&mut s, &id, 0, 3), Value::Null, "the other gable");
    let calc = s.call_tool("calc", &json!({ "id": id })).unwrap();
    one_gable_left_out(&calc["total"]);

    // False takes it off, and anything else is no answer.
    let e = change(&mut s, &id, json!({ "index": 1, "roof_continues": "yes" }));
    let e = e.expect_err("a text for a yes or no");
    assert!(e.contains("roof_continues"), "{e}");
    assert_eq!(flag(&mut s, &id, 0, 1), true, "nothing was saved");
    change(&mut s, &id, json!({ "index": 1, "roof_continues": false })).unwrap();
    assert_eq!(flag(&mut s, &id, 0, 1), Value::Null);
}

#[test]
fn create_project_and_add_part_take_it_for_a_wall_and_in_defaults() {
    let on = || json!({ "roof_continues": true });
    let mut s = server();
    let id = create(&mut s, house("a", on()));
    assert_eq!(flag(&mut s, &id, 0, 1), true);
    let calc = s.call_tool("calc", &json!({ "id": id })).unwrap();
    one_gable_left_out(&calc["total"]);

    let mut second = house("b", on());
    second["points"] = json!([[30, 0], [40, 0], [40, 8], [30, 8]]);
    call(&mut s, "add_part", json!({ "id": id, "part": second }));
    assert_eq!(flag(&mut s, &id, 1, 1), true);
    assert_eq!(flag(&mut s, &id, 1, 3), Value::Null);

    // As a default of every wall: a tent of gables only would have no roof,
    // so the eaves say otherwise.
    let part = |name: &str, x: f64| {
        json!({
            "name": name,
            "points": [[x, 0], [x + 10.0, 0], [x + 10.0, 8], [x, 8]],
            "defaults": { "gable": true, "eave_height": 3, "overhang": 0, "roof_continues": true },
            "edges": [{ "gable": false, "pitch_deg": 40 }, {}, { "gable": false, "pitch_deg": 40 }, {}],
        })
    };
    let other = create(&mut s, part("c", 0.0));
    call(
        &mut s,
        "add_part",
        json!({ "id": other, "part": part("d", 30.0) }),
    );
    for p in 0..2 {
        assert_eq!(flag(&mut s, &other, p, 1), true, "building {p}");
        assert_eq!(flag(&mut s, &other, p, 3), true, "building {p}");
        assert_eq!(flag(&mut s, &other, p, 0), Value::Null, "an eave");
    }
}

#[test]
fn a_wall_that_is_no_plain_gable_is_refused_and_nothing_is_saved() {
    let half_hip = || json!({ "height": 5, "pitch_deg": 50 });
    let mut s = server();
    let id = create(&mut s, house("a", json!({})));
    let was = file(&s, &id);
    for refused in [
        json!({ "index": 0, "roof_continues": true }),
        json!({ "index": 1, "roof_continues": true, "half_hip": half_hip() }),
        json!({ "index": 1, "roof_continues": true, "clad": true }),
    ] {
        let e = change(&mut s, &id, refused.clone()).expect_err(&refused.to_string());
        assert!(e.contains(CODE), "{refused}: {e}");
        assert_eq!(file(&s, &id), was, "{refused}: saved");
    }
    // The same two on a gable that continues already.
    change(&mut s, &id, json!({ "index": 1, "roof_continues": true })).unwrap();
    let was = file(&s, &id);
    for refused in [
        json!({ "index": 1, "half_hip": half_hip() }),
        json!({ "index": 1, "clad": true }),
    ] {
        let e = change(&mut s, &id, refused.clone()).expect_err(&refused.to_string());
        assert!(e.contains(CODE), "{refused}: {e}");
        assert_eq!(file(&s, &id), was, "{refused}: saved");
    }
    // A new job with it is refused as well.
    for east in [
        json!({ "roof_continues": true, "clad": true }),
        json!({ "roof_continues": true, "half_hip": half_hip() }),
    ] {
        let args = json!({ "name": "New", "summary": "x", "parts": [house("n", east)] });
        let e = s.call_tool("create_project", &args).unwrap_err();
        assert!(e.to_string().contains(CODE), "{e}");
    }
}

#[test]
fn a_wall_made_an_eave_loses_it() {
    let mut s = server();
    for eave in [
        json!({ "index": 1, "gable": false }),
        json!({ "index": 1, "gable": false, "pitch_deg": 35 }),
        json!({ "index": 1, "pitch_deg": 35 }),
    ] {
        let id = create(&mut s, house("a", json!({ "roof_continues": true })));
        assert_eq!(flag(&mut s, &id, 0, 1), true);
        let r = change(&mut s, &id, eave.clone()).unwrap();
        assert!(r["quantities"].get("uncounted_lines_m").is_none(), "{r:#}");
        assert_eq!(flag(&mut s, &id, 0, 1), Value::Null, "{eave}");
        // And it does not come back with the gable.
        change(&mut s, &id, json!({ "index": 1, "gable": true })).unwrap();
        assert_eq!(flag(&mut s, &id, 0, 1), Value::Null, "{eave}");
    }
}

#[test]
fn the_review_names_it_and_revert_puts_it_back() {
    let mut s = server();
    let id = create(&mut s, house("a", json!({})));
    // The user has seen the start, so the review lists what follows.
    let ts = s.store.activity_items(&id).unwrap()[0].ts_ms;
    s.store.mark_reviewed(&id, ts).unwrap();
    let was = file(&s, &id);
    change(&mut s, &id, json!({ "index": 1, "roof_continues": true })).unwrap();
    let r = s.call_tool("get_review", &json!({ "id": id })).unwrap();
    let changes = r["pending"]["changes"].as_array().expect("changes");
    let told = changes.iter().find(|c| c["field"] == "roof_continues");
    let told = told.unwrap_or_else(|| panic!("not told: {changes:#?}"));
    assert_eq!(
        (
            &told["part"],
            &told["edge"],
            &told["before"],
            &told["after"]
        ),
        (&json!(0), &json!(1), &json!(false), &json!(true))
    );
    call(&mut s, "revert_last_change", json!({ "id": id }));
    assert_eq!(file(&s, &id), was);
    assert_eq!(flag(&mut s, &id, 0, 1), Value::Null);
}

/// The way the guide gives for an edge that continues over a stretch only:
/// a corner put into the wall under the ridge gives both halves what the
/// wall was, and then one of them stops continuing.
#[test]
fn a_continuing_wall_cut_in_two_continues_on_both_halves() {
    let mut s = server();
    let id = create(&mut s, house("a", json!({ "roof_continues": true })));
    let point = json!({ "op": "insert_point", "after": 1, "x": 10, "y": 4 });
    let cut = json!({ "id": id, "part": 0, "operations": [point] });
    call(&mut s, "edit_walls", cut);
    assert_eq!(flag(&mut s, &id, 0, 1), true);
    assert_eq!(flag(&mut s, &id, 0, 2), true);
    // From outside the north eave the east gable is on the left.
    let r = change(&mut s, &id, json!({ "index": 2, "roof_continues": false })).unwrap();
    let q = &r["quantities"];
    assert_eq!(q["uncounted_lines_m"]["codes"], json!({ "OR": 5.22 }));
    assert_eq!(q["lines_by_dacad_code_m"]["OL"], 10.44);
    assert_eq!(q["lines_by_dacad_code_m"]["OR"], 5.22);
}
