//! `INP-007` over MCP: no tool gives a dormer or roof object a value no roof
//! has, and a refusal saves nothing; the job a write is merged onto and a
//! revert are judged too.

use serde_json::{Value, json};
use tectora_core::geom::Point2;
use tectora_core::model::Chimney;
use tectora_core::store::USER_ACTOR;

use super::session::server;
use crate::Server;

/// The 12 x 8 m gable house, 40 degrees, eave 3 m, overhang 0.5 m: 152.73 m2.
fn house(s: &mut Server) -> String {
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "House", "type": "gable", "length": 12, "width": 8, "pitch_deg": 40, "eave_height": 3, "overhang": 0.5, "summary": "start" }),
        )
        .unwrap();
    r["id"].as_str().unwrap().to_string()
}

fn call(s: &mut Server, id: &str, tool: &str, mut args: Value) -> Result<Value, String> {
    args["id"] = json!(id);
    args["summary"] = json!("x");
    s.call_tool(tool, &args)
}

/// Each call is refused with its code and the job in the library stays as it
/// was, with its history.
fn all_refused(s: &mut Server, id: &str, calls: &[(&str, &str, Value)]) {
    let before = s.store.load(id).unwrap();
    let log = s.store.activity(id).unwrap().len();
    for (want, tool, args) in calls {
        let e = call(s, id, tool, args.clone()).unwrap_err();
        assert!(e.contains(want), "{tool} {args}: {e}");
        assert_eq!(s.store.load(id).unwrap(), before, "{tool} {args} saved");
    }
    assert_eq!(s.store.activity(id).unwrap().len(), log);
}

