//! Round 2 of hunt 2026-12-31-whole-mcp, package obj: the tools of the
//! objects on the roof (`tools/objects.rs`).

use serde_json::{Value, json};
use tectora_core::Project;
use tectora_core::edit::dormers::{host_roof, host_slope_in, parse_dormer, section};
use tectora_core::geom::Point2;
use tectora_core::model::ManualFace;

use super::session::server;
use crate::Server;
use crate::tools::tools;

/// The 12 x 8 m gable house, 40 degrees, eave 3 m, overhang 0.5 m.
fn house(s: &mut Server) -> String {
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "House", "type": "gable", "length": 12, "width": 8, "pitch_deg": 40,
                "eave_height": 3, "overhang": 0.5, "summary": "start" }),
        )
        .unwrap();
    r["id"].as_str().unwrap().to_string()
}

fn call(s: &mut Server, id: &str, tool: &str, args: &Value) -> Result<Value, String> {
    let mut args = args.clone();
    args["id"] = json!(id);
    args["summary"] = json!("x");
    s.call_tool(tool, &args)
}

fn ok(s: &mut Server, id: &str, tool: &str, args: &Value) -> Value {
    call(s, id, tool, args).unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
}

fn job(s: &Server, id: &str) -> Project {
    s.store.load(id).unwrap()
}

/// The refusal of `args`, with nothing saved.
fn refused(s: &mut Server, id: &str, tool: &str, args: &Value) -> String {
    let (before, log) = (job(s, id), s.store.activity(id).unwrap().len());
    let e = match call(s, id, tool, args) {
        Ok(r) => panic!("{tool} took {args}: {r}"),
        Err(e) => e,
    };
    assert_eq!(job(s, id), before, "{tool} saved {args}");
    assert_eq!(s.store.activity(id).unwrap().len(), log, "{tool} {args}");
    e
}

fn tool(name: &str) -> Value {
    let all = tools();
    let t = all.as_array().unwrap().iter().find(|t| t["name"] == name);
    t.unwrap().clone()
}

fn note(r: &Value) -> &str {
    r["note"].as_str().unwrap_or_default()
}

/// OBJ-02: a window keeps its place turned about itself, whatever the angle,
/// and the answer says so; about a `centre` it moves.
#[test]
fn a_turn_of_windows_alone_names_the_angle_as_not_used() {
    let mut s = server();
    let id = house(&mut s);
    for x in [3.0, 6.0] {
        let w = json!({ "kind": "window", "x": x, "y": 1.5 });
        ok(&mut s, &id, "add_object", &w);
    }
    let start = job(&s, &id);
    let one = json!([{ "kind": "window", "index": 0 }]);
    let turn = |items: &Value, deg: Value| json!({ "items": items, "op": "rotate", "deg": deg });
    for deg in [json!(30), json!(1e8)] {
        let r = ok(&mut s, &id, "transform_items", &turn(&one, deg));
        assert_eq!(r["saved"], false, "{r}");
        assert_eq!(r["not_used"], json!(["deg"]), "{r}");
        assert!(
            note(&r).starts_with("Nothing changed: `deg` is not used by a roof window"),
            "{r}"
        );
        assert_eq!(job(&s, &id), start);
    }
    // Beside an argument the operation does not use, both are named.
    let mut both = turn(&one, json!(30));
    both["dx"] = json!(1);
    let r = ok(&mut s, &id, "transform_items", &both);
    assert_eq!(r["not_used"], json!(["dx", "deg"]), "{r}");
    assert!(
        note(&r).contains("`dx`") && note(&r).contains("`deg`"),
        "{r}"
    );
    // Without an angle it is still no whole call.
    let none = json!({ "items": one, "op": "rotate" });
    let e = refused(&mut s, &id, "transform_items", &none);
    assert!(e.contains("missing argument `deg`"), "{e}");
    // About a pivot the window moves, and the angle is used.
    let mut about = turn(&one, json!(5));
    about["centre"] = json!([4, 1.5]);
    let r = ok(&mut s, &id, "transform_items", &about);
    assert!(r.get("not_used").is_none(), "{r}");
    assert_ne!(job(&s, &id).windows[0], start.windows[0]);
    // A chimney listed with the window turns, so the angle is used.
    let c = json!({ "kind": "chimney", "x": 9, "y": 1.5 });
    ok(&mut s, &id, "add_object", &c);
    let two = json!([{ "kind": "window", "index": 0 }, { "kind": "chimney", "index": 0 }]);
    let r = ok(&mut s, &id, "transform_items", &turn(&two, json!(10)));
    assert!(r.get("not_used").is_none(), "{r}");
}

