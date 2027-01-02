//! OUTLINE-01 over MCP: what `set_outline` and `edit_walls` answer when an
//! outline is moved and changed in one call, or only changed in place.

use serde_json::{Value, json};
use tectora_core::Project;

use super::session::server;
use crate::Server;

type Xy = [f64; 2];

fn call(s: &mut Server, tool: &str, id: &str, mut args: Value) -> Value {
    args["id"] = json!(id);
    args["summary"] = json!("x");
    s.call_tool(tool, &args)
        .unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
}

/// A house of 40 degrees from 3 m with 0.5 m of overhang; past the gables
/// `on` the roof goes on.
fn house(s: &mut Server, points: &[Xy], gables: &[usize], on: &[usize]) -> String {
    let edges: Vec<Value> = (0..points.len())
        .map(|i| match gables.contains(&i) {
            true => json!({ "gable": true, "roof_continues": on.contains(&i) }),
            false => json!({}),
        })
        .collect();
    let r = s
        .call_tool(
            "create_project",
            &json!({ "name": "House", "summary": "x", "parts": [{ "points": points, "edges": edges,
                "defaults": { "pitch_deg": 40, "eave_height": 3, "overhang": 0.5 } }] }),
        )
        .unwrap();
    r["id"].as_str().unwrap().to_string()
}

/// The changes of `roof_continues` an answer tells: wall, before, after.
fn told(answer: &Value) -> Vec<(u64, bool, bool)> {
    let changes = answer["changes"].as_array().expect("changes");
    (changes.iter())
        .filter(|c| c["field"] == "roof_continues")
        .map(|c| {
            let on = |k: &str| c[k].as_bool().unwrap();
            (c["edge"].as_u64().unwrap(), on("before"), on("after"))
        })
        .collect()
}

/// The walls of the job past which the roof goes on, from corner to corner.
fn continuing(p: &Project) -> Vec<(Xy, Xy)> {
    let e = &p.parts[0].edges;
    let at = |i: usize| [e[i % e.len()].start.x, e[i % e.len()].start.y];
    (0..e.len())
        .filter(|&i| e[i].roof_continues)
        .map(|i| (at(i), at(i + 1)))
        .collect()
}

/// N1: the stem of a T 3 m wider in place and a corner left out. The west
/// wall did not move: it stays the gable past which the roof goes on.
#[test]
fn a_wider_stem_in_place_leaves_the_west_gable_and_its_verge() {
    let mut s = server();
    let tee = [
        [0.0, 0.0],
        [2.0, 0.0],
        [4.0, 0.0],
        [4.0, -3.0],
        [8.0, -3.0],
        [8.0, 0.0],
        [18.0, 0.0],
        [18.0, 7.0],
        [13.0, 7.0],
        [0.0, 7.0],
    ];
    let id = house(&mut s, &tee, &[3, 6, 9], &[9]);
    let wider = json!([
        [0, 0],
        [4, 0],
        [4, -3],
        [11, -3],
        [11, 0],
        [21, 0],
        [21, 7],
        [16, 7],
        [0, 7]
    ]);
    let r = call(&mut s, "set_outline", &id, json!({ "points": wider }));
    let now = s.store.load(&id).unwrap();
    assert_eq!(continuing(&now), [([0.0, 7.0], [0.0, 0.0])]);
    assert_eq!(told(&r), []);
    assert!(r.get("new_walls").is_none(), "{r}");
    // By hand: 4 + 10 m of eave in the south, 3 m on each side of the stem,
    // 22 m in the north; ridges of 22 m and 7 m; 8 m of gable in plan with the
    // overhangs, two verges of 4 / cos 40 = 5.22 m.
    let q = &r["quantities"];
    assert_eq!(q["lines_by_dacad_code_m"]["T"], 42.0, "{q:#}");
    assert_eq!(q["lines_by_dacad_code_m"]["F"], 29.0, "{q:#}");
    assert_eq!(q["uncounted_lines_m"]["total"], 10.44, "{q:#}");
}

const L_CUT: [Xy; 7] = [
    [0.0, 0.0],
    [5.6, 0.0],
    [14.0, 0.0],
    [14.0, 5.0],
    [8.0, 5.0],
    [8.0, 12.0],
    [0.0, 12.0],
];

