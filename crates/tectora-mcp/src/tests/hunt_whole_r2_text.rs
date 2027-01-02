//! Round 2 of hunt 2026-12-31-whole-mcp, package text: sentences of
//! `guide.md` and of the end-user skill that a client still followed into a
//! wrong result, each beside the tool's own answer where it can be asked,
//! and the names the skills quote.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tectora_core::Project;

use super::session::server;
use crate::{GUIDE, Server};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `text` without line breaks and emphasis.
fn flat(text: &str) -> String {
    let plain = text.replace("**", "");
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn skill(name: &str) -> String {
    let path = root().join(format!("integrations/skills/{name}/SKILL.md"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// What a client gets from `tectora_guide`.
fn guide(args: Value) -> String {
    let mut s = server();
    let v = s.call_tool("tectora_guide", &args).unwrap();
    let _ = std::fs::remove_dir_all(&s.store.dir);
    flat(v.as_str().expect("a text"))
}

#[track_caller]
fn says(what: &str, text: &str, needle: &str) {
    assert!(text.contains(needle), "{what} does not say `{needle}`");
}

/// `gone` is in no part of the guide and in neither skill.
#[track_caller]
fn nowhere(gone: &str) {
    for (what, text) in [
        ("guide.md", flat(GUIDE)),
        ("tectora-roof", flat(&skill("tectora-roof"))),
        ("tectora-roof-check", flat(&skill("tectora-roof-check"))),
    ] {
        assert!(!text.contains(gone), "{what} still says `{gone}`");
    }
}

fn call(s: &mut Server, id: &str, tool: &str, mut args: Value) -> Result<Value, String> {
    args["id"] = json!(id);
    args["summary"] = json!("s");
    s.call_tool(tool, &args)
}

/// A job with these buildings in a library of its own; its id.
fn job(s: &mut Server, parts: Value) -> String {
    let args = json!({ "name": "R2", "parts": parts, "summary": "s" });
    let r = s.call_tool("create_project", &args).unwrap();
    r["id"].as_str().unwrap().to_string()
}

fn done(s: &Server) {
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

/// A gable house 12 x 8 m with its ridge along x, without overhangs.
fn gable_house() -> Value {
    json!([{ "points": [[0, 0], [12, 0], [12, 8], [0, 8]],
             "defaults": { "pitch_deg": 40, "eave_height": 3, "overhang": 0 },
             "edges": [{}, { "gable": true }, {}, { "gable": true }] }])
}

// --------------------------------------------------------- the sentences

/// NAIVE-19: step 6 is where the origin is registered, and a client may read
/// it alone.
#[test]
fn step_6_and_the_skill_register_the_origin_shifted_for_unequal_overhangs() {
    let shift = "(shifted inwards by hand when the overhangs are unequal, as step 2 says)";
    for args in [
        json!({ "step": 6 }),
        json!({ "role": "builder", "step": 6 }),
    ] {
        says(&args.to_string(), &guide(args), shift);
    }
    let of_the_guide = shift.replace("step 2", "the guide's step 2");
    says("SKILL.md", &flat(&skill("tectora-roof")), &of_the_guide);
    let inwards = "shift `origin_sheet_mm` by the same overhangs (inwards, in sheet mm)";
    says("step 2", &guide(json!({ "step": 2 })), inwards);
}

/// R2-T1 (NAIVE-03): the skill's "resolve every warning" has the exception
/// of a floor plan, as the guide's step 6 has.
#[test]
fn the_skill_excepts_a_floor_plan_from_the_warnings_to_resolve() {
    says(
        "SKILL.md",
        &flat(&skill("tectora-roof")),
        "A floor plan draws no ridges, hips or valleys, so a `roof_line_on_drawing` or `roof_lines_on_drawing` warning against one is no fault.",
    );
}

/// R2-T2: whose roof definition an arc's walls carry. The corner between an
/// eave and the gable before it gets the eave's, and a bent gable none of its
/// own.
#[test]
fn the_guide_says_whose_roof_definition_an_arc_keeps() {
    nowhere("that keep the wall's roof definition");
    let text = guide(json!({ "topic": "towers" }));
    says(
        "towers",
        &text,
        "A rounded corner's walls carry the roof definition of the wall before the corner (of wall `index` when that one is a gable and wall `index` is not), a bend's that of the bent wall, except that a gable becomes eaves.",
    );
    let gables = |operation: Value| {
        let mut s = server();
        let id = job(&mut s, gable_house());
        let args = json!({ "part": 0, "operations": [operation] });
        call(&mut s, &id, "edit_walls", args).unwrap();
        let p = s.store.load(&id).unwrap();
        done(&s);
        let edges = &p.parts[0].edges;
        edges.iter().filter(|e| e.pitch_deg == 90.0).count()
    };
    // Corner 2 follows the gable 1 and is followed by the eave 2; corner 1
    // the other way round. Neither makes a wall of the arc a gable.
    for index in [1, 2] {
        let op = json!({ "op": "round_corner", "index": index, "radius": 1 });
        assert_eq!(gables(op), 2, "corner {index}");
    }
    let bend = json!({ "op": "bend_wall", "index": 1, "bulge": 4 });
    assert_eq!(gables(bend), 1, "the bent gable is none any more");
}

/// R2-T2: `pointed` is how a dormer is asked for, not how it is listed.
#[test]
fn the_guide_says_that_a_pointed_dormer_is_listed_as_gable() {
    says(
        "editor",
        &guide(json!({ "topic": "editor" })),
        "`pointed` is a gable dormer with a front wall of 0 and is listed as `gable`",
    );
    let mut s = server();
    let id = job(&mut s, gable_house());
    let dormer = json!({ "kind": "pointed", "start": [4, 1], "width": 2 });
    call(&mut s, &id, "add_dormer", dormer).unwrap();
    let p = s.call_tool("get_project", &json!({ "id": id })).unwrap();
    done(&s);
    assert_eq!(p["dormers"][0]["kind"], "gable", "{}", p["dormers"]);
}

/// R2-T3: a refusal has a code when a rule refuses, none when an argument is
/// missing or malformed.
#[test]
fn no_tool_is_promised_a_code_for_every_refusal() {
    nowhere("`set_evidence` refusals end with");
    nowhere("A tower or an arc refused for its values has its code");
    nowhere("A refused tower or arc ends with its code");
    let rule = "a missing or malformed argument has none";
    let (evidence, towers) = (
        guide(json!({ "topic": "roof-check" })),
        guide(json!({ "topic": "towers" })),
    );
    for (what, text, start) in [
        (
            "roof-check",
            evidence,
            "A refusal of a `set_evidence` rule ends with its code",
        ),
        ("towers", towers, "A refusal of a rule ends with its code"),
        (
            "SKILL.md",
            flat(&skill("tectora-roof")),
            "A refusal of a rule for towers and arcs ends with its code",
        ),
    ] {
        says(what, &text, start);
        says(what, &text, rule);
    }
    let mut s = server();
    let id = job(&mut s, gable_house());
    let mut refusal = |tool: &str, args: Value| {
        let e = call(&mut s, &id, tool, args.clone());
        e.expect_err(&format!("{tool} {args}"))
    };
    let tower = json!({ "center": [5, 4], "width": 0, "base_height": 9, "preset": "cone" });
    assert!(refusal("set_tower", tower).ends_with("(tower_size)"));
    // The one that begins with its code, as the guide says.
    let chimney = json!({ "kind": "chimney", "x": 5, "y": 2 });
    call(&mut s, &id, "add_object", chimney).unwrap();
    let mut refusal = |tool: &str, args: Value| {
        let e = call(&mut s, &id, tool, args.clone());
        e.expect_err(&format!("{tool} {args}"))
    };
    let over = json!({ "center": [5.2, 2.2], "width": 2, "base_height": 9, "preset": "cone" });
    assert!(refusal("set_tower", over).starts_with("tower_over_object: "));
    says(
        "towers",
        &guide(json!({ "topic": "towers" })),
        "(`tower_over_object` and `object_off_roof` stand at its start)",
    );
    let bare = json!({ "width": 2, "base_height": 9, "preset": "cone" });
    assert!(!refusal("set_tower", bare).ends_with(')'));
    let reading = json!({ "kind": "pitch", "value": 40, "part": 7, "wall": 0 });
    let e = refusal("set_evidence", json!({ "readings": [reading] }));
    assert!(e.ends_with("(evidence_target)"), "{e}");
    let e = refusal("set_evidence", json!({ "readings": [{ "kind": "nope" }] }));
    assert!(!e.ends_with(')'), "{e}");
}

/// R2-T3: no call answers `tower_missing`, so the guide does not name it.
#[test]
fn the_guide_names_no_code_for_a_tower_that_does_not_exist() {
    nowhere("tower_missing");
    let mut s = server();
    let id = job(&mut s, gable_house());
    let item = json!([{ "kind": "tower", "index": 4 }]);
    for (tool, args) in [
        ("set_tower", json!({ "index": 4, "width": 2 })),
        ("delete_items", json!({ "items": item })),
        (
            "transform_items",
            json!({ "items": item, "op": "move", "dx": 1 }),
        ),
    ] {
        let e = call(&mut s, &id, tool, args).expect_err(tool);
        assert!(e.contains("tower 4 does not exist"), "{tool}: {e}");
        assert!(!e.contains("tower_missing"), "{tool}: {e}");
    }
    done(&s);
}

/// R2-T4 (NAIVE-07): no check compares a chimney's size and place, so the
/// checker does it on the picture.
#[test]
fn the_checkers_brief_has_chimneys_compared_by_eye() {
    says(
        "the checker's brief",
        &guide(json!({ "role": "checker" })),
        "No check compares their size and position: compare them by eye on the overlay",
    );
}

/// From section objects (`INP-006`, PAIR-05): an object stored partly off the
/// roof may come nearer in steps.
#[test]
fn the_guide_and_the_skill_say_that_an_object_off_the_roof_may_come_nearer() {
    let steps = "may be brought nearer in steps";
    says("openings", &guide(json!({ "topic": "openings" })), steps);
    says("SKILL.md", &flat(&skill("tectora-roof")), steps);
    let mut s = server();
    let id = job(&mut s, gable_house());
    let mut p = s.store.load(&id).unwrap();
    let at = |x: f64, y: f64| tectora_core::geom::Point2::new(x, y);
    p.chimneys.push(tectora_core::model::Chimney {
        corners: vec![at(11.6, 1.0), at(12.4, 1.0), at(12.4, 1.8), at(11.6, 1.8)],
        height: 9.0,
    });
    s.store.save(Some(id.clone()), &p).unwrap();
    let item = json!([{ "kind": "chimney", "index": 0 }]);
    let mut by = |dx: f64| {
        let args = json!({ "items": item, "op": "move", "dx": dx });
        call(&mut s, &id, "transform_items", args)
    };
    let e = by(0.1).expect_err("further off");
    assert!(e.starts_with("object_off_roof: chimney 0"), "{e}");
    // Nearer, and still 0.2 m off; then onto it.
    by(-0.2).unwrap();
    by(-0.2).unwrap();
    done(&s);
}

/// From section objects: the valley is no example of `dormer_not_calculated`
/// any more (a front across it is refused with `dormer_below_roof`, a dormer
/// that runs back over it is calculated); a front on a ridge that faces down
/// neither slope is one.
#[test]
fn the_guide_names_a_dormer_the_calculation_really_leaves_out() {
    nowhere("it reaches over a valley into another");
    let text = guide(json!({ "topic": "warnings" }));
    says(
        "warnings",
        &text,
        "its front stands on a ridge and faces down neither slope, as after a hip was made a gable under it",
    );
    says(
        "warnings",
        &text,
        "a front with a corner under the roof, as across a valley, is refused before with `dormer_below_roof`, one that crosses a valley above it is calculated",
    );
    let mut s = server();
    // An L: the valley runs from its inward corner (4, 0) up the slope.
    let points = json!([
        [0, 0],
        [4, 0],
        [4, -6],
        [10, -6],
        [10, 0],
        [14, 0],
        [14, 8],
        [0, 8]
    ]);
    let values = json!({ "pitch_deg": 40, "eave_height": 3, "overhang": 0.3 });
    let id = job(&mut s, json!([{ "points": points, "defaults": values }]));
    let across = json!({ "kind": "gable", "start": [2.5, 0.3], "width": 3 });
    let e = call(&mut s, &id, "add_dormer", across).expect_err("across the valley");
    assert!(e.starts_with("dormer_below_roof"), "{e}");
    let warned = |s: &mut Server, id: &str| {
        let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
        c["parts"][0]["warnings"].to_string()
    };
    // Beside it, running back over it.
    let over = json!({ "kind": "gable", "start": [1.5, 0.3], "width": 1.6 });
    call(&mut s, &id, "add_dormer", over).unwrap();
    assert!(!warned(&mut s, &id).contains("dormer_not_calculated"));

    // On the west slope of a hip roof, facing west; then that end is a gable
    // and the ridge, at y = 4, runs on under the middle of the front.
    let house = json!([{ "points": [[0, 0], [12, 0], [12, 8], [0, 8]], "defaults": values }]);
    let id = job(&mut s, house);
    let west = json!({ "kind": "gable", "start": [1.5, 5], "width": 2, "angle_deg": 270 });
    call(&mut s, &id, "add_dormer", west).unwrap();
    assert!(!warned(&mut s, &id).contains("dormer_not_calculated"));
    let gable = json!({ "changes": [{ "index": 3, "gable": true }] });
    call(&mut s, &id, "update_edges", gable).unwrap();
    let told = warned(&mut s, &id);
    assert!(told.contains("dormer_not_calculated"), "{told}");
    done(&s);
}

// ------------------------------------ TEST-11: roof_continues goes along

/// A gable house 10 x 8 m without overhangs whose east gable, from (10, 0) to
/// (10, 8), continues. Its slopes are 40 and 30 degrees, so its two verges
/// differ and a mirror image is told from a turned one.
fn continuing_house() -> Value {
    json!([{ "points": [[0, 0], [10, 0], [10, 8], [0, 8]],
             "defaults": { "pitch_deg": 40, "eave_height": 3, "overhang": 0 },
             "edges": [{}, { "gable": true, "roof_continues": true },
                       { "pitch_deg": 30 }, { "gable": true }] }])
}

/// The lengths of the two verges: the ridge lies where both slopes meet.
fn verges() -> (f64, f64) {
    let (a, b) = (40f64.to_radians(), 30f64.to_radians());
    let south = 8.0 * b.tan() / (a.tan() + b.tan());
    (south / a.cos(), (8.0 - south) / b.cos())
}

/// The ends of every wall of building `part` that continues, in centimetres,
/// the lower one first.
fn continuing(p: &Project, part: usize) -> Vec<[(i64, i64); 2]> {
    let edges = &p.parts[part].edges;
    let cm = |v: f64| (v * 100.0).round() as i64;
    let at = |i: usize| {
        let s = edges[i % edges.len()].start;
        (cm(s.x), cm(s.y))
    };
    let on = (0..edges.len()).filter(|&i| edges[i].roof_continues);
    let ends = on.map(|i| {
        let mut e = [at(i), at(i + 1)];
        e.sort_unstable();
        e
    });
    ends.collect()
}

/// The lengths `calc` leaves out, left and right verge, and nothing else.
#[track_caller]
fn left_out(s: &mut Server, id: &str, left: f64, right: f64) {
    let c = s.call_tool("calc", &json!({ "id": id })).unwrap();
    let codes = &c["total"]["uncounted_lines_m"]["codes"];
    assert_eq!(codes.as_object().map(|o| o.len()), Some(2), "{codes}");
    for (code, want) in [("OL", left), ("OR", right)] {
        let got = codes[code].as_f64().unwrap_or(f64::NAN);
        // Each verge is rounded on its own, and copies are added up.
        assert!((got - want).abs() < 0.021, "{code}: {got}, not {want}");
    }
}

/// Catches: a building moved, turned or mirrored that loses `roof_continues`,
/// keeps it on the wall with the same number instead of the same place, or
/// counts its verge again. `copies` is the same for the copy beside it.
#[test]
fn a_moved_turned_or_mirrored_building_continues_on_the_same_wall() {
    let (south, north) = verges();
    assert!(north - south > 1.0);
    let wall = [(1000, 0), (1000, 800)];
    // Seen from outside an eave: the east gable is to the left of the north
    // slope and to the right of the south one.
    let (left, right) = (north, south);
    for (what, op, image, mirrored) in [
        (
            "moved",
            json!({ "op": "move", "dx": 30, "dy": 5 }),
            [(4000, 500), (4000, 1300)],
            false,
        ),
        // A quarter turn about (-10, 0).
        (
            "turned",
            json!({ "op": "rotate", "deg": 90, "centre": [-10, 0] }),
            [(-1800, 2000), (-1000, 2000)],
            false,
        ),
        // The mirror line x = 20.
        (
            "mirrored",
            json!({ "op": "mirror", "deg": 90, "centre": [20, 0] }),
            [(3000, 0), (3000, 800)],
            true,
        ),
    ] {
        let mut s = server();
        let id = job(&mut s, continuing_house());
        assert_eq!(continuing(&s.store.load(&id).unwrap(), 0), [wall]);
        left_out(&mut s, &id, left, right);
        let image_of = if mirrored {
            (right, left)
        } else {
            (left, right)
        };

        let mut args = op.clone();
        args["part"] = json!(0);
        call(&mut s, &id, "transform_part", args.clone()).unwrap();
        let p = s.store.load(&id).unwrap();
        assert_eq!(continuing(&p, 0), [image], "{what}");
        left_out(&mut s, &id, image_of.0, image_of.1);

        // The copy beside the building, which stays.
        let id = job(&mut s, continuing_house());
        args["copies"] = json!(1);
        call(&mut s, &id, "transform_part", args).unwrap();
        let p = s.store.load(&id).unwrap();
        assert_eq!(p.parts.len(), 2, "{what}");
        assert_eq!(continuing(&p, 0), [wall], "{what}: the original");
        assert_eq!(continuing(&p, 1), [image], "{what}: the copy");
        left_out(&mut s, &id, left + image_of.0, right + image_of.1);
        done(&s);
    }
}

/// Catches: a duplicated job that loses `roof_continues` or counts its verge.
#[test]
fn a_duplicated_job_continues_on_the_same_wall() {
    let mut s = server();
    let id = job(&mut s, continuing_house());
    let before = s.call_tool("calc", &json!({ "id": id })).unwrap();
    let args = json!({ "name": "Copy", "with_files": false });
    let r = call(&mut s, &id, "duplicate_project", args).unwrap();
    let copy = r["id"].as_str().unwrap().to_string();
    assert_ne!(copy, id);
    let p = s.store.load(&copy).unwrap();
    assert_eq!(continuing(&p, 0), [[(1000, 0), (1000, 800)]]);
    let after = s.call_tool("calc", &json!({ "id": copy })).unwrap();
    for key in ["uncounted_lines_m", "lines_by_dacad_code_m"] {
        assert_eq!(after["total"][key], before["total"][key], "{key}");
    }
    let (south, north) = verges();
    let total = after["total"]["uncounted_lines_m"]["total"].as_f64();
    assert!((total.unwrap() - south - north).abs() < 0.011, "{total:?}");
    done(&s);
}