/// OBJ-02: `follow_roof` of a move is used by what has a height (chimney,
/// dormer, line), and named for the others.
#[test]
fn follow_roof_is_named_where_no_listed_item_has_a_height() {
    let mut s = server();
    let id = house(&mut s);
    for o in [
        json!({ "kind": "window", "x": 2, "y": 1 }),
        json!({ "kind": "roof_opening", "x": 4, "y": 1 }),
        json!({ "kind": "chimney", "x": 7, "y": 1 }),
    ] {
        ok(&mut s, &id, "add_object", &o);
    }
    let t = json!({ "center": [9, 6], "width": 1, "base_height": 9 });
    ok(&mut s, &id, "set_tower", &t);
    let drawn = json!({ "faces": [{ "points": [[20, 0], [22, 0], [22, 2]] }],
        "lines": [{ "a": [20, 5, 1], "b": [22, 5, 1], "code": "T" }] });
    ok(&mut s, &id, "set_manual", &drawn);
    let d = json!({ "kind": "gable", "start": [9, 1.5], "width": 1.5 });
    ok(&mut s, &id, "add_dormer", &d);
    let start = job(&s, &id);
    for (kind, used, whose) in [
        ("window", false, "a roof window"),
        ("roof_opening", false, "a roof opening"),
        ("tower", false, "a tower"),
        ("manual_face", false, "a hand-drawn face"),
        ("chimney", true, ""),
        ("dormer", true, ""),
        ("manual_line", true, ""),
    ] {
        for follow in [json!(false), json!(true)] {
            let a = json!({ "items": [{ "kind": kind, "index": 0 }], "op": "move", "dx": 0.2,
                "follow_roof": follow });
            let r = ok(&mut s, &id, "transform_items", &a);
            assert_eq!(r["saved"], true, "{r}");
            if used {
                assert!(r.get("not_used").is_none(), "{kind}: {r}");
            } else {
                assert_eq!(r["not_used"], json!(["follow_roof"]), "{kind}: {r}");
                let said = format!("`follow_roof` is not used by {whose}.");
                assert!(note(&r).contains(&said), "{kind}: {r}");
            }
            s.store.save(Some(id.clone()), &start).unwrap();
        }
    }
    // Two such kinds are both named, and one chimney makes it used.
    let items = json!([{ "kind": "window", "index": 0 }, { "kind": "tower", "index": 0 }]);
    let mut a = json!({ "items": items, "op": "move", "dx": 0.2, "follow_roof": false });
    let r = ok(&mut s, &id, "transform_items", &a);
    assert!(
        note(&r).contains("not used by a roof window or a tower."),
        "{r}"
    );
    (a["items"].as_array_mut().unwrap()).push(json!({ "kind": "chimney", "index": 0 }));
    let r = ok(&mut s, &id, "transform_items", &a);
    assert!(r.get("not_used").is_none(), "{r}");
    let text = tool("transform_items")["description"].to_string();
    assert!(text.contains("or none of the listed items uses"), "{text}");
}

/// OBJ-08: the largest inward `bulge` the description gives is the one the
/// tool takes on tall and narrow tiers too, where the axis stops the curve.
#[test]
fn the_described_inward_limit_holds_for_tall_and_narrow_tiers() {
    let text = tool("set_tower")["inputSchema"]["properties"]["tiers"]["items"]["properties"]
        ["bulge"]["description"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        text.contains("(√a + √b)² / (4 · (1 + sin p))"),
        "the formula: {text}"
    );
    let mut s = server();
    let id = house(&mut s);
    for (width, rise, top, known) in [
        (3.0_f64, 4.0_f64, 3.0_f64, Some(1.5)),
        (3.0, 6.0, 0.5, Some(0.751)),
        (1.0, 6.0, 0.2, Some(0.262)),
        // What the other limit stops, a point and a tier leaning outward.
        (3.0, 1.0, 2.0, None),
        (3.0, 3.0, 0.0, None),
        (1.0, 6.0, 1.6, None),
        (3.0, 2.0, 5.0, None),
    ] {
        let run = (width - top) / 2.0;
        let chord = run.hypot(rise);
        let p = rise.atan2(run).to_degrees();
        let lean = if p > 90.0 { 180.0 - p } else { p };
        let ends = chord / 2.0 * (lean / 2.0).to_radians().tan();
        let axis = (width.sqrt() + top.sqrt()).powi(2) / (4.0 * (1.0 + p.to_radians().sin()));
        let most = ends.min(axis);
        let at = format!("{width} wide, rise {rise}, to {top}: {most}");
        if let Some(k) = known {
            assert!((most - k).abs() < 0.002, "{at}");
        }
        let tower = |bulge: f64| {
            json!({ "center": [6, 4], "width": width, "base_height": 9,
                "tiers": [{ "rise": rise, "top_width": top, "bulge": -bulge }] })
        };
        let start = job(&s, &id);
        call(&mut s, &id, "set_tower", &tower(most * 0.995))
            .unwrap_or_else(|e| panic!("{at}: {e}"));
        let e = refused(&mut s, &id, "set_tower", &tower(most * 1.015));
        assert!(e.contains("(tower_bulge)"), "{at}: {e}");
        s.store.save(Some(id.clone()), &start).unwrap();
    }
}