#[test]
fn a_dormer_no_roof_has_is_refused_and_saves_nothing() {
    let mut s = server();
    let id = house(&mut s);
    call(
        &mut s,
        &id,
        "add_dormer",
        json!({ "kind": "gable", "start": [4, 1], "width": 2 }),
    )
    .unwrap();
    let add = |more: Value| {
        let mut a = json!({ "kind": "gable", "start": [8, 1], "width": 2 });
        (a.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
        a
    };
    let item = json!([{ "kind": "dormer", "index": 0 }]);
    all_refused(
        &mut s,
        &id,
        &[
            (
                "dormer_overhang",
                "add_dormer",
                add(json!({ "front_overhang": 60 })),
            ),
            (
                "dormer_overhang",
                "add_dormer",
                add(json!({ "kind": "shed", "side_overhang": 5 })),
            ),
            (
                "dormer_overhang",
                "update_dormer",
                json!({ "index": 0, "front_overhang": 60 }),
            ),
            ("dormer_width", "add_dormer", add(json!({ "width": 0.01 }))),
            // OBJ-03: the ridge at 6.776 m, the dormer's 1 m over its eave.
            (
                "dormer_too_high",
                "add_dormer",
                add(json!({ "eave_height": 7.8 })),
            ),
            (
                "dormer_too_high",
                "update_dormer",
                json!({ "index": 0, "eave_height": 60 }),
            ),
            (
                "dormer_half_hip",
                "add_dormer",
                add(json!({ "kind": "half_hip", "half_hip_height": 5 })),
            ),
            (
                "dormer_half_hip",
                "add_dormer",
                add(json!({ "kind": "half_hip", "half_hip_height": 0 })),
            ),
            (
                "dormer_direction",
                "add_dormer",
                add(json!({ "angle_deg": 90, "eave_height": 6 })),
            ),
            (
                "dormer_direction",
                "add_dormer",
                add(json!({ "start": [10, 1], "angle_deg": 180, "eave_height": 6 })),
            ),
            // SEQ-10.
            (
                "dormer_direction",
                "transform_items",
                json!({ "items": item, "op": "move", "dx": 0, "dy": 6 }),
            ),
            (
                "dormer_direction",
                "transform_items",
                json!({ "items": item, "op": "move", "dx": 0, "dy": 1.6, "copies": 3 }),
            ),
            (
                "dormer_direction",
                "transform_items",
                json!({ "items": item, "op": "rotate", "deg": 180 }),
            ),
            // OBJ-04.
            (
                "dormer_below_roof",
                "transform_items",
                json!({ "items": item, "op": "move", "dx": 0, "dy": 2, "follow_roof": false }),
            ),
            (
                "dormer_below_roof",
                "transform_items",
                json!({ "items": item, "op": "move", "dx": 0, "dy": 1.5, "copies": 3, "follow_roof": false }),
            ),
        ],
    );
}

#[test]
fn a_chimney_or_opening_no_roof_has_is_refused_and_saves_nothing() {
    let mut s = server();
    let id = house(&mut s);
    call(
        &mut s,
        &id,
        "add_object",
        json!({ "kind": "chimney", "x": 3, "y": 1 }),
    )
    .unwrap();
    let add = |kind: &str, w: f64, d: f64| json!({ "kind": kind, "x": 8, "y": 1, "width": w, "depth": d });
    all_refused(
        &mut s,
        &id,
        &[
            (
                "chimney_height",
                "add_object",
                json!({ "kind": "chimney", "x": 8, "y": 1, "height": 60 }),
            ),
            (
                "chimney_height",
                "add_object",
                json!({ "kind": "chimney", "x": 8, "y": 1, "height": -1 }),
            ),
            (
                "chimney_height",
                "update_opening",
                json!({ "kind": "chimney", "index": 0, "height": -50 }),
            ),
            (
                "chimney_height",
                "update_opening",
                json!({ "kind": "chimney", "index": 0, "height": 500 }),
            ),
            ("0.05", "add_object", add("chimney", 0.001, 1.0)),
            ("0.05", "add_object", add("roof_opening", 2.0, 0.004)),
            ("0.05", "add_object", add("chimney", -0.6, -0.6)),
            (
                "0.05",
                "update_opening",
                json!({ "kind": "chimney", "index": 0, "width": 0.02 }),
            ),
            (
                "0.05",
                "set_openings",
                json!({ "chimneys": [{ "x": 8, "y": 1, "width": -0.6, "depth": 0.6, "height": 7 }] }),
            ),
            (
                "object_too_small",
                "set_openings",
                json!({ "roof_openings": [{ "corners": [[8, 1], [8.004, 1], [8.004, 3], [8, 3]] }] }),
            ),
            (
                "0.05",
                "add_object",
                json!({ "kind": "window", "x": 8, "y": 1, "width": 0.01, "height": 0.01 }),
            ),
        ],
    );
}

/// OBJ-14: a wide dormer whose first corner lies on the roof's very edge
/// gets its height from the middle of its front, and a narrow half-hipped
/// one a half-hip below its ridge. (A start beside the roof is refused,
/// INP-006.)
#[test]
fn a_dormer_gets_defaults_that_fit_it() {
    let mut s = server();
    let id = house(&mut s);
    call(
        &mut s,
        &id,
        "add_dormer",
        json!({ "kind": "shed", "start": [-0.5, 1], "width": 10 }),
    )
    .unwrap();
    let roof = 3.0 + 1.5 * 40f64.to_radians().tan();
    let d = &s.store.load(&id).unwrap().dormers[0];
    assert!(
        (d.edges[0].eave_height - (roof + 1.0)).abs() < 0.006,
        "{d:?}"
    );
    call(
        &mut s,
        &id,
        "add_dormer",
        json!({ "kind": "half_hip", "start": [9.5, 1], "width": 0.8 }),
    )
    .unwrap();
}

/// OBJ-04, OBJ-05: raising the eaves under a dormer is taken and told, and
/// its material can still be changed.
#[test]
fn a_dormer_a_wall_edit_buried_is_listed_and_stays_editable() {
    let mut s = server();
    let id = house(&mut s);
    call(
        &mut s,
        &id,
        "add_dormer",
        json!({ "kind": "gable", "start": [4, 1], "width": 2 }),
    )
    .unwrap();
    call(
        &mut s,
        &id,
        "update_edges",
        json!({ "part": 0, "changes": [{ "index": 0, "eave_height": 5 }, { "index": 2, "eave_height": 5 }] }),
    )
    .unwrap();
    let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
    let n = (c["input_notices"].as_array().unwrap().iter())
        .find(|n| n["kind"] == "dormer_below_roof")
        .unwrap_or_else(|| panic!("{}", c["input_notices"]));
    assert_eq!(n["object"], json!({ "kind": "dormer", "index": 0 }));
    call(
        &mut s,
        &id,
        "update_dormer",
        json!({ "index": 0, "material": 2 }),
    )
    .unwrap();
}

/// A chimney whose top suits the tall house is moved to the low one by the
/// user while the AI makes it higher: 25 m is 5 m over the tall roof and
/// 20 m too much over the low one.
fn two_houses() -> tectora_core::Project {
    let mut p = tectora_core::examples::find("gable").unwrap().project();
    let mut tall = p.parts[0].clone();
    for e in &mut tall.edges {
        e.start.x += 30.0;
        e.eave_height = 18.0;
    }
    p.parts.push(tall);
    p.chimneys.push(at(33.0, 22.0));
    p
}

fn at(x: f64, height: f64) -> Chimney {
    Chimney {
        corners: [(x, 1.0), (x + 0.6, 1.0), (x + 0.6, 1.6), (x, 1.6)]
            .map(|(x, y)| Point2::new(x, y))
            .to_vec(),
        height,
    }
}

#[test]
fn a_merged_job_is_judged_too() {
    let s = server();
    let p = two_houses();
    let id = s.store.save_as(None, &p, USER_ACTOR, "Created").unwrap();
    let (_, before) = s.load(&json!({ "id": id })).unwrap();
    let mut higher = before.clone();
    higher.chimneys[0].height = 25.0;
    let mut low = before.clone();
    low.chimneys[0] = at(3.0, 22.0);
    s.store
        .save_as(Some(id.clone()), &low, USER_ACTOR, "Moved")
        .unwrap();
    let e = s
        .commit(Some(&id), Some(&before), &higher, "AI raises it")
        .unwrap_err();
    assert!(
        e.contains("was changed in the app while this change was made")
            && e.contains("chimney_height: chimney 0")
            && e.contains("nothing was saved"),
        "{e}"
    );
    assert_eq!(s.store.load(&id).unwrap().chimneys, low.chimneys);
}

/// An input the calculation leaves out (`Project::problems`) is not new to
/// the job by any write: the first call was found by a fuzzer, saved with a
/// cheek whose eave lay under the ground, 20.1 m of side overhang down.
#[test]
fn a_dormer_with_a_new_input_problem_is_refused_and_saves_nothing() {
    let mut s = server();
    let r = s
        .call_tool(
            "create_from_example",
            &json!({ "example_id": "l-shape", "summary": "x" }),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    let found = json!({"angle_deg":-15.0,"front_overhang":0.886,"front_pitch_deg":83.574,"half_hip_height":9.413,"kind":"trapezoid","material":4,"overhang":1.28,"side_overhang":20.1,"start":[6.071,2.514],"wall_height":0.052});
    // Within the bound of the overhang a steep cheek does the same.
    let mut steep = found.clone();
    steep["side_overhang"] = json!(3);
    steep["pitch_deg"] = json!(80);
    steep["width"] = json!(0.3); // its ridge stays low
    steep["front_pitch_deg"] = json!(15);
    all_refused(
        &mut s,
        &id,
        &[
            ("dormer_overhang", "add_dormer", found),
            ("eave_negative: dormer", "add_dormer", steep),
        ],
    );
}

#[test]
fn a_revert_that_mixes_two_states_is_judged_too() {
    let mut s = server();
    let mut p = two_houses();
    p.chimneys[0].height = 26.0;
    let id = s.store.save_as(None, &p, USER_ACTOR, "Created").unwrap();
    // The AI lowers the chimney, the user moves it to the low house.
    call(
        &mut s,
        &id,
        "update_opening",
        json!({ "kind": "chimney", "index": 0, "height": 22 }),
    )
    .unwrap();
    let mut low = s.store.load(&id).unwrap();
    assert_eq!(low.chimneys[0].height, 22.0);
    low.chimneys[0].corners = at(3.0, 0.0).corners;
    s.store.save(Some(id.clone()), &low).unwrap();
    let e = call(&mut s, &id, "revert_last_change", json!({})).unwrap_err();
    assert!(
        e.starts_with("chimney_height: chimney 0") && e.contains("nothing was reverted"),
        "{e}"
    );
    assert_eq!(s.store.load(&id).unwrap().chimneys, low.chimneys);
    // Back on the tall house the revert is taken.
    low.chimneys[0].corners = at(33.0, 0.0).corners;
    s.store.save(Some(id.clone()), &low).unwrap();
    call(&mut s, &id, "revert_last_change", json!({})).unwrap();
    assert_eq!(s.store.load(&id).unwrap().chimneys[0].height, 26.0);
}

/// SEQ-01 through the store: a pitch break comes back under an eave the user
/// raised since.
#[test]
fn a_revert_that_breaks_a_wall_rule_is_refused() {
    let mut s = server();
    let id = house(&mut s);
    call(&mut s, &id, "update_edges", json!({ "part": 0, "changes": [{ "index": 0, "breaks": [{ "height": 4, "pitch_deg": 20 }] }] }))
        .unwrap();
    call(
        &mut s,
        &id,
        "update_edges",
        json!({ "part": 0, "changes": [{ "index": 0, "breaks": [] }] }),
    )
    .unwrap();
    let mut p = s.store.load(&id).unwrap();
    p.parts[0].edges[0].eave_height = 5.0;
    s.store.save(Some(id.clone()), &p).unwrap();
    let e = call(&mut s, &id, "revert_last_change", json!({})).unwrap_err();
    assert!(e.contains("break_below_eave"), "{e}");
    assert!(
        s.store.load(&id).unwrap().parts[0].edges[0]
            .breaks
            .is_empty()
    );
}

/// `INP-002`: a pitch break up to 5 mm below the eave is below it on every
/// route: an edit, a revert and a merged save. The eave itself is taken.
#[test]
fn a_break_a_hair_below_the_eave_is_refused_on_every_route() {
    let mut s = server();
    let id = house(&mut s);
    let breaks = |h: f64| json!({ "part": 0, "changes": [{ "index": 0, "breaks": [{ "height": h, "pitch_deg": 20 }] }] });
    all_refused(
        &mut s,
        &id,
        &[
            ("break_below_eave", "update_edges", breaks(2.998)),
            ("break_below_eave", "update_edges", breaks(2.9999999)),
        ],
    );
    for h in [3.001, 3.0] {
        call(&mut s, &id, "update_edges", breaks(h)).unwrap();
    }
    // The AI takes the break off, the user raises the eave by 2 mm.
    call(
        &mut s,
        &id,
        "update_edges",
        json!({ "part": 0, "changes": [{ "index": 0, "breaks": [] }] }),
    )
    .unwrap();
    let low = s.store.load(&id).unwrap();
    let mut raised = low.clone();
    raised.parts[0].edges[0].eave_height = 3.002;
    s.store.save(Some(id.clone()), &raised).unwrap();
    let kept = s.store.load(&id).unwrap();
    let e = call(&mut s, &id, "revert_last_change", json!({})).unwrap_err();
    assert!(e.contains("break_below_eave"), "{e}");
    assert_eq!(s.store.load(&id).unwrap(), kept);
    // An AI that read the job before that puts a break at the old eave.
    let mut ai = low.clone();
    ai.parts[0].edges[0].breaks = vec![tectora_core::model::PitchBreak {
        height: 3.0,
        pitch_deg: 20.0,
    }];
    let e = s
        .commit(Some(&id), Some(&low), &ai, "AI breaks the pitch")
        .unwrap_err();
    assert!(e.contains("break_below_eave"), "{e}");
    assert_eq!(s.store.load(&id).unwrap(), kept);
}

/// `set_part_height` takes an eave height finer than a millimetre where a
/// pitch break is at the eave: the break goes along and stays at it.
#[test]
fn an_eave_height_finer_than_a_millimetre_takes_the_break_at_the_eave_along() {
    let mut s = server();
    let id = house(&mut s);
    let wall = |x: u32, y: u32| json!({ "start": { "x": x, "y": y }, "pitch_deg": 40, "eave_height": 3, "overhang": 0 });
    let mut front = wall(0, 0);
    front["breaks"] = json!([{ "height": 3, "pitch_deg": 60 }]);
    let mut p = s.store.load(&id).unwrap();
    p.parts[0].edges =
        serde_json::from_value(json!([front, wall(10, 0), wall(10, 8), wall(0, 8)])).unwrap();
    s.store.save(Some(id.clone()), &p).unwrap();
    let finer = (0..20).map(|k| f64::from(200_043_719 + 30_000_000 * k) / 1e8);
    for eave in [3.0004, 3.1234, 27_182_818.0 / 1e7]
        .into_iter()
        .chain(finer)
    {
        let args = json!({ "part": 0, "eave_height": eave });
        // Heights are stored to the millimetre (HEIGHT-01): 3.0004 is the
        // 3.0 the house has, and the tool says so.
        let stored = (eave * 1000.0).round() / 1000.0;
        let r = call(&mut s, &id, "set_part_height", args);
        if stored == 3.0 {
            assert!(r.unwrap_err().contains("already has eave height 3 m"));
            continue;
        }
        r.unwrap_or_else(|e| panic!("{eave}: {e}"));
        let p = s.store.load(&id).unwrap();
        let e = &p.parts[0].edges[0];
        assert_eq!(e.eave_height, stored);
        assert!(e.breaks[0].height >= stored, "{eave}: {:?}", e.breaks);
        let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
        assert_eq!(c["total"]["roof_area_m2"], 112.85, "{eave}");
        // Each from 3.0 again.
        let back = json!({ "part": 0, "eave_height": 3 });
        call(&mut s, &id, "set_part_height", back).unwrap();
    }
}

/// Moved on from there by whole millimetres, without going back to one between:
/// two pairs, and 100 each that round down and up to the millimetre.
#[test]
fn an_eave_height_moved_on_by_whole_millimetres_takes_the_break_along() {
    let typed = |v: u32| f64::from(v) / 1e4;
    let chain = |last: u32| -> Vec<f64> {
        let at = |k: u32| typed(20_000 + 10 * ((k * k * 37 + k * 911) % 6000) + last);
        (0..=100).map(at).collect()
    };
    let (mut bad, mut moves) = (Vec::new(), 0);
    for chain in [
        vec![3.1234, 3.6234],
        vec![3.0004, 4.0004],
        chain(4),
        chain(6),
    ] {
        let mut s = server();
        let id = house(&mut s);
        let wall = |x: u32, y: u32| json!({ "start": { "x": x, "y": y }, "pitch_deg": 40, "eave_height": chain[0], "overhang": 0 });
        let mut front = wall(0, 0);
        front["breaks"] = json!([{ "height": chain[0], "pitch_deg": 60 }]);
        let mut p = s.store.load(&id).unwrap();
        p.parts[0].edges =
            serde_json::from_value(json!([front, wall(10, 0), wall(10, 8), wall(0, 8)])).unwrap();
        s.store.save(Some(id.clone()), &p).unwrap();
        for &eave in &chain[1..] {
            moves += 1;
            let args = json!({ "part": 0, "eave_height": eave });
            if let Err(e) = call(&mut s, &id, "set_part_height", args) {
                bad.push(format!("{eave}: {e}"));
                continue;
            }
            let p = s.store.load(&id).unwrap();
            let e = &p.parts[0].edges[0];
            let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
            let total = &c["total"];
            let broken = total["lines_by_dacad_code_m"].get("c").is_some();
            // Heights are stored to the millimetre (HEIGHT-01).
            let stored = (eave * 1000.0).round() / 1000.0;
            if e.eave_height != stored
                || e.breaks[0].height < stored
                || total["roof_area_m2"] != 112.85
                || broken
            {
                bad.push(format!("{eave}: {:?} {total}", e.breaks));
            }
        }
    }
    let first = bad[..bad.len().min(4)].join("\n");
    assert!(bad.is_empty(), "{} of {moves}:\n{first}", bad.len());
}

/// A job stored with such a break takes other edits, a move and a copy.
#[test]
fn a_stored_break_a_hair_below_the_eave_stops_no_other_tool() {
    let mut s = server();
    let id = house(&mut s);
    let mut p = s.store.load(&id).unwrap();
    p.parts[0].edges[0].breaks = vec![tectora_core::model::PitchBreak {
        height: 2.998,
        pitch_deg: 20.0,
    }];
    s.store.save(Some(id.clone()), &p).unwrap();
    for (tool, args) in [
        (
            "update_edges",
            json!({ "part": 0, "changes": [{ "index": 2, "overhang": 0.6 }] }),
        ),
        (
            "transform_part",
            json!({ "part": 0, "op": "move", "dx": 1, "dy": 2 }),
        ),
        (
            "transform_part",
            json!({ "part": 0, "op": "move", "dx": 30, "dy": 0, "copies": 1 }),
        ),
    ] {
        call(&mut s, &id, tool, args.clone()).unwrap_or_else(|e| panic!("{tool} {args}: {e}"));
    }
    let after = s.store.load(&id).unwrap();
    for part in &after.parts {
        assert_eq!(part.edges[0].breaks, p.parts[0].edges[0].breaks);
    }
    assert_eq!(after.parts.len(), 2);
}

/// `section.above_roof` in `get_project` is the height `calc` warns of: a
/// ridge of 7.276 + 1 m over the house's 3 + 4.5 tan 40 = 6.776 m, a shed roof
/// that meets the roof plane beyond the ridge, and none for a low dormer.
#[test]
fn a_dormers_section_says_how_far_it_rises_above_the_roof() {
    let mut s = server();
    let id = house(&mut s);
    for (kind, x, width, eave) in [
        ("gable", 4.0, 2.0, 7.276),
        ("gable", 8.0, 2.0, 5.276),
        ("shed", 1.0, 1.5, 6.5),
    ] {
        let args = json!({ "kind": kind, "start": [x, 1], "width": width, "eave_height": eave });
        call(&mut s, &id, "add_dormer", args).unwrap();
    }
    let p = s.call_tool("get_project", &json!({ "id": id })).unwrap();
    let above = |i: usize| p["dormers"][i]["section"]["above_roof"].as_f64();
    assert_eq!(above(0), Some(1.5));
    assert_eq!(above(1), None);
    let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
    let warned: Vec<(u64, f64)> = (c["parts"][0]["warnings"].as_array().unwrap().iter())
        .filter(|w| w["kind"] == "dormer_above_roof")
        .map(|w| (w["dormer"].as_u64().unwrap(), w["value"].as_f64().unwrap()))
        .collect();
    assert_eq!(warned.len(), 2, "{warned:?}");
    for (i, value) in warned {
        let a = above(i as usize).unwrap();
        assert!((a - value).abs() < 1e-3, "dormer {i}: {a} {value}");
    }
}

/// OBJ-03: a shed dormer as steep as its roof runs to the back eave: refused
/// by add and update, and `section.above_roof` is the calculated height.
#[test]
fn a_shed_dormer_as_steep_as_its_roof_is_refused_and_measured_as_built() {
    let mut s = server();
    let id = house(&mut s);
    let shed = |front: f64, wall: f64| json!({ "kind": "shed", "start": [4, 1], "width": 2, "front_pitch_deg": front, "wall_height": wall });
    let (low, high) = (shed(15.0, 0.3), "dormer_too_high");
    let first = call(&mut s, &id, "add_dormer", low).unwrap();
    assert_eq!(first["dormer"]["section"]["above_roof"], Value::Null);
    let to = |front: f64| json!({ "index": 0, "kind": "shed", "front_pitch_deg": front });
    let mut calls: Vec<(&str, &str, Value)> = Vec::new();
    for front in [41.0, 45.0, 60.0, 89.0] {
        calls.push((high, "add_dormer", shed(front, 1.0)));
        calls.push((high, "update_dormer", to(front)));
    }
    all_refused(&mut s, &id, &calls);
    // Flatter it meets the roof plane beyond the ridge, about 1 m above it.
    let flatter = json!({ "index": 0, "front_pitch_deg": 25, "wall_height": 1.6 });
    let r = call(&mut s, &id, "update_dormer", flatter).unwrap();
    let told = r["dormer"]["section"]["above_roof"].as_f64().unwrap();
    assert!((0.5..2.0).contains(&told), "{told}");
    // And a stored one of 60 degrees, as the calculation builds it.
    for steep in [false, true] {
        if steep {
            let mut p = s.store.load(&id).unwrap();
            p.dormers[0].edges[1].pitch_deg = 60.0;
            s.store.save(Some(id.clone()), &p).unwrap();
        }
        let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
        let warned = (c["parts"][0]["warnings"].as_array().unwrap().iter())
            .find(|w| w["kind"] == "dormer_above_roof")
            .unwrap();
        let p = s.call_tool("get_project", &json!({ "id": id })).unwrap();
        let above = p["dormers"][0]["section"]["above_roof"].as_f64().unwrap();
        assert!((warned["value"].as_f64().unwrap() - above).abs() < 1e-3);
        assert!(if steep { above > 8.0 } else { above == told }, "{above}");
    }
}

/// OBJ-07, SEQ-06, NEW-OBJ-01: what the job holds goes along.
#[test]
fn a_stored_fault_goes_with_its_building_and_its_slope() {
    let mut s = server();
    let id = house(&mut s);
    let add = json!({ "kind": "chimney", "x": 3, "y": 2, "width": 0.6, "depth": 0.6, "height": 0 });
    let chimney = json!([{ "kind": "chimney", "index": 0 }]);
    call(&mut s, &id, "add_object", add).unwrap();
    for args in [
        json!({ "items": chimney, "op": "move", "dx": 0, "dy": -0.5 }),
        json!({ "items": chimney, "op": "move", "dx": 0, "dy": -1, "copies": 1 }),
    ] {
        call(&mut s, &id, "transform_items", args).unwrap();
    }
    let place = json!({ "kind": "chimney", "index": 0, "from_eave": 0.5 });
    call(&mut s, &id, "place_item", place).unwrap();
    // Deeper than it lay it is not put.
    all_refused(
        &mut s,
        &id,
        &[(
            "chimney_height",
            "update_opening",
            json!({ "kind": "chimney", "index": 0, "height": -5 }),
        )],
    );

    let id = house(&mut s);
    let dormer = json!({ "kind": "gable", "start": [0.5, 2], "width": 2 });
    call(&mut s, &id, "add_dormer", dormer).unwrap();
    let edges = json!({ "part": 0, "changes": [
        { "index": 0, "gable": true }, { "index": 2, "gable": true },
        { "index": 1, "pitch_deg": 40 }, { "index": 3, "pitch_deg": 40 }] });
    call(&mut s, &id, "update_edges", edges).unwrap();
    for deg in [5, 17, 21] {
        for op in ["rotate", "mirror"] {
            call(
                &mut s,
                &id,
                "transform_part",
                json!({ "part": 0, "op": op, "deg": deg }),
            )
            .unwrap();
        }
    }

    let id = house(&mut s);
    call(
        &mut s,
        &id,
        "add_dormer",
        json!({ "kind": "gable", "start": [8, 1], "width": 2 }),
    )
    .unwrap();
    let tall =
        json!({ "shape": "gable", "length": 14, "width": 10, "eave_height": 9, "at": [30, -1] });
    call(&mut s, &id, "add_shape_part", tall).unwrap();
    let r = call(
        &mut s,
        &id,
        "transform_part",
        json!({ "part": 0, "op": "move", "dx": 31, "dy": 0 }),
    )
    .unwrap();
    assert!(
        r["input_notices"].to_string().contains("dormer_below_roof"),
        "{r}"
    );
}

/// OBJ-02, OBJ-08, OBJ-09, NEW-OBJ-02: a steep dormer, an object that takes a
/// flat roof and a chimney typed before there was a roof are told; a window
/// too small may grow.
#[test]
fn what_no_roof_has_is_told_on_every_roof() {
    let mut s = server();
    let id = house(&mut s);
    let kinds = |r: &Value| -> Vec<String> {
        (r["input_notices"].as_array().into_iter().flatten())
            .map(|n| n["kind"].as_str().unwrap_or_default().to_string())
            .collect()
    };
    let steep = |deg: f64| json!({ "kind": "gable", "start": [4, 1], "width": 1, "wall_height": 0.2, "pitch_deg": deg });
    let r = call(&mut s, &id, "add_dormer", steep(75.0)).unwrap();
    assert_eq!(kinds(&r), Vec::<String>::new());
    let r = call(
        &mut s,
        &id,
        "update_dormer",
        json!({ "index": 0, "pitch_deg": 75.1 }),
    )
    .unwrap();
    assert_eq!(kinds(&r), ["unusual_pitch"]);

    let mut p = s.store.load(&id).unwrap();
    p.dormers.clear();
    p.windows.push(tectora_core::model::RoofWindow {
        x: 3.0,
        y: 1.0,
        width: 0.02,
        height: 1.0,
    });
    s.store.save(Some(id.clone()), &p).unwrap();
    let wider = |w: f64| json!({ "kind": "window", "index": 0, "width": w });
    call(&mut s, &id, "update_opening", wider(0.03)).unwrap();
    assert!(call(&mut s, &id, "update_opening", wider(0.01)).is_err());

    let id = house(&mut s);
    call(
        &mut s,
        &id,
        "set_roof_options",
        json!({ "flat_roof": true }),
    )
    .unwrap();
    let big = json!({ "kind": "chimney", "x": -0.45, "y": -0.45, "width": 12.9, "depth": 8.9, "height": 4 });
    let r = call(&mut s, &id, "add_object", big).unwrap();
    assert_eq!(kinds(&r), ["unusual_object_size"]);

    let id = house(&mut s);
    let long = |edge: Value| {
        let mut second = edge.clone();
        let mut first = edge;
        (first["index"], second["index"]) = (json!(0), json!(2));
        json!({ "part": 0, "changes": [first, second] })
    };
    call(&mut s, &id, "update_edges", long(json!({ "gable": true }))).unwrap();
    let high =
        json!({ "kind": "chimney", "x": 3, "y": 1, "width": 0.6, "depth": 0.6, "height": 99999 });
    call(&mut s, &id, "add_object", high).unwrap();
    let r = call(
        &mut s,
        &id,
        "update_edges",
        long(json!({ "pitch_deg": 40 })),
    )
    .unwrap();
    assert_eq!(kinds(&r), ["chimney_too_high"]);
}

/// A dormer made a shed or trapezoid one gets the front pitch of a new one, as
/// in the editor; a pitch given is taken as given.
#[test]
fn a_dormer_made_a_shed_one_gets_a_usual_front_pitch() {
    let mut s = server();
    let id = house(&mut s);
    call(
        &mut s,
        &id,
        "add_dormer",
        json!({ "kind": "hip", "start": [4, 1], "width": 2 }),
    )
    .unwrap();
    for kind in ["trapezoid", "hip", "shed"] {
        let args = json!({ "index": 0, "kind": kind });
        let r = call(&mut s, &id, "update_dormer", args).unwrap();
        if kind != "hip" {
            assert_eq!(r["dormer"]["front_pitch_deg"], 15.0, "{kind}");
        }
    }
    let given = json!({ "index": 0, "kind": "trapezoid", "front_pitch_deg": 20 });
    let r = call(&mut s, &id, "update_dormer", given).unwrap();
    assert_eq!(r["dormer"]["front_pitch_deg"], 20.0);
    // From one to the other it keeps its own.
    let r = call(
        &mut s,
        &id,
        "update_dormer",
        json!({ "index": 0, "kind": "shed" }),
    )
    .unwrap();
    assert_eq!(r["dormer"]["front_pitch_deg"], 20.0);
}

/// HUNTC-003, OBJ-07: a stored window larger than its face stands in the way of
/// no other and excuses none; a chimney without a height goes down with its
/// building.
#[test]
fn a_stored_fault_is_judged_by_itself() {
    let mut s = server();
    let id = house(&mut s);
    // 77.4 m2 on a slope of 76.37, a little over the ridge.
    let mut p = s.store.load(&id).unwrap();
    p.windows.push(tectora_core::model::RoofWindow {
        x: -0.45,
        y: -0.45,
        width: 12.9,
        height: 6.0,
    });
    s.store.save(Some(id.clone()), &p).unwrap();
    let window = |x: f64, y: f64, w: f64, h: f64| json!({ "kind": "window", "x": x, "y": y, "width": w, "height": h });
    all_refused(
        &mut s,
        &id,
        &[(
            "larger than what is left",
            "add_object",
            window(12.45, 8.45, 12.9, 6.0),
        )],
    );
    let smaller = json!({ "kind": "window", "index": 0, "height": 5.98 });
    call(&mut s, &id, "update_opening", smaller).unwrap();

    let id = house(&mut s);
    let low = json!({ "kind": "chimney", "x": 3, "y": 1, "width": 0.6, "depth": 0.6, "height": 0 });
    call(&mut s, &id, "add_object", low).unwrap();
    call(
        &mut s,
        &id,
        "set_part_height",
        json!({ "part": 0, "height": 1 }),
    )
    .unwrap();
    assert_eq!(s.store.load(&id).unwrap().chimneys[0].height, -2.0);
}

/// `PAR-004`: a write that leaves a chimney far too high, or takes a building
/// under a higher roof, answers with the notices and warnings of `calc`.
#[test]
fn a_write_that_leaves_an_odd_object_answers_as_calc_does() {
    let mut s = server();
    let id = house(&mut s);
    call(
        &mut s,
        &id,
        "add_dormer",
        json!({ "kind": "gable", "start": [8, 1], "width": 2 }),
    )
    .unwrap();
    call(
        &mut s,
        &id,
        "add_object",
        json!({ "kind": "chimney", "x": 3, "y": 1, "width": 0.6, "depth": 0.6 }),
    )
    .unwrap();
    let tall =
        json!({ "shape": "gable", "length": 14, "width": 10, "eave_height": 9, "at": [30, -1] });
    call(&mut s, &id, "add_shape_part", tall).unwrap();
    let mut p = s.store.load(&id).unwrap();
    p.chimneys[0].height = 60.0;
    s.store.save(Some(id.clone()), &p).unwrap();
    for (kind, tool, args) in [
        ("chimney_too_high", "update_job", json!({ "notes": "n" })),
        (
            "chimney_too_high",
            "transform_items",
            json!({ "op": "move", "items": [{ "kind": "chimney", "index": 0 }], "dx": 0.5, "dy": 0 }),
        ),
        (
            "dormer_below_roof",
            "transform_part",
            json!({ "part": 0, "op": "move", "dx": 31, "dy": 0 }),
        ),
    ] {
        let r = call(&mut s, &id, tool, args).unwrap();
        let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
        assert!(r["input_notices"].to_string().contains(kind), "{tool}: {r}");
        assert_eq!(r["input_notices"], c["input_notices"], "{tool}");
    }
}

/// OBJ-14: a shed dormer given no front pitch is one its roof can carry,
/// also when a dormer is made one; a pitch given is taken as given.
#[test]
fn a_shed_dormer_without_a_pitch_suits_a_shallow_roof() {
    let mut s = server();
    let mut said = Vec::new();
    for pitch in [5, 10, 12, 15, 18, 20, 40, 60] {
        let args = json!({ "name": "House", "type": "gable", "length": 12, "width": 8, "pitch_deg": pitch, "eave_height": 3, "overhang": 0.5, "summary": "x" });
        let r = s.call_tool("create_standard_roof", &args).unwrap();
        let id = r["id"].as_str().unwrap().to_string();
        let shed = json!({ "kind": "shed", "start": [4, 1], "width": 2 });
        let r = call(&mut s, &id, "add_dormer", shed.clone()).unwrap();
        let front = r["dormer"]["front_pitch_deg"].as_f64().unwrap();
        assert!(front < f64::from(pitch), "{pitch} {front}");
        said.push(front);
        // The gable dormer beside it, made a shed one, gets the same.
        let gable = json!({ "kind": "gable", "start": [8, 1], "width": 2 });
        call(&mut s, &id, "add_dormer", gable).unwrap();
        let to = json!({ "index": 1, "kind": "shed" });
        let r = call(&mut s, &id, "update_dormer", to).unwrap();
        assert_eq!(r["dormer"]["front_pitch_deg"], front, "{pitch}");
        // One it has or is given stays.
        let r = call(
            &mut s,
            &id,
            "update_dormer",
            json!({ "index": 1, "front_pitch_deg": 4.5 }),
        );
        assert_eq!(r.unwrap()["dormer"]["front_pitch_deg"], 4.5);
        let to = json!({ "index": 1, "kind": "shed", "width": 1.8 });
        let r = call(&mut s, &id, "update_dormer", to).unwrap();
        assert_eq!(r["dormer"]["front_pitch_deg"], 4.5);
        if pitch == 15 {
            let mut given = shed;
            given["front_pitch_deg"] = json!(15);
            given["start"] = json!([1, 1]);
            all_refused(&mut s, &id, &[("dormer_too_high", "add_dormer", given)]);
        }
    }
    assert_eq!(said[5..], [15.0; 3]);
}

/// SEQ-06, NEW2-OBJ-03: a chimney the narrower eaves left partly off the roof
/// and a window at the edge of a flat roof go with their building.
#[test]
fn an_object_at_the_roofs_edge_goes_with_its_building() {
    let mut s = server();
    let id = house(&mut s);
    let args =
        json!({ "kind": "chimney", "x": 3, "y": -0.4, "width": 0.6, "depth": 0.6, "height": 6 });
    call(&mut s, &id, "add_object", args).unwrap();
    let mut p = s.store.load(&id).unwrap();
    for e in &mut p.parts[0].edges {
        e.overhang = 0.1;
    }
    s.store.save(Some(id.clone()), &p).unwrap();
    for op in [
        json!({ "op": "move", "part": 0, "dx": 30, "dy": 0 }),
        json!({ "op": "rotate", "part": 0, "deg": 5 }),
    ] {
        call(&mut s, &id, "transform_part", op).unwrap();
    }
    let further = json!({ "kind": "chimney", "index": 0, "x": 60, "y": 60 });
    all_refused(
        &mut s,
        &id,
        &[("object_off_roof", "update_opening", further)],
    );
    let flat = house(&mut s);
    call(
        &mut s,
        &flat,
        "set_roof_options",
        json!({ "flat_roof": true }),
    )
    .unwrap();
    call(
        &mut s,
        &flat,
        "add_object",
        json!({ "kind": "window", "x": 0, "y": 0 }),
    )
    .unwrap();
    let turn = json!({ "op": "rotate", "part": 0, "deg": 61 });
    call(&mut s, &flat, "transform_part", turn).unwrap();
}

/// ARCH-011 (issue #114): 0 is no material. `update_dormer` made a dormer of
/// sheet metal one of tiles for it, where `update_edges` refuses it.
#[test]
fn a_dormer_material_of_0_is_refused_as_for_a_wall() {
    let mut s = server();
    let id = house(&mut s);
    let dormer = |more: Value| {
        let mut a = json!({ "kind": "gable", "start": [4, 1], "width": 2 });
        (a.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
        a
    };
    call(&mut s, &id, "add_dormer", dormer(json!({ "material": 2 }))).unwrap();
    let why = "material";
    for bad in [json!(0), json!(256), json!(-1), json!(1.5), json!("2")] {
        all_refused(
            &mut s,
            &id,
            &[
                (why, "update_dormer", json!({ "index": 0, "material": bad })),
                (
                    why,
                    "add_dormer",
                    dormer(json!({ "start": [8, 1], "material": bad })),
                ),
                (
                    why,
                    "update_edges",
                    json!({ "changes": [{ "index": 0, "material": bad }] }),
                ),
            ],
        );
    }
    // Left out or null, the dormer keeps its material.
    for keeps in [
        json!({ "width": 1.9 }),
        json!({ "width": 1.8, "material": null }),
    ] {
        let mut args = keeps;
        args["index"] = json!(0);
        call(&mut s, &id, "update_dormer", args).unwrap();
        let p = s.store.load(&id).unwrap();
        assert!(p.dormers[0].edges.iter().all(|e| e.material == 2));
    }
    call(
        &mut s,
        &id,
        "update_dormer",
        json!({ "index": 0, "material": 3 }),
    )
    .unwrap();
    let p = s.store.load(&id).unwrap();
    assert!(p.dormers[0].edges.iter().all(|e| e.material == 3));
}

/// TEST-002 (issue #115): a dormer plane from 89.999 degrees is a gable to
/// the calculation (`MODEL-005`), which leaves the dormer out. A write gives
/// none; one stored with it takes other changes and a pitch that puts it right.
#[test]
fn a_dormer_pitch_the_calculation_takes_for_a_gable_is_refused() {
    let mut s = server();
    let id = house(&mut s);
    call(
        &mut s,
        &id,
        "add_dormer",
        json!({ "kind": "gable", "start": [4, 1], "width": 2 }),
    )
    .unwrap();
    all_refused(
        &mut s,
        &id,
        &[
            (
                "dormer_pitch",
                "add_dormer",
                json!({ "kind": "gable", "start": [8, 1], "width": 2, "pitch_deg": 89.9995, "eave_height": 4.5 }),
            ),
            (
                "dormer_pitch",
                "update_dormer",
                json!({ "index": 0, "pitch_deg": 89.9995 }),
            ),
        ],
    );
    let mut p = s.store.load(&id).unwrap();
    let n = p.dormers[0].edges.len();
    for i in [0, n - 1] {
        p.dormers[0].edges[i].pitch_deg = 89.9995;
    }
    (s.store.save_as(Some(id.clone()), &p, USER_ACTOR, "x")).unwrap();
    let item = json!([{ "kind": "dormer", "index": 0 }]);
    let args = json!({ "items": item, "op": "move", "dx": 1, "dy": 0 });
    call(&mut s, &id, "transform_items", args).unwrap();
    let p = s.store.load(&id).unwrap();
    assert_eq!(p.dormers[0].edges[0].pitch_deg, 89.9995);
    assert_eq!(p.dormers[0].edges[0].start.x, 5.0);
    let args = json!({ "index": 0, "kind": "gable", "pitch_deg": 45, "eave_height": 4.5 });
    call(&mut s, &id, "update_dormer", args).unwrap();
    let (_, calc) = roof_area(&mut s, &id);
    assert!(
        !calc.to_string().contains("dormer_not_calculated"),
        "{calc}"
    );
}

/// The roof area `calc` gives, m2, with its whole answer.
fn roof_area(s: &mut Server, id: &str) -> (f64, Value) {
    let r = s.call_tool("calc", &json!({ "id": id })).unwrap();
    (r["total"]["roof_area_m2"].as_f64().unwrap(), r)
}

fn description(tool: &str) -> String {
    let tools = crate::tools::tools();
    let t = (tools.as_array().unwrap().iter()).find(|t| t["name"] == tool);
    t.unwrap()["description"].as_str().unwrap().to_string()
}

/// GEO-005: the `calc` description says that a window with `no_face` is in
/// neither figure, and promises the list's whole window only for the others.
#[test]
fn the_calc_description_tells_a_window_on_no_face_apart() {
    let text = description("calc");
    let at = text.find("`window_past_face`").unwrap();
    let clause = &text[at..at + text[at..].find("`tower_roof_blocked`").unwrap()];
    let (past, on_none) = clause.split_once("with `code` `no_face`").expect(clause);
    assert!(
        past.contains("export_list books the whole window"),
        "{past}"
    );
    assert!(!past.contains("ridge itself"), "{past}");
    for part in [
        "the ridge or the top edge of the roof",
        "export_list has no row for it either",
    ] {
        assert!(on_none.contains(part), "{on_none}");
    }
}

/// The guide with its line breaks taken out.
fn guide() -> String {
    let words: Vec<&str> = crate::GUIDE.split_whitespace().collect();
    words.join(" ")
}

/// UX-010 (issue #116, `MODEL-019`): a window of 2 x 2 m over the ridge of the
/// 12 x 8 m house of 40 degrees, its foot 0.5 m before the ridge in plan, takes
/// off the 1.31 m2 on its face, and the texts do not promise its 4 m2.
#[test]
fn a_window_over_the_ridge_deducts_what_the_guide_says() {
    let mut s = server();
    let id = house(&mut s);
    let (bare, _) = roof_area(&mut s, &id);
    let window = json!({ "windows": [{ "x": 5, "y": 3.5, "width": 2, "height": 2 }] });
    call(&mut s, &id, "set_openings", window).unwrap();
    let (less, r) = roof_area(&mut s, &id);
    let on_face = 2.0 * 0.5 / 40f64.to_radians().cos();
    assert!((bare - less - on_face).abs() < 0.011, "{bare} {less}");
    assert!(r.to_string().contains("window_past_face"), "{r}");
    for text in [guide(), description("set_openings")] {
        assert!(!text.contains("deducts width × height"), "{text}");
        assert!(!text.contains("deduct width × height"), "{text}");
        assert!(text.contains("what of it lies on its roof face"), "{text}");
    }
}

/// UX-011 (issue #116, `INP-007`): a front off the eave is calculated, up to
/// 45 degrees off the fall line; the guide said that a fraction of a degree
/// makes the calculation fail.
#[test]
fn a_dormer_turned_off_the_eave_is_calculated_as_the_guide_says() {
    let mut s = server();
    let id = house(&mut s);
    let (bare, _) = roof_area(&mut s, &id);
    for kind in ["gable", "shed"] {
        for deg in [0.3, 15.0, 44.0] {
            let d = json!({ "kind": kind, "start": [5, 1], "width": 1.5, "angle_deg": deg });
            call(&mut s, &id, "add_dormer", d).unwrap_or_else(|e| panic!("{kind} {deg}: {e}"));
            let (area, r) = roof_area(&mut s, &id);
            assert!(r["parts"][0].get("error").is_none(), "{kind} {deg}: {r}");
            assert!(
                !r.to_string().contains("dormer_not_calculated"),
                "{kind} {deg}: {r}"
            );
            assert!((area - bare).abs() > 0.05, "{kind} {deg}: {area} {bare}");
            let gone = json!({ "items": [{ "kind": "dormer", "index": 0 }] });
            call(&mut s, &id, "delete_items", gone).unwrap();
        }
    }
    let guide = guide();
    assert!(!guide.contains("off the eave makes the calculation fail"));
    assert!(guide.contains("up to 45° off the fall line"));
}

/// UX-012 (issue #116, `MODEL-019`, `MODEL-020`): the core cuts an inward
/// corner out as drawn and counts a dormer above the roof as built, so `calc`
/// tells no one to split the one or that the other's figures are too large.
#[test]
fn the_calc_description_names_no_limit_of_the_former_core() {
    let calc = description("calc");
    assert!(!calc.contains("non_convex_opening"), "{calc}");
    assert!(!calc.contains("split them"), "{calc}");
    assert!(!calc.contains("area and lines too large"), "{calc}");
    assert!(calc.contains("inward corner is cut out as drawn"), "{calc}");
}

/// Issue #133: the descriptions name the line rows by covering the tools
/// answer, and no list that is never in the answer (ADR-0015).
#[test]
fn the_calc_descriptions_name_the_rows_by_covering() {
    let calc = description("calc");
    assert!(calc.contains("covering_lines_m"), "{calc}");
    assert!(description("calc_breakdown").contains("`coverings`"));
}
