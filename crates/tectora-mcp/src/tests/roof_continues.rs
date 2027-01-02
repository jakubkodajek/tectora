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

/// The house with `edit` done to its east gable in the file, as a job of a
/// person's own hand has it: the flag beside what makes it mean nothing.
fn stored(s: &mut Server, edit: Value) -> String {
    let id = create(s, house("a", json!({})));
    let mut v = serde_json::to_value(file(s, &id)).unwrap();
    let gable = v["parts"][0]["edges"][1].as_object_mut().unwrap();
    gable.extend(edit.as_object().unwrap().clone());
    gable.insert("roof_continues".into(), json!(true));
    let p = Project::from_json(&v.to_string()).unwrap();
    s.store.save(Some(id.clone()), &p).unwrap();
    assert_eq!(flag(s, &id, 0, 1), true, "stored with {edit}");
    id
}

/// A gable with a pitch break is calculated as a half-hip: no new flag.
#[test]
fn a_gable_with_a_stored_pitch_break_takes_no_flag() {
    let mut s = server();
    let brk = json!([{ "height": 5, "pitch_deg": 40 }]);
    let id = stored(&mut s, json!({ "breaks": brk }));
    let calc = s.call_tool("calc", &json!({ "id": id })).unwrap();
    assert!(
        calc["total"].get("uncounted_lines_m").is_none(),
        "{:#}",
        calc["total"]
    );
    let mut p = file(&s, &id);
    p.parts[0].edges[1].roof_continues = false;
    s.store.save(Some(id.clone()), &p).unwrap();
    let was = file(&s, &id);
    let e = change(&mut s, &id, json!({ "index": 1, "roof_continues": true }));
    let e = e.expect_err("a flag on a gable with a break");
    assert!(e.contains(CODE), "{e}");
    assert_eq!(file(&s, &id), was);
}

/// Its verge leaves the totals only when asked: an edit that takes away what
/// kept a stored flag from meaning anything takes the flag with it.
#[test]
fn a_stored_flag_does_not_come_to_life_with_another_edit() {
    let mut s = server();
    let half_hip = || json!({ "half_hip": { "height": 5, "pitch_deg": 50 } });
    let breaks = || json!({ "breaks": [{ "height": 5, "pitch_deg": 40 }] });
    let mut bad = Vec::new();
    for (stored_with, edit) in [
        (half_hip(), json!({ "index": 1, "half_hip": null })),
        (
            json!({ "clad": true }),
            json!({ "index": 1, "clad": false }),
        ),
        (breaks(), json!({ "index": 1, "breaks": [] })),
        (breaks(), json!({ "index": 1, "breaks": null })),
        (breaks(), json!({ "index": 1, "gable": true })),
        (
            json!({ "pitch_deg": 40.0 }),
            json!({ "index": 1, "gable": true }),
        ),
    ] {
        let id = stored(&mut s, stored_with.clone());
        let r = change(&mut s, &id, edit.clone()).unwrap();
        let left_out = r["quantities"].get("uncounted_lines_m");
        if flag(&mut s, &id, 0, 1) != Value::Null || left_out.is_some() {
            bad.push(format!("{stored_with}, then {edit}: {left_out:?}"));
        }
        // Said in the same change it is asked for.
        let id = stored(&mut s, stored_with.clone());
        let mut asked = edit.clone();
        asked["roof_continues"] = json!(true);
        change(&mut s, &id, asked).unwrap();
        assert_eq!(flag(&mut s, &id, 0, 1), true, "{edit} with the flag");
    }
    // A half-hip stays with the first half of a wall cut in two; the second
    // is a plain gable.
    let id = stored(&mut s, half_hip());
    let point = json!({ "op": "insert_point", "after": 1, "x": 10, "y": 4 });
    let cut = json!({ "id": id, "part": 0, "operations": [point] });
    call(&mut s, "edit_walls", cut);
    if flag(&mut s, &id, 0, 2) != Value::Null {
        bad.push("a half-hip's wall cut in two: its second half continues".into());
    }
    assert!(bad.is_empty(), "came to life:\n{}", bad.join("\n"));
}