/// OBJ-13: a place past the range of a job names `x` or `y` and the range.
#[test]
fn an_object_out_of_range_names_the_coordinate_and_the_limit() {
    let mut s = server();
    let id = house(&mut s);
    for kind in ["chimney", "roof_opening", "window"] {
        for v in [1e5 + 1.0, 1e6, -1e6, 2e6, 1e9] {
            for (k, other) in [("x", "y"), ("y", "x")] {
                let a = json!({ "kind": kind, k: v, other: 1 });
                let e = refused(&mut s, &id, "add_object", &a);
                assert!(e.starts_with(&format!("`{k}` is out of range: ")), "{e}");
                assert!(e.contains("±100000"), "{e}");
                assert!(e.len() < 200, "{e}");
            }
        }
    }
    let rect = json!({ "x": 1e6, "y": 1, "width": 1, "depth": 1 });
    let e = refused(
        &mut s,
        &id,
        "set_openings",
        &json!({ "chimneys": [{ "x": 1, "y": 1, "width": 0.5, "depth": 0.5 }, rect] }),
    );
    assert!(e.starts_with("`chimneys[1]`: `x` is out of range: "), "{e}");
    assert!(e.contains("±100000"), "{e}");
}

/// R2-O1: every refusal of one object of a list names it as the call does.
#[test]
fn a_refused_opening_is_named_by_its_place_in_the_list() {
    let mut s = server();
    let id = house(&mut s);
    let good = json!({ "x": 4, "y": 1.5, "width": 0.5, "depth": 0.5 });
    let line = json!([[1, 1], [2, 1], [3, 1]]);
    let bow = json!([[1, 1], [2, 2], [2, 1], [1, 2]]);
    for (args, start) in [
        (
            json!({ "chimneys": [{ "corners": line }] }),
            "`chimneys[0]`: ",
        ),
        (
            json!({ "chimneys": [good, { "corners": bow }] }),
            "`chimneys[1]`: ",
        ),
        (
            json!({ "roof_openings": [{ "corners": [[6, 1], [7, 1], [7, 2]] }, { "corners": line }] }),
            "`roof_openings[1]`: ",
        ),
        (
            json!({ "windows": [{ "x": 1, "y": 1, "width": 1, "height": 1 },
                { "x": 3, "y": 1, "width": 0, "height": 1 }] }),
            "`windows[1]`: ",
        ),
    ] {
        let e = refused(&mut s, &id, "set_openings", &args);
        assert!(e.starts_with(start), "{args}: {e}");
    }
    // Two at once: each has its place.
    let two = json!({ "chimneys": [{ "corners": bow }], "roof_openings": [{ "corners": bow }] });
    let e = refused(&mut s, &id, "set_openings", &two);
    assert!(
        e.contains("`chimneys[0]`: ") && e.contains("`roof_openings[0]`: "),
        "{e}"
    );
}

fn flat(points: Value) -> Value {
    json!({ "faces": [{ "points": points, "pitch_deg": 0 }] })
}