/// CODE-002: a corner deleted and two walls shifted in one `edit_walls`. The
/// east gable continues as before, and nothing is told of it.
#[test]
fn walls_shifted_with_a_corner_deleted_tell_no_flag_that_stayed() {
    let mut s = server();
    let id = house(&mut s, &L_CUT, &[2], &[2]);
    let ops = json!([
        { "op": "delete_point", "index": 1 },
        { "op": "shift_wall", "index": 0, "distance": 2 },
        { "op": "shift_wall", "index": 3, "distance": -2 },
    ]);
    let r = call(
        &mut s,
        "edit_walls",
        &id,
        json!({ "part": 0, "operations": ops }),
    );
    let now = s.store.load(&id).unwrap();
    assert_eq!(continuing(&now), [([14.0, -2.0], [14.0, 5.0])]);
    assert_eq!(told(&r), []);
}

/// Edits of the walls that change how many there are, on an L whose east gable
/// continues: where that wall still does, no change of the flag is told, and
/// where it is made one with a wall that did not, the loss is told once.
/// `update_edges` changes no count; it tells the flag it takes off.
#[test]
fn an_edit_of_the_walls_tells_only_the_flags_it_changes() {
    let mut s = server();
    let drop = |i: usize| json!({ "op": "delete_point", "index": i });
    let shift = |i: usize, by: f64| json!({ "op": "shift_wall", "index": i, "distance": by });
    let put =
        |i: usize, x: f64, y: f64| json!({ "op": "insert_point", "after": i, "x": x, "y": y });
    // Past the wall 2, (14,0)-(14,5), the roof goes on; the wall `end` after
    // the edit is its place.
    let stays = [
        ("south corner off", json!([drop(1)]), 1),
        ("and south out", json!([drop(1), shift(0, 2.0)]), 1),
        ("and inner in", json!([drop(1), shift(3, -2.0)]), 1),
        (
            "south out and inner in",
            json!([drop(1), shift(0, 2.0), shift(3, -2.0)]),
            1,
        ),
        ("and north out", json!([drop(1), shift(4, 3.0)]), 1),
        (
            "all round",
            json!([
                drop(1),
                shift(0, 1.0),
                shift(1, 1.0),
                shift(2, 1.0),
                shift(3, 1.0)
            ]),
            1,
        ),
        ("east out", json!([drop(1), shift(1, 6.0)]), 1),
        (
            "a corner put into the west wall, all moved up",
            json!([put(6, 0.0, 5.0), shift(3, 1.0), shift(5, 4.0)]),
            2,
        ),
        (
            "south rounded",
            json!([{ "op": "round_corner", "index": 0, "radius": 1, "segments": 4 }]),
            6,
        ),
        (
            "west bent",
            json!([{ "op": "bend_wall", "index": 6, "bulge": 1, "segments": 6 }]),
            2,
        ),
    ];
    let mut bad = Vec::new();
    for (what, ops, end) in stays {
        let id = house(&mut s, &L_CUT, &[2], &[2]);
        let args = json!({ "part": 0, "operations": ops });
        let r = call(&mut s, "edit_walls", &id, args);
        let e = s.store.load(&id).unwrap().parts[0].edges.clone();
        assert_ne!(e.len(), L_CUT.len(), "{what}");
        let on: Vec<usize> = (0..e.len()).filter(|&i| e[i].roof_continues).collect();
        if on != [end] || !told(&r).is_empty() {
            bad.push(format!(
                "{what}: {on:?} continue, want [{end}]; told {:?}",
                told(&r)
            ));
        }
    }
    // The gable in two pieces, the first of them continuing, made one.
    let mut halves = L_CUT.to_vec();
    halves.insert(3, [14.0, 2.0]);
    for (what, ops) in [
        ("two pieces made one", json!([drop(3)])),
        ("and inner in", json!([drop(3), shift(4, -2.0)])),
    ] {
        let id = house(&mut s, &halves, &[2, 3], &[2]);
        let args = json!({ "part": 0, "operations": ops });
        let r = call(&mut s, "edit_walls", &id, args);
        let left = continuing(&s.store.load(&id).unwrap());
        if !left.is_empty() || told(&r) != [(2, true, false)] {
            bad.push(format!("{what}: {left:?} continue, told {:?}", told(&r)));
        }
    }
    let id = house(&mut s, &L_CUT, &[2], &[2]);
    let args = json!({ "changes": [{ "index": 2, "roof_continues": false }] });
    let r = call(&mut s, "update_edges", &id, args);
    if told(&r) != [(2, true, false)] {
        bad.push(format!("update_edges: told {:?}", told(&r)));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The outlines of the sweep: name, old corners, gables, the flags and the new
/// corners in place. A corner inside a wall is left out, put in, or both in
/// other walls, a wall is bent, a corner of the house cut off.
type Case = (String, Vec<Xy>, Vec<usize>, Vec<usize>, Vec<Xy>);
fn cases() -> Vec<Case> {
    let shapes: [(&str, Vec<Xy>, Vec<usize>); 4] = [
        (
            "rectangle",
            vec![[0., 0.], [12., 0.], [12., 8.], [0., 8.]],
            vec![1, 3],
        ),
        (
            "L",
            vec![
                [0., 0.],
                [12., 0.],
                [12., 5.],
                [5., 5.],
                [5., 12.],
                [0., 12.],
            ],
            vec![1, 4],
        ),
        (
            "T",
            vec![
                [0., 0.],
                [14., 0.],
                [14., 5.],
                [10., 5.],
                [10., 11.],
                [5., 11.],
                [5., 5.],
                [0., 5.],
            ],
            vec![1, 4, 7],
        ),
        (
            "Z",
            vec![
                [0., 0.],
                [8., 0.],
                [8., 4.],
                [14., 4.],
                [14., 12.],
                [6., 12.],
                [6., 8.],
                [0., 8.],
            ],
            vec![1, 3, 5, 7],
        ),
    ];
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    // The point `s` along wall `k`, `out` m before it, as a corner after `k`.
    let with = |p: &[Xy], k: usize, s: f64, out: f64| -> Vec<Xy> {
        let (a, b) = (p[k], p[(k + 1) % p.len()]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let long = dx.hypot(dy);
        let at = [
            mm(a[0] + s * dx + out * dy / long),
            mm(a[1] + s * dy - out * dx / long),
        ];
        let mut q = p.to_vec();
        q.insert(k + 1, at);
        q
    };
    let mut out = Vec::new();
    for (name, shape, gables) in shapes {
        let n = shape.len();
        for k in 0..n {
            let cut = with(&shape, k, 0.4, 0.0);
            let cut_gables: Vec<usize> = (0..=n)
                .filter(|&i| gables.contains(&if i > k { i - 1 } else { i }))
                .collect();
            // The corner k cut off: a point on the wall after it and one on
            // the wall before it instead.
            let mut off = with(&shape, k, 0.2, 0.0);
            let (a, b) = (shape[k], shape[(k + n - 1) % n]);
            off[k] = [mm(0.8 * a[0] + 0.2 * b[0]), mm(0.8 * a[1] + 0.2 * b[1])];
            let kinds = [
                ("dropped", &cut, &cut_gables, shape.clone()),
                ("put", &shape, &gables, cut.clone()),
                ("bent", &shape, &gables, with(&shape, k, 0.4, 1.0)),
                ("cut off", &shape, &gables, off),
                (
                    "dropped and put",
                    &cut,
                    &cut_gables,
                    with(&shape, (k + 1) % n, 0.3, 0.0),
                ),
            ];
            for (kind, was, gables, now) in kinds {
                let mut flags: Vec<Vec<usize>> = gables.iter().map(|&g| vec![g]).collect();
                if was.len() > n && gables.contains(&k) {
                    flags.push(vec![k, k + 1]);
                }
                for on in flags {
                    out.push((
                        format!("{name}, {kind} at {k}, {on:?} continuing"),
                        was.clone(),
                        gables.clone(),
                        on,
                        now.clone(),
                    ));
                }
            }
        }
    }
    out
}

/// OUTLINE-01: `set_outline` with an outline moved and changed in one call
/// tells of the flags and of the new walls what it tells in place, and the
/// roof goes on past the same walls.
#[test]
fn a_moved_and_changed_outline_tells_the_flags_as_in_place() {
    let shifts = [
        [3.0, 0.0],
        [0.0, 3.0],
        [5.0, 2.0],
        [30.0, 5.0],
        [-7.0, -4.0],
        [0.5, 0.0],
    ];
    let mut bad = Vec::new();
    let (mut all, mut lost) = (0, 0);
    for (k, (what, was, gables, on, points)) in cases().into_iter().enumerate() {
        // A library of its own: one that grows makes every call slower.
        let mut s = server();
        let id = house(&mut s, &was, &gables, &on);
        let before = s.store.load(&id).unwrap();
        // The job as it was before each call.
        let mut outline = |by: Xy| {
            s.store.save(Some(id.clone()), &before).unwrap();
            let moved: Vec<Xy> = points
                .iter()
                .map(|p| [p[0] + by[0], p[1] + by[1]])
                .collect();
            let r = call(&mut s, "set_outline", &id, json!({ "points": moved }));
            let on: Vec<bool> = (s.store.load(&id).unwrap().parts[0].edges.iter())
                .map(|e| e.roof_continues)
                .collect();
            (told(&r), r["new_walls"].clone(), on)
        };
        let here = outline([0.0, 0.0]);
        lost += usize::from(!here.0.is_empty());
        // One of the shifts, the next one for the next case.
        let by = shifts[k % shifts.len()];
        all += 1;
        let gone = outline(by);
        if gone != here {
            bad.push(format!(
                "{what}, by {by:?}: told {:?}, new {}, in place {:?}, new {}",
                gone.0, gone.1, here.0, here.1
            ));
        }
    }
    assert!(lost > 0, "no flag is lost in place");
    let some = bad.iter().take(8).cloned().collect::<Vec<_>>().join("\n");
    assert!(bad.is_empty(), "{} of {all} wrong:\n{some}", bad.len());
}

/// M1d: a gable house moved by (20,5), 1 m longer and without the corner
/// inside its south wall, in one call: both gables stay, nothing is new.
#[test]
fn a_gable_house_moved_lengthened_and_losing_a_corner_keeps_both_gables() {
    let mut s = server();
    let was = [[0.0, 0.0], [4.8, 0.0], [12.0, 0.0], [12.0, 8.0], [0.0, 8.0]];
    let id = house(&mut s, &was, &[2, 4], &[]);
    let points = json!([[20, 5], [33, 5], [33, 13], [20, 13]]);
    let r = call(&mut s, "set_outline", &id, json!({ "points": points }));
    let e = s.store.load(&id).unwrap().parts[0].edges.clone();
    let gables: Vec<usize> = (0..4).filter(|&i| e[i].is_gable()).collect();
    assert_eq!(gables, [1, 3]);
    assert!(r.get("new_walls").is_none(), "{r}");
    // By hand: two eaves and a ridge of 13 m with 0.5 m at both ends.
    let q = &r["quantities"]["lines_by_dacad_code_m"];
    assert_eq!((&q["T"], &q["F"]), (&json!(28.0), &json!(14.0)), "{q}");
}

/// R9: another writer takes a building out of the job, puts one in first or
/// adds one while `set_outline` gives the second building its outline: both
/// changed the list, so nothing is saved and no flag is told of a wrong one.
#[test]
fn an_outline_given_while_another_writer_changes_the_buildings_saves_nothing() {
    for what in ["first taken out", "one put first", "one added"] {
        let mut s = server();
        let id = house(&mut s, &L_CUT, &[2], &[2]);
        let mut before = s.store.load(&id).unwrap();
        let farther = |by: f64, of: &tectora_core::RoofPart| {
            let mut p = of.clone();
            p.name = format!("{by} m north");
            p.edges.iter_mut().for_each(|e| e.start.y += by);
            p
        };
        let first = farther(40.0, &before.parts[0]);
        before.parts.insert(0, first);
        s.store.save(Some(id.clone()), &before).unwrap();
        let before = s.store.load(&id).unwrap();
        // What the tool makes of the job it loaded.
        let points = json!([[5, 2], [19, 2], [19, 7], [13, 7], [13, 14], [5, 14]]);
        let args = json!({ "part": 1, "points": points });
        call(&mut s, "set_outline", &id, args);
        let ours = s.store.load(&id).unwrap();
        let mut theirs = before.clone();
        let third = farther(80.0, &before.parts[1]);
        match what {
            "first taken out" => drop(theirs.parts.remove(0)),
            "one put first" => theirs.parts.insert(0, third),
            _ => theirs.parts.push(third),
        }
        s.store.save(Some(id.clone()), &theirs).unwrap();
        let theirs = s.store.load(&id).unwrap();
        let e = (s.commit_outline(&id, &before, &ours, 1, "x")).expect_err(what);
        assert!(e.contains("nothing was saved"), "{what}: {e}");
        assert_eq!(s.store.load(&id).unwrap(), theirs, "{what}");
    }
}