/// The corner between a continuing half and one that does not is deleted: the
/// wall that is left does not continue, and the change says so, whichever
/// half came first (its verge is counted again, 5.22 m more in the offer).
#[test]
fn deleting_the_corner_beside_a_continuing_wall_says_it_no_longer_continues() {
    let mut s = server();
    let mut bad = Vec::new();
    for off in [None, Some(1), Some(2)] {
        let id = create(&mut s, house("a", json!({ "roof_continues": true })));
        let ops = |op: Value| json!({ "id": id, "part": 0, "operations": [op] });
        let point = json!({ "op": "insert_point", "after": 1, "x": 10, "y": 4 });
        call(&mut s, "edit_walls", ops(point));
        if let Some(wall) = off {
            let args = json!({ "index": wall, "roof_continues": false });
            change(&mut s, &id, args).unwrap();
        }
        let ts = s.store.activity_items(&id).unwrap()[0].ts_ms;
        s.store.mark_reviewed(&id, ts).unwrap();
        let delete = json!({ "op": "delete_point", "index": 2 });
        call(&mut s, "edit_walls", ops(delete));

        let what = match off {
            None => "both continue",
            Some(1) => "the second continues",
            _ => "the first continues",
        };
        let want = if off.is_none() {
            json!(true)
        } else {
            Value::Null
        };
        let got = flag(&mut s, &id, 0, 1);
        if got != want {
            bad.push(format!("{what}: the merged wall has {got}, want {want}"));
        }
        let r = s.call_tool("get_review", &json!({ "id": id })).unwrap();
        let changes = r["pending"]["changes"].as_array().expect("changes");
        let told: Vec<_> = (changes.iter())
            .filter(|c| c["field"] == "roof_continues")
            .map(|c| (c["part"].clone(), c["before"].clone(), c["after"].clone()))
            .collect();
        let want = match off {
            None => vec![],
            Some(_) => vec![(json!(0), json!(true), json!(false))],
        };
        if told != want {
            bad.push(format!("{what}: the review tells {told:?}, want {want:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The house with its east gable in two walls that meet at `y`, `first` and
/// `second` continuing or not.
fn two_halves(s: &mut Server, y: f64, first: bool, second: bool) -> String {
    let gable = |on: bool| json!({ "gable": true, "roof_continues": on });
    create(
        s,
        json!({
            "name": "a",
            "points": [[0, 0], [10, 0], [10, y], [10, 8], [0, 8]],
            "defaults": { "pitch_deg": 40, "eave_height": 3, "overhang": 0 },
            "edges": [{}, gable(first), gable(second), {}, { "gable": true }],
        }),
    )
}

/// `before` and `after` of the changes of `roof_continues` a write's answer
/// lists.
fn told(answer: &Value) -> Vec<(Value, Value)> {
    let changes = answer["changes"].as_array().expect("changes");
    (changes.iter())
        .filter(|c| c["field"] == "roof_continues")
        .map(|c| (c["before"].clone(), c["after"].clone()))
        .collect()
}

/// An outline given anew without the corner between the two halves makes them
/// one wall, as deleting the corner does: it continues only where both did,
/// the answer names a flag that is lost, and no half gives its flag to the
/// whole, whichever half is the longer. Also where the outline grows by a
/// metre on that side.
#[test]
fn an_outline_without_the_corner_between_two_halves_spreads_no_flag() {
    let mut s = server();
    let mut bad = Vec::new();
    let halves = [(true, true), (true, false), (false, true), (false, false)];
    for (x, y) in [(10, 3.0), (10, 4.0), (10, 5.0), (11, 3.0), (11, 5.0)] {
        for (first, second) in halves {
            let id = two_halves(&mut s, y, first, second);
            let points = json!([[0, 0], [x, 0], [x, 8], [0, 8]]);
            let r = call(&mut s, "set_outline", json!({ "id": id, "points": points }));
            let on = flag(&mut s, &id, 0, 1) == true;
            let lost = (json!(true), json!(false));
            let want = if first != second { vec![lost] } else { vec![] };
            if on != (first && second) || told(&r) != want {
                bad.push(format!(
                    "x = {x}, parted at {y}, halves {first}, {second}: continues {on}, told {:?}, want {} and {want:?}",
                    told(&r),
                    first && second
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A flag kept in the job on a clad half means nothing, its verge was counted:
/// the one wall an outline without the corner makes does not continue.
#[test]
fn an_outline_does_not_take_over_the_flag_of_a_clad_half() {
    let mut s = server();
    let mut bad = Vec::new();
    let halves = [(3.0, 1), (3.0, 2), (5.0, 1), (5.0, 2)];
    for (x, (y, clad)) in [10, 11].into_iter().flat_map(|x| halves.map(|h| (x, h))) {
        let id = two_halves(&mut s, y, true, true);
        let path = s.store.dir.join(format!("{id}.tectora"));
        let mut job: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        job["parts"][0]["edges"][clad]["clad"] = json!(true);
        std::fs::write(&path, job.to_string()).unwrap();
        assert!(file(&s, &id).parts[0].edges[clad].roof_continues);
        let points = json!([[0, 0], [x, 0], [x, 8], [0, 8]]);
        call(&mut s, "set_outline", json!({ "id": id, "points": points }));
        let wall = &file(&s, &id).parts[0].edges[1];
        if wall.continues_roof() {
            bad.push(format!("x = {x}, parted at {y}, clad {clad}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A corner moved onto its neighbour (`move_point`), as dragged there in the
/// plan: the half that is stretched to the whole gable keeps its flag.
#[test]
fn a_half_stretched_over_the_other_keeps_its_own_flag() {
    let mut s = server();
    let mut bad = Vec::new();
    for (first, second) in [(true, false), (false, true), (true, true)] {
        for (y, on) in [(8, first), (0, second)] {
            let id = two_halves(&mut s, 4.0, first, second);
            let op = json!({ "op": "move_point", "index": 2, "x": 10, "y": y });
            let args = json!({ "id": id, "part": 0, "operations": [op] });
            call(&mut s, "edit_walls", args);
            assert_eq!(file(&s, &id).parts[0].edges.len(), 4);
            let got = flag(&mut s, &id, 0, 1) == true;
            if got != on {
                bad.push(format!(
                    "halves {first}, {second}, corner to y = {y}: {got}, want {on}"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The answer says that the roof no longer continues only where it does not:
/// edits that move the gable's corner or add walls elsewhere, and leave the
/// flag on the gable, say nothing of it.
#[test]
fn an_edit_that_leaves_the_flag_says_nothing_of_it() {
    let mut s = server();
    let mut bad = Vec::new();
    let mut step = |s: &mut Server, id: &str, what: &str, ops: Value| {
        let args = json!({ "id": id, "part": 0, "operations": ops });
        let r = call(s, "edit_walls", args);
        let edges = file(s, id).parts[0].edges.clone();
        let on: Vec<_> = edges.iter().filter(|e| e.continues_roof()).collect();
        assert_eq!(on.len(), 1, "{what}: the gable alone continues");
        if !told(&r).is_empty() {
            bad.push(format!("{what}: told {:?}", told(&r)));
        }
    };
    let on = || house("a", json!({ "roof_continues": true }));
    let id = create(&mut s, on());
    let ops = json!([
        { "op": "move_point", "index": 1, "x": 11, "y": 0 },
        { "op": "insert_point", "after": 3, "x": 0, "y": 4 },
    ]);
    step(&mut s, &id, "a corner moved, one put in elsewhere", ops);

    let id = create(&mut s, on());
    let ops = json!([{ "op": "round_corner", "index": 1, "radius": 1, "segments": 4 }]);
    step(&mut s, &id, "the corner before the gable rounded", ops);
    let ops = json!([{ "op": "straighten_arc", "index": 2 }]);
    step(&mut s, &id, "and made sharp again", ops);
    assert_eq!(file(&s, &id).parts[0].edges.len(), 4);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The step between two continuing halves that meet at y = 3, the north one with 0.5 m of
/// overhang, runs along the lower end of its plane: 0.5 m of eave (T), in no
/// total and named apart. The tools that give it say that a step is there too.
#[test]
fn the_step_between_two_continuing_halves_is_given_apart() {
    let mut s = server();
    let id = two_halves(&mut s, 3.0, true, true);
    let args = json!({ "index": 2, "overhang": 0.5 });
    let r = change(&mut s, &id, args).unwrap();
    let q = &r["quantities"];
    assert_eq!(q["uncounted_lines_m"]["codes"]["T"], 0.5, "{q:#}");
    // The eaves: 10 m on the south, 10.5 m on the north.
    assert_eq!(q["lines_by_dacad_code_m"]["T"], 20.5, "{q:#}");

    let tools = crate::tools::tools();
    for name in ["calc", "calc_breakdown"] {
        let tool = tools.as_array().unwrap().iter().find(|t| t["name"] == name);
        let text = tool.expect(name)["description"].as_str().unwrap();
        let mut said = text.split(['.', ';']).filter(|s| s.contains("uncounted"));
        assert!(
            said.any(|s| s.contains("step")),
            "{name}: no word of a step beside `uncounted`"
        );
    }
}

/// `set_outline` with `points`: which walls continue then, as (start, end),
/// and what the answer tells of the flag.
type Outlined = (Vec<([f64; 2], [f64; 2])>, Vec<(Value, Value)>, Value);
fn outlined(s: &mut Server, id: &str, points: &[[f64; 2]]) -> Outlined {
    let r = call(s, "set_outline", json!({ "id": id, "points": points }));
    let edges = file(s, id).parts[0].edges.clone();
    let at = |i: usize| {
        let c = edges[i % edges.len()].start;
        [c.x, c.y]
    };
    let on = (0..edges.len()).filter(|&i| edges[i].roof_continues);
    let on = on.map(|i| (at(i), at(i + 1))).collect();
    let uncounted = r["quantities"]["uncounted_lines_m"]["total"].clone();
    (on, told(&r), uncounted)
}

/// A new outline puts the flag on no edge that did not continue before: a new
/// wall that lies along old walls only in part, or along none that continued,
/// does not get it, though the count of walls, or the shape, is the old one's.
/// The house's east gable is in two halves that meet at y = 3, 4 or 5, one of
/// them continuing.
/// - The house 3 m farther north: its gable over y 3 to 11 lies along the old
///   one to y = 8 only.
/// - The corner between the halves dropped and one put into another wall: the
///   whole gable lies along both halves, and one of them did not continue; the
///   eave or the west gable that is cut in two never did.
#[test]
fn a_new_outline_puts_the_flag_on_no_other_edge() {
    let mut s = server();
    let outlines: [(&str, Vec<[f64; 2]>); 4] = [
        (
            "3 m north",
            vec![[0., 3.], [10., 3.], [10., 11.], [0., 11.]],
        ),
        (
            "south cut",
            vec![[0., 0.], [5., 0.], [10., 0.], [10., 8.], [0., 8.]],
        ),
        (
            "north cut",
            vec![[0., 0.], [10., 0.], [10., 8.], [5., 8.], [0., 8.]],
        ),
        (
            "west cut",
            vec![[0., 0.], [10., 0.], [10., 8.], [0., 8.], [0., 5.]],
        ),
    ];
    let lost = vec![(json!(true), json!(false))];
    let mut bad = Vec::new();
    for (what, points) in &outlines {
        for y in [3.0, 4.0, 5.0] {
            for first in [true, false] {
                // From the outline's other corners too: each is the first once.
                for start in 0..points.len() {
                    let id = two_halves(&mut s, y, first, !first);
                    let mut points = points.clone();
                    points.rotate_left(start);
                    let (on, told, uncounted) = outlined(&mut s, &id, &points);
                    // With as many walls as before the change list goes by the
                    // walls' order, so it is asked of the old start only.
                    let silent = start == 0 && told != lost;
                    if !on.is_empty() || !uncounted.is_null() || silent {
                        let half = if first { "south" } else { "north" };
                        bad.push(format!(
                            "{what}, parted at {y}, {half} half, from corner {start}: {on:?} continue, {uncounted} m, told {told:?}"
                        ));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong:\n{}", bad.len(), bad.join("\n"));
}

/// Where a new wall lies wholly along walls that continued, the flag stays:
/// the outline as it was, from another corner or the other way round, a corner
/// put into a continuing wall, and two continuing halves made one while another
/// wall is cut. Where the walls keep their order nothing is told.
#[test]
fn a_new_outline_along_continuing_walls_keeps_the_flag() {
    let mut s = server();
    let halves = [[0., 0.], [10., 0.], [10., 3.], [10., 8.], [0., 8.]];
    let (south, north) = (([10., 0.], [10., 3.]), ([10., 3.], [10., 8.]));
    let whole = ([10., 0.], [10., 8.]);
    let from_the_third = [[10., 3.], [10., 8.], [0., 8.], [0., 0.], [10., 0.]];
    let backwards = [[0., 8.], [10., 8.], [10., 3.], [10., 0.], [0., 0.]];
    let south_cut = [[0., 0.], [5., 0.], [10., 0.], [10., 8.], [0., 8.]];
    let mut bad = Vec::new();
    for (what, first, second, points, want, silent) in [
        ("as it was", true, false, &halves[..], south, true),
        ("as it was", false, true, &halves, north, true),
        ("another start", true, false, &from_the_third, south, false),
        ("backwards", false, true, &backwards, north, false),
        ("both one, south cut", true, true, &south_cut, whole, false),
    ] {
        let id = two_halves(&mut s, 3.0, first, second);
        let (on, told, _) = outlined(&mut s, &id, points);
        if on != [want] || (silent && !told.is_empty()) {
            bad.push(format!(
                "{what}, halves {first}, {second}: {on:?}, told {told:?}"
            ));
        }
    }
    // A corner put into the whole gable, and into the continuing half.
    let id = create(&mut s, house("a", json!({ "roof_continues": true })));
    let (on, told, _) = outlined(&mut s, &id, &halves);
    if on != [south, north] || told.iter().any(|t| t.1 != true) {
        bad.push(format!("a corner in the gable: {on:?}, told {told:?}"));
    }
    let id = two_halves(&mut s, 3.0, false, true);
    let cut = [
        [0., 0.],
        [10., 0.],
        [10., 3.],
        [10., 5.],
        [10., 8.],
        [0., 8.],
    ];
    let (on, told, _) = outlined(&mut s, &id, &cut);
    let want = [([10., 3.], [10., 5.]), ([10., 5.], [10., 8.])];
    if on != want || told.iter().any(|t| t.1 != true) {
        bad.push(format!("a corner in the half: {on:?}, told {told:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