/// R2-O2: the refusal of a crossing face says nothing of touching, which is
/// taken.
#[test]
fn the_refusal_of_a_crossing_face_does_not_forbid_touching() {
    let mut s = server();
    let id = house(&mut s);
    let bow = json!([[20, 0], [24, 4], [24, 0], [20, 4]]);
    let e = refused(&mut s, &id, "set_manual", &flat(bow));
    assert!(e.starts_with("face 0: its outline crosses itself"), "{e}");
    assert!(!e.contains("touches"), "{e}");
    assert!(e.contains("in order around the face"), "{e}");
}

/// R2-O3: an outline that runs twice round an area counts it twice: refused,
/// whichever way it turns; a stored one still opens and can be replaced.
#[test]
fn a_face_that_covers_its_area_twice_is_refused() {
    let mut s = server();
    let id = house(&mut s);
    let square = json!([[20, 0], [22, 0], [22, 2], [20, 2]]);
    let mut twice = square.as_array().unwrap().clone();
    twice.extend(twice.clone());
    let back: Vec<Value> = twice.iter().rev().cloned().collect();
    let inner = json!([
        [20, 0],
        [26, 0],
        [26, 6],
        [20, 6],
        [20, 0],
        [24, 2],
        [24, 4],
        [22, 4]
    ]);
    for points in [json!(twice), json!(back), inner] {
        let e = refused(&mut s, &id, "set_manual", &flat(points));
        assert!(
            e.starts_with("face 0: the outline covers part of its area twice"),
            "{e}"
        );
        assert!(e.contains("face_overlaps_itself"), "{e}");
    }
    ok(&mut s, &id, "set_manual", &flat(square.clone()));
    // A file that holds one (an older Tectora wrote it).
    let mut p = job(&s, &id);
    let corner = |v: &Value| Point2::new(v[0].as_f64().unwrap(), v[1].as_f64().unwrap());
    p.manual_faces = vec![ManualFace {
        points: twice.iter().map(corner).collect(),
        pitch_deg: 0.0,
        label: String::new(),
        material: 1,
    }];
    s.store.save(Some(id.clone()), &p).unwrap();
    s.call_tool("get_project", &json!({ "id": id })).unwrap();
    s.call_tool("calc", &json!({ "id": id })).unwrap();
    let c = json!({ "kind": "chimney", "x": 4, "y": 1.5 });
    ok(&mut s, &id, "add_object", &c);
    assert_eq!(job(&s, &id).manual_faces, p.manual_faces);
    ok(&mut s, &id, "set_manual", &flat(square));
    let text = tool("set_manual")["description"].to_string();
    assert!(text.contains("covers part of its area twice"), "{text}");
}

/// R2-O3: a loop that lies partly on the outline, far from the origin too,
/// counts as twice round; parts that only touch, and a slit of 1 cm, do not.
#[test]
fn only_a_face_with_area_covered_twice_is_told_apart_from_one_that_touches_itself() {
    use tectora_core::edit::check_manual_face;
    let face = |pts: &[(f64, f64)], (dx, dy): (f64, f64)| ManualFace {
        points: pts
            .iter()
            .map(|&(x, y)| Point2::new(x + dx, y + dy))
            .collect(),
        pitch_deg: 0.0,
        label: String::new(),
        material: 1,
    };
    // A star drawn through its five inner corners: its middle is covered twice.
    let star: Vec<(f64, f64)> = (0..5)
        .flat_map(|k| {
            let at = |deg: f64, r: f64| {
                let a = deg.to_radians();
                (r * a.cos(), r * a.sin())
            };
            let tip = 90.0 + 144.0 * f64::from(k);
            let inner = 2.0 * 18f64.to_radians().sin() / (2.0 * 54f64.to_radians().sin());
            [
                at(tip, 4.0),
                at(tip + 36.0, 4.0 * inner),
                at(tip + 108.0, 4.0 * inner),
            ]
        })
        .collect();
    let on_the_outline = [
        (0., 0.),
        (6., 0.),
        (6., 6.),
        (0., 6.),
        (0., 0.),
        (4., 0.),
        (4., 4.),
    ];
    let triangle_twice = [(0., 0.), (3., 0.), (0., 3.), (0., 0.), (3., 0.), (0., 3.)];
    let corner_to_corner = [
        (0., 0.),
        (2., 0.),
        (2., 2.),
        (4., 2.),
        (4., 4.),
        (2., 4.),
        (2., 2.),
        (0., 2.),
    ];
    let slit = [
        (0., 0.),
        (6., 0.),
        (6., 6.),
        (3.01, 6.),
        (3.01, 1.),
        (3., 1.),
        (3., 6.),
        (0., 6.),
    ];
    for at in [(0.0, 0.0), (99_000.123, -99_000.456)] {
        for (name, pts) in [
            ("star", &star[..]),
            ("on the outline", &on_the_outline),
            ("triangle", &triangle_twice),
        ] {
            let e = check_manual_face(&face(pts, at)).unwrap_err();
            assert_eq!(e.0, "face_overlaps_itself", "{name} at {at:?}");
        }
        for (name, pts) in [("squares", &corner_to_corner[..]), ("slit", &slit)] {
            assert_eq!(
                check_manual_face(&face(pts, at)),
                Ok(()),
                "{name} at {at:?}"
            );
        }
    }
}

/// DORM-06 (`INP-007`): other segments keep the front wall of a round dormer.
#[test]
fn other_segments_keep_the_front_wall_of_a_round_dormer() {
    let mut s = server();
    let id = house(&mut s);
    let d = json!({ "kind": "round", "start": [5, 1.5], "width": 2, "side_overhang": 0.5,
        "wall_height": 0.8 });
    ok(&mut s, &id, "add_dormer", &d);
    let wall = |s: &Server| {
        let p = job(s, &id);
        let d = parse_dormer(&p.dormers[0]);
        section(&d, host_slope_in(&host_roof(&p), &d).unwrap()).wall_height
    };
    let (was, eave) = (wall(&s), parse_dormer(&job(&s, &id).dormers[0]).eave_height);
    for segments in [2, 3, 8] {
        let a = json!({ "index": 0, "segments": segments });
        ok(&mut s, &id, "update_dormer", &a);
        let now = parse_dormer(&job(&s, &id).dormers[0]);
        assert_eq!(now.segments, segments);
        assert!((wall(&s) - was).abs() < 1.1e-3, "{segments}: {}", wall(&s));
    }
    // An eave given with them is taken as it is.
    let a = json!({ "index": 0, "segments": 3, "eave_height": eave + 0.1 });
    ok(&mut s, &id, "update_dormer", &a);
    let now = parse_dormer(&job(&s, &id).dormers[0]).eave_height;
    assert!((now - eave - 0.1).abs() < 1e-3, "{now}");
}

/// R2-O4: a chimney or opening without `rotation_deg` is turned along the
/// eave of the roof face under it, not along the nearest wall, which beside a
/// wing built into the house is the hidden wall of the wing.
#[test]
fn a_placed_object_is_turned_along_the_eave_of_its_face() {
    let mut s = server();
    let d = json!({ "pitch_deg": 40, "eave_height": 3, "overhang": 0 });
    let g = json!({ "gable": true });
    let r = s
        .call_tool(
            "create_project",
            &json!({ "name": "T", "summary": "x", "parts": [
                { "points": [[0, 0], [12, 0], [12, 8], [0, 8]], "defaults": d, "edges": [{}, g, {}, g] },
                { "points": [[3, -5], [8, -5], [8, 2], [3, 2]], "defaults": d, "edges": [g, {}, {}, {}] }
            ] }),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    let start = job(&s, &id);
    for (kind, side) in [("roof_opening", 1.0), ("chimney", 0.6)] {
        for (x, y, along) in [
            // The house's south slope beside the wing, its north slope and the
            // two slopes of the wing.
            (7.6, 1.9, [1.0, 0.0]),
            (10.0, 1.5, [1.0, 0.0]),
            (6.0, 6.5, [-1.0, 0.0]),
            (7.0, -3.0, [0.0, 1.0]),
            (4.0, -3.0, [0.0, -1.0]),
        ] {
            let a = json!({ "kind": kind, "x": x, "y": y });
            ok(&mut s, &id, "add_object", &a);
            let p = job(&s, &id);
            let c = p.chimneys.first().or(p.roof_openings.first()).unwrap();
            let (from, to) = (c.corners[0], c.corners[1]);
            assert_eq!((from.x, from.y), (x, y));
            let turned = [(to.x - from.x) / side, (to.y - from.y) / side];
            assert!(
                (turned[0] - along[0]).abs() < 1e-6 && (turned[1] - along[1]).abs() < 1e-6,
                "{kind} at ({x}, {y}): {turned:?}"
            );
            s.store.save(Some(id.clone()), &start).unwrap();
        }
    }
    let text = tool("add_object")["description"].to_string();
    assert!(
        text.contains("along the eave of the roof face under the point"),
        "{text}"
    );
}
